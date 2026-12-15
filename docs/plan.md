# Skill Explorer | Windows desktop application

14 December 2026 · Requirements and proposed design · Draft for review

Skill Explorer is a working name.
This document uses [ASD-STE100 Issue 9](https://www.asd-ste100.org/assets/files/ASD-STE100_ISSUE9.pdf) as its writing standard.
The technical names below apply to this document.

| Term | Meaning |
| --- | --- |
| Agent | A coding application or service that can use a skill. |
| Skill | Instructions and associated files that an agent can use. |
| Installation | One physical copy of a skill. |
| Entry | A path or a rule that gives an agent access to an installation. |
| Controller | The user, administrator, plugin, package, or service that manages the installation. |
| Source | The location from which the installer obtained the files. |
| Baseline | The files that the installer supplied before local changes. |
| Lock file | A file in which an installer records information about installations. |

## 1. Confirmed requirements

| ID | Requirement | Acceptance test |
| --- | --- | --- |
| R1 | Build a Windows desktop application with Rust and GPUI. | T1 |
| R2 | Show skills by agent. Include all agents that the Vercel skills CLI supports. | T2 |
| R3 | Include user folders and all Git projects on local fixed and removable drives. | T3 |
| R4 | Include all locally discoverable skills. Show the controller, including plugins and built-in providers. | T4 |
| R5 | Get updates from a verified installation source. Show the changes before you apply them. | T5 |
| R6 | Let the user remove access for one agent when possible. | T6 |
| R7 | Provide a separate action to delete a shared installation for all agents. Permit recovery. | T7 |

The user requested research and a plan for this phase. The sections that follow contain findings and proposals.
They do not authorize implementation or changes to installed skills.

## 2. Product review

[Product comparison and sources](research/products.md) gives the evidence and a comparison procedure.
The review included published workflows, a public catalog, and source code. It did not include desktop trials.

| Product | Existing function | Design response |
| --- | --- | --- |
| Skill Deck | Agent filters, project selection, removal previews, and separate treatment of copies and links | Compare the effects across projects and drives in one view. |
| Skills Manager by xingkongliang | Agent pages, shared library, and Git updates | Show existing installations before any import. |
| Skills Manager by jiweiyeah | Link checks and a preview before transfer to a library | Give the reason for each agent match. |
| Skills Desktop | Separate states for missing and inaccessible links | Keep access errors visible in the inventory. |
| Skillshare | File comparison, target previews, and trash | Verify recovery of links and installer records as well as files. |
| Vercel skills CLI and skills.sh | Installation records, maintenance commands, and a public catalog | Connect local evidence to the exact source. Never select a source by title. |

### Proposed advantage

Help the user answer three questions from one screen.

1. Which copy can this agent use in this project?
2. Which other agents and projects will this change affect?
3. Which files and records can I restore?

Test the proposal against Skill Deck and Skillshare first. They already cover much of the requested workflow.
Use the same test data in each product. Include a disconnected drive and a local script change.
Record prediction errors, time to identify the correct copy, and differences after recovery.
Report unsupported tasks separately. Claim an advantage only if the comparison shows one.

## 3. Proposed interface

Use one window. Keep the current project and agent visible during each action.

| Area | Contents | User action |
| --- | --- | --- |
| Left pane | All installations, agents, and counts | Select an agent or all agents. |
| Top bar | Search, user or project scope, drive, and scan status | Filter the list or stop the scan. |
| Center pane | Skill, project, controller, source status, and local changes | Select one installation. Expand its entries. |
| Right pane | Full paths, matching rules, links, source revision, and affected agents | Inspect the evidence. Select an available action. |
| Change preview | File differences, affected entries, installer records, and recovery location | Confirm the exact action or cancel it. |
| History | Completed, interrupted, and recoverable operations | Inspect a result or preview a restore. |

Count each installation once in the combined view. Count it once per applicable agent in the agent views.
Keep uncertain matches in a separate group. Show the reason for each unavailable action.
Distinguish an empty result from a scan in progress, a failed scan, and an offline drive.
Provide keyboard access, visible focus, and text labels for status indicators.

### Example with test data

Two agent links point to one user installation of `review`. A Git project contains an independent copy with a local edit.
The combined view shows two installations. The user selects the first installation.

| Action | Expected preview |
| --- | --- |
| Update | Both links will use the new files. The project copy will keep its local edit. |
| Remove from agent A | The application will remove only the link for A. Agent B will keep its link. |
| Delete for all | The application will move the shared files and both links to recovery storage. The project copy will stay in place. |

If both agents read one directory directly, there is no separate link to remove.
Disable removal for one agent unless its controller provides a verified independent control.

## 4. Proposed discovery design

The [coverage table](research/coverage.md) lists every destination in Vercel skills 1.11.0.
The published package and the source revision agree. There are 78 agent entries and one Universal target.
Of these 79 entries, 26 use the same project path.
A path match alone cannot prove agent use.

The [agent research](research/discovery.md) identifies additional locations, precedence rules, and controller restrictions.
Use a versioned set of rules for each agent. Record the source and test result for each rule.
Include older paths, plugin manifests, package records, settings, and local lists of built-in skills.
Show a built-in skill without a separate file if a reliable local record identifies it.
Report missing evidence. Do not present an incomplete inventory as complete.

### Scan procedure

1. Read the current user settings and installation records.
2. Enumerate local [fixed and removable drives](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getdrivetypew).
3. Search accessible directories in the background. Include hidden directories.
4. Check both forms of the [Git marker](https://git-scm.com/docs/gitrepository-layout). It can be a file or a directory.
5. Validate each working tree. Include nested repositories, linked worktrees, and submodules.
6. Check applicable skill paths inside each working tree. Include nested paths where the agent permits them.
7. Record bare repositories separately. They have no working tree to inspect.
8. Check user locations independently of repository discovery.
9. Inspect links and junctions without unrestricted traversal. Report cycles, inaccessible paths, and missing targets.
10. Compare the [volume serial number and file identifier](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_id_info) where available. Keep each entry path.
11. Keep independent copies separate even when their contents match.
12. Report skipped locations and scan errors. Mark disconnected results as offline.

Never execute a skill, project script, or Git hook during discovery.
Do not fetch a remote file during a local scan.
Use a full scan to check the results of faster repeat scans.
Verify the volume again after reconnection. A drive letter alone is insufficient.

## 5. Proposed change procedures

### 5.1 Update

1. Identify the controller and the exact installation record.
2. Verify the source location, skill path, and installed revision or content hash against independent local evidence.
3. If the evidence conflicts, stop the update. Show the conflict.
4. Resolve the requested update to a fixed revision. Get the files in a separate directory.
5. Check the package identity and contents. Reject files that can escape the staging directory.
6. Compare the baseline, installed files, and proposed files. Include scripts, assets, and deleted files.
7. If the baseline is unknown, stop automatic replacement. Show the missing evidence.
8. If local files have changed, show the differences. Keep the files until the user resolves the conflict.
9. Show the revision, affected entries, and changes to installation records.
10. Get confirmation. Apply the common procedure in section 5.3.

A source match does not establish that new code is safe.
Do not execute downloaded code during preview.
For managed skills, use only a controller operation that respects the preview and recovery requirements.
Otherwise, show the controller and the reason for the restriction.

### 5.2 Remove or delete

**CAUTION**\
A shared installation can supply several agents. Check the affected entries before deletion.

1. Review all known entries for the selected installation.
2. For one agent, remove only its independent entry or use its supported control.
3. If another rule still gives access, show that rule before confirmation.
4. For all agents, list the shared target, dependent entries, and applicable installer records.
5. Exclude independent copies. If an unresolved entry can change the result, block the operation.
6. Get separate confirmation for deletion. Apply the common procedure in section 5.3.

### 5.3 Apply and recover

1. Lock the affected installation against other changes by the application.
2. Check paths, file identities, permissions, free space, and content again.
3. If the preview is stale, stop. Request a new preview.
4. Save the original files, link types, link targets, and affected record values outside agent search paths.
5. Verify the recovery copy before the first change.
6. Record each step in a persistent operation log. Use same-volume replacement where possible.
7. Apply only the approved changes. Preserve unrelated lock entries.
8. Scan the affected locations again. Compare the result with the preview.
9. If verification fails, restore the original state when safe. Report any remaining difference.
10. After an interruption, check the log before further changes. Wait for missing drives.
11. For a later restore, preview conflicts first. Never overwrite a newer file without resolution.
12. Verify restored content, links, and installer records. Keep unresolved operations visible.

## 6. Proposed Rust design

Start with one Rust application. Separate the following modules so that tests can run without a window.

| Module | Responsibility |
| --- | --- |
| GPUI interface | Display visible rows. Handle selection, keyboard input, preview, and confirmation. |
| Discovery | Enumerate volumes and repositories. Send results in batches. Ignore results from obsolete scans. |
| Agent rules | Resolve paths, controller evidence, scope, and agent precedence. |
| Inventory | Relate installations to entries, sources, and projects. Keep the scan time and evidence. |
| Change planner | Produce an immutable preview from the inventory and staged files. Make no installation changes. |
| File operations | Recheck the preview. Apply changes and manage recovery. |
| Local storage | Separate the replaceable scan index from the persistent operation log and recovery files. |

Keep file access and network work outside the GPUI render function.
Do not store credentials in the index or log.
Use the [GPUI feasibility notes](research/gpui.md) for the Windows build checks.

## 7. Implementation sequence and release tests

Each stage requires evidence before the next stage starts. Use disposable test data.

| Stage | Work | Required result |
| --- | --- | --- |
| 0 | Confirm open decisions. Run the product comparison. Record the CLI revision and test environment. | The scope and comparison results have a review record. |
| 1 | Build a GPUI window and a list in debug and release modes. | T1 passes. Record Rust, GPUI, SDK, and driver versions. |
| 2 | Implement the agent rules and a read-only scanner. | T2, T3, and T4 pass. Record coverage gaps by agent. |
| 3 | Connect the inventory to the panes and preview. | Users can predict the example outcomes without changing files. |
| 4 | Implement the operation log and recovery before live changes. | T7 passes with simulated file operations and interrupted writes. |
| 5 | Connect verified update sources and removal controls. | T5, T6, and T7 pass with real temporary files. |
| 6 | Test the packaged application on clean Windows systems. | Repeat T1 to T7. Resolve gaps before a claim of full support. |

### Acceptance tests

- **T1.** Open the release build as a standard user. Navigate by keyboard during a scan. Cancel the scan. Check focus and screen reader output.
- **T2.** Compare all CLI identifiers and paths with the selected release. Test each rule with sample data. Record actual agent checks separately.
- **T3.** Compare a known set of repositories on fixed and removable drives with the scan. Include a non-Git control. Disconnect and reconnect a drive.
- **T4.** Include legacy, plugin, built-in, managed, malformed, and inaccessible cases. Check the controller or the reason for uncertainty. Verify zero writes to scanned folders.
- **T5.** Test a verified update, a changed script, a missing baseline, a false source, and cancellation. Only the approved update can change installed files.
- **T6.** Remove one link. Verify the other link, target, and independent copy. Repeat with a junction and a directory without separate controls.
- **T7.** Delete and restore a shared installation. Interrupt each write step. Compare file hashes, link targets, and records. Test a restore conflict and a full drive.

Record scan duration, peak memory, input delay, and time to the first result on a documented test set.
Agree on limits after measurement. Do not claim a speed advantage from the choice of GPUI.

## 8. Decisions before implementation

| Decision | Evidence or approval required |
| --- | --- |
| Windows versions and processor types | Select the test systems and verify graphics support. |
| Agent coverage | Check the published CLI again. Agree on evidence for agents without a local Windows runtime. |
| Discovery boundary | Confirm treatment of other user profiles, cloud placeholders, and repositories with external Git metadata. |
| Source policy | Approve source types, authentication, revision selection, and proof for installations without a lock file. |
| Recovery policy | Select storage locations, access controls, retention time, and the limit for disk use. |
| Distribution | Select an installer format and a signing method after the Windows build test. |

The first review must resolve these decisions or record which work each decision blocks.
No release date or performance target has approval.
