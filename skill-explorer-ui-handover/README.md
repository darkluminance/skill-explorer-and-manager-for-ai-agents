# Skill Explorer — UI Design Handover Package

**Target Platform:** Native Windows 11 Desktop (Rust + GPUI)\
**Selected Direction:** Tactile Phosphor (Acrylic Translucent Rail + 16×16 Pixel Craft)\
**Breakpoints:** 1440px (Full 3-Zone) & 900px (Compact Rail + Stacked/Tabbed)\
**Themes:** Dark Mode (Primary) & Light Mode (Native Windows 11)

## Package Contents

```text
skill-explorer-ui-handover/
├── README.md
├── docs/
│   ├── 01-design-directions.md          # Direction A vs. B rationale & visual identity
│   ├── 02-screens-and-annotations.md    # Annotated specs for all 4 screens (1440px & 900px)
│   └── 03-component-states-and-keyboard.md # Interactive states & Windows keyboard shortcuts
├── tokens/
│   ├── design-tokens.json               # Machine-readable Dark & Light tokens
│   └── gpui_theme.rs                    # Starter Rust/GPUI ThemeTokens struct
└── mockups/
    ├── dark/
    │   ├── 01-inventory-dark.png
    │   ├── 02-skill-details-dark.png
    │   ├── 03-change-preview-dark.png
    │   └── 04-recovery-dark.png
    └── light/
        ├── 01-inventory-light.png
        ├── 02-skill-details-light.png
        ├── 03-change-preview-light.png
        └── 04-recovery-light.png
```

## Priority Decision Screens
1. **Inventory (`01-inventory-*.png`)**: Zero-noise agent sidebar (only discovered agents), live non-blocking scan banner with updating folder count and `Stop scan`, scope/drive filters, and nested name-collision rows.
2. **Change Preview (`03-change-preview-*.png`)**: Unmistakable separation between *Remove from this agent* (low-impact unlink) and *Delete for all agents* (destructive physical deletion), inline local-edit / offline-drive blockers, affected paths list, and syntax-highlighted `SKILL.md` diff.
