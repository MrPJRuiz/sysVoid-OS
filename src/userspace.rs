use core::arch::{asm, global_asm};
use core::ptr::{addr_of, addr_of_mut};

use crate::file_calls::{Request, Service};

use crate::{
    elf::Executable, memory::FrameAllocator, paging::UserPages, serial, timer::SliceTimer,
};

const KERNEL_CODE: u16 = 0x08;
const KERNEL_DATA: u16 = 0x10;
const USER_CODE: u16 = 0x1b;
const USER_DATA: u16 = 0x23;
const TSS_SELECTOR: u16 = 0x28;
pub const SYSCALL_VECTOR: usize = 0x80;

#[repr(C, packed)]
struct Tss {
    reserved0: u32,
    rsp: [u64; 3],
    reserved1: u64,
    ist: [u64; 7],
    reserved2: u64,
    reserved3: u16,
    io_map_offset: u16,
}

#[repr(C, packed)]
struct GdtPointer {
    limit: u16,
    base: *const u64,
}

#[repr(C, align(16))]
struct KernelStack([u8; 16 * 1024]);

static mut RING0_STACK: KernelStack = KernelStack([0; 16 * 1024]);
static mut TSS: Tss = Tss {
    reserved0: 0,
    rsp: [0; 3],
    reserved1: 0,
    ist: [0; 7],
    reserved2: 0,
    reserved3: 0,
    io_map_offset: size_of::<Tss>() as u16,
};

static mut GDT: [u64; 7] = [
    0,
    0x00af_9a00_0000_ffff, // Kernel code, 64-bit.
    0x00cf_9200_0000_ffff, // Kernel data.
    0x00af_fa00_0000_ffff, // User code, 64-bit.
    0x00cf_f200_0000_ffff, // User data.
    0,
    0,
];

// Field order matches the software pushes and the CPU's IRETQ frame.
#[repr(C)]
#[derive(Default)]
struct Registers {
    r15: u64,
    r14: u64,
    r13: u64,
    r12: u64,
    r11: u64,
    r10: u64,
    r9: u64,
    r8: u64,
    rdi: u64,
    rsi: u64,
    rbp: u64,
    rbx: u64,
    rdx: u64,
    rcx: u64,
    rax: u64,
    rip: u64,
    cs: u64,
    rflags: u64,
    rsp: u64,
    ss: u64,
}

#[repr(C, align(16))]
struct Context {
    fx: [u8; 512],
    registers: Registers,
    fault: [u64; 4],
    gs_base: u64,
}

impl Context {
    fn new(pages: &UserPages, input: u64, probe: bool, timer_enabled: bool, files: bool) -> Self {
        let mut fx = [0; 512];
        fx[..2].copy_from_slice(&0x037f_u16.to_le_bytes());
        fx[24..28].copy_from_slice(&0x1f80_u32.to_le_bytes());
        Self {
            fx,
            fault: [0; 4],
            gs_base: 0,
            registers: Registers {
                rip: pages.entry,
                cs: u64::from(USER_CODE),
                rflags: if timer_enabled { 0x202 } else { 2 }, // IOPL zero.
                rsp: pages.stack_top,
                ss: u64::from(USER_DATA),
                rdi: input,
                r8: u64::from(files),
                r9: if files { pages.supervisor_alias } else { 0 },
                rdx: u64::from(cfg!(feature = "preemption-self-test") && input == 41),
                rsi: if probe { pages.supervisor_alias } else { 0 },
                ..Registers::default()
            },
        }
    }
}

const _: () = {
    assert!(size_of::<Registers>() == 160);
    assert!(core::mem::offset_of!(Context, registers) == 512);
};

global_asm!(
    include_str!("userspace.s"),
    register_offset = const core::mem::offset_of!(Context, registers),
    frame_bytes = const size_of::<Registers>(),
    frame_qwords = const size_of::<Registers>() / size_of::<u64>(),
    kernel_data = const KERNEL_DATA,
    fault_offset = const core::mem::offset_of!(Context, fault),
    env_enabled = const cfg!(feature = "win32-env-self-test") as u8,
    gs_offset = const core::mem::offset_of!(Context, gs_base),
);

unsafe extern "efiapi" {
    fn sysvoid_enter_user(context: *mut Context) -> u32;
    pub fn sysvoid_syscall_entry();
}

unsafe extern "C" {
    fn sysvoid_preempt_entry();
}

struct Task {
    pages: UserPages,
    context: Context,
    id: u64,
    expected_status: u64,
    #[cfg(feature = "win32-memory-self-test")]
    last_error: u32,
    #[cfg(feature = "win32-env-self-test")]
    launch_env: Option<crate::win32_env::launch::Environment>,
    #[cfg(feature = "win32-env-self-test")]
    launch_paths: Option<crate::win32_env::launch::paths::Paths>,
    #[cfg(feature = "win32-dynamic-self-test")]
    modules:Option<crate::win32_dynamic::Modules>,
    #[cfg(feature = "win32-user32-self-test")]
    windows:Option<crate::win32_user32::Windows>,
    #[cfg(feature = "win32-gdi32-self-test")]
    graphics:Option<crate::win32_gdi32::Graphics>,
    #[cfg(feature = "win32-dxgi-self-test")]
    dxgi:Option<crate::win32_dxgi::Dxgi>,
    #[cfg(feature = "win32-dxgi-self-test")]
    d3d12:bool,
    #[cfg(feature="win32-d3d12-object-self-test")]
    d3objects:Option<crate::frame_span::FrameOwned<crate::win32_d3d12_objects::Objects>>,
    #[cfg(feature = "win32-render-self-test")]
    software:Option<crate::software_gpu::Device>,
    #[cfg(feature = "win32-files-self-test")]
    win32_handles: crate::win32_files::Handles,
    #[cfg(feature = "win32-files-self-test")]
    win32_file_only: bool,
    finished: bool,
    faulted: bool,
}

impl Task {
    fn new(
        frames: &mut FrameAllocator,
        program: &crate::load_layout::Layout<'_>,
        id: u64,
        input: u64,
        timer_enabled: bool,
        files: bool,
    ) -> Option<Self> {
        let mut pages = UserPages::build(frames, program)?;
        let address = pages.stack_top - 32;
        let expected = [id as u8; 32];
        let mut actual = [0; 32];
        let mut untouched = [0xcc; 2];
        let guard = pages.stack_top - 4096 - 1;
        if !pages.copy_to_user(address, &expected)
            || !pages.copy_from_user(address, &mut actual)
            || actual != expected
            || pages.copy_to_user(pages.entry, &[0xff])
            || pages.copy_from_user(pages.supervisor_alias, &mut untouched)
            || pages.copy_from_user(guard, &mut untouched)
            || untouched != [0xcc; 2]
            || pages.copy_to_user(pages.stack_top - 1, &[0x99; 2])
            || !pages.copy_from_user(address, &mut actual)
            || actual != expected
        {
            return None;
        }
        let context = Context::new(
            &pages,
            input,
            cfg!(feature = "user-isolation-self-test"),
            timer_enabled,
            files,
        );
        Some(Self {
            pages,
            context,
            id,
            expected_status: input + 1,
            #[cfg(feature = "win32-memory-self-test")]
            last_error: 0,
            #[cfg(feature = "win32-env-self-test")]
            launch_env: None,
            #[cfg(feature = "win32-env-self-test")]
            launch_paths: None,
            #[cfg(feature = "win32-dynamic-self-test")]
            modules:None,
            #[cfg(feature = "win32-user32-self-test")]
            windows:None,
            #[cfg(feature = "win32-gdi32-self-test")]
            graphics:None,
            #[cfg(feature = "win32-dxgi-self-test")]
            dxgi:None,
            #[cfg(feature = "win32-dxgi-self-test")]
            d3d12:false,
            #[cfg(feature="win32-d3d12-object-self-test")]
            d3objects:None,
            #[cfg(feature = "win32-render-self-test")]
            software:None,
            #[cfg(feature = "win32-files-self-test")]
            win32_handles: crate::win32_files::Handles::new(),
            #[cfg(feature = "win32-files-self-test")]
            win32_file_only: false,
            finished: false,
            faulted: false,
        })
    }

    fn dispatch(
        &mut self,
        timer: Option<&SliceTimer>,
        service: &mut impl Service,
    ) -> Result<(), &'static [u8]> {
        self.pages.activate();
        if let Some(timer) = timer {
            timer.arm();
        }
        let action = unsafe { sysvoid_enter_user(&mut self.context) };
        if let Some(timer) = timer {
            timer.disarm();
        }
        self.pages.restore_boot_root();
        #[cfg(feature = "win32-dynamic-self-test")]
        if matches!(action,1|5) && self.modules.is_some(){
            if !self.pages.dynamic_map(false){return Err(b"dynamic teardown failed");}
            self.modules=None;
        }
        #[cfg(feature = "win32-user32-self-test")]
        if matches!(action,1|5) {if let Some(windows)=self.windows.as_mut(){windows.clear();}}
        #[cfg(feature = "win32-gdi32-self-test")]
        if matches!(action,1|5){if let Some(g)=self.graphics.as_mut(){g.clear();}}
        #[cfg(feature = "win32-dxgi-self-test")]
        if matches!(action,1|5){if let Some(d)=self.dxgi.as_mut(){d.clear();}}
        #[cfg(feature = "win32-render-self-test")]
        if matches!(action,1|5){if let Some(d)=self.software.as_mut(){d.clear();}}
        #[cfg(feature="win32-d3d12-object-self-test")]
        if matches!(action,1|5){if let Some(d)=self.d3objects.as_mut(){if !d.clear(&mut self.pages){return Err(b"D3D12 mapping cleanup failed");}}}
        match action {
            1 => {
                self.log(b" exited with status=");
                serial::write_hex(self.context.registers.rax);
                serial::write(b"\r\n");
                service.close_task(self.id)?;
                if self.context.registers.rax != self.expected_status {
                    serial::write(b"sysVoid: unexpected ring-3 exit status\r\n");
                    return Err(b"unexpected ring-3 exit status");
                }
                self.finished = true;
            }
            5 => {
                self.log(b" terminated after user fault vector=");
                for value in self.context.fault {
                    serial::write_hex(value);
                    serial::write(b" ");
                }
                serial::write(b"\r\n");
                self.finished = true;
                self.faulted = true;
                service.close_task(self.id)?;
            }
            2 => {
                self.log(b" yielded\r\n");
            }
            3 => self.log(b" preempted\r\n"),
            #[cfg(feature = "win32-memory-self-test")]
            7 => {
                let r = &self.context.registers;
                let result = match r.rax {
                    5 => self.pages.win32_allocate(r.rcx, r.rdx, r.r8, r.r9),
                    6 => self.pages.win32_release(r.rcx, r.rdx, r.r8),
                    7 => self.pages.win32_protect(r.rcx, r.rdx, r.r8, r.r9),
                    8 => Ok(u64::from(self.read_last_error()?)),
                    9 => {
                        self.write_last_error(r.rcx as u32)?;
                        Ok(0)
                    }
                    _ => Err(87),
                };
                self.context.registers.rax = match result {
                    Ok(value) => value,
                    Err(code) => {
                        self.write_last_error(code)?;
                        0
                    }
                };
            }
            #[cfg(feature = "win32-process-self-test")]
            6 => {
                // Return scheduler-owned process identity, never a guest-supplied ID.
                self.context.registers.rax = u64::from(u32::try_from(self.id).map_err(|_| &b"process ID out of DWORD range"[..])?);
            }
            #[cfg(feature = "win32-files-self-test")]
            8 => {
                let r = &self.context.registers;
                let op = r.rax;
                let args = [r.rcx,r.rdx,r.r8,r.r9,r.r10];
                let result = match op {
                    28 => self.win32_handles.open(self.id, &mut self.pages, service, args),
                    29 => self.win32_handles.read(self.id, &mut self.pages, service, args),
                    30 => {
                        #[cfg(feature = "win32-spawn-self-test")]
                        if let Some(result)=service.process_call(self.id,&mut self.pages,30,args){result}
                        else {self.win32_handles.close(self.id,&mut self.pages,service,args[0])}
                        #[cfg(not(feature = "win32-spawn-self-test"))]
                        self.win32_handles.close(self.id,&mut self.pages,service,args[0])
                    },
                    #[cfg(feature = "win32-write-self-test")]
                    31 => self.win32_handles.write(self.id, &mut self.pages, service, args),
                    #[cfg(feature = "win32-write-self-test")]
                    32 => self.win32_handles.mkdir(self.id, &mut self.pages, service, args[0], args[1]),
                    #[cfg(feature = "win32-write-self-test")]
                    33 => self.win32_handles.seek(self.id, &mut self.pages, service, args[0], args[1], args[2], args[3]),
                    #[cfg(feature = "win32-write-self-test")]
                    34 => self.win32_handles.flush(self.id, &mut self.pages, service, args[0]),
                    #[cfg(feature = "win32-write-self-test")]
                    35 => self.win32_handles.mutate_file(self.id, &self.pages, service, args[0], None),
                    #[cfg(feature = "win32-write-self-test")]
                    36 => self.win32_handles.mutate_file(self.id, &self.pages, service, args[0], Some(args[1])),
                    _ => Err(87),
                };
                self.context.registers.rax = match result {
                    Ok(value) => value,
                    Err(code) => {
                        self.write_last_error(code)?;
                        if op == 28 { u64::MAX } else { 0 }
                    }
                };
            }
            #[cfg(feature = "win32-registry-self-test")]
            9 => {
                let r = &self.context.registers;
                let status = service.registry_call(self.id, &mut self.pages, r.rax,
                    [r.rcx,r.rdx,r.r8,r.r9,r.r10]);
                // Registry APIs return LSTATUS directly, not GetLastError.
                self.context.registers.rax = u64::from(status);
            }
            #[cfg(feature = "win32-env-self-test")]
            10 => {
                let r=&self.context.registers;
                let op=r.rax;
                let args=[r.rcx,r.rdx,r.r8];
                let result=match self.launch_env.as_mut(){
                    Some(env)=>match op {
                        46=>Ok((crate::win32_env::COMMAND_LINE as u64,false)),
                        47=>env.get_user(&mut self.pages,args[0],args[1],args[2]as u32),
                        48=>env.set_user(&self.pages,args[0],args[1]).map(|n|(n,false)),
                        _=>Err(87),
                    },
                    None=>Err(50),
                };
                self.context.registers.rax=match result{
                    Ok((n,clear))=>{if clear{self.write_last_error(0)?;}n},
                    Err(code)=>{self.write_last_error(code)?;0},
                };
            }
            #[cfg(feature = "win32-env-self-test")]
            11 => {
                let r=&self.context.registers;
                let args=[r.rcx,r.rdx,r.r8,r.r9];
                let result=match self.launch_paths.as_mut(){
                    Some(paths)=>match r.rax {
                        49=>paths.module_user(&mut self.pages,args[0],args[1],args[2]as u32),
                        50=>paths.current_user(&mut self.pages,args[0]as u32,args[1]).map(|n|(n,false)),
                        51=>paths.set_user(&self.pages,args[0]).map(|n|(n,false)),
                        52=>paths.full_user(&mut self.pages,args[0],args[1]as u32,args[2],args[3]).map(|n|(n,false)),
                        _=>Err(87),
                    },
                    None=>Err(50),
                };
                self.context.registers.rax=match result{
                    Ok((n,truncated))=>{if truncated{self.write_last_error(122)?;}n},
                    Err(code)=>{self.write_last_error(code)?;0},
                };
            }
            #[cfg(feature = "win32-spawn-self-test")]
            12 => {
                let r=&self.context.registers;
                let op=r.rax;
                let args=[r.rcx,r.rdx,r.r8,r.r9,r.r10];
                let result=service.process_call(self.id,&mut self.pages,op,args).unwrap_or(Err(50));
                self.context.registers.rax=match result{
                    Ok(value)=>value,
                    Err(code)=>{self.write_last_error(code)?;if op==55{u64::from(u32::MAX)}else{0}}
                };
            }
            #[cfg(feature = "win32-dynamic-self-test")]
            13 => {
                let r=&self.context.registers;
                let (op,a,b)=(r.rax,r.rcx,r.rdx);
                let result=match self.modules.as_mut(){
                    Some(modules)=>{
                        let result=match op{
                            57=>modules.load(&self.pages,a),
                            58=>modules.free(a),
                            59=>modules.handle(&self.pages,a),
                            60=>modules.proc(&self.pages,a,b),
                            _=>Err(87),
                        };
                        if result.is_ok() && !self.pages.dynamic_map(modules.loaded()){
                            return Err(b"dynamic mapping invariant failed");
                        }
                        result
                    },
                    None=>Err(50),
                };
                self.context.registers.rax=match result{
                    Ok(n)=>n,Err(code)=>{self.write_last_error(code)?;0}
                };
            }
            #[cfg(feature = "win32-user32-self-test")]
            14 => {
                let r=&self.context.registers;
                let op=r.rax;let args=[r.rcx,r.rdx,r.r8,r.r9,r.r10];
                #[cfg(feature = "win32-present-self-test")]
                let result=if matches!(op,80|81){
                    match (self.windows.as_ref(),self.graphics.as_mut()){
                        (Some(w),Some(g))=>w.view(args[0]).and_then(|(_,_,width,height,_)|{
                            if op==80{g.get_dc(args[0],width,height)}else{g.release_dc(args[0],args[1])}
                        }),
                        _=>Err(50),
                    }
                }else{
                    let result=self.windows.as_mut().map_or(Err(50),|w|w.call(&mut self.pages,op,args));
                    if op==62&&result.is_ok(){if let Some(g)=self.graphics.as_mut(){g.detach(args[0]);}}
                    result
                };
                #[cfg(not(feature = "win32-present-self-test"))]
                let result=self.windows.as_mut().map_or(Err(50),|w|w.call(&mut self.pages,op,args));
                self.context.registers.rax=match result{Ok(n)=>n,Err(code)=>{self.write_last_error(code)?;0}};
            }
            #[cfg(feature = "win32-gdi32-self-test")]
            15 => {
                let r=&self.context.registers;let op=r.rax;let args=[r.rcx,r.rdx,r.r8,r.r9,r.r10];
                let result=self.graphics.as_mut().map_or(Err(50),|g|g.call(&self.pages,op,args));
                self.context.registers.rax=match result{Ok(n)=>n,Err(code)=>{self.write_last_error(code)?;if matches!(op,72|73){u64::from(u32::MAX)}else{0}}};
            }
            #[cfg(feature = "win32-dxgi-self-test")]
            16 => {
                let r=&self.context.registers;let op=r.rax;let args=[r.rcx,r.rdx,r.r8,r.r9,r.r10];
                // Only the dedicated pair exercises the public constructor.
                // Normal capability probes still report unsupported.
                #[cfg(feature="dxil-pe-self-test")]
                if op==95&&self.d3d12&&matches!(self.id,0x6a01|0x6a02|0x6b01|0x6b02|0x6c01|0x6c02|0x6d01|0x6d02|0x6e01|0x6e02|0x6f01|0x6f02){
                    self.context.registers.rax=self.d3objects.as_mut().map_or(0x887a0004,|d|d.call(&mut self.pages,op,args));
                    return Ok(());
                }
                self.context.registers.rax=if op==95&&self.d3d12{crate::win32_dxgi::create_device(&mut self.pages,args)}
                    else{self.dxgi.as_mut().map_or(0x887a0004,|d|d.call(&mut self.pages,op,args))};
            }
            #[cfg(feature = "win32-render-self-test")]
            17 => {
                let r=&self.context.registers;let op=r.rax;let args=[r.rcx,r.rdx,r.r8,r.r9,r.r10];
                self.context.registers.rax=self.software.as_mut().map_or(0,|d|crate::software_gpu_calls::call(d,&mut self.pages,op,args));
            }
            #[cfg(feature="win32-d3d12-object-self-test")]
            18 => {
                let r=&self.context.registers;let op=r.rax;let args=[r.rcx,r.rdx,r.r8,r.r9,r.r10];
                self.context.registers.rax=self.d3objects.as_mut().map_or(0x80004001,|d|d.call(&mut self.pages,op,args));
            }
            4 => {
                let r = &self.context.registers;
                let request = Request {
                    operation: r.rax,
                    args: [r.rdi, r.rsi, r.rdx, r.r10],
                };
                #[cfg(feature = "win32-files-self-test")]
                let reply = if self.win32_file_only {
                    crate::file_calls::Reply { value: 0, status: crate::file_calls::Status::Unavailable }
                } else { service.call(self.id, &mut self.pages, request) };
                #[cfg(not(feature = "win32-files-self-test"))]
                let reply = service.call(self.id, &mut self.pages, request);
                self.context.registers.rax = reply.value;
                self.context.registers.rdx = reply.status as u64;
            }
            _ => return Err(b"unknown userspace scheduler action"),
        }
        Ok(())
    }

    #[cfg(feature = "win32-memory-self-test")]
    fn read_last_error(&self) -> Result<u32, &'static [u8]> {
        #[cfg(feature = "win32-env-self-test")]
        if self.context.gs_base != 0 {
            let mut bytes = [0; 4];
            if !self.pages.copy_from_user(crate::win32_env::LAST_ERROR, &mut bytes) {
                return Err(b"TEB last-error read failed");
            }
            return Ok(u32::from_le_bytes(bytes));
        }
        Ok(self.last_error)
    }

    #[cfg(feature = "win32-memory-self-test")]
    fn write_last_error(&mut self, value: u32) -> Result<(), &'static [u8]> {
        #[cfg(feature = "win32-env-self-test")]
        if self.context.gs_base != 0
            && !self.pages.copy_to_user(crate::win32_env::LAST_ERROR, &value.to_le_bytes()) {
            return Err(b"TEB last-error write failed");
        }
        self.last_error = value;
        Ok(())
    }

    fn log(&self, message: &[u8]) {
        serial::write(b"sysVoid: task ");
        serial::write_hex(self.id);
        serial::write(message);
    }
}

