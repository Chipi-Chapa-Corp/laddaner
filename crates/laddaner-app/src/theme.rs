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
            color: hsla(0x000000, 0.60),
            offset: point(px(0.), px(24.)),
            blur_radius: px(56.),
            spread_radius: px(0.),
            inset: false,
        },
        BoxShadow {
            color: hsla(0x000000, 0.30),
            offset: point(px(0.), px(4.)),
            blur_radius: px(14.),
            spread_radius: px(0.),
            inset: false,
        },
    ]
}

pub fn keycap_shadow() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: hsla(0x000000, 0.42),
        offset: point(px(0.), px(3.)),
        blur_radius: px(10.),
        spread_radius: px(0.),
        inset: false,
    }]
}

pub fn accent_shadow(color: u32, alpha: f32, blur: Pixels) -> Vec<BoxShadow> {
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
        color: hsla(0x000000, 0.48),
        offset: point(px(0.), px(2.)),
        blur_radius: px(7.),
        spread_radius: px(0.),
        inset: false,
    }]
}

pub const BG_VOID: u32 = 0x0C0D11;
pub const BG_DEEP: u32 = 0x111319;
pub const BG_GLASS: u32 = 0x161922;
pub const BG_ELEVATED: u32 = 0x1E222E;
pub const BG_KEY_TOP: u32 = 0x252A38;
pub const BG_KEY_BOT: u32 = 0x191D27;
pub const BG_KEY_HOVER_TOP: u32 = 0x2E3446;
pub const BG_KEY_HOVER_BOT: u32 = 0x202532;

pub const RULE: u32 = 0x1E222D;
pub const SPECULAR: u32 = 0xFFFFFF;

pub const INK_PRIMARY: u32 = 0xF2F1EE;
pub const INK_SECONDARY: u32 = 0x9B9DA8;
pub const INK_MUTED: u32 = 0x5E6270;

pub const JADE: u32 = 0x24BD8D;
pub const JADE_BRIGHT: u32 = 0x45E0AF;
pub const JADE_DEEP: u32 = 0x115E46;

pub const AMBER: u32 = 0xDF9230;
pub const AMBER_BRIGHT: u32 = 0xF5B962;
pub const AMBER_DEEP: u32 = 0x5A360D;

pub const AZURE: u32 = 0x62B2FA;
pub const AZURE_BRIGHT: u32 = 0x94CDFF;
pub const AZURE_DEEP: u32 = 0x1B4B7A;

pub const CORAL: u32 = 0xF26D7D;
