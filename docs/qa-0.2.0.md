# Skill Explorer 0.2.0 | Windows x64 QA

**Hold release.** The inventory includes ordinary files. Recovery can report success when a skill is still unavailable.

## Skill detection and maintenance

| ID | Test | Result | Expected |
|---|---|---|---|
| High 01 | With Codex and OpenCode present, put only `docs` in `~/.agents/skills/README.md`. Press F5. | Both agents gain an available skill. Details labels the README as `SKILL.md`. | Exclude the README. |
| High 02 | Remove the Roo Code link. Delete the shared installation. Restore the link first. | Recovery reports success. The link points to a missing folder. | Require restoration of the target first. |
| High 03 | Edit only the installed `SKILL.md`. Keep Git at the installed revision. Preview the update. | “Stash and update” proposes to undo the edit. No upstream change exists. | Report that the source is current. Keep local edits. |
| Medium 04 | Create a directory named `~/.agents/skills/fake/SKILL.md`. Rescan. | Scan issues reports an error. Inventory still counts a managed skill. | Show only the error. |
| Medium 05 | At 900 px, preview an update with local edits. Select File diff, then Show all changes. | The first view shows local edits. The second shows paths. | Show the upstream changes too. |
| Low 06 | Put an indented `---` inside a multiline YAML description. | The description stops at that line. | Show the full description. |

## Black-box checks

| ID | Test | Result | Expected |
|---|---|---|---|
| Medium 07 | Click a row. Press Enter, then Esc or Alt+Left. | Details stays open in both themes. The Inventory button works. | Return to Inventory. |
| Medium 08 | Type `bet` in Search. Press Ctrl+A. | The query disappears. All rows return. | Select the text. Keep the filter until the text changes. |
| Low 09 | Filter six installations to one Codex result. | The footer reads “1 installations across 2 agents”. | Show “1 installation across 1 agent” or label the total separately. |

## Design comparison

The layout, 220/56 px rail, Segoe UI Variable Text and Cascadia Mono match the handover. The visual match is partial.

| Item | App | Handover |
|---|---|---|
| Rail opacity, dark / light | 85% / 90% | 72% / 78% |
| Light Git / warning / danger | `#047857` / `#9A5100` / `#B91C1C` | `#059669` / `#D97706` / `#DC2626` |
| Diff fill | 11% | 12% for dark additions, 14% elsewhere |
| App title | 17 px | 18 px |
| Search and filter focus | 1 px border | 2 px ring |
| Compact rail | All agents and OpenCode use the same icon | Distinct controls |
| Inventory | Generic app mark, text-only drive filters | Branded mark, drive icons, version, indexed-drive count and settings control |
| Delete scope | Generic warning | Names of all affected agents on the card |

Windows Mica Alt is enabled. The rail looked nearly solid. The test did not isolate the Windows blur effect.

## Evidence and limits

- The packaged app ran with a disposable profile in read-only mode. F5, search filtering, Enter, skill text, theme switching and Ctrl+B worked. Tests 01, 04 and 07–09 used this build.
- All 27 existing Rust tests passed. Local Git preview, file replacement, removal, shared deletion and normal restore passed in fixtures. Tests 02, 03 and 06 used additional fixtures. Test 03 required confirmation. No automatic overwrite occurred.
- Test 05 follows the branches in [decision_design.rs](../src/view/decision_design.rs#L145). The comparison used all eight mockups, the design tokens and the UI code. Only Inventory and Details received live visual checks.
- Live GitHub updates, agent execution, Open Directory and final UI confirmation of changes remain unverified. No installed skills changed.