#[cfg_attr(feature = "file-syscall-self-test", allow(dead_code))]
pub fn run(frames: &mut FrameAllocator, image: &[u8], timer_verified: bool) -> ! {
    if let Err(error) = run_with_service(
        frames,
        image,
        timer_verified,
        &mut crate::file_calls::Unavailable,
    ) {
        serial::write(error);
    }
    crate::halt()
}
pub fn run_with_service(
    frames: &mut FrameAllocator,
    image: &[u8],
    timer_verified: bool,
    service: &mut impl Service,
) -> Result<(), &'static [u8]> {
    run_session(frames, image, timer_verified, 1, service)
}
/// Launch a pair with scheduler-owned, non-reused task IDs.
pub fn run_session(
    frames: &mut FrameAllocator,
    image: &[u8],
    timer_verified: bool,
    first_id: u64,
    service: &mut impl Service,
) -> Result<(), &'static [u8]> {
    run_session_report(frames, image, timer_verified, first_id, service).map(|_| ())
}
/// Number of terminated user contexts; storage/cleanup failures remain errors.
pub fn run_session_report(
    frames: &mut FrameAllocator,
    image: &[u8],
    timer_verified: bool,
    first_id: u64,
    service: &mut impl Service,
) -> Result<usize, &'static [u8]> {
    let second_id = first_id
        .checked_add(1)
        .filter(|_| first_id != 0)
        .ok_or(&b"invalid session task IDs"[..])?;
    let Some(program) = Executable::parse(image) else {
        serial::write(b"sysVoid: rejected boot executable ELF\r\n");
        return Err(b"rejected boot executable ELF");
    };
    let program = program.layout().ok_or(&b"ELF mapping layout refused"[..])?;
    serial::write(b"sysVoid: validated external x86-64 ELF\r\n");
    install_segments();
    let timer = SliceTimer::after_probe(timer_verified);
    if timer.is_some() {
        crate::exceptions::install_with_timer(sysvoid_preempt_entry);
    } else {
        crate::exceptions::install();
    }

    let checkpoint = frames.checkpoint();
    let (first_root, faulted) = {
        let (Some(first), Some(second)) = (
            Task::new(
                frames,
                &program,
                first_id,
                41,
                timer.is_some(),
                service.enabled(),
            ),
            Task::new(
                frames,
                &program,
                second_id,
                6,
                timer.is_some(),
                service.enabled(),
            ),
        ) else {
            serial::write(b"sysVoid: could not construct two userspace address spaces\r\n");
            return Err(b"could not construct userspace address spaces");
        };
        if first.pages.supervisor_alias == second.pages.supervisor_alias {
            serial::write(b"sysVoid: tasks received overlapping code frames\r\n");
            return Err(b"overlapping userspace code frames");
        }
        let first_root = first.pages.root_address();
        let mut first_stack = [0; 32];
        let mut second_stack = [0; 32];
        if !first
            .pages
            .copy_from_user(first.pages.stack_top - 32, &mut first_stack)
            || !second
                .pages
                .copy_from_user(second.pages.stack_top - 32, &mut second_stack)
            || first_stack != [first_id as u8; 32]
            || second_stack != [second_id as u8; 32]
        {
            serial::write(b"sysVoid: user buffer copies crossed task address spaces\r\n");
            return Err(b"user buffer address-space isolation failed");
        }
        serial::write(
            b"sysVoid: checked user buffer copies and invalid-pointer isolation verified\r\n",
        );
        let mut tasks = [first, second];
        serial::write(b"sysVoid: switched to kernel-owned page-table roots for two tasks\r\n");
        while tasks.iter().any(|task| !task.finished) {
            for task in tasks.iter_mut().filter(|task| !task.finished) {
                task.dispatch(timer.as_ref(), service)?;
            }
        }
        #[cfg(feature = "file-fault-recovery-self-test")]
        {
            if !tasks[0].faulted
                || tasks[1].faulted
                || !match tasks[0].context.fault[0] {
                    14 => {
                        tasks[0].context.fault[1] == 5
                            && tasks[0].context.fault[3] == tasks[0].pages.supervisor_alias
                    }
                    0 | 6 => tasks[0].context.fault[1] == 0 && tasks[0].context.fault[3] == 0,
                    _ => false,
                }
            {
                return Err(b"file crash recovery metadata or peer failed");
            }
            serial::write(b"sysVoid: file crash contained; healthy peer completed\r\n");
        }
        (first_root, tasks.iter().filter(|task| task.faulted).count())
    };

    service.idle()?;
    // Both tasks have exited, and the original root is active again.
    unsafe { frames.rewind(checkpoint) };
    let probe_checkpoint = frames.checkpoint();
    let reclaimed = frames.allocate().map(|frame| frame.address());
    // This temporary frame has no surviving owner or mapping.
    unsafe {
        frames.rewind(probe_checkpoint);
    }
    if reclaimed != Some(first_root) {
        serial::write(b"sysVoid: could not reuse reclaimed task frames\r\n");
        return Err(b"could not reuse reclaimed task frames");
    }
    serial::write(b"sysVoid: completed two cooperative ring-3 tasks with reclaimed frames\r\n");
    Ok(faulted)
}

fn install_segments() {
    let stack_top = addr_of!(RING0_STACK).addr() + size_of::<KernelStack>();
    let tss_base = addr_of!(TSS).addr() as u64;
    let tss_limit = (size_of::<Tss>() - 1) as u64;
    let low = tss_limit
        | ((tss_base & 0x00ff_ffff) << 16)
        | (0x89 << 40)
        | (((tss_base >> 24) & 0xff) << 56);
    unsafe {
        addr_of_mut!(TSS.rsp)
            .cast::<u64>()
            .write_unaligned(stack_top as u64);
        let table = addr_of_mut!(GDT).cast::<u64>();
        table.add(5).write(low);
        table.add(6).write(tss_base >> 32);
    }
    let descriptor = GdtPointer {
        limit: (size_of::<[u64; 7]>() - 1) as u16,
        base: addr_of!(GDT).cast(),
    };
    unsafe {
        asm!(
            "lgdt [{descriptor}]",
            "push {code}",
            "lea rax, [rip + 2f]",
            "push rax",
            "retfq",
            "2:",
            "mov ax, {data}",
            "mov ss, ax",
            "mov ds, ax",
            "mov es, ax",
            "mov ax, {tss}",
            "ltr ax",
            descriptor = in(reg) addr_of!(descriptor),
            code = const KERNEL_CODE,
            data = const KERNEL_DATA,
            tss = const TSS_SELECTOR,
            out("rax") _,
        );
    }
    // The firmware's old GS selector need not be valid in our new GDT.
    // This single-core prototype has no kernel GS-relative data.
    #[cfg(feature = "win32-env-self-test")]
    unsafe {
        asm!(
            "xor eax, eax",
            "mov gs, ax",
            "mov ecx, 0xc0000101",
            "xor edx, edx",
            "wrmsr",
            out("eax") _, out("ecx") _, out("edx") _, options(nostack),
        );
    }
}

#[unsafe(no_mangle)]
extern "efiapi" fn sysvoid_user_event(context: &mut Context, timer_interrupt: u64) -> u32 {
    let registers = &mut context.registers;
    if registers.cs != u64::from(USER_CODE) {
        serial::write(b"sysVoid: unexpected userspace call origin\r\n");
        crate::halt();
    }
    if timer_interrupt != 0 {
        crate::timer::acknowledge_slice();
        return 3;
    }
    match registers.rax {
        1 => {
            registers.rax = registers.rdi;
            1 // Exit to the scheduler.
        }
        2 => {
            registers.rax = registers.rdi.wrapping_add(1);
            0 // Resume this task.
        }
        3 => {
            registers.rax = 0;
            2 // Yield to the scheduler.
        }
        #[cfg(feature = "win32-process-self-test")]
        4 => 6, // Resolve the current process ID on the owned scheduler stack.
        #[cfg(feature = "win32-memory-self-test")]
        5..=9 => 7, // Page-table changes only after restoring the boot root.
        #[cfg(feature = "win32-files-self-test")]
        28..=30 => 8,
        #[cfg(feature = "win32-write-self-test")]
        31..=36 => 8,
        #[cfg(feature = "win32-registry-self-test")]
        37..=45 => 9,
        #[cfg(feature = "win32-env-self-test")]
        46..=48 => 10,
        #[cfg(feature = "win32-env-self-test")]
        49..=52 => 11,
        #[cfg(feature = "win32-spawn-self-test")]
        53..=56 => 12,
        #[cfg(feature = "win32-dynamic-self-test")]
        57..=60 => 13,
        #[cfg(feature = "win32-user32-self-test")]
        61..=68 | 77..=84 => 14,
        #[cfg(feature = "win32-gdi32-self-test")]
        69..=76 => 15,
        #[cfg(feature = "win32-dxgi-self-test")]
        85..=95 => 16,
        #[cfg(feature = "win32-render-self-test")]
        96..=106 => 17,
        #[cfg(feature="win32-d3d12-object-self-test")]
        107..=172 => 18,
        #[cfg(feature="dxil-pe-self-test")]
        173..=174 => 18,
        #[cfg(feature="win32-d3d12-object-self-test")]
        175 => 18,
        #[cfg(feature="dxil-pe-self-test")]
        176 => 18,
        #[cfg(feature="win32-d3d12-object-self-test")]
        177 => 18,
        #[cfg(feature="dxil-pe-self-test")]
        178..=182 => 18,
        crate::file_calls::FIRST..=crate::file_calls::LAST => 4, // Defer onto the owned kernel stack.
        _ => {
            registers.rax = u64::MAX;
            registers.rdx = crate::file_calls::Status::Invalid as u64;
            0
        }
    }
}

