# Skill Explorer planning

- [x] Check the repository and prior lessons. The folder was empty.
- [x] Record user decisions and open questions. Separate requirements from proposals.
- [x] Inspect competing tools and compare documented workflows.
- [x] Check agent discovery, update sources, shared files and GPUI constraints.
- [x] Draft the plan in controlled English with design, stages and acceptance tests.
- [x] Review sources, links, language and coverage. Record results here.

The user approved full implementation after this review.

## Review

- The user confirmed Windows, the full CLI list, user locations, and Git projects on fixed and removable drives.
- The plan includes other local providers, verified update previews, separate removal and recoverable deletion.
- The npm 1.11.0 revision matched the source. The table check found 79 unique IDs and no path discrepancies.
- All five relative document links resolved. Seven requirements have seven acceptance tests.
- The sentence length screen found no sentence above 20 words. Full STE vocabulary conformity remains unverified.
- This review covered public material and source code. No desktop trials, build, or changes to skills took place.

## Implementation

- [x] Build a Windows x64 GPUI application and verify startup.
- [x] Scan user locations and Git projects. Verify the pinned Vercel rules and local Windows volume discovery code.
- [x] Present agent, project, controller, and physical-copy evidence.
- [x] Stage verified updates with file differences. Connect scoped removal and recoverable deletion.
- [x] Test conflict detection, interrupted operations, and recovery.
- [x] Verify the final release archive and run its executable.

### Implementation review

- The native window showed fixture installations from a user folder and a Git working tree. Agent filtering, document preview, `Escape`, and keyboard search worked through the normal interface.
- The Windows accessibility tree exposed the agent controls, inventory options, and focused search control. A spoken screen-reader session was outside this test.
- All 17 Windows tests passed. They exercise installer record matching, file identity, managed locations, Git worktrees, safe update staging, local conflicts, shared deletion and recovery, and NTFS junctions.
- The Windows x64 archive checksum matched. The extracted release opened the fixture inventory with zero scan issues and opened the recovery page.
- The production Git fetch flags fetched the exact pinned revision from the public Vercel repository. The update and restore test used a disposable Git repository.
- Coverage used pinned CLI paths and selected agent-specific evidence. Agent runtime tests, private or undocumented provider catalogs, and competitor usability trials remain outside the verification performed.
- The Windows target is x64. The package is portable and unsigned. Other Windows versions, ARM64, actual loss of power, and physical removable-drive disconnection remain untested.
- Recovery records stay on disk until the user removes them. Candidate updates use supported Vercel GitHub lock records and require a provable baseline. The app does not take the Vercel CLI's own lock. It detects changed files and records before writing, and preserves an interrupted operation in the journal when recovery cannot proceed.

## Release follow-up

- [x] Scan the actual profile and compare the Codex runtime inventory and known local agent paths.
- [x] Keep only agents with discovered skills in the sidebar. Put live scan status in the header.
- [x] Verify scanning a skill on an attached USB drive. Simulate disconnect, replacement, and reassignment.
- [x] Repeat update, deletion, and recovery tests with disposable copies.
- [x] Package and smoke-test the revised release. Record remaining constraints.
- [ ] Verify an actual physical eject and reconnect. This requires a user-operated disconnect.
- [ ] Compare the runtime inventory of each remaining supported agent. Most runtimes were unavailable on this PC.

### Release 0.1.1 review

