use crate::uefi::{self, BootServices, Guid, SystemTable};

const GOP: Guid = Guid(
    0x9042a9de,
    0x23dc,
    0x4a38,
    [0x96, 0xfb, 0x7a, 0xde, 0xd0, 0x80, 0x51, 0x6a],
);

#[repr(C)]
struct GraphicsOutput {
    methods: [usize; 3],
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

pub struct Framebuffer {
    base: *mut u32,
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
        let mode = unsafe { (*interface.cast::<GraphicsOutput>()).mode.as_ref()? };
        if mode.info_size < core::mem::size_of::<ModeInfo>() {
            return None;
        }
        let info = unsafe { mode.info.as_ref()? };
        let blue_first = match info.format {
            0 => false,
            1 => true,
            _ => return None,
        };
        let (width, height, stride) = (
            info.width as usize,
            info.height as usize,
            info.stride as usize,
        );
        let base = mode.framebuffer_base as usize;
        let bytes = stride.checked_mul(height)?.checked_mul(4)?;
        if width == 0
            || height == 0
            || stride < width
            || base == 0
            || base % 4 != 0
            || bytes > mode.framebuffer_size
            || bytes > isize::MAX as usize
        {
            return None;
        }
        base.checked_add(bytes)?;
        Some(Self {
            base: base as *mut u32,
            width,
            height,
            stride,
            blue_first,
        })
    }

    pub fn paint(self) {
        let background = self.pixel([10, 16, 26]);
        let accent = self.pixel([33, 214, 235]);
        for y in 0..self.height {
            let color =
                if (self.height / 2..self.height / 2 + (self.height / 100).max(1)).contains(&y) {
                    accent
                } else {
                    background
                };
            for x in 0..self.width {
                // The mode bounds were checked before firmware handoff.
                unsafe {
                    self.base
                        .wrapping_add(y * self.stride + x)
                        .write_volatile(color)
                };
            }
        }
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