/// Executes only the original embedded import-free probe, never a user-selected EXE.
#[cfg(feature = "pe-execution-self-test")]
pub fn verify_pe_execution(
    frames: &mut FrameAllocator,
    timer_verified: bool,
    #[cfg(feature="virtio-texture-self-test")]
    texture_frame:&mut [[u32;1024];3],
) -> Result<(), &'static [u8]> {
    let plan = crate::pe_process::Plan::parse(include_bytes!("../assets/pe/return42-user.exe"))
        .map_err(|_| &b"PE process plan refused\r\n"[..])?;
    let layout = plan
        .layout()
        .map_err(|_| &b"PE process layout refused\r\n"[..])?;
    let data = plan
        .image()
        .sections()
        .find(|s| &s.name[..5] == b".data")
        .ok_or(&b"PE probe data section missing"[..])?;
    let data_address = plan.image().preferred_base() + u64::from(data.rva);
    install_segments();
    let timer = SliceTimer::after_probe(timer_verified);
    if timer.is_some() {
        crate::exceptions::install_with_timer(sysvoid_preempt_entry);
    } else {
        crate::exceptions::install();
    }
    let checkpoint = frames.checkpoint();
    let outcome = (|| {
        let mut first = Task::new(frames, &layout, 0x1001, 41, timer.is_some(), false)
            .ok_or(&b"PE first process construction failed"[..])?;
        let mut second = Task::new(frames, &layout, 0x1002, 41, timer.is_some(), false)
            .ok_or(&b"PE second process construction failed"[..])?;
        let root = first.pages.root_address();
        if root == second.pages.root_address() {
            return Err(&b"PE process roots overlap"[..]);
        }
        for task in [&mut first, &mut second] {
            let mut value = [0xff; 4];
            if !task.pages.copy_from_user(data_address, &mut value)
                || value != [0; 4]
                || task.pages.copy_to_user(plan.image().preferred_base(), b"X")
                || task.pages.copy_to_user(
                    plan.image().preferred_base() + u64::from(plan.image().entry_rva()),
                    b"X",
                )
                || !task.pages.copy_to_user(data_address, &[0; 4])
            {
                return Err(&b"PE initial page permissions or data failed"[..]);
            }
        }
        serial::write(b"sysVoid: PE32+ isolated Win64 probe entering ring 3\r\n");
        let mut service = crate::file_calls::Unavailable;
        while !first.finished {
            first.dispatch(timer.as_ref(), &mut service)?;
        }
        let mut value = [0; 4];
        if !first.pages.copy_from_user(data_address, &mut value) || value != 42u32.to_le_bytes() {
            return Err(&b"PE first process state missing"[..]);
        }
        if !second.pages.copy_from_user(data_address, &mut value) || value != [0; 4] {
            return Err(&b"PE private data crossed process roots"[..]);
        }
        while !second.finished {
            second.dispatch(timer.as_ref(), &mut service)?;
        }
        if !second.pages.copy_from_user(data_address, &mut value) || value != 42u32.to_le_bytes() {
            return Err(&b"PE second process state missing"[..]);
        }
        serial::write(
            b"sysVoid: PE32+ probes returned 42; CPL3 Win64 stack and private data verified\r\n",
        );
        Ok(root)
    })();
    // All tasks are dropped and dispatch restored the boot root before any Result.
    // This dedicated probe uses no device/DMA allocations or external file service.
    unsafe { frames.rewind(checkpoint) };
    let root = outcome?;
    let checkpoint = frames.checkpoint();
    let reclaimed = frames.allocate().map(|f| f.address());
    unsafe { frames.rewind(checkpoint) };
    if reclaimed != Some(root) {
        return Err(b"PE process frames were not reclaimed");
    }
    serial::write(b"sysVoid: PE32+ process frames reclaimed; experimental execution complete\r\n");
    #[cfg(feature = "pe-pair-execution-self-test")]
    verify_pe_pair(frames, timer_verified)?;
    #[cfg(feature = "pe-pair-fault-self-test")]
    verify_pe_pair_fault(frames, timer_verified)?;
    #[cfg(feature = "win32-process-self-test")]
    verify_win32_process(frames, timer_verified)?;
    #[cfg(feature = "win32-memory-self-test")]
    verify_win32_memory(frames, timer_verified)?;
    #[cfg(feature = "win32-env-self-test")]
    verify_win32_env(frames, timer_verified)?;
    #[cfg(feature = "win32-multi-self-test")]
    verify_win32_multi(frames, timer_verified)?;
    #[cfg(feature = "win32-files-self-test")]
    verify_win32_files(frames, timer_verified)?;
    #[cfg(feature = "win32-spawn-self-test")]
    verify_win32_spawn(frames,timer_verified)?;
    #[cfg(feature = "win32-dynamic-self-test")]
    verify_win32_dynamic(frames,timer_verified)?;
    #[cfg(feature = "win32-user32-self-test")]
    verify_win32_user32(frames,timer_verified)?;
    #[cfg(feature = "win32-gdi32-self-test")]
    verify_win32_gdi32(frames,timer_verified)?;
    #[cfg(feature = "win32-dxgi-self-test")]
    verify_win32_dxgi(frames,timer_verified,
        #[cfg(feature="virtio-texture-self-test")]
        texture_frame,
    )?;
    #[cfg(feature = "win32-registry-self-test")]
    verify_win32_registry(frames, timer_verified)?;
    #[cfg(feature = "pe-relocation-self-test")]
    verify_pe_relocation(frames, timer_verified)?;
    #[cfg(feature = "pe-fault-recovery-self-test")]
    verify_pe_fault_recovery(frames, timer_verified)?;
    #[cfg(feature = "pe-nx-self-test")]
    verify_pe_protection(
        frames,
        timer_verified,
        include_bytes!("../assets/pe/probe-nx.exe"),
        b"nx",
    )?;
    #[cfg(feature = "pe-code-write-self-test")]
    verify_pe_protection(
        frames,
        timer_verified,
        include_bytes!("../assets/pe/probe-write.exe"),
        b"write",
    )?;
    #[cfg(feature = "pe-stack-guard-self-test")]
    verify_pe_protection(
        frames,
        timer_verified,
        include_bytes!("../assets/pe/probe-guard.exe"),
        b"guard",
    )?;
    Ok(())
}

/// Deliberate terminal diagnostic; do not combine with the opt-in recovery gate.
#[cfg(any(
    feature = "pe-nx-self-test",
    feature = "pe-code-write-self-test",
    feature = "pe-stack-guard-self-test"
))]
fn verify_pe_protection(
    frames: &mut FrameAllocator,
    timer_verified: bool,
    bytes: &[u8],
    kind: &[u8],
) -> Result<(), &'static [u8]> {
    let plan =
        crate::pe_process::Plan::parse(bytes).map_err(|_| &b"PE protection plan refused"[..])?;
    let layout = plan
        .layout()
        .map_err(|_| &b"PE protection layout refused"[..])?;
    let timer = SliceTimer::after_probe(timer_verified);
    let checkpoint = frames.checkpoint();
    let outcome = (|| {
        let mut task = Task::new(frames, &layout, 0x1003, 41, timer.is_some(), false)
            .ok_or(&b"PE protection process construction failed"[..])?;
        serial::write(b"sysVoid: PE32+ deliberate protection probe ");
        serial::write(kind);
        serial::write(b"\r\n");
        let mut service = crate::file_calls::Unavailable;
        while !task.finished {
            task.dispatch(timer.as_ref(), &mut service)?;
        }
        Err(&b"PE protection probe unexpectedly exited instead of faulting"[..])
    })();
    unsafe { frames.rewind(checkpoint) };
    outcome
}

/// Fault a private probe, then run a healthy peer before reclaiming both roots.
#[cfg(feature = "pe-fault-recovery-self-test")]
fn verify_pe_fault_recovery(
    frames: &mut FrameAllocator,
    timer_verified: bool,
) -> Result<(), &'static [u8]> {
    for (bytes, vector, error, address) in [
        (
            &include_bytes!("../assets/pe/probe-nx.exe")[..],
            14,
            0x15,
            0x7f8000012000,
        ),
        (
            &include_bytes!("../assets/pe/probe-write.exe")[..],
            14,
            7,
            0x7f8000011000,
        ),
        (
            &include_bytes!("../assets/pe/probe-guard.exe")[..],
            14,
            4,
            0,
        ),
        (
            &include_bytes!("../assets/pe/probe-invalid.exe")[..],
            6,
            0,
            0,
        ),
        (
            &include_bytes!("../assets/pe/probe-divide.exe")[..],
            0,
            0,
            0,
        ),
    ] {
        let bad =
            crate::pe_process::Plan::parse(bytes).map_err(|_| &b"fault fixture refused"[..])?;
        let good = crate::pe_process::Plan::parse(include_bytes!("../assets/pe/return42-user.exe"))
            .map_err(|_| &b"healthy fixture refused"[..])?;
        let bad_layout = bad.layout().map_err(|_| &b"fault layout refused"[..])?;
        let good_layout = good.layout().map_err(|_| &b"healthy layout refused"[..])?;
        let timer = SliceTimer::after_probe(timer_verified);
        let checkpoint = frames.checkpoint();
        let result = (|| {
            let mut failed = Task::new(frames, &bad_layout, 0x2001, 41, timer.is_some(), false)
                .ok_or(&b"fault task allocation failed"[..])?;
            let mut peer = Task::new(frames, &good_layout, 0x2002, 41, timer.is_some(), false)
                .ok_or(&b"peer task allocation failed"[..])?;
            let root = failed.pages.root_address();
            let mut service = crate::file_calls::Unavailable;
            while !failed.finished {
                failed.dispatch(timer.as_ref(), &mut service)?;
            }
            let f = failed.context.fault;
            if !failed.faulted
                || f[0] != vector
                || f[1] != error
                || f[2] == 0
                || (address != 0 && f[3] != address)
                || (vector == 14
                    && address == 0
                    && !(0x7f80001fe000..0x7f80001ff000).contains(&f[3]))
                || (vector != 14 && f[3] != 0)
            {
                return Err(&b"unexpected recovered fault metadata"[..]);
            }
            if vector != 14 {
                let rva = f[2]
                    .checked_sub(bad.image().preferred_base())
                    .and_then(|n| u32::try_from(n).ok())
                    .ok_or(&b"CPU fault instruction outside PE image"[..])?;
                let opcode = bad
                    .image()
                    .rva_bytes(rva, 2)
                    .map_err(|_| &b"CPU fault instruction is not file backed"[..])?;
                let expected = if vector == 6 {
                    &b"\x0f\x0b"[..]
                } else {
                    &b"\xf7\xf1"[..]
                };
                if opcode != expected {
                    return Err(&b"CPU fault instruction mismatch"[..]);
                }
            }
            while !peer.finished {
                peer.dispatch(timer.as_ref(), &mut service)?;
            }
            if peer.faulted {
                return Err(&b"healthy peer faulted"[..]);
            }
            Ok(root)
        })();
        // Dispatch restored the boot CR3; all context/page owners are now dropped.
        unsafe { frames.rewind(checkpoint) };
        let root = result?;
        let checkpoint = frames.checkpoint();
        let reused = frames.allocate().map(|f| f.address());
        unsafe { frames.rewind(checkpoint) };
        if reused != Some(root) {
            return Err(b"faulted process frames not reclaimed");
        }
    }
    serial::write(
        b"sysVoid: recovered five PE user faults; healthy peers exited 42; frames reclaimed\r\n",
    );
    #[cfg(feature = "pe-kernel-fault-self-test")]
    unsafe {
        asm!("ud2", options(noreturn));
    }
    #[cfg(not(feature = "pe-kernel-fault-self-test"))]
    Ok(())
}

/// Original relocation fixture only; maps two chosen bases without DLL imports.
#[cfg(feature = "pe-relocation-self-test")]
fn verify_pe_relocation(
    frames: &mut FrameAllocator,
    timer_verified: bool,
) -> Result<(), &'static [u8]> {
    const BYTES: &[u8] = include_bytes!("../assets/pe/relocated.exe");
    let mut staging_first = [0u8; 16384];
    let mut staging_second = [0u8; 16384];
    let first_plan = crate::pe_process::Plan::relocated(BYTES, 0x7f8000010000, &mut staging_first)
        .map_err(|_| &b"first relocated PE plan refused"[..])?;
    let second_plan =
        crate::pe_process::Plan::relocated(BYTES, 0x7f8000050000, &mut staging_second)
            .map_err(|_| &b"second relocated PE plan refused"[..])?;
    let first_layout = first_plan
        .layout()
        .map_err(|_| &b"first relocated layout refused"[..])?;
    let second_layout = second_plan
        .layout()
        .map_err(|_| &b"second relocated layout refused"[..])?;
    let timer = SliceTimer::after_probe(timer_verified);
    let checkpoint = frames.checkpoint();
    let outcome = (|| {
        let mut first = Task::new(frames, &first_layout, 0x3001, 41, timer.is_some(), false)
            .ok_or(&b"relocated task allocation failed"[..])?;
        let mut second = Task::new(frames, &second_layout, 0x3002, 41, timer.is_some(), false)
            .ok_or(&b"relocated peer allocation failed"[..])?;
        let root = first.pages.root_address();
        let mut value = [0; 4];
        for (task, base, other) in [
            (&mut first, first_plan.load_base(), second_plan.load_base()),
            (&mut second, second_plan.load_base(), first_plan.load_base()),
        ] {
            if !task
                .pages
                .copy_from_user((base + 0x2008) as u64, &mut value)
                || value != 41u32.to_le_bytes()
                || task
                    .pages
                    .copy_from_user((other + 0x2008) as u64, &mut value)
                || task.pages.copy_from_user(0x140002008, &mut value)
                || task.pages.copy_to_user((base + 0x1000) as u64, b"X")
            {
                return Err(&b"relocated initial mapping or isolation failed"[..]);
            }
        }
        let mut service = crate::file_calls::Unavailable;
        while !first.finished {
            first.dispatch(timer.as_ref(), &mut service)?;
        }
        if first.faulted
            || !first
                .pages
                .copy_from_user((first_plan.load_base() + 0x2008) as u64, &mut value)
            || value != 42u32.to_le_bytes()
            || !second
                .pages
                .copy_from_user((second_plan.load_base() + 0x2008) as u64, &mut value)
            || value != 41u32.to_le_bytes()
        {
            return Err(&b"relocated private state failed"[..]);
        }
        while !second.finished {
            second.dispatch(timer.as_ref(), &mut service)?;
        }
        if second.faulted
            || !second
                .pages
                .copy_from_user((second_plan.load_base() + 0x2008) as u64, &mut value)
            || value != 42u32.to_le_bytes()
        {
            return Err(&b"relocated peer state failed"[..]);
        }
        Ok(root)
    })();
    // All task owners are dropped and dispatch restored the boot root.
    // This embedded probe has no file service or device/DMA allocations.
    unsafe { frames.rewind(checkpoint) };
    let root = outcome?;
    let checkpoint = frames.checkpoint();
    let reused = frames.allocate().map(|f| f.address());
    unsafe { frames.rewind(checkpoint) };
    if reused != Some(root) {
        return Err(b"relocated task frames not reclaimed");
    }
    serial::write(b"sysVoid: relocated PE code and data at two bases returned 42; private mappings and frame reuse verified\r\n");
    Ok(())
}

/// Runs only the two original build-generated fixtures. No filesystem loading.
#[cfg(feature = "pe-pair-execution-self-test")]
fn verify_pe_pair(
    frames: &mut FrameAllocator,
    timer_verified: bool,
) -> Result<(), &'static [u8]> {
    const EXE: &[u8] = include_bytes!("../target/pe-fixture/paired/imports.exe");
    const DLL: &[u8] = include_bytes!("../target/pe-fixture/paired/SysVoidFixture.dll");
    const IAT: u64 = 0x7f8000012040;
    const CODE: u64 = 0x7f8000021000;
    const DATA: u64 = 0x7f8000023000;
    let mut exe = [0u8; 12288];
    let mut dll = [0u8; 16384];
    let plan = crate::pe_pair_process::Plan::fixed(EXE, DLL, &mut exe, &mut dll)
        .map_err(|_| &b"paired PE plan refused"[..])?;
    let layout = plan.layout().map_err(|_| &b"paired PE layout refused"[..])?;
    let timer = SliceTimer::after_probe(timer_verified);
    let checkpoint = frames.checkpoint();
    let result = (|| {
        // The original fixture invokes AddOne twice, so the expected exit is 43.
        let mut first = Task::new(frames, &layout, 0x4001, 42, timer.is_some(), false)
            .ok_or(&b"paired PE first task allocation failed"[..])?;
        let mut second = Task::new(frames, &layout, 0x4002, 42, timer.is_some(), false)
            .ok_or(&b"paired PE second task allocation failed"[..])?;
        let root = first.pages.root_address();
        if root == second.pages.root_address() {
            return Err(&b"paired PE roots overlap"[..]);
        }
        for task in [&mut first, &mut second] {
            let mut slots = [0u8; 16];
            let mut value = [0u8; 4];
            if !task.pages.copy_from_user(IAT, &mut slots)
                || slots[..8] != CODE.to_le_bytes()
                || slots[8..] != CODE.to_le_bytes()
                || task.pages.copy_to_user(IAT, b"X")
                || task.pages.copy_to_user(CODE, b"X")
                || !task.pages.copy_from_user(DATA, &mut value)
                || value != 41u32.to_le_bytes()
            {
                return Err(&b"paired PE IAT or DLL page protection failed"[..]);
            }
        }
        let mut value = [0u8; 4];
        if !first.pages.copy_to_user(DATA, &99u32.to_le_bytes())
            || !second.pages.copy_from_user(DATA, &mut value)
            || value != 41u32.to_le_bytes()
        {
            return Err(&b"paired PE DLL data isolation failed"[..]);
        }
        let mut service = crate::file_calls::Unavailable;
        for task in [&mut first, &mut second] {
            while !task.finished {
                task.dispatch(timer.as_ref(), &mut service)?;
            }
            if task.faulted {
                return Err(&b"paired PE task faulted"[..]);
            }
        }
        if !first.pages.copy_from_user(DATA, &mut value)
            || value != 99u32.to_le_bytes()
            || !second.pages.copy_from_user(DATA, &mut value)
            || value != 41u32.to_le_bytes()
        {
            return Err(&b"paired PE DLL data changed across roots"[..]);
        }
        Ok(root)
    })();
    // All task owners are dropped and dispatch has restored the boot root.
    unsafe { frames.rewind(checkpoint) };
    let root = result?;
    let checkpoint = frames.checkpoint();
    let reused = frames.allocate().map(|f| f.address());
    unsafe { frames.rewind(checkpoint) };
    if reused != Some(root) {
        return Err(b"paired PE frames not reclaimed");
    }
    serial::write(b"sysVoid: paired PE named and ordinal calls returned 43; private DLL data and frames verified\r\n");
    Ok(())
}

