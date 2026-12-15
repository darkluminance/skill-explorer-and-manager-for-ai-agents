//! Starter GPUI theme tokens for Skill Explorer (Tactile Phosphor).
//! Pair `surface_rail_acrylic` with Windows 11 Acrylic/Mica backdrop on the root window.

use gpui::{Rgba, rgba, rgb};

#[derive(Debug, Clone, Copy)]
pub struct ThemeTokens {
    pub surface_rail_acrylic: Rgba,
    pub surface_canvas: Rgba,
    pub surface_card: Rgba,
    pub surface_elevated: Rgba,
    pub border_subtle: Rgba,
    pub border_strong: Rgba,
    pub text_primary: Rgba,
    pub text_muted: Rgba,
    pub accent_primary: Rgba,
    pub accent_shared: Rgba,
    pub accent_git: Rgba,
    pub status_warn: Rgba,
    pub status_danger: Rgba,
}

impl ThemeTokens {
    pub fn dark() -> Self {
        Self {
            surface_rail_acrylic: rgba(0x12151CB8),
            surface_canvas: rgb(0x0E1014),
            surface_card: rgb(0x151820),
            surface_elevated: rgb(0x1C202B),
            border_subtle: rgb(0x242936),
            border_strong: rgb(0x353C4F),
            text_primary: rgb(0xF1F5F9),
            text_muted: rgb(0x8B94A7),
            accent_primary: rgb(0x5E9EFF),
            accent_shared: rgb(0xA78BFA),
            accent_git: rgb(0x34D399),
            status_warn: rgb(0xF59E0B),
            status_danger: rgb(0xEF4444),
        }
    }

    pub fn light() -> Self {
        Self {
            surface_rail_acrylic: rgba(0xF1F5F9C7),
            surface_canvas: rgb(0xF8FAFC),
            surface_card: rgb(0xFFFFFF),
            surface_elevated: rgb(0xF1F5F9),
            border_subtle: rgb(0xE2E8F0),
            border_strong: rgb(0xCBD5E1),
            text_primary: rgb(0x0F172A),
            text_muted: rgb(0x475569),
            accent_primary: rgb(0x2563EB),
            accent_shared: rgb(0x7C3AED),
            accent_git: rgb(0x059669),
            status_warn: rgb(0xD97706),
            status_danger: rgb(0xDC2626),
        }
    }
}
