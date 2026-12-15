# Windows coverage reference

On 14 December 2026, the [npm release record](https://registry.npmjs.org/skills/1.11.0) identified commit `5a6667828c196eb777dd1dc55189464b6f08a333`.
The [agent definitions](https://github.com/vercel-labs/skills/blob/5a6667828c196eb777dd1dc55189464b6f08a333/src/agents/definitions.ts) contain 79 identifiers.
One is the Universal target. Its detection function always returns false.
The other 78 entries identify agents. This table records CLI destinations only.
It gives no assurance that a Windows version of each agent exists or loads a specific skill.

Read project paths from the project directory. Read `~` as the user home directory.
Use the first nonblank environment value before the fallback.
`Config` means `XDG_CONFIG_HOME` or `~/.config`.
For Reasonix, use `REASONIX_HOME`, then the reasonix folder under `APPDATA` or `~/AppData/Roaming`.
For OpenClaw, check `~/.openclaw`, `~/.clawdbot`, and `~/.moltbot` in sequence.
Use the first existing folder. The default is `~/.openclaw`.

| Entry | CLI ID | Project | User |
| --- | --- | --- | --- |
| AiderDesk | `aider-desk` | `.aider-desk/skills` | `~/.aider-desk/skills` |
| Amp | `amp` | `.agents/skills` | `Config/agents/skills` |
| Antigravity | `antigravity` | `.agents/skills` | `~/.gemini/config/skills` |
| Antigravity CLI | `antigravity-cli` | `.agents/skills` | `~/.gemini/config/skills` |
| AstrBot | `astrbot` | `data/skills` | `~/.astrbot/data/skills` |
| Autohand Code CLI | `autohand-code` | `.autohand/skills` | `$AUTOHAND_HOME/skills or ~/.autohand/skills` |
| Augment | `augment` | `.augment/skills` | `~/.augment/skills` |
| IBM Bob | `bob` | `.bob/skills` | `~/.bob/skills` |
| Claude Code | `claude-code` | `.claude/skills` | `$CLAUDE_CONFIG_DIR/skills or ~/.claude/skills` |
| OpenClaw | `openclaw` | `skills` | `OpenClaw/skills` |
| Cline | `cline` | `.agents/skills` | `~/.agents/skills` |
| CodeArts Agent | `codearts-agent` | `.codeartsdoer/skills` | `~/.codeartsdoer/skills` |
| CodeBuddy | `codebuddy` | `.codebuddy/skills` | `~/.codebuddy/skills` |
| Codemaker | `codemaker` | `.codemaker/skills` | `~/.codemaker/skills` |
| Code Studio | `codestudio` | `.codestudio/skills` | `~/.codestudio/skills` |
| Codex | `codex` | `.agents/skills` | `~/.agents/skills` |
| Command Code | `command-code` | `.commandcode/skills` | `~/.commandcode/skills` |
| Continue | `continue` | `.continue/skills` | `~/.continue/skills` |
| Cortex Code | `cortex` | `.cortex/skills` | `~/.snowflake/cortex/skills` |
| Crush | `crush` | `.crush/skills` | `~/.config/crush/skills` |
| Cursor | `cursor` | `.agents/skills` | `~/.cursor/skills` |
| Deep Agents | `deepagents` | `.agents/skills` | `~/.deepagents/agent/skills` |
| Devin for Terminal | `devin` | `.devin/skills` | `Config/devin/skills` |
| Dexto | `dexto` | `.agents/skills` | `~/.agents/skills` |
| Droid | `droid` | `.agents/skills` | `~/.factory/skills` |
| Eve | `eve` | `agent/skills` | `None` |
| Firebender | `firebender` | `.agents/skills` | `~/.firebender/skills` |
| ForgeCode | `forgecode` | `.forge/skills` | `~/.forge/skills` |
| fx | `fx` | `.agents/skills` | `~/.agents/skills` |
| Gemini CLI | `gemini-cli` | `.agents/skills` | `~/.gemini/skills` |
| GitHub Copilot | `github-copilot` | `.agents/skills` | `~/.copilot/skills` |
| Goose | `goose` | `.agents/skills` | `Config/goose/skills` |
| Grok Build | `grok` | `.grok/skills` | `$GROK_HOME/skills or ~/.grok/skills` |
| Hermes Agent | `hermes-agent` | `.hermes/skills` | `$HERMES_HOME/skills or ~/.hermes/skills` |
| inference.sh | `inference-sh` | `.inferencesh/skills` | `~/.inferencesh/skills` |
| Jazz | `jazz` | `.jazz/skills` | `~/.jazz/skills` |
| Junie | `junie` | `.junie/skills` | `~/.junie/skills` |
| iFlow CLI | `iflow-cli` | `.iflow/skills` | `~/.iflow/skills` |
| Kilo Code | `kilo` | `.agents/skills` | `~/.kilo/skills` |
| Kimchi | `kimchi` | `.kimchi/skills` | `~/.config/kimchi/harness/skills` |
| Kimi Code CLI | `kimi-code-cli` | `.agents/skills` | `~/.agents/skills` |
| Kiro CLI | `kiro-cli` | `.kiro/skills` | `~/.kiro/skills` |
| Kode | `kode` | `.kode/skills` | `~/.kode/skills` |
| Lingma | `lingma` | `.lingma/skills` | `~/.lingma/skills` |
| Loaf | `loaf` | `.agents/skills` | `~/.agents/skills` |
| MCPJam | `mcpjam` | `.mcpjam/skills` | `~/.mcpjam/skills` |
| MiniMax Code | `minimax-code` | `.minimax/skills` | `~/.minimax/skills` |
| Mistral Vibe | `mistral-vibe` | `.vibe/skills` | `$VIBE_HOME/skills or ~/.vibe/skills` |
| Moxby | `moxby` | `.moxby/skills` | `~/.moxby/skills` |
| Mux | `mux` | `.mux/skills` | `~/.mux/skills` |
| OpenCode | `opencode` | `.agents/skills` | `Config/opencode/skills` |
| OpenHands | `openhands` | `.openhands/skills` | `~/.openhands/skills` |
| Ona | `ona` | `.ona/skills` | `~/.ona/skills` |
| Pi | `pi` | `.agents/skills` | `~/.agents/skills` |
| Posit Assistant | `posit-assistant` | `.posit/assistant/skills` | `~/.posit/assistant/skills` |
| Qoder | `qoder` | `.qoder/skills` | `~/.qoder/skills` |
| Qoder CN | `qoder-cn` | `.qoder/skills` | `~/.qoder-cn/skills` |
| Qwen Code | `qwen-code` | `.qwen/skills` | `~/.qwen/skills` |
| Replit | `replit` | `.agents/skills` | `Config/agents/skills` |
| Reasonix | `reasonix` | `.reasonix/skills` | `Reasonix/skills` |
| Rovo Dev | `rovodev` | `.rovodev/skills` | `~/.rovodev/skills` |
| Roo Code | `roo` | `.roo/skills` | `~/.roo/skills` |
| Sarvam Code | `sarvam-code` | `.agents/skills` | `~/.agents/skills` |
| Tabnine CLI | `tabnine-cli` | `.tabnine/agent/skills` | `~/.tabnine/agent/skills` |
| Terramind | `terramind` | `.terramind/skills` | `~/.terramind/skills` |
| Tinycloud | `tinycloud` | `.tinycloud/skills` | `~/.tinycloud/skills` |
| Trae | `trae` | `.trae/skills` | `~/.trae/skills` |
| Trae CN | `trae-cn` | `.trae/skills` | `~/.trae-cn/skills` |
| Warp | `warp` | `.agents/skills` | `~/.agents/skills` |
| Windsurf | `windsurf` | `.windsurf/skills` | `~/.codeium/windsurf/skills` |
| Zed | `zed` | `.agents/skills` | `~/.agents/skills` |
| ZCode | `zcode` | `.zcode/skills` | `~/.zcode/skills` |
| Zencoder | `zencoder` | `.agents/skills` | `~/.agents/skills` |
| Zenflow | `zenflow` | `.zencoder/skills` | `~/.zencoder/skills` |
| Neovate | `neovate` | `.neovate/skills` | `~/.neovate/skills` |
| Pochi | `pochi` | `.pochi/skills` | `~/.pochi/skills` |
| PromptScript | `promptscript` | `.agents/skills` | `None` |
| AdaL | `adal` | `.adal/skills` | `~/.adal/skills` |
| Universal | `universal` | `.agents/skills` | `Config/agents/skills` |

## Additional test cases

- 26 entries use the same project path, including Universal. Do not count one folder as 26 installations.
- Test the global shared folder separately. Both Antigravity entries set `globalReadsCanonical` to false.
- Check Eve subagents under `agent/subagents/<name>/skills`. Include flat Markdown files for Eve.
- Check the ten older project paths in `LEGACY_AGENT_PROJECT_SKILL_DIRS`. Keep publication folders separate from confirmed installations.
- Check for actual installation evidence in a repository that publishes skills under `skills/`. The path alone cannot establish OpenClaw ownership.
- Compare each future CLI revision with this list. Review changed paths, IDs, and behavior before release.
