# Skill locations and control of changes

Review date: 14 December 2026. This review covers documents and source code. It does not certify an installed version.

## File format

The [Agent Skills specification](https://agentskills.io/specification) requires a directory with a `SKILL.md` file.
The YAML header must contain a name and a description.
The directory can also contain scripts, references, and assets.
The specification does not require a source URL or a version.
Thus, the name alone cannot identify an update source.
An agent can accept other formats.
For example, [Claude Code](https://code.claude.com/docs/en/skills) also accepts older command files.

## Locations to test

In this table, `~` is the user home directory.
Project paths are relative to the applicable project directory.
These examples supplement the [complete CLI table](coverage.md).

| Agent and evidence | User location | Project location | Important condition |
| --- | --- | --- | --- |
| [Codex source](https://github.com/openai/codex/blob/main/codex-rs/ext/skills/src/host_roots.rs) and [OpenAI installation guide](https://developers.openai.com/api/reference/cli) | `~/.agents/skills` and the older `$CODEX_HOME/skills` | `.agents/skills` | The project search includes parent directories up to the project root. Test a custom Codex home separately. |
| [Claude Code](https://code.claude.com/docs/en/skills#where-skills-live) | `~/.claude/skills` | `.claude/skills` | Nested skills can load after access to a file. Several links to one directory can give one skill. Also check managed locations, plugins, additional directories, and account settings. |
| [Gemini CLI](https://geminicli.com/docs/cli/skills/) | `~/.gemini/skills` or `~/.agents/skills` | `.gemini/skills` or `.agents/skills` | Workspace skills take priority over user skills. At the same level, the shared directory takes priority. Extensions and built-in skills have lower priority. |
| [Cursor documentation URL](https://cursor.com/docs/context/skills) | Check `~/.cursor/skills` and `~/.agents/skills` | Check `.cursor/skills` and `.agents/skills` | The URL redirected to [Grok Build](https://docs.grok.com/build/agents-window/skills). That page distinguishes the Agents Window from the terminal. Verify the product and version before use. |

## Who controls a change?

- [Claude Code removal instructions](https://code.claude.com/docs/en/skills#remove-a-skill) distinguish personal and project folders from other sources.
  An administrator controls enterprise skills.
  A plugin can supply several skills.
  Disable or remove the plugin through its manager.
  An account can restore a deleted local copy at the next synchronization.
- The [Gemini CLI guide](https://geminicli.com/docs/cli/skills/) gives separate commands to disable and uninstall a skill.
  Removal can apply to a specified workspace.
- The [Vercel Skills CLI](https://github.com/vercel-labs/skills/blob/main/docs/commands.md) can check, update, and remove skills.
  It can limit updates by source, scope, and name.
  It can limit removal by agent.
  A named removal can also affect a skill outside the lock file.
  A process without a terminal can install an update after an audit warning.
  A package dependency can supply a linked skill.
- The [Vercel project lock format](https://github.com/vercel-labs/skills#readme) records a content hash in version 2 and a commit for Git sources.
  The [command reference](https://github.com/vercel-labs/skills/blob/main/docs/commands.md) states that the global lock lacks an equivalent installed content hash.
  Do not use a global lock alone as proof that local files have no changes.

## Proposed verification procedure

1. Record the agent version, operating system, project, and active settings.
2. Use a temporary home and a test project.
3. Put one skill in a shared directory. Add a link and an independent copy with the same name.
4. Compare the scan with each agent's list. Record each directory, link, and applicable agent separately.
5. Test a disabled skill, an invalid header, a missing link target, and a directory without read access.
6. Report incomplete coverage. Do not infer that an agent loaded a skill from its path alone.
7. Change a script without changing the header. Verify that the update procedure detects the local change.
8. Test a missing source, a stale lock, and an audit warning. Stop before a write if the result is uncertain.
9. Remove only the test link. Verify that the target, independent copy, and other agents' links remain intact.
10. Compare all affected files and lock entries before and after recovery. Record each difference.
