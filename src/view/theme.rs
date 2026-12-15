use std::cell::Cell;
use std::{io::Write, path::Path};

use gpui::{
    Bounds, Div, ParentElement, Rgba, Styled, WindowAppearance, canvas, div, fill, point, px, rgb,
    rgba, size,
};

pub(super) const CANVAS: u32 = 0x0e1014;
pub(super) const PANEL: u32 = 0x151820;
pub(super) const ACTIVE: u32 = 0x1c202b;
pub(super) const BORDER: u32 = 0x353c4f;
pub(super) const TEXT: u32 = 0xf1f5f9;
pub(super) const MUTED: u32 = 0x8b94a7;
pub(super) const ACCENT: u32 = 0x5e9eff;
pub(super) const WARNING: u32 = 0xf59e0b;
pub(super) const SHARED: u32 = 0xa78bfa;
pub(super) const GIT: u32 = 0x34d399;
pub(super) const DANGER: u32 = 0xef4444;
pub(super) const CYAN: u32 = 0x58cde2;
pub(super) const AMBER: u32 = 0xf7a45c;

thread_local! {
    static LIGHT: Cell<bool> = const { Cell::new(false) };
}

#[derive(Clone, Copy)]
pub(super) enum Appearance {
    System,
    Dark,
    Light,
}

impl Appearance {
    pub(super) fn load(store: &Path) -> Self {
        match std::fs::read_to_string(store.join("appearance")).as_deref() {
            Ok("dark") => Self::Dark,
            Ok("light") => Self::Light,
            _ => Self::System,
        }
    }

    pub(super) fn save(self, store: &Path) -> anyhow::Result<()> {
        std::fs::create_dir_all(store)?;
        let mut file = tempfile::NamedTempFile::new_in(store)?;
        file.write_all(match self {
            Self::System => b"system",
            Self::Dark => b"dark",
            Self::Light => b"light",
        })?;
        file.persist(store.join("appearance"))?;
        Ok(())
    }
    pub(super) fn cycle(self) -> Self {
        match self {
            Self::System => Self::Dark,
            Self::Dark => Self::Light,
            Self::Light => Self::System,
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::System => "System theme",
            Self::Dark => "Dark theme",
            Self::Light => "Light theme",
        }
    }

    pub(super) fn activate(self, appearance: WindowAppearance) {
        LIGHT.set(match self {
            Self::System => matches!(
                appearance,
                WindowAppearance::Light | WindowAppearance::VibrantLight
            ),
            Self::Dark => false,
            Self::Light => true,
        });
    }
}

pub(super) fn tone(color: u32) -> Rgba {
    rgb(if LIGHT.get() {
        match color {
            CANVAS => 0xf8fafc,
            PANEL => 0xffffff,
            ACTIVE => 0xf1f5f9,
            BORDER => 0xcbd5e1,
            TEXT => 0x0f172a,
            MUTED => 0x475569,
            ACCENT => 0x2563eb,
            SHARED => 0x7c3aed,
            GIT => 0x059669,
            WARNING => 0xd97706,
            DANGER => 0xdc2626,
            CYAN => 0x0e7490,
            AMBER => 0x994411,
            _ => color,
        }
    } else {
        color
    })
}

pub(super) fn rail_surface() -> Rgba {
    if LIGHT.get() {
        rgba(0xf1f5f9c7)
    } else {
        rgba(0x12151cb8)
    }
}

pub(super) fn diff_fill(color: u32) -> Rgba {
    match (color, LIGHT.get()) {
        (GIT, true) => rgba(0x10b98124),
        (GIT, false) => rgba(0x34d3991f),
        _ => rgba(0xef444424),
    }
}

pub(super) fn tinted(color: u32) -> Rgba {
    let mut color = tone(color);
    color.a = if LIGHT.get() { 0.08 } else { 0.16 };
    color
}

// Give agents without a custom sprite a stable, mirrored pixel avatar.
fn agent_sprite(name: &str) -> [u16; 16] {
    let bits = name.bytes().fold(0x811c9dc5u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x01000193)
    });
    let mut rows = [0; 16];
    for y in 0..7 {
        for x in 0..4 {
            if bits & (1 << (y * 4 + x)) != 0 {
                let pair = 0x6000u16 >> (2 * x);
                rows[1 + y * 2] |= pair | pair.reverse_bits();
            }
        }
        rows[2 + y * 2] = rows[1 + y * 2];
    }
    rows
}

