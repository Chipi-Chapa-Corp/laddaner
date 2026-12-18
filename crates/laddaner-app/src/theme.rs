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

pub fn sheet_shadow() -> Vec<BoxShadow> {
    vec![
        BoxShadow {
            color: hsla(0x000000, 0.56),
            offset: point(px(0.), px(20.)),
            blur_radius: px(48.),
            spread_radius: px(0.),
            inset: false,
        },
        BoxShadow {
            color: hsla(0x000000, 0.30),
            offset: point(px(0.), px(4.)),
            blur_radius: px(12.),
            spread_radius: px(0.),
            inset: false,
        },
    ]
}

pub fn soft_lift() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: hsla(0x000000, 0.30),
        offset: point(px(0.), px(2.)),
        blur_radius: px(10.),
        spread_radius: px(0.),
        inset: false,
    }]
}

pub fn accent_glow(color: u32, alpha: f32, blur: Pixels) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: hsla(color, alpha),
        offset: point(px(0.), px(2.)),
        blur_radius: blur,
        spread_radius: px(0.),
        inset: false,
    }]
}

pub fn knob_shadow() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: hsla(0x000000, 0.42),
        offset: point(px(0.), px(2.)),
        blur_radius: px(5.),
        spread_radius: px(0.),
        inset: false,
    }]
}

pub const BG_STAGE: u32 = 0x131315;
pub const BG_SIDEBAR: u32 = 0x18181B;
pub const BG_PANEL: u32 = 0x1F1F23;
pub const BG_PANEL_HOVER: u32 = 0x27272C;
pub const BG_WELL: u32 = 0x101012;

pub const BG_KEY_TOP: u32 = 0x2C2C32;
pub const BG_KEY_BOT: u32 = 0x222227;
pub const BG_KEY_HOVER_TOP: u32 = 0x35353C;
pub const BG_KEY_HOVER_BOT: u32 = 0x292930;

pub const DIVIDER: u32 = 0x26262B;
pub const SPECULAR: u32 = 0xFFFFFF;

pub const INK_PRIMARY: u32 = 0xF4F4F5;
pub const INK_SECONDARY: u32 = 0xA1A1AA;
pub const INK_MUTED: u32 = 0x676770;

pub const JADE: u32 = 0x1FA971;
pub const JADE_BRIGHT: u32 = 0x34C789;
pub const JADE_DEEP: u32 = 0x115C3E;

pub const AMBER: u32 = 0xD9822B;
pub const AMBER_BRIGHT: u32 = 0xF0A34B;
pub const AMBER_DEEP: u32 = 0x6E3E0D;

pub const ACCENT: u32 = 0xE4E4E7;
pub const STEEL: u32 = 0x7BA4D9;
pub const STEEL_BRIGHT: u32 = 0x9BBCE8;

pub const CORAL: u32 = 0xE05D6F;
