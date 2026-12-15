# Product comparison

Review date: 14 December 2026

## Evidence and limits

This review compares published procedures and interface descriptions from the product teams.
It does not include tests of installed applications.
The links refer to live documents. Features can change.
An undocumented feature can exist.

## How the products work

| Product | Documented procedure | Design implication for this project |
| --- | --- | --- |
| [Skill Deck](https://github.com/Hccake/skill-deck#readme) | Select the global scope or a project. Filter by agent. Read, update, or remove skills. Skills without a source record stay visible. | Use this workflow as the minimum comparison. Keep a skill in the list if its source is unknown. |
| [Skills Manager](https://github.com/xingkongliang/skills-manager#readme) | Open one agent page or the combined view. Select an agent badge to add or remove a skill. Check Git sources for updates. Import local skills again to refresh them. | Show the difference between a link and a copy before the user selects an action. |
| [Skills Manager product tour](https://skillsmanager.freeourdays.com/) | Import skills to a central library. Connect each tool to the library. A change to a shared file applies to connected tools. | Test whether users prefer to inspect and maintain their current folders without an import step. |
| [Skills Desktop](https://github.com/laststance/skills-desktop#readme) | Inspect the shared skills folder. Check the link status for each agent. The display separates broken, missing, valid, and inaccessible links. | Show access errors separately. An access error gives no evidence that a skill is absent. |
| [Skillshare web dashboard](https://skillshare.runkids.cc/docs/reference/commands/ui/) | Preview changes for each target. Inspect a Git skill update by file. Review local changes before removal of a tracked repository. The dashboard can move the repository to the trash. | Compare the complete procedure. File comparisons and recovery are existing features in this market. |
| [Vercel Skills CLI](https://github.com/vercel-labs/skills#readme) | Check, update, or remove selected skills. Restore project installations from `skills-lock.json`. The lock can identify the Git commit and a content hash. | Test a project restore after each supported change. A stale record can cause a later restore to reverse the change. |

## Additional inspection

The [skills.sh directory](https://skills.sh/) has search, rankings, and audit links.
The [find-skills page](https://skills.sh/vercel-labs/skills/find-skills) shows the repository and installation command.
This is a useful source of package information. A matching title cannot prove where a local copy came from.

The [jiweiyeah Skills Manager](https://github.com/jiweiyeah/Skills-Manager#readme) documents a central library, link diagnostics and adoption with a dry run.
It also describes Windows junctions. Include junctions in the Windows tests.

I inspected Skill Deck at commit `72e9871467b37f59623d87edb200df3ee11ed2e4`.
Its [removal module](https://github.com/Hccake/skill-deck/blob/72e9871467b37f59623d87edb200df3ee11ed2e4/src-tauri/src/application/remove.rs) separates preview from execution.
It has a test for an invalid agent entry.
Its [update planner](https://github.com/Hccake/skill-deck/blob/72e9871467b37f59623d87edb200df3ee11ed2e4/src-tauri/src/application/update_planner.rs) checks links, junctions and copies.
One test requires selection of a private copy. A link follows the shared target.
These are source observations. I did not run the tests.

Two CLI reports suggest regression tests.
One user requested [protection for local edits](https://github.com/vercel-labs/skills/issues/455).
Another reported [a local source that did not refresh](https://github.com/vercel-labs/skills/issues/1440).
These reports do not establish defects in the current release.

## Proposed comparison test

Use disposable test folders. Keep the original installations unchanged.

1. Connect two test agents to one skill folder.
2. Add an independent copy with the same name to a project.
3. Change a file in the copy. Prepare an upstream update.
4. Ask the participant to identify the shared folder and the edited copy.
5. Ask the participant to predict which agents an update will affect.
6. Ask the participant to remove one link and restore it.
7. Compare the files, links, and installation records with the initial state.

Record incorrect predictions, unintended changes, recovery failures, and task time for each product.
Record an unsupported procedure separately from a failed procedure.
Use the same agent versions and paths for each test.

The proposed advantage is a single view that explains why each agent can find a skill.
That view also shows the effect of a change on existing folders before the user approves it.
Test this proposal before you claim an advantage.
