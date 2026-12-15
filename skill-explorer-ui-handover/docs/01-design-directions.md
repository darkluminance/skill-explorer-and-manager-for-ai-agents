# 1. Design Directions & Visual Identity

## Direction A: Workbench Glass (Industrial Utility)
A high-density, CAD-inspired interface modeled after Windows 11 Mica Alt and modern Rust tooling. Uses crisp 1px structural hairlines, muted slate surfaces, and ultra-sharp geometric iconography. Zero decorative elements; relies purely on tabular alignment and muted semantic tints.
- **Strength:** Immediately feels like a native WinUI/GPUI system utility.
- **Weakness:** Can feel sterile and indistinguishable from a generic file manager or VS Code extension.

## Direction B: Tactile Phosphor (Acrylic + Pixel Craft) — SELECTED
A developer-first desktop identity that pairs **Windows 11 Acrylic/Mica translucent blur** on the left navigation rail with **crisp, integer-scaled 16×16 pixel-art glyphs** for agents, drives, and status badges. The main workspace uses a solid, high-contrast canvas (`#0E1014` in Dark Mode, `#F8FAFC` in Light Mode) so code diffs, file paths, and `SKILL.md` previews remain razor-sharp with zero background bleed.

### Why Tactile Phosphor Wins
1. **Clear spatial hierarchy:** Translucent acrylic on the left rail anchors the app to the Windows desktop and separates *navigation* from *decision-making* (solid canvas).
2. **Instant silhouette recognition:** 16×16 integer-scaled pixel sprites (nearest-neighbor filtering in GPUI) give each coding agent (Claude Code, Codex, Cursor) and physical storage state (shared junction, Git copy, offline drive) an unmistakable silhouette at a glance.
3. **Everyday developer ergonomics:** Tabular numerals (`tnum`) in `Cascadia Mono` prevent layout jitter during live folder scans, and native `Segoe UI Variable Text` keeps dense tables effortless to scan.

## Pixel-Art Sprite System (GPUI Crisp-Edge Rendering)
- **Grid:** `16×16` px native sprites (strictly `1x` or `2x` integer scaling; nearest-neighbor filtering).
- **Palette:** Limited 4-color per sprite so they read cleanly in both Dark and Light themes:
  - **Claude Code:** Warm amber terminal spark
  - **Codex:** Cyan bracketed chip
  - **Cursor:** Crisp white/blue pointer block
  - **Shared Junction:** Interlocking purple pixel chain
  - **Disconnected Drive:** Red pixel plug with slash
