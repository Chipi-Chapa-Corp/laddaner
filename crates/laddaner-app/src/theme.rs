use gpui::{BoxShadow, Hsla, Rgba, point, px, rgba};

pub fn hex(v: u32) -> Rgba {
    rgba((v << 8) | 0xFF)
}

pub fn hex_alpha(v: u32, alpha: u8) -> Rgba {
    rgba((v << 8) | u32::from(alpha))
}

pub fn hsla(v: u32, alpha: f32) -> Hsla {
    let mut c: Hsla = hex(v).into();
    c.a = alpha;
    c
}

pub fn dialog_shadow() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: hsla(0x000000, 0.48),
        offset: point(px(0.), px(16.)),
        blur_radius: px(40.),
        spread_radius: px(0.),
        inset: false,
    }]
}

pub const SURFACE_DIM: u32 = 0x0B0B0B;
pub const SURFACE: u32 = 0x111111;
pub const CONTAINER_LOW: u32 = 0x171717;
pub const CONTAINER: u32 = 0x1C1C1C;
pub const CONTAINER_HIGH: u32 = 0x252525;
pub const CONTAINER_HIGHEST: u32 = 0x323232;

pub const OUTLINE: u32 = 0x4A4A4A;

pub const ON_SURFACE: u32 = 0xF3F3F3;
pub const ON_SURFACE_VARIANT: u32 = 0xB0B0B0;
pub const ON_SURFACE_MUTED: u32 = 0x737373;

pub const PRIMARY: u32 = 0xF2F2F2;
pub const ON_PRIMARY: u32 = 0x111111;
pub const PRIMARY_CONTAINER: u32 = 0x2E2E2E;
pub const ON_PRIMARY_CONTAINER: u32 = 0xF5F5F5;

pub const ACCENT: u32 = 0x34D399;
pub const ON_ACCENT: u32 = 0x052E1E;
pub const ACCENT_SOFT: u32 = 0x132920;
pub const ACCENT_MID: u32 = 0x1E5E47;

pub const SECONDARY_CONTAINER: u32 = 0x262626;
pub const ON_SECONDARY_CONTAINER: u32 = 0xF3F3F3;

pub const TERTIARY: u32 = 0xF59E0B;
pub const ON_TERTIARY: u32 = 0x111111;
pub const TERTIARY_CONTAINER: u32 = 0x222222;
pub const ON_TERTIARY_CONTAINER: u32 = 0xEAEAEA;

pub const ERROR: u32 = 0xF2B8B5;
pub const ERROR_CONTAINER: u32 = 0x3D2222;