/// A fault originates in a DLL export, not in the executable or entry bridge.
#[cfg(feature = "pe-pair-fault-self-test")]
fn verify_pe_pair_fault(
    frames: &mut FrameAllocator,
    timer_verified: bool,
) -> Result<(), &'static [u8]> {
    const EXE: &[u8] = include_bytes!("../target/pe-fixture/paired/imports.exe");
    const GOOD: &[u8] = include_bytes!("../target/pe-fixture/paired/SysVoidFixture.dll");
    const BAD: &[u8] = include_bytes!("../target/pe-fixture/paired/fault/SysVoidFixture.dll");
    const CODE: u64 = 0x7f8000021000;
    let bad_image = crate::pe::Image::inspect_dll(BAD)
        .map_err(|_| &b"fault DLL parse failed"[..])?;
    if bad_image.rva_bytes(0x1000, 2).ok() != Some(&b"\x0f\x0b"[..]) {
        return Err(b"fault DLL opcode mismatch");
    }
    let mut bad_exe = [0u8; 12288];
    let mut bad_dll = [0u8; 16384];
    let mut good_exe = [0u8; 12288];
    let mut good_dll = [0u8; 16384];
    let bad = crate::pe_pair_process::Plan::fixed(EXE, BAD, &mut bad_exe, &mut bad_dll)
        .map_err(|_| &b"fault pair plan refused"[..])?;
    let good = crate::pe_pair_process::Plan::fixed(EXE, GOOD, &mut good_exe, &mut good_dll)
        .map_err(|_| &b"healthy pair plan refused"[..])?;
    let bad_layout = bad.layout().map_err(|_| &b"fault pair layout refused"[..])?;
    let good_layout = good.layout().map_err(|_| &b"healthy pair layout refused"[..])?;
    let timer = SliceTimer::after_probe(timer_verified);
    let checkpoint = frames.checkpoint();
    let outcome = (|| {
        let mut failed = Task::new(frames, &bad_layout, 0x4101, 42, timer.is_some(), false)
            .ok_or(&b"fault pair task allocation failed"[..])?;
        let mut peer = Task::new(frames, &good_layout, 0x4102, 42, timer.is_some(), false)
            .ok_or(&b"healthy pair task allocation failed"[..])?;
        let root = failed.pages.root_address();
        if root == peer.pages.root_address() {
            return Err(&b"fault pair roots overlap"[..]);
        }
        let mut service = crate::file_calls::Unavailable;
        while !failed.finished {
            failed.dispatch(timer.as_ref(), &mut service)?;
        }
        if !failed.faulted || failed.context.fault != [6, 0, CODE, 0] {
            return Err(&b"unexpected DLL fault vector or address"[..]);
        }
        while !peer.finished {
            peer.dispatch(timer.as_ref(), &mut service)?;
        }
        if peer.faulted {
            return Err(&b"healthy DLL peer faulted"[..]);
        }
        Ok(root)
    })();
    // Both task owners have been dropped, and the boot root is active.
    unsafe { frames.rewind(checkpoint) };
    let root = outcome?;
    let checkpoint = frames.checkpoint();
    let reused = frames.allocate().map(|f| f.address());
    unsafe { frames.rewind(checkpoint) };
    if reused != Some(root) {
        return Err(b"DLL fault pair frames not reclaimed");
    }
    serial::write(b"sysVoid: DLL invalid instruction contained; healthy DLL peer returned 43; frames reclaimed\r\n");
    Ok(())
}

/// Original executable and independently authored Kernel32 subset only.
#[cfg(feature = "win32-process-self-test")]
fn verify_win32_process(
    frames: &mut FrameAllocator,
    timer_verified: bool,
) -> Result<(), &'static [u8]> {
    const EXE: &[u8] = include_bytes!("../target/pe-fixture/win32/process.exe");
    const DLL: &[u8] = include_bytes!("../target/pe-fixture/win32/Kernel32.dll");
    let mut exe = [0u8; 12288];
    let mut dll = [0u8; 12288];
    let plan = crate::pe_pair_process::Plan::fixed_selected(
        crate::pe_binding::Library::Kernel32, EXE, DLL, &mut exe, &mut dll,
    ).map_err(|_| &b"Win32 API pair plan refused"[..])?;
    let layout = plan.layout().map_err(|_| &b"Win32 API layout refused"[..])?;
    let timer = SliceTimer::after_probe(timer_verified);
    let checkpoint = frames.checkpoint();
    let outcome = (|| {
        let mut first = Task::new(frames, &layout, 0x4201, 0x4200, timer.is_some(), false)
            .ok_or(&b"Win32 first task allocation failed"[..])?;
        let mut peer = Task::new(frames, &layout, 0x4202, 0x4201, timer.is_some(), false)
            .ok_or(&b"Win32 peer task allocation failed"[..])?;
        let root = first.pages.root_address();
        if root == peer.pages.root_address() {
            return Err(&b"Win32 API process roots overlap"[..]);
        }
        let mut service = crate::file_calls::Unavailable;
        // Interleave queries and completion in two different private address spaces.
        while !first.finished || !peer.finished {
            for task in [&mut first, &mut peer] {
                if !task.finished {
                    task.dispatch(timer.as_ref(), &mut service)?;
                    if task.faulted {
                        return Err(&b"Win32 API process faulted"[..]);
                    }
                }
            }
        }
        Ok(root)
    })();
    unsafe { frames.rewind(checkpoint) };
    let root = outcome?;
    let checkpoint = frames.checkpoint();
    let reused = frames.allocate().map(|f| f.address());
    unsafe { frames.rewind(checkpoint) };
    if reused != Some(root) {
        return Err(b"Win32 API frames not reclaimed");
    }
    serial::write(b"sysVoid: original Kernel32 process APIs verified; distinct process IDs and explicit exits; frames reclaimed\r\n");
    Ok(())
}

#[cfg(feature = "win32-memory-self-test")]
fn verify_win32_memory(
    frames: &mut FrameAllocator,
    timer_verified: bool,
) -> Result<(), &'static [u8]> {
    const EXE: &[u8] = include_bytes!("../target/pe-fixture/win32/memory.exe");
    const DLL: &[u8] = include_bytes!("../target/pe-fixture/win32/Kernel32.dll");
    use crate::paging::WIN32_HEAP;
    let mut exe = [0u8; 12288];
    let mut dll = [0u8; 12288];
    let plan = crate::pe_pair_process::Plan::fixed_selected(
        crate::pe_binding::Library::Kernel32, EXE, DLL, &mut exe, &mut dll,
    ).map_err(|_| &b"Win32 memory pair refused"[..])?;
    let layout = plan.layout().map_err(|_| &b"Win32 memory layout refused"[..])?;
    let timer = SliceTimer::after_probe(timer_verified);
    let checkpoint = frames.checkpoint();
    let outcome = (|| {
        let mut first = Task::new(frames, &layout, 0x4301, 0x4300, timer.is_some(), false)
            .ok_or(&b"Win32 memory first task refused"[..])?;
        let mut second = Task::new(frames, &layout, 0x4302, 0x4301, timer.is_some(), false)
            .ok_or(&b"Win32 memory second task refused"[..])?;
        let root = first.pages.root_address();
        if root == second.pages.root_address() {
            return Err(&b"Win32 memory task roots overlap"[..]);
        }
        for task in [&mut first, &mut second] {
            task.pages.prepare_win32_heap(frames).ok_or(&b"Win32 heap frame unavailable"[..])?;
            if task.pages.copy_from_user(WIN32_HEAP, &mut [0u8; 4]) {
                return Err(&b"Win32 heap mapped before allocation"[..]);
            }
        }
        let mut service = crate::file_calls::Unavailable;
        while !first.finished || !second.finished {
            for task in [&mut first, &mut second] {
                if !task.finished {
                    task.dispatch(timer.as_ref(), &mut service)?;
                    if !task.pages.verify_win32_heap_mapping() {
                        return Err(&b"Win32 heap permissions differ from state"[..]);
                    }
                    if task.faulted {
                        return Err(&b"Win32 memory test faulted"[..]);
                    }
                }
            }
        }
        for task in [&mut first, &mut second] {
            if !task.pages.win32_heap_empty()
                || task.pages.copy_from_user(WIN32_HEAP, &mut [0u8; 4])
                || task.pages.copy_to_user(WIN32_HEAP, b"X") {
                return Err(&b"Win32 released heap remained mapped"[..]);
            }
        }
        Ok(root)
    })();
    unsafe { frames.rewind(checkpoint) };
    let root = outcome?;
    let checkpoint = frames.checkpoint();
    let reused = frames.allocate().map(|f| f.address());
    unsafe { frames.rewind(checkpoint) };
    if reused != Some(root) {
        return Err(b"Win32 memory frames not reclaimed");
    }
    serial::write(b"sysVoid: Win32 virtual allocation protection and release verified; private zeroed reuse and frames reclaimed\r\n");
    Ok(())
}

#[cfg(feature = "win32-env-self-test")]
fn read_gs_base() -> u64 {
    let low: u32;
    let high: u32;
    unsafe {
        asm!("rdmsr", in("ecx") 0xc0000101u32, out("eax") low, out("edx") high, options(nostack));
    }
    u64::from(low) | (u64::from(high) << 32)
}

#[cfg(feature = "win32-env-self-test")]
fn verify_win32_env(
    frames: &mut FrameAllocator,
    timer_verified: bool,
) -> Result<(), &'static [u8]> {
    use crate::win32_env::{Blocks, TEB, PEB};
    const EXE: &[u8] = include_bytes!("../target/pe-fixture/win32/env.exe");
    const DLL: &[u8] = include_bytes!("../target/pe-fixture/win32/Kernel32.dll");
    let image = crate::pe::Image::parse(EXE).map_err(|_| &b"Win32 env image refused"[..])?;
    let mut exe = [0u8; 12288];
    let mut dll = [0u8; 12288];
    let plan = crate::pe_pair_process::Plan::fixed_selected(
        crate::pe_binding::Library::Kernel32, EXE, DLL, &mut exe, &mut dll,
    ).map_err(|_| &b"Win32 env pair refused"[..])?;
    let layout = plan.layout().map_err(|_| &b"Win32 env base layout refused"[..])?;
    let a = Blocks::new(0x4401, image.preferred_base()).and_then(|b|b.with_command_line(br#""C:\Program Files\sysVoid\env.exe" --session=A"#)).ok_or(&b"Win32 env A refused"[..])?;
    let b = Blocks::new(0x4402, image.preferred_base()).and_then(|b|b.with_command_line(br#""C:\Program Files\sysVoid\env.exe" --session=B"#)).ok_or(&b"Win32 env B refused"[..])?;
    let la = a.layout(&layout).ok_or(&b"Win32 env A layout refused"[..])?;
    let lb = b.layout(&layout).ok_or(&b"Win32 env B layout refused"[..])?;
    let timer = SliceTimer::after_probe(timer_verified);
    let gs = read_gs_base();
    let checkpoint = frames.checkpoint();
    let outcome = (|| {
        let mut first = Task::new(frames, &la, 0x4401, 0x4400, timer.is_some(), false)
            .ok_or(&b"Win32 env A task refused"[..])?;
        let mut second = Task::new(frames, &lb, 0x4402, 0x4401, timer.is_some(), false)
            .ok_or(&b"Win32 env B task refused"[..])?;
        let root = first.pages.root_address();
        if root == second.pages.root_address() {
            return Err(&b"Win32 env roots overlap"[..]);
        }
        for task in [&mut first, &mut second] {
            task.context.gs_base = TEB as u64;
            if !task.pages.copy_to_user(PEB as u64 + 0xff0, &[0; 8]) {
                return Err(&b"Win32 env PEB not writable"[..]);
            }
        }
        for (task,ch) in [(&mut first,65u16),(&mut second,66u16)] {
            task.launch_paths=Some(crate::win32_env::launch::paths::Paths::fixture());
            task.launch_env=Some(crate::win32_env::launch::Environment::fixture(ch)
                .map_err(|_| &b"launch environment refused"[..])?);
            if task.pages.copy_to_user(crate::win32_env::COMMAND_LINE as u64,&[0]) {
                return Err(&b"command line unexpectedly writable"[..]);
            }
        }
        let mut service = crate::file_calls::Unavailable;
        while !first.finished || !second.finished {
            for task in [&mut first, &mut second] {
                if !task.finished {
                    task.dispatch(timer.as_ref(), &mut service)?;
                    if task.faulted || read_gs_base() != gs {
                        return Err(&b"Win32 env task fault or kernel GS restoration failed"[..]);
                    }
                }
            }
        }
        for task in [&mut first, &mut second] {
            let mut bytes = [0; 8];
            if !task.pages.copy_from_user(PEB as u64 + 0xff0, &mut bytes)
                || u64::from_le_bytes(bytes) != task.id
                || task.read_last_error()? != task.id as u32 {
                return Err(&b"Win32 env private metadata mismatch"[..]);
            }
            let paths=task.launch_paths.as_ref().ok_or(&b"launch paths missing"[..])?;
            let expected: &[u16]=if task.id==0x4401 {&[67,58,92,84,101,109,112]}else{&[67,58,92,87,105,110,100,111,119,115]};
            if paths.current()!=expected{return Err(&b"working directory isolation mismatch"[..]);}
            let env=task.launch_env.as_ref().ok_or(&b"launch environment missing"[..])?;
            let ch=(task.id-0x4401)as u16+65;
            if env.get(&[76,79,67,65,76])!=Ok(&[ch][..]) || env.get(&[84,69,77,80])!=Err(203) {
                return Err(&b"launch environment isolation mismatch"[..]);
            }
        }
        Ok(root)
    })();
    unsafe { frames.rewind(checkpoint) };
    let root = outcome?;
    let checkpoint = frames.checkpoint();
    let reused = frames.allocate().map(|f| f.address());
    unsafe { frames.rewind(checkpoint) };
    if reused != Some(root) {
        return Err(b"Win32 env frames not reclaimed");
    }
    serial::write(b"sysVoid: Win32 executable path and isolated working directory APIs verified\r\n");
    serial::write(b"sysVoid: Win32 command line and private environment APIs verified\r\n");
    serial::write(b"sysVoid: Win32 PEB TEB GS switching and private last-error state verified; frames reclaimed\r\n");
    Ok(())
}

#[cfg(feature = "win32-multi-self-test")]
fn verify_win32_multi(
    frames: &mut FrameAllocator,
    timer_verified: bool,
) -> Result<(), &'static [u8]> {
    use crate::win32_env::{Blocks, TEB};
    const EXE: &[u8] = include_bytes!("../target/pe-fixture/win32/multi.exe");
    const KERNEL: &[u8] = include_bytes!("../target/pe-fixture/win32/Kernel32.dll");
    const NT: &[u8] = include_bytes!("../target/pe-fixture/win32/ntdll.dll");
    let mut exe = [0u8; 12288];
    let mut kernel = [0u8; 12288];
    let mut nt = [0u8; 12288];
    let plan = crate::pe_multi_process::Plan::fixed(EXE, KERNEL, NT, &mut exe, &mut kernel, &mut nt)
        .map_err(|_| &b"Win32 multi-library plan refused"[..])?;
    let layout = plan.layout().map_err(|_| &b"Win32 multi-library layout refused"[..])?;
    let a = Blocks::new(0x4501, 0x7f8000010000).ok_or(&b"Win32 multi env A refused"[..])?;
    let b = Blocks::new(0x4502, 0x7f8000010000).ok_or(&b"Win32 multi env B refused"[..])?;
    let la = a.layout(&layout).ok_or(&b"Win32 multi env A layout refused"[..])?;
    let lb = b.layout(&layout).ok_or(&b"Win32 multi env B layout refused"[..])?;
    let timer = SliceTimer::after_probe(timer_verified);
    let gs = read_gs_base();
    let checkpoint = frames.checkpoint();
    let outcome = (|| {
        let mut first = Task::new(frames, &la, 0x4501, 0x4500, timer.is_some(), false)
            .ok_or(&b"Win32 multi A task refused"[..])?;
        let mut second = Task::new(frames, &lb, 0x4502, 0x4501, timer.is_some(), false)
            .ok_or(&b"Win32 multi B task refused"[..])?;
        let root = first.pages.root_address();
        if root == second.pages.root_address() {
            return Err(&b"Win32 multi roots overlap"[..]);
        }
        for task in [&mut first, &mut second] {
            task.context.gs_base = TEB as u64;
            for address in [0x7f8000021000, 0x7f8000031000] {
                if task.pages.copy_to_user(address, b"X") {
                    return Err(&b"Win32 multi DLL code writable"[..]);
                }
            }
        }
        let mut service = crate::file_calls::Unavailable;
        while !first.finished || !second.finished {
            for task in [&mut first, &mut second] {
                if !task.finished {
                    task.dispatch(timer.as_ref(), &mut service)?;
                    if task.faulted || read_gs_base() != gs {
                        return Err(&b"Win32 multi fault or GS restoration failed"[..]);
                    }
                }
            }
        }
        for task in [&mut first, &mut second] {
            if task.read_last_error()? != task.id as u32 {
                return Err(&b"Win32 multi private TEB error mismatch"[..]);
            }
        }
        Ok(root)
    })();
    unsafe { frames.rewind(checkpoint) };
    let root = outcome?;
    let checkpoint = frames.checkpoint();
    let reused = frames.allocate().map(|f| f.address());
    unsafe { frames.rewind(checkpoint) };
    if reused != Some(root) {
        return Err(b"Win32 multi frames not reclaimed");
    }
    serial::write(b"sysVoid: Win32 two-library Kernel32 NTDLL binding and coherent private TEB errors verified; frames reclaimed\r\n");
    Ok(())
}

#[cfg(feature = "win32-files-self-test")]
fn verify_win32_files(frames: &mut FrameAllocator, timer_verified: bool) -> Result<(), &'static [u8]> {
    let mut service = crate::win32_files::Fixture::new();
    run_win32_files(frames, timer_verified, &mut service)?;
    if !service.empty() || service.closed_tasks != 2 {
        return Err(b"Win32 file teardown leaked descriptors");
    }
    serial::write(b"sysVoid: Win32 read-only file bridge verified; private handles cursors and teardown; frames reclaimed\r\n");
    Ok(())
}

#[cfg(feature = "win32-files-self-test")]
pub fn run_win32_files(frames: &mut FrameAllocator, timer_verified: bool,
    service: &mut impl Service) -> Result<(), &'static [u8]> {
    run_win32_file_probe(frames, timer_verified, service,
        include_bytes!("../target/pe-fixture/win32/files.exe"), 0x4601, false)
}