- The read-only profile scan found 109 physical installations and five Git projects after excluding disposable fixtures. Codex CLI and the app independently found the same 22 shared user skill documents.
- The Claude Code executable and OpenCode Desktop were present. All 25 Claude Code rows and 73 OpenCode rows pointed to existing skill documents. This checks local discovery evidence. It does not prove runtime activation for those agents.
- A fixture exercises the project discovery path for each of the 78 agent identifiers. The compatibility table still includes the Universal target.
- The baseline release displayed 36 zero-count agent rows. The revised release showed zero. Keyboard and accessibility inspection found the new scan indicator and the Stop scan action. The live folder count increased during discovery.
- The physical WD USB disk was mounted as `G:` and Windows classified it as fixed. A disposable Git folder on that disk added exactly one detected installation. The test removed the fixture afterward.
- The test suite simulates loss of an entry volume, loss of a linked target, reuse of a drive letter, and rediscovery under a different letter. All 23 Windows tests passed.
- A copied installation from the actual profile updated from a public source, and restore recovered its original files and record. A separate copied installation passed shared deletion and recovery, including its junction and the byte-identical lock. All 84 sampled original files retained their hashes.
- Older Vercel GitHub records can now use a verified upstream tree or matching installed-content hash. Two records in the actual profile lack the path or hash needed to verify a baseline.
- The portable x64 archive checksum matched. The extracted release completed the scan on the actual profile with disposable app data. It listed 26 agents with results, no empty agent rows, and 827 scan issues. The live indicator cleared after completion.

## Project skill classification

- [x] Compare the project inventory with the Agent Skills format.
- [x] Require a readable project skill entrypoint in a recognized installation location.
- [x] Add regression tests, package the correction, and prepare the designer brief.

Release 0.1.2 passed all 24 Windows tests. A read-only scan of the same five project roots produced 26 entries with readable `SKILL.md` files across four projects. The earlier scan counted 38 entries, including one flat Markdown file and 11 entries in generic publication locations.

## Native UI handover

- [x] Review the handover assets and compare the four workflows with the app.
- [x] Implement the token palette, compact navigation, and desktop keyboard shortcuts.
- [x] Build the inventory, details, change preview, and recovery views.
- [x] Connect explicit update stash and recovery conflict resolution to the operation journal.
- [x] Run Windows fixtures, inspect the native layouts, and package the release.

### Release 0.2.0 review

- The native inventory and details rendered at 1440px. The 900px inventory used the compact rail and stacked paths in dark and light mode. The configured palette follows the handover and uses the native Mica Alt backdrop.
- The Recovery fixture exposed a duplicate GPUI hover assertion. The shared button now applies those styles once. The corrected layout exposed the three restore-conflict controls to Windows accessibility.
- The 27 Windows tests cover Git index evidence, update stash, restore comparison and overwrite, junction recovery, and stale preview rejection. Writes took place in disposable fixtures.
- The portable archive checksum matched. The extracted release completed a scoped scan of the three fixture installations.
- Shared deletion remains recoverable. The app uses verified data for Git and update labels. It keeps the existing recovery journal location and exports side-by-side copies outside agent search paths.

## Windows 0.2.0 QA
- [x] Compare native screens with both themes, tokens, and keyboard requirements.
- [x] Check discovery, updates, removal, and recovery with disposable data.
- [x] Exercise release navigation, search, and previews. Record reproducible failures and coverage limits.

### QA review

All 27 existing tests passed outside the sandbox. Additional tests found false skill entries, an unnecessary update, and a broken restore. See [the report](../docs/qa-0.2.0.md) for methods and limits.

## 0.2.0 QA remediation plan

**Approved.** Use [the QA report](../docs/qa-0.2.0.md) for reproduction steps and [the handover](../skill-explorer-ui-handover/README.md) for visual acceptance.

### 1. Protect installed files and recovery

- [ ] Reproduce each defect before changing its code. Add a failing regression test where feasible. Use disposable profiles, Git repositories, junctions and recovery stores for all writes.
- [x] BUG-02 · Check the link target during restore preview and again at execution. If missing, explain which installation to restore first. Keep the snapshot usable. Test both restore orders and verify the restored link opens the expected file.
- [x] BUG-03 · Compare upstream skill content with the verified baseline separately from local edits. With no upstream change, show current status and preserve local files and lock records. Test local-only, upstream-only, combined and unrelated repository changes.

