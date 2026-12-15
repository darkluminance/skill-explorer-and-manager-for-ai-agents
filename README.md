# Skill Explorer

Skill Explorer is a native Windows desktop app for viewing and maintaining coding-agent skills. It uses Rust and GPUI.

## Run on Windows

Extract the Windows x64 release archive and open `skill-explorer.exe`. The app runs under your Windows account. Install Git for Windows and put `git.exe` on PATH to check for updates.

The inventory starts scanning your user skill folders and accessible Git working trees on local fixed and removable drives. **Scanning now** shows the folder count and current path. The sidebar shows agents with discovered skills. Search names, paths, and the contents of readable skill files. The sidebar theme control switches between System, Dark, and Light. Open **Scan issues** to see access and discovery errors.

Use Ctrl+K or Ctrl+F for search, F5 for a rescan, and Ctrl+B to collapse the sidebar. Use the arrow keys to select an installation and Enter to open it. Delete opens a removal preview. The preview requires separate confirmation.

## Manage an installation

| Action | What happens |
| --- | --- |
| **Skill details** | Shows the skill text, controller, recorded source, and agent entries. Switch between same-name physical copies. |
| **Preview update** | Verifies the recorded GitHub source, then shows file changes and affected entries. If local edits conflict with the update, inspect the diff and choose whether to save them to Recovery and update. |
| **Remove from agent** | Removes an independent link or private copy when the selected agent has no other known access to that installation. |
| **Delete for all** | Moves the selected physical installation and its independent links to recovery storage. Independent copies stay in place. |
| **Recovery** | Shows the snapshots and affected paths. When newer files conflict with a restore, compare changes, export a side-by-side copy outside the active skill paths, or approve an overwrite that saves a fresh snapshot. |

The inventory includes the destinations from Vercel skills CLI 1.11.0 and additional locations from individual agents. A match indicates a discovery rule or local record. Actual skill use can also depend on agent settings, availability, and precedence.

Project inventory requires a readable `SKILL.md` in a recognized installation location. Generic source folders and project command files stay out of the inventory. The app flags malformed headers and keeps those entries read-only.

This release can fetch updates for supported Vercel GitHub records with a verifiable baseline. Older user-wide records can use a matching Git tree in recent history or a matching installed-content hash. Skills from other installers and managed providers can appear in the inventory. Use their controller when the app cannot verify an update or an independent removal.

Select **Scan again** after you connect or disconnect a drive. The app retains previously scanned entries from unavailable drives and blocks changes that depend on those entries.

Keep recovery files until you finish testing a change. The app keeps the journal under `%LOCALAPPDATA%\Skill Explorer`. A change on another volume can also keep files in that volume's `.skill-explorer-recovery` directory. Connect the original drive before recovery.

## Build and verify

Use stable Rust with the Windows MSVC target, Visual Studio C++ Build Tools, and a Windows SDK with `fxc.exe`.

```powershell
cargo test --locked
cargo run --locked
./scripts/package.ps1
```

The tests create disposable files, Git repositories, and NTFS junctions. Run them from a normal Windows developer shell with Git on PATH.

For read-only inspection of selected directory trees, pass absolute folder paths to the executable. The user-wide locations still appear in this view.

```powershell
./target/debug/skill-explorer.exe D:\Projects
```

See [the product plan](docs/plan.md) and [the implementation review](tasks/todo.md) for scope and verification.
