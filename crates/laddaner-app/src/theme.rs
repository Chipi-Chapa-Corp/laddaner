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

pub const SURFACE_DIM: u32 = 0x101412;
pub const SURFACE: u32 = 0x131815;
pub const CONTAINER_LOW: u32 = 0x191F1B;
pub const CONTAINER: u32 = 0x1E2521;
pub const CONTAINER_HIGH: u32 = 0x27302B;
pub const CONTAINER_HIGHEST: u32 = 0x313B35;

pub const OUTLINE: u32 = 0x424E47;

pub const ON_SURFACE: u32 = 0xE2E9E3;
pub const ON_SURFACE_VARIANT: u32 = 0xB8C3BB;
pub const ON_SURFACE_MUTED: u32 = 0x808D84;

pub const PRIMARY: u32 = 0x9BE5BE;
pub const ON_PRIMARY: u32 = 0x063822;
pub const PRIMARY_CONTAINER: u32 = 0x1B5138;
pub const ON_PRIMARY_CONTAINER: u32 = 0xB7F5D3;

pub const SECONDARY_CONTAINER: u32 = 0x2F4137;
pub const ON_SECONDARY_CONTAINER: u32 = 0xD2E7DA;

pub const TERTIARY: u32 = 0xF5BF84;
pub const ON_TERTIARY: u32 = 0x482904;
pub const TERTIARY_CONTAINER: u32 = 0x623F17;
pub const ON_TERTIARY_CONTAINER: u32 = 0xFFDCBA;

pub const ERROR: u32 = 0xFFB4AB;
pub const ERROR_CONTAINER: u32 = 0x692927;