### 2. Correct inventory and metadata

- [x] BUG-01 and BUG-04 · In inventory.rs, keep flat Markdown support specific to agents that accept it. Exclude ordinary README files and directories named SKILL.md. Report invalid paths in Scan issues. Verify valid shared skills, links and malformed read-only entries.
- [x] BUG-06 · End YAML front matter only at a valid delimiter. Test indented separators in literal and folded descriptions with Windows and Unix line endings.

### 3. Repair interaction and feedback

- [x] BUG-05 · Separate the selected preview tab from the local or full diff selection. At 900 and 1440 px, verify affected paths, local edits and upstream changes remain reachable before confirmation.
- [x] BUG-07 · Restore keyboard focus on page changes. Check Enter, Esc and Alt+Left after mouse and keyboard selection. Preserve the selected row and filter. Verify Esc still cancels previews.
- [x] BUG-08 · Implement search selection. Ctrl+A must leave the query and results intact until typing, paste or deletion replaces the selection.
- [x] BUG-09 · Count visible installations and distinct matching agents. Check zero, singular, plural and shared results with search and filters combined.

### 4. Match the Windows handover

- [x] Set dark and light rail opacity to 72% and 78%. Verify the backdrop on Windows with transparency enabled and check the opaque fallback. Assess blur separately from opacity.
- [x] Match light status colors and diff fills to the tokens. Set the title to 18 px and keyboard focus rings to 2 px. Retain the matching fonts. Check contrast and legibility.
- [x] Distinguish compact agent icons. Restore the app mark, drive icons, version and indexed-drive count. Connect the settings control to existing preferences.
- [x] List affected agents directly on the delete card. Check long names, shared links and independent copies.

### 5. Verify the candidate

- [x] Run cargo test --locked. Require all 27 baseline tests and new regression tests to pass. Recheck stale previews, conflicts and rollback.
- [ ] Compare Inventory, Details, Change Preview and Recovery with all eight mockups at both widths in both themes. Record screenshots and remaining differences.
- [ ] Test the packaged app with disposable data. Check scan, search, open directory, update, cancel, remove, delete and restore. Verify files, links and records on disk. Check a supported GitHub source and agent discovery where available. Record unverified cases separately.
- [x] Add review results here. Record pass, fail or blocked for each finding. Keep release on hold for unresolved high-severity defects.

### Candidate review

- Fixed BUG-01 through BUG-09 and applied the handover changes. The typography keeps Segoe UI Variable Text and Cascadia Mono. The sidebar uses Windows Mica Alt with the specified rail opacity.
- All 32 tests passed on Windows, including all 27 baseline tests. The update and restore regressions extend existing local Git and junction tests. Formatting passed.
- The extracted release candidate completed a scoped scan. The cache lists the four expected fixtures and excludes the plain README and the directory named SKILL.md.
- BUG-01 and BUG-04 passed scanner regressions and the packaged scan. BUG-02, BUG-03 and BUG-06 passed regression checks. BUG-05, BUG-07 and BUG-08 built successfully and await live repro checks. BUG-09 passed the footer grammar test and awaits a live filter check.
- Live keyboard and four-screen visual acceptance are pending. Windows Computer Use returned “foreground window did not report a process id” on retry. Blur, Open Directory, live GitHub and agent execution, and end-to-end UI confirmation remain unverified. Maintenance writes were exercised in disposable fixtures.
- Candidate archive SHA-256 is `BD7C7BA242E15CC2866CD634B503CEE1748A4F7E323FD8993761ACB8910C3817`.

## Initial public push

- [x] Confirm the public repository name and review the project files.
- [x] Keep build outputs and local fixtures ignored. Track the docs needed by tests.
- [x] Commit on main, create the empty GitHub repository and push.
- [x] Verify the remote branch and public visibility.


GitHub confirmed public visibility and main as the default branch. The remote matched initial commit 8236810.
