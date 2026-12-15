# 2. Screen Specifications & Responsive Annotations

## Screen 1: Inventory (Priority View)
- **Sidebar:** Translucent acrylic left rail (`220px` at 1440px, collapses to `56px` icon-only rail at 900px, toggleable via `Ctrl+B`). Shows **only agents with ≥1 discovered skill** (e.g., Claude Code 14, Codex 11, Cursor 7). Agents with 0 skills are omitted.
- **Search & Filters:** Global search (`Ctrl+K`) across skill names, paths, and `SKILL.md` contents. Filter pills for Scope (`All`, `User`, `Git Projects`) and physical drives (`C:`, `D:`, `E:`).
- **Live Scanning State:** Inline non-blocking banner directly above the table: `Scanning now · 1,428 folders scanned · Scanning D:\repos\ledger-core` with a `Stop scan` button. Folder count uses `tnum` monospace digits so the layout never shifts. Stopping a scan preserves partial results.
- **Name-Collision Grouping:** When a skill exists in multiple physical locations (e.g., `sql-migration-guard`), the independent Git copy nests directly beneath the shared user installation with an indented `↳ +1 independent copy` row.
- **900px Responsive Behavior:** Left rail collapses to 56px icons with count tooltips; Scope and Drive filters wrap cleanly into a compact toolbar; secondary path details stack under the skill name.

## Screen 2: Skill Details
- **Topology & Ownership Cards:** Side-by-side cards (stacked at 900px) make shared vs. independent installations obvious at a glance:
  - **Shared Installation (Purple accent):** `User-Managed · Junctions`, physical path `C:\Users\dev\.agents\skills\sql-migration-guard`, source `github.com/acme-dev/agent-skills @ v1.4.2`, and linked agent entries for both **Claude Code** (`C:\Users\dev\.claude\skills\sql-migration-guard`) and **Codex** (`C:\Users\dev\.codex\skills\sql-migration-guard`).
  - **Independent Copy (Emerald accent):** `Git-Managed`, project `ledger-core (main)`, physical path `D:\repos\ledger-core\.claude\skills\sql-migration-guard`, tracked in Git (clean), used by **Claude Code (Project)**.
- **SKILL.md Preview:** Syntax-formatted YAML frontmatter + Markdown body with a switcher (`Switch to Git Copy (D:\)`) and `Open Directory` action.

## Screen 3: Change Preview (Priority View)
- **Action Scope Cards:** Two side-by-side radio cards (stacked at 900px):
  - **Remove from this agent (Claude Code):** Blue selection border, `Low Impact · Reversible`. Explicitly states it removes only the junction link and that Codex continues working normally.
  - **Delete for all agents:** Red danger tint/border, `Destructive · Snapshot saved`. Explicitly lists all affected agents (Claude Code and Codex) and warns that the physical folder will be deleted.
- **Blocking Conditions:**
  - **Local Edits Detected (Amber banner):** Flags hash mismatch (`SKILL.md modified locally 14 mins ago`), blocks blind overwrite, and offers `Inspect Local Diff` or `Stash to Recovery & Update`.
  - **Unavailable Drive (Red banner):** Flags unreachable target (e.g., `E:\worktrees\ui-kit\...` offline) and offers `Retry Drive Check` or `Forget Stale Entry`.
- **Blast Radius & Diff:** Split pane (tabbed at 900px) showing `Affected Paths` (`UNLINK` vs. `UNCHANGED`) alongside a red/green `FILE DIFF: SKILL.md`.

## Screen 4: Recovery
- **Snapshot Timeline:** Lists past destructive/mutating actions stored in `%LOCALAPPDATA%\SkillExplorer\snapshots\` with storage usage (`14.2 MB`) and one-click `Restore` / `Restore Link`.
- **Restore Conflict State:** When a target path already has newer local edits (e.g., `rust-gpui-layout`), an inline amber `RESTORE CONFLICT` box compares the snapshot hash (`v2.0.0 · SHA 8f3a1c`) against the current file on disk (`Modified · SHA 9b2d4e`) and offers three safe resolutions: `Compare Diff`, `Restore as Side-by-Side Copy`, or `Overwrite Disk` (which saves a new snapshot first).
