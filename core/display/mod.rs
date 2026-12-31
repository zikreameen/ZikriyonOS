//! Display output backend contract.
//!
//! The current live implementation is fbdev and intentionally reports a single
//! output with no hotplug, modesetting, multi-output, or hardware-cursor support.
//! Future DRM/KMS backends can implement DisplayOutputBackend without changing
//! ZDS topology or ZDM composition ownership.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum DisplayBackendKind {
    Fbdev = 0,
    DrmKms = 1,
    Virtual = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplayCapabilities {
    pub modesetting: bool,
    pub hotplug_events: bool,
    pub multiple_outputs: bool,
    pub hardware_cursor: bool,
}

impl DisplayCapabilities {
    pub const FBDEV: Self = Self {
        modesetting: false,
        hotplug_events: false,
        multiple_outputs: false,
        hardware_cursor: false,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplayOutput {
    pub id: u8,
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub bits_per_pixel: u32,
    pub backend: DisplayBackendKind,
    pub capabilities: DisplayCapabilities,
}

impl DisplayOutput {
    pub const EMPTY: Self = Self {
        id: 0,
        width: 0,
        height: 0,
        stride: 0,
        bits_per_pixel: 0,
        backend: DisplayBackendKind::Fbdev,
        capabilities: DisplayCapabilities::FBDEV,
    };

    pub fn is_valid(&self) -> bool {
        if self.width == 0 || self.height == 0 {
            return false;
        }
        let bytes_per_pixel = match self.bits_per_pixel {
            16 | 24 | 32 => self.bits_per_pixel / 8,
            _ => return false,
        };
        let Some(minimum_stride) = self.width.checked_mul(bytes_per_pixel) else {
            return false;
        };
        if self.stride < minimum_stride {
            return false;
        }
        let Some(last_row) = (self.height as usize - 1)
            .checked_mul(self.stride as usize) else {
                return false;
            };
        last_row.checked_add(minimum_stride as usize).is_some()
    }
}

/// Enumerates scanout outputs into caller-owned fixed storage. Implementations
/// must never write beyond the supplied slice and return the number of entries.
pub trait DisplayOutputBackend {
    fn kind(&self) -> DisplayBackendKind;
    fn capabilities(&self) -> DisplayCapabilities;
    fn enumerate(&self, outputs: &mut [DisplayOutput]) -> usize;
}

/// Adapter for the already-open /dev/fb0 mapping. It does not open devices or
/// own the mapping; core/fb remains responsible for framebuffer memory safety.
#[derive(Clone, Copy)]
pub struct FbdevBackend {
    width: u32,
    height: u32,
    stride: u32,
    bits_per_pixel: u32,
}

impl FbdevBackend {
    pub const fn new(width: u32, height: u32, stride: u32, bits_per_pixel: u32) -> Self {
        Self { width, height, stride, bits_per_pixel }
    }
}

impl DisplayOutputBackend for FbdevBackend {
    fn kind(&self) -> DisplayBackendKind {
        DisplayBackendKind::Fbdev
    }

    fn capabilities(&self) -> DisplayCapabilities {
        DisplayCapabilities::FBDEV
    }

    fn enumerate(&self, outputs: &mut [DisplayOutput]) -> usize {
        if outputs.is_empty() {
            return 0;
        }
        let output = DisplayOutput {
            id: 0,
            width: self.width,
            height: self.height,
            stride: self.stride,
            bits_per_pixel: self.bits_per_pixel,
            backend: self.kind(),
            capabilities: self.capabilities(),
        };
        if !output.is_valid() {
            return 0;
        }
        outputs[0] = output;
        1
    }
}
