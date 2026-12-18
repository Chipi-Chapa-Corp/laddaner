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
            color: hsla(0x05070D, 0.52),
            offset: point(px(0.), px(20.)),
            blur_radius: px(48.),
            spread_radius: px(0.),
            inset: false,
        },
        BoxShadow {
            color: hsla(0x05070D, 0.28),
            offset: point(px(0.), px(4.)),
            blur_radius: px(12.),
            spread_radius: px(0.),
            inset: false,
        },
    ]
}

pub fn soft_lift() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: hsla(0x06080F, 0.34),
        offset: point(px(0.), px(4.)),
        blur_radius: px(14.),
        spread_radius: px(0.),
        inset: false,
    }]
}

pub fn accent_glow(color: u32, alpha: f32, blur: Pixels) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: hsla(color, alpha),
        offset: point(px(0.), px(4.)),
        blur_radius: blur,
        spread_radius: px(0.),
        inset: false,
    }]
}

pub fn knob_shadow() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: hsla(0x000000, 0.42),
        offset: point(px(0.), px(2.)),
        blur_radius: px(6.),
        spread_radius: px(0.),
        inset: false,
    }]
}

pub const BG_STAGE: u32 = 0x131620;
pub const BG_SIDEBAR: u32 = 0x191D2A;
pub const BG_PANEL: u32 = 0x1E2333;
pub const BG_PANEL_HOVER: u32 = 0x252B3E;
pub const BG_WELL: u32 = 0x11141E;

pub const BG_KEY_TOP: u32 = 0x293045;
pub const BG_KEY_BOT: u32 = 0x1F2536;
pub const BG_KEY_HOVER_TOP: u32 = 0x333C56;
pub const BG_KEY_HOVER_BOT: u32 = 0x272E44;

pub const DIVIDER: u32 = 0x262C3F;
pub const SPECULAR: u32 = 0xFFFFFF;

pub const INK_PRIMARY: u32 = 0xF4F6FB;
pub const INK_SECONDARY: u32 = 0xA6AFC4;
pub const INK_MUTED: u32 = 0x6C758E;

pub const JADE: u32 = 0x22C58B;
pub const JADE_BRIGHT: u32 = 0x4CE3AC;
pub const JADE_DEEP: u32 = 0x136E4E;

pub const AMBER: u32 = 0xF59E0B;
pub const AMBER_BRIGHT: u32 = 0xFBBF24;
pub const AMBER_DEEP: u32 = 0x7C4706;

pub const COBALT: u32 = 0x5B8CFF;
pub const COBALT_BRIGHT: u32 = 0x89ADFF;
pub const VIOLET: u32 = 0x8B5CF6;

pub const CORAL: u32 = 0xFB7185;
pub const PINK: u32 = 0xEC4899;