fn sprite(kind: &str) -> [u16; 16] {
    match kind {
        "Skill" => [
            0, 0x0e70, 0x0810, 0x0810, 0x0910, 0x1108, 0x2104, 0x6206, 0x2204, 0x1208, 0x0410,
            0x0810, 0x0810, 0x0e70, 0, 0,
        ],
        "All agents" => [
            0, 0x03c0, 0x0240, 0x0240, 0x03c0, 0x0180, 0x1ff8, 0x1008, 0x1008, 0x7e7e, 0x4242,
            0x4242, 0x4242, 0x7e7e, 0, 0,
        ],
        "Settings" => [
            0, 0x03c0, 0x1248, 0x2c34, 0x4002, 0x2424, 0x1998, 0x518a, 0x518a, 0x1998, 0x2424,
            0x4002, 0x2c34, 0x1248, 0x03c0, 0,
        ],
        "Drive" => [
            0, 0, 0x0ff0, 0x0810, 0x1008, 0x1008, 0x2004, 0x2004, 0x7ffe, 0x4002, 0x4032, 0x4032,
            0x4002, 0x7ffe, 0, 0,
        ],
        "Claude Code" => [
            0, 0x7ffe, 0x4002, 0x4002, 0x4422, 0x4242, 0x4182, 0x4242, 0x4422, 0x4002, 0x41e2,
            0x4002, 0x4002, 0x7ffe, 0, 0,
        ],
        "Codex" => [
            0x0550, 0x0550, 0x1ffc, 0x1004, 0x5015, 0x5225, 0x5445, 0x5885, 0x5885, 0x5445, 0x5225,
            0x5015, 0x1004, 0x1ffc, 0x0550, 0x0550,
        ],
        "Cursor" => [
            0x6000, 0x7000, 0x7800, 0x7c00, 0x7e00, 0x7f00, 0x7f80, 0x7fe0, 0x7ff0, 0x7f00, 0x7780,
            0x6380, 0x01c0, 0x01c0, 0x0080, 0,
        ],
        "Recovery" => [
            0, 0x07e0, 0x1818, 0x2004, 0x4102, 0x4102, 0x4102, 0x41c2, 0x4022, 0x4022, 0x2004,
            0x1818, 0x07e0, 0, 0, 0,
        ],
        "Shared" => [
            0, 0, 0x0420, 0x0420, 0x0420, 0x0420, 0x7ffe, 0x0420, 0x0420, 0x7ffe, 0x0420, 0x0420,
            0x0420, 0x0420, 0, 0,
        ],
        "Git" => [
            0, 0x0e70, 0x0a50, 0x0e70, 0x0420, 0x0440, 0x0480, 0x0500, 0x0600, 0x0400, 0x0400,
            0x0400, 0x0e00, 0x0a00, 0x0e00, 0,
        ],
        "Offline" => [
            0, 0x6000, 0x3018, 0x1838, 0x0c70, 0x0660, 0x0340, 0x0380, 0x07c0, 0x0ce0, 0x1870,
            0x0038, 0x001c, 0x000e, 0, 0,
        ],
        "Lock" => [
            0, 0x07e0, 0x0810, 0x1008, 0x1008, 0x1008, 0x3ffc, 0x2004, 0x20c4, 0x20c4, 0x2004,
            0x2004, 0x3ffc, 0, 0, 0,
        ],
        "Status" => [
            0, 0, 0x07e0, 0x0ff0, 0x1ff8, 0x1ff8, 0x1ff8, 0x1ff8, 0x1ff8, 0x1ff8, 0x0ff0, 0x07e0,
            0, 0, 0, 0,
        ],
        "Search" => [
            0, 0x1f00, 0x2080, 0x4040, 0x4040, 0x4040, 0x4040, 0x2080, 0x1f00, 0x0300, 0x0180,
            0x00c0, 0x0060, 0x0030, 0, 0,
        ],
        _ => agent_sprite(kind),
    }
}

pub(super) fn glyph(kind: &str, color: u32) -> Div {
    let rows = sprite(kind);
    let ink = tone(color);
    div().size(px(16.0)).flex_shrink_0().child(
        canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                for (y, row) in rows.into_iter().enumerate() {
                    for x in 0..16 {
                        if row & (0x8000 >> x) != 0 {
                            let origin = bounds.origin + point(px(x as f32), px(y as f32));
                            window.paint_quad(fill(Bounds::new(origin, size(px(1.), px(1.))), ink));
                        }
                    }
                }
            },
        )
        .size_full(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_rail_icons_are_distinct() {
        let mut seen = std::collections::BTreeSet::new();
        for label in ["Skill", "All agents", "Recovery", "Settings"]
            .into_iter()
            .chain(
                include_str!("../agent_paths.tsv")
                    .lines()
                    .map(|line| line.split_once('\t').unwrap().0),
            )
        {
            assert!(seen.insert(sprite(label)), "Duplicate icon for {label}");
        }
    }
}