#[cfg(feature = "win32-write-self-test")]
pub fn run_win32_write(frames: &mut FrameAllocator, timer_verified: bool,
    service: &mut impl Service) -> Result<(), &'static [u8]> {
    run_win32_file_probe(frames, timer_verified, service,
        include_bytes!("../target/pe-fixture/win32/write.exe"), 0x4701, true)
}

#[cfg(feature = "win32-files-self-test")]
fn run_win32_file_probe(frames: &mut FrameAllocator, timer_verified: bool,
    service: &mut impl Service, exe_bytes: &[u8], first_id: u64, write: bool) -> Result<(), &'static [u8]> {
    use crate::win32_env::{Blocks, TEB};
    const DLL: &[u8] = include_bytes!("../target/pe-fixture/win32/Kernel32.dll");
    let mut exe = [0u8; 12288];
    let mut dll = [0u8; 12288];
    let plan = crate::pe_pair_process::Plan::fixed_selected(
        crate::pe_binding::Library::Kernel32, exe_bytes, DLL, &mut exe, &mut dll,
    ).map_err(|_| &b"Win32 file pair refused"[..])?;
    let layout = plan.layout().map_err(|_| &b"Win32 file layout refused"[..])?;
    let a = Blocks::new(first_id,0x7f8000010000).ok_or(&b"Win32 file env A refused"[..])?;
    let b = Blocks::new(first_id+1,0x7f8000010000).ok_or(&b"Win32 file env B refused"[..])?;
    let la = a.layout(&layout).ok_or(&b"Win32 file A layout refused"[..])?;
    let lb = b.layout(&layout).ok_or(&b"Win32 file B layout refused"[..])?;
    let timer = SliceTimer::after_probe(timer_verified);
    let gs = read_gs_base();
    let checkpoint = frames.checkpoint();
    let outcome = (|| {
        let mut first = Task::new(frames,&la,first_id,first_id-1,timer.is_some(),false)
            .ok_or(&b"Win32 file A task refused"[..])?;
        let mut second = Task::new(frames,&lb,first_id+1,first_id,timer.is_some(),false)
            .ok_or(&b"Win32 file B task refused"[..])?;
        let root = first.pages.root_address();
        if root == second.pages.root_address() { return Err(&b"Win32 file roots overlap"[..]); }
        first.context.gs_base = TEB as u64;
        second.context.gs_base = TEB as u64;
        first.win32_file_only = true;
        second.win32_file_only = true;
        if write {
            #[cfg(feature = "win32-write-self-test")]
            {
                first.win32_handles.allow_write();
                second.win32_handles.allow_write();
            }
            #[cfg(not(feature = "win32-write-self-test"))]
            return Err(&b"Win32 write feature disabled"[..]);
        }
        while !first.finished || !second.finished {
            for task in [&mut first,&mut second] {
                if !task.finished {
                    task.dispatch(timer.as_ref(), service)?;
                    if task.faulted || read_gs_base() != gs {
                        return Err(&b"Win32 file task fault or GS restore failed"[..]);
                    }
                }
            }
        }
        Ok(root)
    })();
    unsafe { frames.rewind(checkpoint) };
    let root = outcome?;
    let checkpoint = frames.checkpoint();
    let reused = frames.allocate().map(|f| f.address());
    unsafe { frames.rewind(checkpoint) };
    if reused != Some(root) { return Err(b"Win32 file frames not reclaimed"); }
    Ok(())
}

#[cfg(feature = "win32-registry-self-test")]
fn verify_win32_registry(frames: &mut FrameAllocator, timer_verified: bool) -> Result<(), &'static [u8]> {
    let mut service = crate::win32_registry_calls::Fixture::new().map_err(|_| &b"registry hives refused"[..])?;
    run_registry_probe(frames,timer_verified,&mut service,
        include_bytes!("../target/pe-fixture/win32/registry.exe"),0x4801)?;
    serial::write(b"sysVoid: original Advapi32 registry calls and isolated user hives verified; frames reclaimed\r\n");
    Ok(())
}

#[cfg(feature = "win32-registry-self-test")]
pub fn run_registry_probe(frames: &mut FrameAllocator,timer_verified: bool,
    service: &mut crate::win32_registry_calls::Fixture, exe_bytes:&[u8], first_id:u64) -> Result<(), &'static [u8]> {
    use crate::win32_env::{Blocks, TEB};
    const KERNEL: &[u8] = include_bytes!("../target/pe-fixture/win32/Kernel32.dll");
    const ADV: &[u8] = include_bytes!("../target/pe-fixture/win32/Advapi32.dll");
    let mut exe = [0;12288];
    let mut kernel = [0;12288];
    let mut adv = [0;12288];
    let plan = crate::pe_multi_process::Plan::fixed_selected(crate::pe_binding::Library::Advapi32,
        exe_bytes,KERNEL,ADV,&mut exe,&mut kernel,&mut adv).map_err(|_| &b"registry PE plan refused"[..])?;
    let layout = plan.layout().map_err(|_| &b"registry PE layout refused"[..])?;
    let a = Blocks::new(first_id,0x7f8000010000).ok_or(&b"registry A env refused"[..])?;
    let b = Blocks::new(first_id+1,0x7f8000010000).ok_or(&b"registry B env refused"[..])?;
    let la = a.layout(&layout).ok_or(&b"registry A layout refused"[..])?;
    let lb = b.layout(&layout).ok_or(&b"registry B layout refused"[..])?;
    let timer = SliceTimer::after_probe(timer_verified);
    let gs = read_gs_base();
    let checkpoint = frames.checkpoint();
    let result = (|| {
        let mut first = Task::new(frames,&la,first_id,first_id-1,timer.is_some(),false)
            .ok_or(&b"registry A task refused"[..])?;
        let mut second = Task::new(frames,&lb,first_id+1,first_id,timer.is_some(),false)
            .ok_or(&b"registry B task refused"[..])?;
        let root = first.pages.root_address();
        if root == second.pages.root_address() { return Err(&b"registry roots overlap"[..]); }
        first.context.gs_base = TEB as u64;
        second.context.gs_base = TEB as u64;
        while !first.finished || !second.finished {
            for task in [&mut first,&mut second] {
                if !task.finished {
                    task.dispatch(timer.as_ref(),service)?;
                    if task.faulted || read_gs_base() != gs {
                        return Err(&b"registry task fault or GS restoration failed"[..]);
                    }
                }
            }
        }
        if !service.verify() { return Err(&b"registry isolation or cleanup failed"[..]); }
        Ok(root)
    })();
    unsafe { frames.rewind(checkpoint) };
    let root = result?;
    let checkpoint = frames.checkpoint();
    let reused = frames.allocate().map(|f| f.address());
    unsafe { frames.rewind(checkpoint) };
    if reused != Some(root) { return Err(b"registry frames not reclaimed"); }
    Ok(())
}

#[cfg(feature = "win32-spawn-self-test")]
fn verify_win32_spawn(frames:&mut FrameAllocator,timer_verified:bool)->Result<(),&'static [u8]>{
    run_win32_spawn(frames,timer_verified,
        include_bytes!("../target/pe-fixture/win32/spawn-parent.exe"),
        include_bytes!("../target/pe-fixture/win32/spawn-child.exe"))
}

#[cfg(feature = "win32-spawn-self-test")]
pub fn run_win32_spawn(frames:&mut FrameAllocator,timer_verified:bool,p_bytes:&[u8],c_bytes:&[u8])->Result<(),&'static [u8]>{
    use crate::win32_spawn::{Fixture,PARENT,CHILD};
    use crate::win32_env::{Blocks,TEB,PEB};
    const K:&[u8]=include_bytes!("../target/pe-fixture/win32/Kernel32.dll");
    let mut pe=[0;12288];let mut ce=[0;12288];let mut pd=[0;12288];let mut cd=[0;12288];
    let parent=crate::pe_pair_process::Plan::fixed_selected(crate::pe_binding::Library::Kernel32,p_bytes,K,&mut pe,&mut pd)
        .map_err(|_| &b"spawn parent pair refused"[..])?;
    let child=crate::pe_pair_process::Plan::fixed_selected(crate::pe_binding::Library::Kernel32,c_bytes,K,&mut ce,&mut cd)
        .map_err(|_| &b"spawn child pair refused"[..])?;
    let pl=parent.layout().map_err(|_| &b"spawn parent layout refused"[..])?;
    let cl=child.layout().map_err(|_| &b"spawn child layout refused"[..])?;
    let pb=Blocks::new(PARENT,0x7f8000010000).ok_or(&b"spawn parent env refused"[..])?;
    let cb=Blocks::new(CHILD,0x7f8000010000).ok_or(&b"spawn child env refused"[..])?;
    let pl=pb.layout(&pl).ok_or(&b"spawn parent combined layout refused"[..])?;
    let cl=cb.layout(&cl).ok_or(&b"spawn child combined layout refused"[..])?;
    let timer=SliceTimer::after_probe(timer_verified);
    let gs=read_gs_base();
    let checkpoint=frames.checkpoint();
    let result=(||{
        let mut parent=Task::new(frames,&pl,PARENT,PARENT-1,timer.is_some(),false)
            .ok_or(&b"spawn parent task refused"[..])?;
        // Reserve and map the one trusted child before accepting a request.
        // It cannot run until the parent successfully calls CreateProcessW.
        let mut child=Task::new(frames,&cl,CHILD,CHILD-1,timer.is_some(),false)
            .ok_or(&b"spawn child task refused"[..])?;
        let root=parent.pages.root_address();
        if root==child.pages.root_address(){return Err(&b"spawn roots overlap"[..]);}
        parent.context.gs_base=TEB as u64;child.context.gs_base=TEB as u64;
        parent.win32_file_only=true;child.win32_file_only=true;
        let mut service=Fixture::new();
        for _ in 0..1024{
            if !parent.finished{parent.dispatch(timer.as_ref(),&mut service)?;}
            if service.requested() && !service.start(){return Err(&b"spawn state invalid"[..]);}
            if service.running(){
                child.dispatch(timer.as_ref(),&mut service)?;
                if child.finished && !service.complete(if child.faulted{0xc0000005}else{child.context.registers.rax as u32}){
                    return Err(&b"spawn completion refused"[..]);
                }
            }
            if read_gs_base()!=gs || parent.faulted || child.faulted{return Err(&b"spawn task fault or GS mismatch"[..]);}
            if parent.finished && child.finished{
                if !service.verified(){return Err(&b"spawn handle cleanup failed"[..]);}
                for task in [&parent,&child]{
                    let mut data=[0;8];
                    if !task.pages.copy_from_user(PEB as u64+0xff0,&mut data) || u64::from_le_bytes(data)!=task.id{
                        return Err(&b"spawn private page mismatch"[..]);
                    }
                }
                return Ok(root);
            }
        }
        Err(&b"spawn dispatch budget exhausted"[..])
    })();
    unsafe{frames.rewind(checkpoint);}
    let root=result?;
    let checkpoint=frames.checkpoint();let reused=frames.allocate().map(|f|f.address());
    unsafe{frames.rewind(checkpoint);}
    if reused!=Some(root){return Err(b"spawn frames not reclaimed");}
    serial::write(b"sysVoid: restricted CreateProcessW child execution handles and polling verified; frames reclaimed\r\n");
    Ok(())
}

#[cfg(feature = "win32-dynamic-self-test")]
fn verify_win32_dynamic(frames:&mut FrameAllocator,timer_verified:bool)->Result<(),&'static [u8]>{
    use crate::win32_env::{Blocks,TEB};
    const EXE:&[u8]=include_bytes!("../target/pe-fixture/win32/dynamic.exe");
    const DLL:&[u8]=include_bytes!("../target/pe-fixture/win32/Kernel32.dll");
    let mut e=[0;12288];let mut d=[0;12288];
    let plan=crate::pe_pair_process::Plan::fixed_selected(crate::pe_binding::Library::Kernel32,EXE,DLL,&mut e,&mut d)
        .map_err(|_| &b"dynamic PE plan refused"[..])?;
    let layout=plan.layout().map_err(|_| &b"dynamic layout refused"[..])?;
    let a=Blocks::new(0x4b01,0x7f8000010000).ok_or(&b"dynamic env A refused"[..])?;
    let b=Blocks::new(0x4b02,0x7f8000010000).ok_or(&b"dynamic env B refused"[..])?;
    let la=a.layout(&layout).ok_or(&b"dynamic layout A refused"[..])?;
    let lb=b.layout(&layout).ok_or(&b"dynamic layout B refused"[..])?;
    let timer=SliceTimer::after_probe(timer_verified);let gs=read_gs_base();
    let checkpoint=frames.checkpoint();
    let outcome=(||{
        let mut a=Task::new(frames,&la,0x4b01,0x4b00,timer.is_some(),false).ok_or(&b"dynamic task A refused"[..])?;
        let mut b=Task::new(frames,&lb,0x4b02,0x4b01,timer.is_some(),false).ok_or(&b"dynamic task B refused"[..])?;
        let root=a.pages.root_address();
        if root==b.pages.root_address(){return Err(&b"dynamic roots overlap"[..]);}
        for task in [&mut a,&mut b]{
            task.context.gs_base=TEB as u64;
            task.pages.prepare_dynamic(frames).ok_or(&b"dynamic reserve refused"[..])?;
            task.modules=Some(crate::win32_dynamic::Modules::new());
            if task.pages.copy_from_user(crate::win32_dynamic::BASE,&mut [0;1]){return Err(&b"dynamic image mapped too early"[..]);}
        }
        let mut service=crate::file_calls::Unavailable;
        for _ in 0..1024{
            for task in [&mut a,&mut b]{
                if !task.finished{task.dispatch(timer.as_ref(),&mut service)?;}
                if task.faulted || read_gs_base()!=gs || !task.pages.dynamic_verify(){return Err(&b"dynamic isolation invariant failed"[..]);}
            }
            if a.finished&&b.finished{
                if a.modules.is_some()||b.modules.is_some() || a.pages.copy_from_user(crate::win32_dynamic::BASE,&mut [0;1])
                    || b.pages.copy_from_user(crate::win32_dynamic::BASE,&mut [0;1]){
                    return Err(&b"dynamic final unload failed"[..]);
                }
                return Ok(root);
            }
        }
        Err(&b"dynamic dispatch budget exhausted"[..])
    })();
    unsafe{frames.rewind(checkpoint);}
    let root=outcome?;
    let checkpoint=frames.checkpoint();let reused=frames.allocate().map(|f|f.address());
    unsafe{frames.rewind(checkpoint);}
    if reused!=Some(root){return Err(b"dynamic frames not reclaimed");}
    serial::write(b"sysVoid: runtime DLL mapping named export calls reference counts and unload verified; frames reclaimed\r\n");
    Ok(())
}

