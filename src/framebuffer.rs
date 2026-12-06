use core::ops::Range;
use core::ptr::null_mut;

use crate::uefi::{self, BootServices, Guid, Status, SystemTable};

use crate::splash;

const MIN_WIDTH: u32 = splash::WIDTH as u32;
const MIN_HEIGHT: u32 = splash::HEIGHT as u32;

const GOP: Guid = Guid(
    0x9042a9de,
    0x23dc,
    0x4a38,
    [0x96, 0xfb, 0x7a, 0xde, 0xd0, 0x80, 0x51, 0x6a],
);

#[repr(C)]
struct GraphicsOutput {
    query_mode:
        extern "efiapi" fn(*mut GraphicsOutput, u32, *mut usize, *mut *mut ModeInfo) -> Status,
    set_mode: extern "efiapi" fn(*mut GraphicsOutput, u32) -> Status,
    blt: usize,
    mode: *const Mode,
}

#[repr(C)]
struct Mode {
    max_mode: u32,
    mode: u32,
    info: *const ModeInfo,
    info_size: usize,
    framebuffer_base: u64,
    framebuffer_size: usize,
}

#[repr(C)]
struct ModeInfo {
    version: u32,
    width: u32,
    height: u32,
    format: u32,
    pixel_masks: [u32; 4],
    stride: u32,
}

impl ModeInfo {
    fn supported(&self) -> bool {
        self.width >= MIN_WIDTH
            && self.height >= MIN_HEIGHT
            && self.stride >= self.width
            && matches!(self.format, 0 | 1)
    }
}

pub struct Framebuffer {
    base: *mut u32,
    size: usize,
    width: usize,
    height: usize,
    stride: usize,
    blue_first: bool,
}

impl Framebuffer {
    pub unsafe fn discover(
        table: *const SystemTable,
        services: *const BootServices,
    ) -> Option<Self> {
        let interface = unsafe { uefi::find_protocol(table, services, &GOP)? };
        let output = interface.cast::<GraphicsOutput>();
        let max_mode = unsafe { (*output).mode.as_ref()?.max_mode };
        if let Some(framebuffer) = unsafe { Self::active(output) } {
            return Some(framebuffer);
        }

        for index in 0..max_mode {
            let mut size = 0;
            let mut info = null_mut();
            let status = unsafe { ((*output).query_mode)(output, index, &mut size, &mut info) };
            if status != 0 || info.is_null() {
                continue;
            }

            let supported =
                size >= core::mem::size_of::<ModeInfo>() && unsafe { (*info).supported() };
            // QueryMode allocates the information buffer from the firmware pool.
            unsafe { ((*services).free_pool)(info.cast()) };
            if supported && unsafe { ((*output).set_mode)(output, index) } == 0 {
                if let Some(framebuffer) = unsafe { Self::active(output) } {
                    return Some(framebuffer);
                }
            }
        }
        None
    }

    unsafe fn active(output: *const GraphicsOutput) -> Option<Self> {
        let mode = unsafe { (*output).mode.as_ref()? };
        if mode.info_size < core::mem::size_of::<ModeInfo>() {
            return None;
        }
        let info = unsafe { mode.info.as_ref()? };
        if !info.supported() {
            return None;
        }
        let (width, height, stride) = (
            info.width as usize,
            info.height as usize,
            info.stride as usize,
        );
        let base = mode.framebuffer_base as usize;
        let bytes = stride.checked_mul(height)?.checked_mul(4)?;
        if base == 0
            || base % 4 != 0
            || bytes > mode.framebuffer_size
            || bytes > isize::MAX as usize
        {
            return None;
        }
        base.checked_add(mode.framebuffer_size)?;
        Some(Self {
            base: base as *mut u32,
            size: mode.framebuffer_size,
            width,
            height,
            stride,
            blue_first: info.format == 1,
        })
    }

    pub fn physical_range(&self) -> Range<usize> {
        let base = self.base.addr();
        base..base + self.size
    }

