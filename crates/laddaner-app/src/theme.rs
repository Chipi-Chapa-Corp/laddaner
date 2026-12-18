use gpui::{BoxShadow, Hsla, Pixels, Rgba, point, px, rgba};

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

pub fn soft_shadow() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: hsla(0x000000, 0.55),
        offset: point(px(0.), px(24.)),
        blur_radius: px(48.),
        spread_radius: px(0.),
        inset: false,
    }]
}

pub fn glow_shadow(color: u32, alpha: f32, blur: Pixels) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: hsla(color, alpha),
        offset: point(px(0.), px(0.)),
        blur_radius: blur,
        spread_radius: px(0.),
        inset: false,
    }]
}

pub const BG_CANVAS: u32 = 0x090B0F;
pub const BG_SHEET: u32 = 0x10141C;
pub const BG_LIFT: u32 = 0x151B26;
pub const BG_TRACK_OFF: u32 = 0x1B2230;

pub const HAIRLINE: u32 = 0x171D28;
pub const HAIRLINE_STRONG: u32 = 0x242E40;

pub const TEXT_PRIMARY: u32 = 0xF3F6FA;
pub const TEXT_SECONDARY: u32 = 0x8D99AE;
pub const TEXT_MUTED: u32 = 0x525E73;

pub const EMERALD: u32 = 0x10B981;
pub const EMERALD_BRIGHT: u32 = 0x34D399;

pub const AMBER: u32 = 0xF59E0B;
pub const AMBER_BRIGHT: u32 = 0xFBBF24;

pub const CYAN: u32 = 0x38BDF8;
pub const CYAN_SOFT: u32 = 0x7DD3FC;

pub const ROSE_BRIGHT: u32 = 0xFB7185;