#[cfg(feature = "win32-user32-self-test")]
fn verify_win32_user32(frames:&mut FrameAllocator,timer_verified:bool)->Result<(),&'static [u8]>{
    use crate::win32_env::{Blocks,TEB};
    const E:&[u8]=include_bytes!("../target/pe-fixture/win32/user32.exe");
    const K:&[u8]=include_bytes!("../target/pe-fixture/win32/Kernel32.dll");
    const U:&[u8]=include_bytes!("../target/pe-fixture/win32/User32.dll");
    let mut e=[0;12288];let mut k=[0;12288];let mut u=[0;12288];
    let plan=crate::pe_multi_process::Plan::fixed_selected(crate::pe_binding::Library::User32,E,K,U,&mut e,&mut k,&mut u)
        .map_err(|_| &b"User32 plan refused"[..])?;
    let layout=plan.layout().map_err(|_| &b"User32 layout refused"[..])?;
    let a=Blocks::new(0x4c01,0x7f8000010000).ok_or(&b"User32 env A refused"[..])?;
    let b=Blocks::new(0x4c02,0x7f8000010000).ok_or(&b"User32 env B refused"[..])?;
    let la=a.layout(&layout).ok_or(&b"User32 layout A refused"[..])?;
    let lb=b.layout(&layout).ok_or(&b"User32 layout B refused"[..])?;
    let timer=SliceTimer::after_probe(timer_verified);let gs=read_gs_base();
    let checkpoint=frames.checkpoint();
    let outcome=(||{
        let mut a=Task::new(frames,&la,0x4c01,0x4c00,timer.is_some(),false).ok_or(&b"User32 task A refused"[..])?;
        let mut b=Task::new(frames,&lb,0x4c02,0x4c01,timer.is_some(),false).ok_or(&b"User32 task B refused"[..])?;
        let root=a.pages.root_address();
        if root==b.pages.root_address(){return Err(&b"User32 roots overlap"[..]);}
        for task in [&mut a,&mut b]{task.context.gs_base=TEB as u64;task.windows=Some(crate::win32_user32::Windows::new(task.id as u32));}
        let mut service=crate::file_calls::Unavailable;
        for _ in 0..1024{
            for task in [&mut a,&mut b]{
                if !task.finished{task.dispatch(timer.as_ref(),&mut service)?;}
                if task.faulted || read_gs_base()!=gs{return Err(&b"User32 isolation or GS failed"[..]);}
            }
            if a.finished&&b.finished{
                if !a.windows.as_ref().unwrap().empty()||!b.windows.as_ref().unwrap().empty(){return Err(&b"User32 window cleanup failed"[..]);}
                return Ok(root);
            }
        }
        Err(&b"User32 dispatch budget exhausted"[..])
    })();
    unsafe{frames.rewind(checkpoint);}
    let root=outcome?;let checkpoint=frames.checkpoint();let reused=frames.allocate().map(|f|f.address());
    unsafe{frames.rewind(checkpoint);}
    if reused!=Some(root){return Err(b"User32 frames not reclaimed");}
    serial::write(b"sysVoid: User32 private message queues filtering quit and cleanup verified\r\n");
    serial::write(b"sysVoid: original User32 window objects titles visibility geometry and ownership verified; frames reclaimed\r\n");
    Ok(())
}

#[cfg(feature = "win32-gdi32-self-test")]
fn verify_win32_gdi32(frames:&mut FrameAllocator,timer_verified:bool)->Result<(),&'static [u8]>{
    use crate::win32_env::{Blocks,TEB};
    const E:&[u8]=include_bytes!("../target/pe-fixture/win32/gdi32.exe");
    const K:&[u8]=include_bytes!("../target/pe-fixture/win32/Kernel32.dll");
    const U:&[u8]=include_bytes!("../target/pe-fixture/win32/Gdi32.dll");
    let mut e=[0;12288];let mut k=[0;12288];let mut u=[0;12288];
    let plan=crate::pe_multi_process::Plan::fixed_selected(crate::pe_binding::Library::Gdi32,E,K,U,&mut e,&mut k,&mut u)
        .map_err(|_| &b"Gdi32 plan refused"[..])?;
    let layout=plan.layout().map_err(|_| &b"Gdi32 layout refused"[..])?;
    let a=Blocks::new(0x4d01,0x7f8000010000).ok_or(&b"Gdi32 env A refused"[..])?;
    let b=Blocks::new(0x4d02,0x7f8000010000).ok_or(&b"Gdi32 env B refused"[..])?;
    let la=a.layout(&layout).ok_or(&b"Gdi32 layout A refused"[..])?;
    let lb=b.layout(&layout).ok_or(&b"Gdi32 layout B refused"[..])?;
    let timer=SliceTimer::after_probe(timer_verified);let gs=read_gs_base();
    let checkpoint=frames.checkpoint();
    let outcome=(||{
        let mut a=Task::new(frames,&la,0x4d01,0x4d00,timer.is_some(),false).ok_or(&b"Gdi32 task A refused"[..])?;
        let mut b=Task::new(frames,&lb,0x4d02,0x4d01,timer.is_some(),false).ok_or(&b"Gdi32 task B refused"[..])?;
        let root=a.pages.root_address();
        if root==b.pages.root_address(){return Err(&b"Gdi32 roots overlap"[..]);}
        for task in [&mut a,&mut b]{task.context.gs_base=TEB as u64;task.graphics=Some(crate::win32_gdi32::Graphics::new(task.id as u32));}
        let mut service=crate::file_calls::Unavailable;
        for _ in 0..1024{
            for task in [&mut a,&mut b]{
                if !task.finished{task.dispatch(timer.as_ref(),&mut service)?;}
                if task.faulted || read_gs_base()!=gs{return Err(&b"Gdi32 isolation or GS failed"[..]);}
            }
            if a.finished&&b.finished{
                if !a.graphics.as_ref().unwrap().empty()||!b.graphics.as_ref().unwrap().empty(){return Err(&b"Gdi32 graphics cleanup failed"[..]);}
                return Ok(root);
            }
        }
        Err(&b"Gdi32 dispatch budget exhausted"[..])
    })();
    unsafe{frames.rewind(checkpoint);}
    let root=outcome?;let checkpoint=frames.checkpoint();let reused=frames.allocate().map(|f|f.address());
    unsafe{frames.rewind(checkpoint);}
    if reused!=Some(root){return Err(b"Gdi32 frames not reclaimed");}
    serial::write(b"sysVoid: original Gdi32 memory DC bitmap pixel copy and ownership verified; frames reclaimed\r\n");
    Ok(())
}

#[cfg(feature = "win32-present-self-test")]
pub fn verify_win32_present(frames:&mut FrameAllocator,timer_verified:bool,display:&mut crate::framebuffer::Framebuffer)->Result<(),&'static [u8]>{
    use crate::win32_env::{Blocks,TEB};
    #[cfg(not(feature = "win32-input-self-test"))]
    const E:&[u8]=include_bytes!("../target/pe-fixture/win32/present.exe");
    #[cfg(all(feature = "win32-input-self-test",not(feature = "win32-mouse-self-test")))]
    const E:&[u8]=include_bytes!("../target/pe-fixture/win32/interactive.exe");
    #[cfg(feature = "win32-mouse-self-test")]
    const E:&[u8]=include_bytes!("../target/pe-fixture/win32/mouse.exe");
    const K:&[u8]=include_bytes!("../target/pe-fixture/win32/Kernel32.dll");
    const U:&[u8]=include_bytes!("../target/pe-fixture/win32/User32.dll");
    const G:&[u8]=include_bytes!("../target/pe-fixture/win32/Gdi32.dll");
    let mut e=[0;12288];let mut k=[0;12288];let mut u=[0;12288];let mut g=[0;12288];
    let plan=crate::pe_gui_process::Plan::fixed(E,K,U,G,&mut e,&mut k,&mut u,&mut g).map_err(|_| &b"GUI PE plan refused"[..])?;
    let layout=plan.layout().map_err(|_| &b"GUI layout refused"[..])?;
    let blocks=Blocks::new(0x4e01,0x7f8000010000).ok_or(&b"GUI environment refused"[..])?;
    let layout=blocks.layout(&layout).ok_or(&b"GUI combined layout refused"[..])?;
    let timer=SliceTimer::after_probe(timer_verified);let gs=read_gs_base();let checkpoint=frames.checkpoint();
    let result=(||{
        let mut task=Task::new(frames,&layout,0x4e01,0x4e00,timer.is_some(),false).ok_or(&b"GUI task refused"[..])?;
        let root=task.pages.root_address();
        task.context.gs_base=TEB as u64;
        task.windows=Some(crate::win32_user32::Windows::new(task.id as u32));
        task.graphics=Some(crate::win32_gdi32::Graphics::new(task.id as u32));
        let (start,end)=plan.code_range().ok_or(&b"GUI executable code range refused"[..])?;
        task.windows.as_mut().unwrap().enable_callbacks(start,end).map_err(|_| &b"GUI callback range refused"[..])?;
        let mut service=crate::file_calls::Unavailable;
        let mut injected=false;
        let mut presented=false;
        #[cfg(feature = "win32-input-self-test")]
        let mut keyboard=crate::keyboard::Keyboard::new()?;
        #[cfg(feature = "win32-input-self-test")]
        let mut updated=false;
        #[cfg(feature = "win32-mouse-self-test")]
        let mut mouse_updated=false;
        for _ in 0..4096{
            task.dispatch(timer.as_ref(),&mut service)?;
            if task.faulted||read_gs_base()!=gs{return Err(&b"GUI task fault or GS mismatch"[..]);}
            if !task.finished&&!injected{
                let windows=task.windows.as_mut().unwrap();
                if let Some(hwnd)=windows.focused_callback_window(){
                    windows.key_down(hwnd,65).map_err(|_| &b"GUI key event rejected"[..])?;
                    windows.left_down(hwnd,99,100).map_err(|_| &b"GUI pointer event rejected"[..])?;
                    injected=true;
                }
            }
            if !task.finished&&!presented{
                if let Some((hwnd,w,h,pixels))=task.graphics.as_ref().unwrap().present(){
                    let (x,y,width,height,visible)=task.windows.as_ref().unwrap().view(hwnd).map_err(|_| &b"GUI window lookup failed"[..])?;
                    if (x,y,width,height,w,h,visible)!=(96,96,64,64,64,64,true){return Err(&b"GUI geometry mismatch"[..]);}
                    for yy in 0..64{for xx in 0..64{
                        let expected=if xx==yy{0xffff00}else if xx+yy==63{0x0080ff}else{0};
                        if pixels[yy*64+xx]!=expected{return Err(&b"GUI surface mismatch"[..]);}
                    }}
                    if !display.present_probe(x,y,w,h,pixels){return Err(&b"GUI framebuffer presentation failed"[..]);}
                    presented=true;
                    #[cfg(feature = "win32-input-self-test")]
                    {
                        // Wait on the trusted scheduler stack, not guest code.
                        // The host must deliver a real i8042 event after this marker.
                        let clock=crate::ui_clock::Clock::new()?;
                        serial::write(b"sysVoid: GUI keyboard input ready after first presentation\r\n");
                        let key=loop{
                            if clock.milliseconds()?>15000{return Err(&b"GUI keyboard input timed out"[..]);}
                            if let Some(crate::account_form::Key::Text(ch))=keyboard.poll(){
                                if ch.is_ascii_alphanumeric(){break u32::from(ch.to_ascii_uppercase());}
                            }
                            core::hint::spin_loop();
                        };
                        task.windows.as_mut().unwrap().key_down(hwnd,key)
                            .map_err(|_| &b"GUI hardware key routing refused"[..])?;
                        serial::write(b"sysVoid: GUI received decoded i8042 key event\r\n");
                    }
                }
            }
            #[cfg(feature = "win32-input-self-test")]
            if !task.finished&&presented&&!updated{
                if let Some((hwnd,w,h,pixels))=task.graphics.as_ref().unwrap().present(){
                    if pixels[0]==0x00ff00{
                        let (x,y,width,height,visible)=task.windows.as_ref().unwrap().view(hwnd)
                            .map_err(|_| &b"GUI updated window lookup failed"[..])?;
                        if (x,y,width,height,w,h,visible)!=(96,96,64,64,64,64,true){return Err(&b"GUI updated geometry mismatch"[..]);}
                        for yy in 0..64{for xx in 0..64{
                            let expected=if xx==0&&yy==0{0x00ff00}else if xx==yy{0xffff00}else if xx+yy==63{0x0080ff}else{0};
                            if pixels[yy*64+xx]!=expected{return Err(&b"GUI updated surface mismatch"[..]);}
                        }}
                        if !display.present_probe(x,y,w,h,pixels){return Err(&b"GUI updated framebuffer failed"[..]);}
                        updated=true;
                        #[cfg(feature = "win32-mouse-self-test")]
                        {
                            keyboard.enable_mouse()?;
                            let mut decoder=crate::ps2_mouse::Decoder::default();
                            let mut pointer=crate::ps2_mouse::Pointer::new(1920,1080,100,100).ok_or(&b"GUI pointer init failed"[..])?;
                            let clock=crate::ui_clock::Clock::new()?;
                            serial::write(b"sysVoid: GUI mouse input ready after keyboard update\r\n");
                            loop{
                                if clock.milliseconds()?>15000{return Err(&b"GUI mouse input timed out"[..]);}
                                if let Some(packet)=keyboard.poll_mouse(&mut decoder){
                                    if let Some((x,y))=pointer.update(packet){
                                        let hit=task.windows.as_mut().unwrap().route_click(x,y).map_err(|_| &b"GUI mouse route failed"[..])?;
                                        if hit==Some(hwnd){break;}
                                    }
                                }
                                core::hint::spin_loop();
                            }
                            serial::write(b"sysVoid: GUI received decoded i8042 mouse click and selected focused window\r\n");
                        }
                    }
                }
            }
            #[cfg(feature = "win32-mouse-self-test")]
            if !task.finished&&updated&&!mouse_updated{
                if let Some((hwnd,w,h,pixels))=task.graphics.as_ref().unwrap().present(){
                    if pixels[10*64+12]==0x0000ff{
                        let (x,y,width,height,visible)=task.windows.as_ref().unwrap().view(hwnd).map_err(|_| &b"GUI mouse window refused"[..])?;
                        if (x,y,width,height,w,h,visible)!=(96,96,64,64,64,64,true){return Err(&b"GUI mouse geometry mismatch"[..]);}
                        for yy in 0..64{for xx in 0..64{
                            let expected=if xx==12&&yy==10{0x0000ff}else if xx==0&&yy==0{0x00ff00}else if xx==yy{0xffff00}else if xx+yy==63{0x0080ff}else{0};
                            if pixels[yy*64+xx]!=expected{return Err(&b"GUI mouse surface mismatch"[..]);}
                        }}
                        if !display.present_probe(x,y,w,h,pixels){return Err(&b"GUI mouse framebuffer update failed"[..]);}
                        mouse_updated=true;
                    }
                }
            }
            if task.finished{
                #[cfg(feature = "win32-mouse-self-test")]
                if !mouse_updated{return Err(&b"GUI mouse response missing"[..]);}
                #[cfg(feature = "win32-input-self-test")]
                if !updated{return Err(&b"GUI did not render a response to device input"[..]);}
                if !injected||!presented||!task.windows.as_ref().unwrap().empty()||!task.graphics.as_ref().unwrap().empty(){
                    return Err(&b"GUI presentation or cleanup missing"[..]);
                }
                return Ok(root);
            }
        }
        Err(&b"GUI dispatch budget exhausted"[..])
    })();
    unsafe{frames.rewind(checkpoint);}
    let root=result?;let checkpoint=frames.checkpoint();let reused=frames.allocate().map(|f|f.address());
    unsafe{frames.rewind(checkpoint);}
    if reused!=Some(root){return Err(b"GUI frames not reclaimed");}
    serial::write(b"sysVoid: User32 user-mode callbacks and trusted synthetic key pointer delivery verified\r\n");
    #[cfg(feature = "win32-input-self-test")]
    serial::write(b"sysVoid: native i8042 keyboard event dispatched to GUI PE and responsive framebuffer update verified\r\n");
    #[cfg(feature = "win32-mouse-self-test")]
    serial::write(b"sysVoid: native i8042 mouse click dispatched to GUI PE and responsive framebuffer update verified\r\n");
    serial::write(b"sysVoid: original GUI-subsystem PE rendered client pixels to physical GOP; DC lease and cleanup verified\r\n");
    Ok(())
}

