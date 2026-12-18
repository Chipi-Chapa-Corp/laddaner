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
            color: hsla(0x000000, 0.62),
            offset: point(px(0.), px(28.)),
            blur_radius: px(64.),
            spread_radius: px(0.),
            inset: false,
        },
        BoxShadow {
            color: hsla(0x000000, 0.32),
            offset: point(px(0.), px(6.)),
            blur_radius: px(18.),
            spread_radius: px(0.),
            inset: false,
        },
    ]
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

pub fn knob_shadow() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: hsla(0x000000, 0.45),
        offset: point(px(0.), px(3.)),
        blur_radius: px(8.),
        spread_radius: px(0.),
        inset: false,
    }]
}

pub const BG_VOID: u32 = 0x0C0D10;
pub const BG_DEEP: u32 = 0x111318;
pub const BG_GLASS: u32 = 0x161921;
pub const BG_ELEVATED: u32 = 0x1D212C;
pub const BG_PILL: u32 = 0x242936;

pub const RULE: u32 = 0x1D2028;
pub const SPECULAR: u32 = 0xFFFFFF;

pub const INK_PRIMARY: u32 = 0xF2F1EE;
pub const INK_SECONDARY: u32 = 0x9B9DA6;
pub const INK_MUTED: u32 = 0x5D606B;

pub const JADE: u32 = 0x27C492;
pub const JADE_BRIGHT: u32 = 0x4BE3B2;
pub const JADE_DEEP: u32 = 0x105D46;

pub const AMBER: u32 = 0xE29635;
pub const AMBER_BRIGHT: u32 = 0xF5B962;
pub const AMBER_DEEP: u32 = 0x59360E;

pub const AZURE: u32 = 0x67B7FF;
pub const AZURE_BRIGHT: u32 = 0x9AD1FF;

pub const CORAL: u32 = 0xF26D7D;
