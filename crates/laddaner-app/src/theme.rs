use gpui::{Rgba, rgba};

pub fn hex(v: u32) -> Rgba {
    rgba((v << 8) | 0xFF)
}

pub fn hex_alpha(v: u32, alpha: u8) -> Rgba {
    rgba((v << 8) | u32::from(alpha))
}

pub const BG_CANVAS: u32 = 0x0A0D12;
pub const BG_SURFACE: u32 = 0x11161F;
pub const BG_ELEVATED: u32 = 0x171D28;
pub const BG_HOVER: u32 = 0x1E2634;
pub const BG_INPUT: u32 = 0x0D1118;

pub const BORDER_SUBTLE: u32 = 0x1E2634;
pub const BORDER_DEFAULT: u32 = 0x283244;
pub const BORDER_STRONG: u32 = 0x38465E;

pub const TEXT_PRIMARY: u32 = 0xF1F5F9;
pub const TEXT_SECONDARY: u32 = 0x94A3B8;
pub const TEXT_MUTED: u32 = 0x64748B;

pub const EMERALD: u32 = 0x10B981;
pub const EMERALD_BRIGHT: u32 = 0x34D399;

pub const AMBER: u32 = 0xF59E0B;
pub const AMBER_BRIGHT: u32 = 0xFBBF24;

pub const CYAN: u32 = 0x38BDF8;

pub const ROSE: u32 = 0xF43F5E;
pub const ROSE_BRIGHT: u32 = 0xFB7185;