#[cfg(feature = "win32-compositor-self-test")]
pub fn verify_win32_compositor(frames:&mut FrameAllocator,timer_verified:bool,display:&mut crate::framebuffer::Framebuffer)->Result<(),&'static [u8]>{
    use crate::{win32_env::{Blocks,TEB},win32_compositor::{Scene,Layer}};
    const E:&[u8]=include_bytes!("../target/pe-fixture/win32/compositor.exe");
    const K:&[u8]=include_bytes!("../target/pe-fixture/win32/Kernel32.dll");
    const U:&[u8]=include_bytes!("../target/pe-fixture/win32/User32.dll");
    const G:&[u8]=include_bytes!("../target/pe-fixture/win32/Gdi32.dll");
    let mut e=[0;12288];let mut k=[0;12288];let mut u=[0;12288];let mut g=[0;12288];
    let plan=crate::pe_gui_process::Plan::fixed(E,K,U,G,&mut e,&mut k,&mut u,&mut g).map_err(|_| &b"compositor PE plan refused"[..])?;
    let layout=plan.layout().map_err(|_| &b"compositor layout refused"[..])?;
    let a=Blocks::new(0x4f01,0x7f8000010000).ok_or(&b"compositor environment A refused"[..])?;
    let b=Blocks::new(0x4f02,0x7f8000010000).ok_or(&b"compositor environment B refused"[..])?;
    let la=a.layout(&layout).ok_or(&b"compositor layout A refused"[..])?;
    let lb=b.layout(&layout).ok_or(&b"compositor layout B refused"[..])?;
    let timer=SliceTimer::after_probe(timer_verified);let gs=read_gs_base();let checkpoint=frames.checkpoint();
    let result=(||{
        let mut a=Task::new(frames,&la,0x4f01,0x4f00,timer.is_some(),false).ok_or(&b"compositor task A refused"[..])?;
        let mut b=Task::new(frames,&lb,0x4f02,0x4f01,timer.is_some(),false).ok_or(&b"compositor task B refused"[..])?;
        let root=a.pages.root_address();
        if root==b.pages.root_address(){return Err(&b"compositor roots overlap"[..]);}
        let (start,end)=plan.code_range().ok_or(&b"compositor code refused"[..])?;
        for task in [&mut a,&mut b]{
            task.context.gs_base=TEB as u64;
            let mut windows=crate::win32_user32::Windows::new(task.id as u32);
            windows.enable_callbacks(start,end).map_err(|_| &b"compositor callbacks refused"[..])?;
            task.windows=Some(windows);
            task.graphics=Some(crate::win32_gdi32::Graphics::new(task.id as u32));
        }
        let mut service=crate::file_calls::Unavailable;
        // Stop each client at the first released surface until both are ready.
        for _ in 0..4096{
            for task in [&mut a,&mut b]{
                if task.graphics.as_ref().unwrap().present().is_none(){
                    task.dispatch(timer.as_ref(),&mut service)?;
                }
                if task.finished||task.faulted||read_gs_base()!=gs{return Err(&b"compositor client terminated before presentation"[..]);}
            }
            if a.graphics.as_ref().unwrap().present().is_some()&&b.graphics.as_ref().unwrap().present().is_some(){break;}
        }
        fn layer(task:&Task,position:usize,color:u32)->Result<Layer,&'static [u8]>{
            let (hwnd,w,h,pixels)=task.graphics.as_ref().unwrap().present().ok_or(&b"compositor surface missing"[..])?;
            let (x,y,width,height,visible)=task.windows.as_ref().unwrap().view(hwnd).map_err(|_| &b"compositor window refused"[..])?;
            if (x,y,width,height,w,h,visible)!=(position,position,16,16,16,16,true){return Err(b"compositor geometry mismatch");}
            for yy in 0..64{for xx in 0..64{
                if pixels[yy*64+xx]!=if xx<16&&yy<16{color}else{0}{return Err(b"compositor private pixel mismatch");}
            }}
            Ok(Layer{owner:task.id,hwnd,x,y,w,h})
        }
        let al=layer(&a,200,0xff)?;let bl=layer(&b,208,0xff0000)?;
        let mut scene=Scene::new([al,bl]).ok_or(&b"compositor scene refused"[..])?;
        // Initial overlap is blue, as B is on top.
        {
            let pixels=[a.graphics.as_ref().unwrap().present().unwrap().3,b.graphics.as_ref().unwrap().present().unwrap().3];
            if scene.sample(210,210,pixels)!=Some(0xff0000)||!display.present_scene(&scene,pixels){return Err(&b"compositor initial output failed"[..]);}
        }
        // Cross-process targeting: B receives the overlap click, then A is
        // raised by a click in its exposed region. Only A receives the key.
        if scene.click(210,210,|l|l==bl&&b.windows.as_mut().unwrap().route_click(210,210)==Ok(Some(l.hwnd)))!=Some(bl){
            return Err(&b"compositor topmost delivery failed"[..]);
        }
        if scene.click(201,201,|l|l==al&&a.windows.as_mut().unwrap().route_click(201,201)==Ok(Some(l.hwnd)))!=Some(al)||scene.focus()!=Some(al){
            return Err(&b"compositor raise or focus failed"[..]);
        }
        if a.windows.as_mut().unwrap().key_down(al.hwnd,67)!=Ok(1){return Err(&b"compositor focused key failed"[..]);}
        {
            let pixels=[a.graphics.as_ref().unwrap().present().unwrap().3,b.graphics.as_ref().unwrap().present().unwrap().3];
            if scene.sample(210,210,pixels)!=Some(0xff)||scene.sample(223,223,pixels)!=Some(0xff0000)
                ||!display.present_scene(&scene,pixels){return Err(&b"compositor raised output failed"[..]);}
        }
        // Retain the last composed framebuffer only for independent screenshot
        // verification. All actual windows and surface allocations are cleared.
        for _ in 0..1024{
            for task in [&mut a,&mut b]{
                if !task.finished{task.dispatch(timer.as_ref(),&mut service)?;}
                if task.faulted||read_gs_base()!=gs{return Err(&b"compositor client fault"[..]);}
            }
            if a.finished&&b.finished{
                for task in [&a,&b]{
                    if !task.windows.as_ref().unwrap().empty()||!task.graphics.as_ref().unwrap().empty(){return Err(&b"compositor cleanup failed"[..]);}
                }
                return Ok(root);
            }
        }
        Err(&b"compositor client budget exhausted"[..])
    })();
    unsafe{frames.rewind(checkpoint);}
    let root=result?;let checkpoint=frames.checkpoint();let reused=frames.allocate().map(|f|f.address());
    unsafe{frames.rewind(checkpoint);}
    if reused!=Some(root){return Err(b"compositor frames not reclaimed");}
    serial::write(b"sysVoid: two isolated GUI PE clients composed with overlap focus and targeted callbacks verified; frames reclaimed\r\n");
    Ok(())
}

#[cfg(feature = "win32-desktop-self-test")]
pub fn run_desktop_gui(frames:&mut FrameAllocator,timer_verified:bool,display:&mut crate::framebuffer::Framebuffer,
    keyboard:&mut crate::keyboard::Keyboard,name:&[u8],exe:&[u8],id:u64)->Result<bool,&'static [u8]>{
    use crate::{win32_env::{Blocks,TEB},account_form::Key,desktop_apps::Placement};
    const K:&[u8]=include_bytes!("../target/pe-fixture/win32/Kernel32.dll");
    const U:&[u8]=include_bytes!("../target/pe-fixture/win32/User32.dll");
    const G:&[u8]=include_bytes!("../target/pe-fixture/win32/Gdi32.dll");
    if id==0||id>u32::MAX as u64{return Err(b"desktop GUI task ID refused");}
    let mut e=[0;12288];let mut k=[0;12288];let mut u=[0;12288];let mut g=[0;12288];
    let plan=crate::pe_gui_process::Plan::fixed(exe,K,U,G,&mut e,&mut k,&mut u,&mut g).map_err(|_| &b"desktop GUI image refused"[..])?;
    let layout=plan.layout().map_err(|_| &b"desktop GUI layout refused"[..])?;
    let env=Blocks::new(id,0x7f8000010000).ok_or(&b"desktop GUI environment refused"[..])?;
    let layout=env.layout(&layout).ok_or(&b"desktop GUI combined layout refused"[..])?;
    let timer=SliceTimer::after_probe(timer_verified);
    if timer.is_none(){return Err(b"desktop GUI requires preemption");}
    let gs=read_gs_base();let checkpoint=frames.checkpoint();
    let result=(||{
        let mut task=Task::new(frames,&layout,id,id-1,true,false).ok_or(&b"desktop GUI task refused"[..])?;
        let root=task.pages.root_address();task.context.gs_base=TEB as u64;
        task.win32_file_only=true;
        let (start,end)=plan.code_range().ok_or(&b"desktop GUI code range refused"[..])?;
        let mut windows=crate::win32_user32::Windows::new(id as u32);
        windows.enable_callbacks(start,end).map_err(|_| &b"desktop GUI callback range refused"[..])?;
        task.windows=Some(windows);task.graphics=Some(crate::win32_gdi32::Graphics::new(id as u32));
        let mut service=crate::file_calls::Unavailable;
        let mut placement=Placement::new();
        let mut shown=false;let mut green=false;let mut redraw=true;let mut closing=false;
        let clock=crate::ui_clock::Clock::new()?;
        let mut last_action=clock.milliseconds()?;
        crate::desktop::render(display,name,crate::desktop::State::Ready,0);
        loop{
            if clock.milliseconds()?.saturating_sub(last_action)>120000{return Err(&b"desktop GUI idle timeout"[..]);}
            task.dispatch(timer.as_ref(),&mut service)?;
            if read_gs_base()!=gs{return Err(&b"desktop GUI GS mismatch"[..]);}
            if task.finished{
                if !task.windows.as_ref().unwrap().empty()||!task.graphics.as_ref().unwrap().empty(){return Err(&b"desktop GUI cleanup failed"[..]);}
                if task.faulted{return Err(&b"desktop GUI user fault contained"[..]);}
                return Ok((root,false));
            }
            if let Some((hwnd,w,h,pixels))=task.graphics.as_ref().unwrap().present(){
                let (_,_,ww,hh,visible)=task.windows.as_ref().unwrap().view(hwnd).map_err(|_| &b"desktop GUI window refused"[..])?;
                if (w,h,ww,hh,visible)!=(32,32,32,32,true){return Err(&b"desktop GUI client geometry refused"[..]);}
                let changed=pixels[0]==0x00ff00&&!green;
                if redraw||!shown||changed{
                    if !placement.paint(display,pixels){return Err(&b"desktop GUI paint failed"[..]);}
                    redraw=false;
                    if !shown{shown=true;serial::write(b"sysVoid: desktop GUI application visible\r\n");}
                    if changed{green=true;serial::write(b"sysVoid: desktop GUI application responded to keyboard\r\n");}
                }
            }
            if let Some(key)=keyboard.poll(){
                last_action=clock.milliseconds()?;
                if key==Key::Lock{
                    task.windows.as_mut().unwrap().clear();
                    task.graphics.as_mut().unwrap().clear();
                    return Ok((root,true));
                }
                if placement.input(key){
                    crate::desktop::render(display,name,crate::desktop::State::Ready,0);
                    redraw=true;
                    serial::write(b"sysVoid: desktop GUI presentation geometry changed\r\n");
                }else if let Some(hwnd)=task.windows.as_ref().unwrap().focused_callback_window(){
                    let vk=match key{
                        Key::Escape|Key::Applications=>{closing=true;Some(81)},
                        Key::Text(b'q'|b'Q')=>{closing=true;Some(81)},
                        Key::Text(b'b'|b'B') if !closing=>Some(66),
                        _=>None
                    };
                    if let Some(vk)=vk{task.windows.as_mut().unwrap().key_down(hwnd,vk).map_err(|_| &b"desktop GUI key delivery refused"[..])?;}
                }
            }
        }
    })();
    // No outstanding guest execution: boot root restored on every dispatch.
    unsafe{frames.rewind(checkpoint);}
    let (root,lock)=result?;let checkpoint=frames.checkpoint();let reused=frames.allocate().map(|f|f.address());
    unsafe{frames.rewind(checkpoint);}
    if reused!=Some(root){return Err(b"desktop GUI frames not reclaimed");}
    serial::write(b"sysVoid: desktop GUI task closed and resources reclaimed\r\n");
    Ok(lock)
}

#[cfg(feature = "win32-dxgi-self-test")]
fn verify_win32_dxgi_pair(frames:&mut FrameAllocator,timer_verified:bool,first:u64,exe:&[u8],dll:&[u8],library:crate::pe_binding::Library,#[allow(unused_mut,unused_variables)] mut capture:Option<&mut [[u32;1024]]>)->Result<(),&'static [u8]>{
    use crate::win32_env::{Blocks,TEB};
    const K:&[u8]=include_bytes!("../target/pe-fixture/win32/Kernel32.dll");
    // The expanded original footprint fixture may occupy a fourth PE page.
    // Keep the existing 12 KiB restriction for every other client and DLL.
    let size=crate::pe::Image::parse(exe).map_err(|_| &b"DXGI EXE inspection refused"[..])?.image_size();
    if size!=12288&&!(first==0x6601&&size==16384)&&!(cfg!(feature="dxil-pe-self-test")&&matches!(first,0x6a01|0x6b01|0x6c01|0x6d01|0x6e01|0x6f01)&&(16384..=32768).contains(&size)){return Err(b"DXGI EXE staging size refused");}
    let mut e=[0;32768];let mut k=[0;12288];let mut u=[0;12288];
    let plan=crate::pe_multi_process::Plan::fixed_selected(library,exe,K,dll,&mut e[..size],&mut k,&mut u)
        .map_err(|_| &b"DXGI plan refused"[..])?;
    let layout=plan.layout().map_err(|_| &b"DXGI layout refused"[..])?;
    let a=Blocks::new(first,0x7f8000010000).ok_or(&b"DXGI env A refused"[..])?;
    let b=Blocks::new(first+1,0x7f8000010000).ok_or(&b"DXGI env B refused"[..])?;
    let la=a.layout(&layout).ok_or(&b"DXGI layout A refused"[..])?;
    let lb=b.layout(&layout).ok_or(&b"DXGI layout B refused"[..])?;
    let timer=SliceTimer::after_probe(timer_verified);let gs=read_gs_base();
    let checkpoint=frames.checkpoint();
    let outcome=(||{
        let mut a=Task::new(frames,&la,first,first-1,timer.is_some(),false).ok_or(&b"DXGI task A refused"[..])?;
        let mut b=Task::new(frames,&lb,first+1,first,timer.is_some(),false).ok_or(&b"DXGI task B refused"[..])?;
        let root=a.pages.root_address();
        if root==b.pages.root_address(){return Err(&b"DXGI roots overlap"[..]);}
        for task in [&mut a,&mut b]{task.context.gs_base=TEB as u64;if library==crate::pe_binding::Library::Dxgi{task.dxgi=Some(crate::win32_dxgi::Dxgi::new(0x7f8000072000,0x7f8000073000));}else if library==crate::pe_binding::Library::D3d12{task.d3d12=true;
                #[cfg(feature="win32-d3d12-object-self-test")]
                if matches!(first,0x5701|0x5801|0x5901|0x5a01|0x5b01|0x5c01|0x5d01|0x5e01|0x5f01|0x6001|0x6101|0x6201|0x6301|0x6401|0x6501|0x6601|0x6701|0x6801|0x6901|0x6a01|0x6b01|0x6c01|0x6d01|0x6e01|0x6f01){task.pages.prepare_graphics_buffers(frames).ok_or(&b"D3D12 mapping frames unavailable"[..])?;task.d3objects=Some(frames.allocate_owned(crate::win32_d3d12_objects::Objects::new(0x7f8000092000,0x7f8000092008)).ok_or(&b"D3D12 supervisor backing unavailable"[..])?);}
            }
            #[cfg(feature = "win32-render-self-test")]
            if library==crate::pe_binding::Library::SvRender{task.pages.prepare_win32_heap(frames).ok_or(&b"software readback heap unavailable"[..])?;task.software=Some(crate::software_gpu::Device::new(task.id as u32).map_err(|_| &b"software device refused"[..])?);}}
        #[cfg(feature="win32-d3d12-object-self-test")]
        if let (Some(x),Some(y))=(&a.d3objects,&b.d3objects){
            let (x,y)=(x.span(),y.span());
            if x.start<y.end&&y.start<x.end{return Err(b"D3D12 supervisor backing overlap");}
            for task in [&a,&b]{
                for span in [&x,&y]{
                    let mut byte=[0u8;1];
                    if task.pages.copy_from_user(span.start as u64,&mut byte){return Err(b"D3D12 supervisor backing exposed");}
                }
            }
        }
        let mut service=crate::file_calls::Unavailable;
        #[cfg(feature="virtio-d3d12-present-self-test")]
        let mut sequence=1u64;
        // The trusted depth-policy fixture checks 102 cases with two complete
        // row-readback submissions each. Keep a finite larger budget only for
        // that test pair. The 228-case stencil/cull/face pair uses 32768; ordinary
        // probes retain their original limit.
        let dispatch_limit=if cfg!(feature="win32-d3d12-stencil-self-test")&&first==0x6301{32768}
            else if cfg!(feature="win32-d3d12-depth-self-test")&&first==0x6201{16384}else{1024};
        for _ in 0..dispatch_limit{
            for task in [&mut a,&mut b]{
                if !task.finished{task.dispatch(timer.as_ref(),&mut service)?;}
                if task.faulted || read_gs_base()!=gs{return Err(&b"DXGI isolation or GS failed"[..]);}
                #[cfg(feature="virtio-d3d12-present-self-test")]
                if matches!(first,0x5d01|0x5e01)&&task.id==first&&!task.finished{
                    if let (Some(d),Some(out))=(task.d3objects.as_ref(),capture.as_deref_mut()){
                        let index=(sequence-1)as usize;
                        if index>=out.len(){return Err(b"D3D12 capture capacity exceeded");}
                        if d.capture_draw(sequence,&mut out[index]){
                            for y in 0..32{for x in 0..32{
                                let expected=if sequence==1{
                                    if x>=4&&y>=4&&x+y<=27{0x123456}else{0}
                                }else{if x>=8&&y>=8&&x+y<=31{0x65ab21}else{0}};
                                if out[index][y*32+x]!=expected{return Err(b"D3D12 committed frame mismatch");}
                            }}
                            serial::write(b"sysVoid: trusted scheduler captured committed D3D12 draw frame\r\n");
                            sequence+=1;
                            if index+1==out.len(){capture=None;}
                        }
                    }
                }
                #[cfg(feature="virtio-d3d12-present-self-test")]
                if first==0x6901&&task.id==first&&!task.finished{
                    if let (Some(d),Some(out))=(task.d3objects.as_ref(),capture.as_deref_mut()){
                        if out.len()!=1{return Err(b"programmed capture capacity refused");}
                        if d.capture_programmed_draw(&mut out[0]){
                            for y in 0..32{for x in 0..32{
                                let expected=if x>=4&&y>=4&&x+y<=27{
                                    let r=((x+8)*255+16)/32;let g=((y+4)*255+16)/32;
                                    r as u32|((g as u32)<<8)|(128<<16)|(64<<24)
                                }else{0};
                                if out[0][y*32+x]!=expected{return Err(b"PE programmed frame mismatch");}
                            }}
                            capture=None;
                            serial::write(b"sysVoid: trusted scheduler captured committed PE programmed shader frame\r\n");
                        }
                    }
                }
                #[cfg(feature="virtio-texture-self-test")]
                if task.id==first&&!task.finished&&capture.is_some(){
                    // Freeze a copy of the actual first published guest frame.
                    // No guest pointer or DMA address is accepted here.
                    if let Some(d)=task.software.as_ref(){
                        if d.completed()==1{
                            if let Some(h)=d.front(){
                                let pixels=d.present(h).map_err(|_| &b"guest front buffer refused"[..])?;
                                for y in 0..32{for x in 0..32{
                                    let expected=if first==0x5601{crate::software_gpu::clipping::expected(x,y)}else if first==0x5501{crate::software_gpu::perspective::expected(x,y)}else{crate::software_gpu::texture::expected(x,y)};
                                    if pixels[y*32+x]!=expected{
                                        return Err(&b"guest texture frame mismatch"[..]);
                                    }
                                }}
                                capture.take().unwrap()[0]=*pixels;
                                serial::write(b"sysVoid: trusted scheduler captured published PE texture frame\r\n");
                            }
                        }
                    }
                }
            }
            if a.finished&&b.finished{
                #[cfg(feature="virtio-texture-self-test")]
                if capture.is_some(){return Err(&b"guest texture publication missing"[..]);}
                #[cfg(feature="win32-d3d12-object-self-test")]
                if [&a,&b].iter().any(|t|t.d3objects.as_ref().is_some_and(|d|!d.empty()||!t.pages.graphics_buffers_empty())){return Err(&b"D3D12 object cleanup failed"[..]);}
                #[cfg(feature="win32-d3d12-object-self-test")]
                for task in [&mut a,&mut b]{
                    if let Some(owner)=task.d3objects.take(){
                        let span=owner.span();
                        drop(owner);
                        // The enclosing frame checkpoint has not yet been
                        // rewound, so this retired span cannot be reallocated.
                        if (span.start..span.end).step_by(8).any(|p|unsafe{core::ptr::with_exposed_provenance::<u64>(p).read_volatile()}!=0){
                            return Err(b"D3D12 retired supervisor backing not scrubbed");
                        }
                    }
                }
                if [&a,&b].iter().any(|t|t.dxgi.as_ref().is_some_and(|d|!d.empty())){return Err(&b"DXGI graphics cleanup failed"[..]);}
                #[cfg(feature = "win32-render-self-test")]
                if [&a,&b].iter().any(|t|t.software.as_ref().is_some_and(|d|!d.empty()||!t.pages.win32_heap_empty())){return Err(&b"software resource teardown failed"[..]);}
                return Ok(root);
            }
        }
        Err(&b"DXGI dispatch budget exhausted"[..])
    })();
    unsafe{frames.rewind(checkpoint);}
    let root=outcome?;let checkpoint=frames.checkpoint();let reused=frames.allocate().map(|f|f.address());
    unsafe{frames.rewind(checkpoint);}
    if reused!=Some(root){return Err(b"DXGI frames not reclaimed");}
    Ok(())
}

