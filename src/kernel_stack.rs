//! Owned bootstrap stack. Its PE image pages remain reserved in the UEFI map.
use core::{
    arch::{asm, global_asm},
    ffi::c_void,
    ptr::addr_of_mut,
};
// The cumulative graphics qualification builds contain multiple large
// inline task objects and transactional resource snapshots. Keep the normal
// bootstrap footprint unchanged, but give the opt-in native graphics gates
// sufficient owned stack space until backing storage moves out of Task.
#[cfg(any(feature = "win32-d3d12-object-self-test",feature="dxil-stage-self-test",feature="virtio-dxil-draw-self-test"))]
const SIZE: usize = 4 * 1024 * 1024;
#[cfg(not(any(feature = "win32-d3d12-object-self-test",feature="dxil-stage-self-test",feature="virtio-dxil-draw-self-test")))]
const SIZE: usize = 1024 * 1024;
const GUARD: usize = 4096;
const CANARY: u64 = 0x5359_5356_4f49_4453;
#[repr(align(4096))]
struct Stack([u8; SIZE]);
static mut STACK: Stack = Stack([0; SIZE]);

global_asm!(
    r#"
.text
.global sysvoid_switch_stack
sysvoid_switch_stack:
    cli
    mov rsp, rsi
    and rsp, -16
    sub rsp, 8
    mov qword ptr [rsp], 0
    xor ebp, ebp
    jmp rdx
"#
);
unsafe extern "sysv64" {
    fn sysvoid_switch_stack(
        argument: *mut c_void,
        top: usize,
        target: unsafe extern "sysv64" fn(*mut c_void) -> !,
    ) -> !;
}
/// The argument must stay valid until the target has moved it onto this stack.
pub unsafe fn enter(
    argument: *mut c_void,
    target: unsafe extern "sysv64" fn(*mut c_void) -> !,
) -> ! {
    let bottom = unsafe { addr_of_mut!(STACK.0).cast::<u8>() };
    for index in 0..GUARD / 8 {
        unsafe { bottom.cast::<u64>().add(index).write_volatile(CANARY) };
    }
    unsafe { sysvoid_switch_stack(argument, bottom.add(SIZE) as usize, target) }
}
pub fn verify() -> bool {
    let bottom = unsafe { addr_of_mut!(STACK.0).cast::<u8>() };
    let pointer: usize;
    unsafe { asm!("mov {}, rsp",out(reg)pointer,options(nomem,nostack,preserves_flags)) };
    if pointer < bottom as usize + GUARD || pointer >= bottom as usize + SIZE {
        return false;
    }
    (0..GUARD / 8).all(|index| unsafe { bottom.cast::<u64>().add(index).read_volatile() == CANARY })
}
