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
        color: hsla(0x0A080A, 0.56),
        offset: point(px(0.), px(18.)),
        blur_radius: px(44.),
        spread_radius: px(0.),
        inset: false,
    }]
}

pub const SURFACE_DIM: u32 = 0x1B191B;
pub const SURFACE: u32 = 0x211F22;
pub const CONTAINER_LOW: u32 = 0x242224;
pub const CONTAINER: u32 = 0x2C292D;
pub const CONTAINER_HIGH: u32 = 0x322F33;
pub const CONTAINER_HIGHEST: u32 = 0x423E43;

pub const OUTLINE: u32 = 0x524C50;

pub const ON_SURFACE: u32 = 0xF4F0EF;
pub const ON_SURFACE_VARIANT: u32 = 0xC4BCBD;
pub const ON_SURFACE_MUTED: u32 = 0x8E878A;

pub const PRIMARY: u32 = 0xEFD2CC;
pub const ON_PRIMARY: u32 = 0x3D2120;
pub const PRIMARY_CONTAINER: u32 = 0x593E3E;
pub const ON_PRIMARY_CONTAINER: u32 = 0xFAECE9;

pub const ACCENT: u32 = 0xEFD2CC;
pub const ON_ACCENT: u32 = 0x3D2120;
pub const ACCENT_SOFT: u32 = 0x593E3E;
pub const ACCENT_MID: u32 = 0x7A5756;

pub const SECONDARY_CONTAINER: u32 = 0x392F36;
pub const ON_SECONDARY_CONTAINER: u32 = 0xF5EBF0;

pub const TERTIARY: u32 = 0xF2D5B3;
pub const ON_TERTIARY: u32 = 0x3F2912;
pub const TERTIARY_CONTAINER: u32 = 0x352F32;
pub const ON_TERTIARY_CONTAINER: u32 = 0xF5EFED;

pub const ERROR: u32 = 0xEBA8AD;
pub const ERROR_CONTAINER: u32 = 0x582F34;
pub const ON_ERROR_CONTAINER: u32 = 0xFADFE2;