#[cfg(feature = "win32-dxgi-self-test")]
fn verify_win32_dxgi(frames:&mut FrameAllocator,timer_verified:bool,
    #[cfg(feature="virtio-texture-self-test")] texture_frame:&mut [[u32;1024];3],
)->Result<(),&'static [u8]>{
    use crate::pe_binding::Library;
    verify_win32_dxgi_pair(frames,timer_verified,0x5001,include_bytes!("../target/pe-fixture/win32/dxgi.exe"),include_bytes!("../target/pe-fixture/win32/dxgi.dll"),Library::Dxgi,None)?;
    verify_win32_dxgi_pair(frames,timer_verified,0x5101,include_bytes!("../target/pe-fixture/win32/d3d12.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
    serial::write(b"sysVoid: DXGI software adapter COM enumeration and honest D3D12 unsupported device capability verified; frames reclaimed\r\n");
    #[cfg(feature="dxil-pe-self-test")]
    {
        verify_win32_dxgi_pair(frames,timer_verified,0x6a01,include_bytes!("../target/pe-fixture/win32/d3ddxil.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
        serial::write(b"sysVoid: two isolated PE standard DXIL clients verified public device root PSO draw copy mapped RGBA readback and stale pipeline rejection\r\n");
        verify_win32_dxgi_pair(frames,timer_verified,0x6b01,include_bytes!("../target/pe-fixture/win32/d3dcbv.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
        serial::write(b"sysVoid: two isolated PE CBV clients verified public root binding persistent upload and mapped RGBA readback\r\n");
        verify_win32_dxgi_pair(frames,timer_verified,0x6c01,include_bytes!("../target/pe-fixture/win32/d3dsrv.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
        serial::write(b"sysVoid: two isolated PE SRV clients verified public texture upload draw padded RGBA readback and stale resource rejection\r\n");
        verify_win32_dxgi_pair(frames,timer_verified,0x6d01,include_bytes!("../target/pe-fixture/win32/d3dsampled.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
        serial::write(b"sysVoid: two isolated PE sampled clients verified static point and linear filtering and padded RGBA readback\r\n");
        verify_win32_dxgi_pair(frames,timer_verified,0x6e01,include_bytes!("../target/pe-fixture/win32/d3ddynamic.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
        serial::write(b"sysVoid: two isolated PE dynamic sampler clients verified point and linear padded RGBA readback\r\n");
        verify_win32_dxgi_pair(frames,timer_verified,0x6f01,include_bytes!("../target/pe-fixture/win32/d3dmip.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
        serial::write(b"sysVoid: two isolated PE mip clients verified public resource subresource upload MaxLOD and padded RGBA readback\r\n");
    }
    #[cfg(feature="win32-d3d12-object-self-test")]
    {
        verify_win32_dxgi_pair(frames,timer_verified,0x5701,include_bytes!("../target/pe-fixture/win32/d3dobjects.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
        serial::write(b"sysVoid: two isolated PE experimental D3D12 COM device and CPU fence clients verified\r\n");
        #[cfg(feature="win32-d3d12-queue-self-test")]
        {
            verify_win32_dxgi_pair(frames,timer_verified,0x5801,include_bytes!("../target/pe-fixture/win32/d3dqueue.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
            serial::write(b"sysVoid: two isolated PE experimental D3D12 queue allocator list epoch and fence clients verified\r\n");
            #[cfg(feature="win32-d3d12-resource-self-test")]
            {
                verify_win32_dxgi_pair(frames,timer_verified,0x5901,include_bytes!("../target/pe-fixture/win32/d3dresource.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
                serial::write(b"sysVoid: two isolated PE D3D12 committed buffer and descriptor heap clients verified\r\n");
                #[cfg(feature="win32-d3d12-copy-self-test")]
                {
                    verify_win32_dxgi_pair(frames,timer_verified,0x5a01,include_bytes!("../target/pe-fixture/win32/d3dcopy.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
                    serial::write(b"sysVoid: two isolated PE D3D12 barrier and transactional buffer copy clients verified\r\n");
                    #[cfg(feature="win32-d3d12-view-self-test")]
                    {
                        verify_win32_dxgi_pair(frames,timer_verified,0x5b01,include_bytes!("../target/pe-fixture/win32/d3dview.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
                        serial::write(b"sysVoid: two isolated PE D3D12 constant buffer view and descriptor copy clients verified\r\n");
                        #[cfg(feature="win32-d3d12-root-self-test")]
                        {
                            verify_win32_dxgi_pair(frames,timer_verified,0x5c01,include_bytes!("../target/pe-fixture/win32/d3droot.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
                            serial::write(b"sysVoid: two isolated PE experimental D3D12 root binding snapshot and stale resource clients verified\r\n");
                            #[cfg(all(feature="win32-d3d12-draw-self-test",not(feature="virtio-d3d12-present-self-test")))]
                            {
                                verify_win32_dxgi_pair(frames,timer_verified,0x5d01,include_bytes!("../target/pe-fixture/win32/d3ddraw.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
                                serial::write(b"sysVoid: two isolated PE experimental D3D12 draw clients verified rasterized pixels and pipeline lifetime\r\n");
                                #[cfg(feature="win32-d3d12-indexed-self-test")]
                                {
                                    verify_win32_dxgi_pair(frames,timer_verified,0x5f01,include_bytes!("../target/pe-fixture/win32/d3dindexed.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
                                    serial::write(b"sysVoid: two isolated PE D3D12 indexed draw clients verified mesh pixels and invalid index rollback\r\n");
                                    #[cfg(feature="win32-d3d12-rtv-self-test")]
                                    {
                                        verify_win32_dxgi_pair(frames,timer_verified,0x6001,include_bytes!("../target/pe-fixture/win32/d3drtv.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
                                        serial::write(b"sysVoid: two isolated PE D3D12 texture RTV clear and vertex buffer clients verified\r\n");
                                        #[cfg(feature="win32-d3d12-viewport-self-test")]
                                        {
                                            verify_win32_dxgi_pair(frames,timer_verified,0x6101,include_bytes!("../target/pe-fixture/win32/d3dviewport.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
                                            serial::write(b"sysVoid: two isolated PE D3D12 viewport and scissor clients verified clipped pixels\r\n");
                                            #[cfg(feature="win32-d3d12-depth-self-test")]
                                            {
                                                verify_win32_dxgi_pair(frames,timer_verified,0x6201,include_bytes!("../target/pe-fixture/win32/d3ddepth.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
                                                serial::write(b"sysVoid: two isolated PE D3D12 depth texture clients verified persistent depth across submissions\r\n");
                                                serial::write(b"sysVoid: two isolated PE D3D12 depth policy clients verified 102 comparison write mask cases and persistent depth probes\r\n");
                                                #[cfg(feature="win32-d3d12-stencil-self-test")]
                                                {
                                                    verify_win32_dxgi_pair(frames,timer_verified,0x6301,include_bytes!("../target/pe-fixture/win32/d3dstencil.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
                                                    serial::write(b"sysVoid: two isolated PE D3D12 stencil clients verified replace and equal masking\r\n");
                                                    serial::write(b"sysVoid: two isolated PE D3D12 stencil policy clients verified 192 mask comparison operation cases and complete stencil probes\r\n");
                                                    serial::write(b"sysVoid: two isolated PE D3D12 raster clients verified 12 cull and front winding cases with stencil preservation\r\n");
                                                    serial::write(b"sysVoid: two isolated PE D3D12 V2 pipeline clients verified 24 independent front back stencil cases and descriptor ownership\r\n");
                                                    #[cfg(feature="win32-d3d12-blend-self-test")]
                                                    {
                                                        verify_win32_dxgi_pair(frames,timer_verified,0x6401,include_bytes!("../target/pe-fixture/win32/d3dblend.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
                                                        serial::write(b"sysVoid: two isolated PE D3D12 blend clients verified factor snapshots and RGBA write masks\r\n");
                                                        verify_win32_dxgi_pair(frames,timer_verified,0x6501,include_bytes!("../target/pe-fixture/win32/d3dtexturecopy.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
                                                        serial::write(b"sysVoid: two isolated PE D3D12 texture copy clients verified regions chained copies persistent states and rollback\r\n");
                                                        verify_win32_dxgi_pair(frames,timer_verified,0x6601,include_bytes!("../target/pe-fixture/win32/d3dfootprint.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
                                                        serial::write(b"sysVoid: two isolated PE D3D12 footprint clients verified uploads readback row padding offsets chained visibility and rollback\r\n");
                                                        verify_win32_dxgi_pair(frames,timer_verified,0x6701,include_bytes!("../target/pe-fixture/win32/d3dlayout.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
                                                        serial::write(b"sysVoid: two isolated PE D3D12 layout query clients verified sizes optional outputs failure sentinel and queried upload readback\r\n");
                                                        verify_win32_dxgi_pair(frames,timer_verified,0x6801,include_bytes!("../target/pe-fixture/win32/d3dmap.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
                                                        serial::write(b"sysVoid: two isolated PE D3D12 mapping clients verified CPU heaps persistent pointers fences state rollback and page revocation\r\n");
                                                        verify_win32_dxgi_pair(frames,timer_verified,0x6901,include_bytes!("../target/pe-fixture/win32/d3dshader.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,None)?;
                                                        serial::write(b"sysVoid: two isolated PE programmed shader clients verified bytecode ownership distinct RGBA pixels and stale pipeline rejection\r\n");
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    #[cfg(feature = "win32-render-self-test")]
    {
        verify_win32_dxgi_pair(frames,timer_verified,0x5201,include_bytes!("../target/pe-fixture/win32/svrender.exe"),include_bytes!("../target/pe-fixture/win32/SysVoidRender.dll"),Library::SvRender,None)?;
        serial::write(b"sysVoid: two isolated PE tasks used private software render ABI with checked command submission pixel readback and cleanup verified\r\n");
        #[cfg(feature = "virtio-depth-self-test")]
        {
            verify_win32_dxgi_pair(frames,timer_verified,0x5301,include_bytes!("../target/pe-fixture/win32/svdepth.exe"),include_bytes!("../target/pe-fixture/win32/SysVoidRender.dll"),Library::SvRender,None)?;
            serial::write(b"sysVoid: two isolated PE clients verified interpolated depth and bounded pixel program\r\n");
            #[cfg(feature = "virtio-texture-self-test")]
            {
                verify_win32_dxgi_pair(frames,timer_verified,0x5401,include_bytes!("../target/pe-fixture/win32/svtexture.exe"),include_bytes!("../target/pe-fixture/win32/SysVoidRender.dll"),Library::SvRender,Some(&mut texture_frame[..1]))?;
                serial::write(b"sysVoid: two isolated PE texture clients verified upload, atomic submission, protected double-buffer flips and readback\r\n");
                #[cfg(feature="virtio-perspective-self-test")]
                {
                    verify_win32_dxgi_pair(frames,timer_verified,0x5501,include_bytes!("../target/pe-fixture/win32/svperspective.exe"),include_bytes!("../target/pe-fixture/win32/SysVoidRender.dll"),Library::SvRender,Some(&mut texture_frame[..1]))?;
                    serial::write(b"sysVoid: two isolated PE perspective clients verified projection and rational texture interpolation\r\n");
                    #[cfg(feature="virtio-clipping-self-test")]
                    {
                        verify_win32_dxgi_pair(frames,timer_verified,0x5601,include_bytes!("../target/pe-fixture/win32/svclip.exe"),include_bytes!("../target/pe-fixture/win32/SysVoidRender.dll"),Library::SvRender,Some(&mut texture_frame[..1]))?;
                        serial::write(b"sysVoid: two isolated PE clipping clients verified partial geometry and perspective texture readback\r\n");
                    }
                }
            }
        }
    }
    #[cfg(feature="virtio-d3d12-present-self-test")]
    {
        // Keep the private-render regression gates above, then replace their
        // capture with the actual committed D3D12 application frame.
        verify_win32_dxgi_pair(frames,timer_verified,0x5d01,include_bytes!("../target/pe-fixture/win32/d3ddraw.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,Some(&mut texture_frame[..1]))?;
        serial::write(b"sysVoid: two isolated PE experimental D3D12 draw clients verified rasterized pixels and pipeline lifetime\r\n");
        #[cfg(feature="virtio-d3d12-frames-self-test")]
        {
            verify_win32_dxgi_pair(frames,timer_verified,0x5e01,include_bytes!("../target/pe-fixture/win32/d3dframes.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,Some(&mut texture_frame[..2]))?;
            serial::write(b"sysVoid: two isolated PE D3D12 clients submitted two distinct draw frames with allocator reuse\r\n");
        }
        verify_win32_dxgi_pair(frames,timer_verified,0x6901,include_bytes!("../target/pe-fixture/win32/d3dshader.exe"),include_bytes!("../target/pe-fixture/win32/d3d12.dll"),Library::D3d12,Some(&mut texture_frame[2..3]))?;
        serial::write(b"sysVoid: two isolated PE programmed shader clients verified bytecode ownership distinct RGBA pixels and stale pipeline rejection\r\n");
    }
    Ok(())
}