    pub fn paint(&self) {
        let left = (self.width - splash::WIDTH) / 2;
        let top = (self.height - splash::HEIGHT) / 2;
        let mut pixels = splash::pixels();
        let background = [6, 6, 8];
        for y in 0..self.height {
            for x in 0..self.width {
                let rgb = if (left..left + splash::WIDTH).contains(&x)
                    && (top..top + splash::HEIGHT).contains(&y)
                {
                    pixels.next().expect("embedded splash ended early")
                } else {
                    background
                };
                // The mode bounds were checked before firmware handoff.
                unsafe {
                    self.base
                        .wrapping_add(y * self.stride + x)
                        .write_volatile(self.pixel(rgb))
                };
            }
        }
    }

    /// The trusted presenter supplies a checked window rectangle and pixels.
    #[cfg(feature = "win32-present-self-test")]
    pub fn present_probe(&mut self,x:usize,y:usize,w:usize,h:usize,pixels:&[u32])->bool{
        if x<1||y<20||w==0||h==0||w>64||h>64||pixels.len()!=4096
            || x.checked_add(w).is_none_or(|e|e>=self.width)
            || y.checked_add(h).is_none_or(|e|e>=self.height){return false;}
        for yy in y-20..=y+h{
            for xx in x-1..=x+w{
                let rgb=if xx>=x&&xx<x+w&&yy>=y&&yy<y+h{
                    let value=pixels[(yy-y)*64+xx-x];
                    [value as u8,(value>>8)as u8,(value>>16)as u8]
                }else{[38,52,67]};
                let p=self.base.wrapping_add(yy*self.stride+xx);
                let expected=self.pixel(rgb);
                unsafe{p.write_volatile(expected);}
                if unsafe{p.read_volatile()}&0xffffff!=expected&0xffffff{return false;}
            }
        }
        true
    }
    #[cfg(feature = "win32-compositor-self-test")]
    pub fn present_scene(&mut self,scene:&crate::win32_compositor::Scene,surfaces:[&[u32];2])->bool{
        use crate::win32_compositor::{X,Y,SIZE};
        if X+SIZE>self.width||Y+SIZE>self.height{return false;}
        // Validate all source pixels before touching the display.
        for y in Y..Y+SIZE{for x in X..X+SIZE{if scene.sample(x,y,surfaces).is_none(){return false;}}}
        for y in Y..Y+SIZE{for x in X..X+SIZE{
            let color=scene.sample(x,y,surfaces).unwrap();
            let expected=self.pixel([color as u8,(color>>8)as u8,(color>>16)as u8]);
            let p=self.base.wrapping_add(y*self.stride+x);
            unsafe{p.write_volatile(expected);}
            if unsafe{p.read_volatile()}&0xffffff!=expected&0xffffff{return false;}
        }}
        true
    }
    #[cfg(feature = "win32-render-self-test")]
    pub fn present_reference(&mut self,pixels:&[u32;crate::software_gpu::PIXELS])->bool{
        use crate::software_gpu::SIDE;
        if self.width<256+SIDE||self.height<256+SIDE{return false;}
        for y in 0..SIDE{for x in 0..SIDE{
            let color=pixels[y*SIDE+x];
            let expected=self.pixel([color as u8,(color>>8)as u8,(color>>16)as u8]);
            let p=self.base.wrapping_add((256+y)*self.stride+256+x);
            unsafe{p.write_volatile(expected);}
            if unsafe{p.read_volatile()}&0xffffff!=expected&0xffffff{return false;}
        }}
        true
    }
    fn pixel(&self, [red, green, blue]: [u8; 3]) -> u32 {
        let bytes = if self.blue_first {
            [blue, green, red, 0]
        } else {
            [red, green, blue, 0]
        };
        u32::from_le_bytes(bytes)
    }
}

#[cfg(feature = "account-ui-self-test")]
impl crate::account_screen::Canvas for Framebuffer {
    fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }
    fn get(&self, x: usize, y: usize) -> Option<[u8; 3]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let b = unsafe { self.base.add(y * self.stride + x).read_volatile() }.to_le_bytes();
        Some(if self.blue_first {
            [b[2], b[1], b[0]]
        } else {
            [b[0], b[1], b[2]]
        })
    }
    fn put(&mut self, x: usize, y: usize, rgb: [u8; 3]) {
        if x < self.width && y < self.height {
            unsafe {
                self.base
                    .add(y * self.stride + x)
                    .write_volatile(self.pixel(rgb));
            }
        }
    }
}
