use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    env, fs,
    io::{self, Read},
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

const RULES: &str = include_str!("agent_paths.tsv");
const MAX_TEXT_BYTES: u64 = 2 * 1024 * 1024;
const ISSUE_LIMIT: usize = 200;

#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Identity {
    #[cfg(windows)]
    FileId(u64, [u8; 16]),
    Path(PathBuf),
}

mod volumes;
pub use volumes::{VolumeId, VolumeSnapshot, same_cached_entry};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Skill {
    pub path: PathBuf,
    pub target: PathBuf,
    pub skill_file: PathBuf,
    pub identity: Identity,
    /// The volume that contains the entry, which can differ from its target.
    #[serde(default)]
    pub volume: Option<VolumeId>,
    pub agents: Vec<String>,
    pub project: Option<PathBuf>,
    pub name: String,
    pub description: String,
    #[serde(skip)]
    pub search_text: String,
    #[serde(default)]
    pub git_tracked: Option<bool>,
    #[serde(default)]
    pub git_branch: Option<String>,
    pub controller: String,
    pub managed: bool,
    #[serde(default)]
    pub linked: bool,
    #[serde(default)]
    pub aliased_ancestor: bool,
    pub evidence: Vec<String>,
}

#[derive(Debug)]
pub enum ScanEvent {
    Skill(Skill),
    Issue(String),
    OmittedIssues(usize),
    Progress {
        visited: usize,
        path: Option<PathBuf>,
    },
}

#[derive(Clone, Copy)]
struct Rule {
    name: &'static str,
    id: &'static str,
    project: &'static str,
    user: &'static str,
}

fn rules() -> impl Iterator<Item = Rule> {
    RULES.lines().map(|line| {
        let mut fields = line.split('\t');
        Rule {
            name: fields.next().expect("agent name"),
            id: fields.next().expect("agent id"),
            project: fields.next().expect("project skills path"),
            user: fields.next().expect("user skills path"),
        }
    })
}

#[cfg(test)]
pub fn agent_names() -> Vec<&'static str> {
    let mut names: Vec<_> = rules()
        .filter(|rule| rule.id != "universal")
        .map(|rule| rule.name)
        .collect();
    names.sort_unstable();
    names
}

fn env_path(key: &str) -> Option<PathBuf> {
    let value = env::var_os(key)?;
    if value.to_string_lossy().trim().is_empty() {
        None
    } else {
        // Windows paths can contain non-Unicode code units. Preserve those names.
        Some(
            value
                .to_str()
                .map(|text| PathBuf::from(text.trim()))
                .unwrap_or_else(|| PathBuf::from(value)),
        )
    }
}

fn global_path(rule: Rule, home: &Path) -> Option<PathBuf> {
    if let Some(relative) = rule.user.strip_prefix("~/") {
        return Some(home.join(relative));
    }
    if let Some(relative) = rule.user.strip_prefix("Config/") {
        return Some(
            env_path("XDG_CONFIG_HOME")
                .unwrap_or_else(|| home.join(".config"))
                .join(relative),
        );
    }
    if let Some(expression) = rule.user.strip_prefix('$') {
        let (variable, default) = expression.split_once("/skills or ~/")?;
        return Some(
            env_path(variable)
                .map(|base| base.join("skills"))
                .unwrap_or_else(|| home.join(default)),
        );
    }
    match rule.user {
        "OpenClaw/skills" => {
            let base = [".openclaw", ".clawdbot", ".moltbot"]
                .into_iter()
                .map(|relative| home.join(relative))
                .find(|path| path.is_dir())
                .unwrap_or_else(|| home.join(".openclaw"));
            Some(base.join("skills"))
        }
        "Reasonix/skills" => {
            let base = env_path("REASONIX_HOME").unwrap_or_else(|| {
                env_path("APPDATA")
                    .unwrap_or_else(|| home.join("AppData/Roaming"))
                    .join("reasonix")
            });
            Some(base.join("skills"))
        }
        "None" => None,
        _ => unreachable!("unknown global path expression"),
    }
}

fn shared_agent_configured(id: &str, home: &Path, project: Option<&Path>) -> bool {
    // Use the Vercel 1.11.0 detection markers for agents with compatibility paths.
    // A shared skill directory by itself does not identify an agent.
    let config = || env_path("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
    let local_marker = |base: &Path, parts: &[&str]| {
        parts
            .iter()
            .any(|part| local_canonical(&base.join(part)).is_ok())
    };
    let either = |parts: &[&str]| {
        local_marker(home, parts) || project.is_some_and(|path| local_marker(path, parts))
    };
    match id {
        "amp" => config().join("amp").is_dir() || either(&[".amp"]),
        "antigravity" => either(&[
            ".antigravity",
            ".gemini/antigravity",
            ".gemini/antigravity-ide",
            ".gemini/config/config.json",
        ]),
        "antigravity-cli" => either(&[".gemini/antigravity-cli"]),
        "cline" => either(&[".cline"]),
        "codex" => env_path("CODEX_HOME").is_some_and(|path| path.is_dir()) || either(&[".codex"]),
        "cursor" => either(&[".cursor"]),
        "deepagents" => either(&[".deepagents"]),
        "dexto" => either(&[".dexto"]),
        "droid" => either(&[".factory"]),
        "firebender" => either(&[".firebender"]),
        "fx" => either(&[".fx"]),
        "gemini-cli" => {
            const MARKERS: &[&str] = &[
                ".gemini/settings.json",
                ".gemini/skills",
                ".gemini/GEMINI.md",
            ];
            either(MARKERS)
                || env_path("GEMINI_CLI_HOME").is_some_and(|path| local_marker(&path, MARKERS))
        }
        "github-copilot" => either(&[".copilot", ".github/copilot-instructions.md"]),
        "goose" => config().join("goose").is_dir() || either(&[".goose"]),
        "kilo" => either(&[".kilo", ".kilocode"]),
        "kimi-code-cli" => either(&[".kimi-code", ".kimi"]),
        "loaf" => either(&[".loaf"]),
        "opencode" => {
            config().join("opencode").is_dir()
                || env_path("OPENCODE_CONFIG").is_some_and(|path| path.is_file())
                || either(&[".opencode", "opencode.json", "opencode.jsonc"])
        }
        "pi" => {
            env_path("PI_CODING_AGENT_DIR").is_some_and(|path| local_canonical(&path).is_ok())
                || either(&[".pi/agent", ".pi/skills"])
        }
        "replit" => project.is_some_and(|path| local_marker(path, &[".replit"])),
        "sarvam-code" => {
            env_path("SARVAM_HOME").is_some_and(|path| path.is_dir()) || either(&[".sarvam"])
        }
        "warp" => either(&[".warp"]),
        "zed" => {
            config().join("zed").is_dir()
                || env_path("APPDATA").is_some_and(|path| path.join("Zed").is_dir())
                || either(&[".zed"])
        }
        "zencoder" => either(&[".zencoder"]),
        "promptscript" => {
            project.is_some_and(|path| local_marker(path, &[".promptscript", "promptscript.yaml"]))
        }
        _ => false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Controller {
    User,
    Unverified,
    Package,
    Extension,
    Plugin,
    Account,
    BuiltIn,
    Administrator,
}

impl Controller {
    fn label(self) -> &'static str {
        match self {
            Self::User => "User or project files",
            Self::Unverified => "Unverified installation",
            Self::Package => "Package manager",
            Self::Extension => "Agent extension",
            Self::Plugin => "Agent plugin",
            Self::Account => "Agent account sync",
            Self::BuiltIn => "Agent built-in",
            Self::Administrator => "Administrator",
        }
    }
}

#[derive(Default)]
struct SkillRoot {
    candidates: BTreeSet<&'static str>,
    evidence: BTreeSet<&'static str>,
    controller: Option<Controller>,
    deep: bool,
    flat_agents: BTreeSet<&'static str>,
}

impl SkillRoot {
    fn add(
        &mut self,
        agent: &'static str,
        evidence: &'static str,
        controller: Controller,
        deep: bool,
        flat: bool,
    ) {
        self.candidates.insert(agent);
        self.evidence.insert(evidence);
        self.controller = self.controller.max(Some(controller));
        self.deep |= deep;
        if flat {
            self.flat_agents.insert(agent);
        }
    }
}

type RootMap = BTreeMap<PathBuf, SkillRoot>;

fn global_roots(home: &Path) -> RootMap {
    let mut result = RootMap::new();
    for rule in rules() {
        if let Some(path) = global_path(rule, home) {
            let shared = matches!(rule.user, "~/.agents/skills" | "Config/agents/skills");
            if !shared || rule.id == "universal" || shared_agent_configured(rule.id, home, None) {
                result.entry(path).or_default().add(
                    rule.name,
                    "Vercel CLI 1.11.0 user destination",
                    Controller::User,
                    matches!(rule.id, "hermes-agent" | "opencode"),
                    rule.id == "opencode",
                );
            }
        }
        if rule.project == ".agents/skills"
            && !matches!(rule.id, "antigravity" | "antigravity-cli" | "promptscript")
            && (rule.id == "universal" || shared_agent_configured(rule.id, home, None))
        {
            result.entry(home.join(".agents/skills")).or_default().add(
                rule.name,
                "Shared user location in Vercel CLI 1.11.0",
                Controller::User,
                matches!(rule.id, "codex" | "opencode" | "universal"),
                rule.id == "opencode",
            );
        }
    }
    let codex = env_path("CODEX_HOME").unwrap_or_else(|| home.join(".codex"));
    let claude = env_path("CLAUDE_CONFIG_DIR").unwrap_or_else(|| home.join(".claude"));
    let gemini_home = env_path("GEMINI_CLI_HOME").unwrap_or_else(|| home.to_path_buf());
    let pi_home = env_path("PI_CODING_AGENT_DIR").unwrap_or_else(|| home.join(".pi/agent"));
    for (path, agent, evidence, controller, deep, flat) in [
        (
            home.join(".cline/skills"),
            "Cline",
            "Cline user skill location",
            Controller::User,
            false,
            false,
        ),
        (
            home.join(".kilocode/skills"),
            "Kilo Code",
            "Kilo Code legacy user skill location",
            Controller::User,
            true,
            false,
        ),
        (
            home.join(".kilo/skill"),
            "Kilo Code",
            "Kilo Code user skill location",
            Controller::User,
            true,
            false,
        ),
        (
            pi_home.join("skills"),
            "Pi",
            "Pi user skill location",
            Controller::User,
            true,
            true,
        ),
        (
            codex.join("skills"),
            "Codex",
            "Codex user location",
            Controller::User,
            true,
            false,
        ),
        (
            codex.join("skills/.system"),
            "Codex",
            "Codex system skill files",
            Controller::BuiltIn,
            true,
            false,
        ),
        (
            claude.join("commands"),
            "Claude Code",
            "Claude Code legacy commands",
            Controller::User,
            true,
            true,
        ),
        (
            claude.join("skills"),
            "Claude Code",
            "Claude Code user settings directory",
            Controller::User,
            true,
            false,
        ),
        (
            gemini_home.join(".gemini/skills"),
            "Gemini CLI",
            "Gemini CLI user settings directory",
            Controller::User,
            false,
            false,
        ),
        (
            PathBuf::from(r"C:\Program Files\ClaudeCode\skills"),
            "Claude Code",
            "Claude Code enterprise location",
            Controller::Administrator,
            true,
            false,
        ),
    ] {
        result
            .entry(path)
            .or_default()
            .add(agent, evidence, controller, deep, flat);
    }
    if shared_agent_configured("opencode", home, None) {
        result.entry(home.join(".claude/skills")).or_default().add(
            "OpenCode",
            "OpenCode global compatibility location",
            Controller::User,
            true,
            true,
        );
    }
    if shared_agent_configured("gemini-cli", home, None) {
        result
            .entry(gemini_home.join(".agents/skills"))
            .or_default()
            .add(
                "Gemini CLI",
                "Gemini CLI shared alias",
                Controller::User,
                false,
                false,
            );
    }
    result
}

const LEGACY: &[(&str, &str)] = &[
    (".cline/skills", "Cline"),
    (".codex/skills", "Codex"),
    (".factory/skills", "Droid"),
    (".github/skills", "GitHub Copilot"),
    (".goose/skills", "Goose"),
    (".kilo/skills", "Kilo Code"),
    (".kilocode/skills", "Kilo Code"),
    (".opencode/skills", "OpenCode"),
    (".pi/skills", "Pi"),
    (".zencoder/skills", "Zencoder"),
];

fn project_roots(home: &Path, project: &Path) -> RootMap {
    let mut result = RootMap::new();
    for rule in rules() {
        if rule.project == ".agents/skills"
            && rule.id != "universal"
            && !shared_agent_configured(rule.id, home, Some(project))
        {
            continue;
        }
        // An arbitrary source repository can publish skills/ without using OpenClaw.
        if rule.id == "openclaw" && !project.join(".openclaw").is_dir() {
            continue;
        }
        result.entry(project.join(rule.project)).or_default().add(
            rule.name,
            "Vercel CLI 1.11.0 project destination",
            Controller::User,
            matches!(
                rule.id,
                "codex" | "claude-code" | "opencode" | "hermes-agent" | "universal"
            ),
            matches!(rule.id, "eve" | "opencode"),
        );
    }
    for &(relative, agent) in LEGACY {
        result.entry(project.join(relative)).or_default().add(
            agent,
            "Legacy location in Vercel CLI 1.11.0",
            Controller::Unverified,
            false,
            false,
        );
    }
    result
        .entry(project.join(".gemini/skills"))
        .or_default()
        .add(
            "Gemini CLI",
            "Gemini CLI workspace skill location",
            Controller::User,
            false,
            false,
        );
    for (relative, agent) in [
        (".cline/skills", "Cline"),
        (".clinerules/skills", "Cline"),
        (".claude/skills", "GitHub Copilot"),
        (".claude/skills", "OpenCode"),
        (".claude/skills", "Cline"),
        (".kilo/skill", "Kilo Code"),
        (".opencode/skills", "OpenCode"),
        (".pi/skills", "Pi"),
    ] {
        if relative == ".claude/skills" {
            let id = match agent {
                "OpenCode" => "opencode",
                "Cline" => "cline",
                _ => "github-copilot",
            };
            if !shared_agent_configured(id, home, Some(project)) {
                continue;
            }
        }
        result.entry(project.join(relative)).or_default().add(
            agent,
            "Agent documentation for project discovery",
            Controller::User,
            true,
            matches!(agent, "OpenCode" | "Pi"),
        );
    }
    for relative in [
        ".opencode/skills",
        ".cline/skills",
        ".pi/skills",
        ".kilo/skills",
        ".kilocode/skills",
    ] {
        if let Some(root) = result.get_mut(&project.join(relative)) {
            // Agent documentation establishes these legacy locations.
            root.controller = Some(Controller::User);
        }
    }
    result
}

pub fn scan(
    roots: Vec<PathBuf>,
    home: PathBuf,
    cancel: &AtomicBool,
    publish: impl FnMut(ScanEvent),
) {
    let mut scanner = Scanner {
        cancel,
        publish,
        home: &home,
        seen_entries: HashSet::new(),
        git_branches: BTreeMap::new(),
        issue_count: 0,
        visited: 0,
    };
    scanner.scan_home(&home);
    for root in roots {
        scanner.scan_volume(root);
    }
    scanner.emit(ScanEvent::Progress {
        visited: scanner.visited,
        path: None,
    });
    if scanner.issue_count > ISSUE_LIMIT {
        scanner.emit(ScanEvent::OmittedIssues(scanner.issue_count - ISSUE_LIMIT));
    }
}

struct Scanner<'a, Publish> {
    cancel: &'a AtomicBool,
    home: &'a Path,
    publish: Publish,
    seen_entries: HashSet<PathBuf>,
    git_branches: BTreeMap<PathBuf, Option<String>>,
    issue_count: usize,
    visited: usize,
}

impl<Publish: FnMut(ScanEvent)> Scanner<'_, Publish> {
    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    fn emit(&mut self, event: ScanEvent) {
        if !self.cancelled() {
            (self.publish)(event);
        }
    }

    fn issue(&mut self, path: &Path, reason: impl std::fmt::Display) {
        self.issue_count += 1;
        if self.issue_count <= ISSUE_LIMIT {
            self.emit(ScanEvent::Issue(format!("{} — {reason}", path.display())));
        }
    }

    fn entries(&mut self, path: &Path, optional: bool) -> Vec<fs::DirEntry> {
        let directory = match fs::read_dir(path) {
            Ok(directory) => directory,
            Err(error) => {
                if !optional || error.kind() != io::ErrorKind::NotFound {
                    self.issue(path, error);
                }
                return Vec::new();
            }
        };
        let mut result = Vec::new();
        for entry in directory {
            if self.cancelled() {
                break;
            }
            match entry {
                Ok(entry) => result.push(entry),
                Err(error) => self.issue(path, error),
            }
        }
        result
    }

    fn scan_home(&mut self, home: &Path) {
        let mut roots = global_roots(home);
        let opencode = env_path("XDG_CONFIG_HOME")
            .unwrap_or_else(|| home.join(".config"))
            .join("opencode");
        for filename in ["opencode.json", "opencode.jsonc"] {
            self.opencode_roots(&mut roots, &opencode.join(filename), None);
        }
        if let Some(config) = env_path("OPENCODE_CONFIG") {
            self.opencode_roots(&mut roots, &config, None);
        }
        let claude = env_path("CLAUDE_CONFIG_DIR").unwrap_or_else(|| home.join(".claude"));
        let plugins = claude.join("plugins/installed_plugins.json");
        match local_canonical(&plugins)
            .and_then(|path| read_small(&path))
            .and_then(|text| {
                serde_json::from_str::<serde_json::Value>(&text).map_err(io::Error::other)
            }) {
            Ok(value) => {
                if let Some(plugins) = value.get("plugins").and_then(serde_json::Value::as_object) {
                    for plugin in plugins.values() {
                        for install in plugin.as_array().into_iter().flatten() {
                            if let Some(path) = install
                                .get("installPath")
                                .and_then(serde_json::Value::as_str)
                            {
                                let path = Path::new(path);
                                if path.is_absolute() && is_local(path) {
                                    self.plugin_roots(
                                        &mut roots,
                                        path,
                                        "Claude Code",
                                        ".claude-plugin/plugin.json",
                                        "Installed plugin record",
                                    );
                                }
                            }
                        }
                    }
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => self.issue(&plugins, error),
        }
        let codex = env_path("CODEX_HOME").unwrap_or_else(|| home.join(".codex"));
        let cache = codex.join("plugins/cache");
        let mut directories = vec![(cache, 0)];
        while let Some((directory, depth)) = directories.pop() {
            if self.cancelled() {
                return;
            }
            if local_canonical(&directory.join(".codex-plugin/plugin.json")).is_ok() {
                self.plugin_roots(
                    &mut roots,
                    &directory,
                    "Codex",
                    ".codex-plugin/plugin.json",
                    "Cached plugin manifest; activation depends on Codex",
                );
            }
            // cache / marketplace / plugin / version
            if depth < 3 {
                for entry in self.entries(&directory, true) {
                    if is_plain_directory(&entry.path()) {
                        directories.push((entry.path(), depth + 1));
                    }
                }
            }
        }
        let gemini = env_path("GEMINI_CLI_HOME")
            .unwrap_or_else(|| home.to_path_buf())
            .join(".gemini/extensions");
        for entry in self.entries(&gemini, true) {
            if local_canonical(&entry.path().join("gemini-extension.json")).is_ok() {
                roots.entry(entry.path().join("skills")).or_default().add(
                    "Gemini CLI",
                    "Installed extension manifest",
                    Controller::Extension,
                    true,
                    false,
                );
            }
        }
        self.scan_roots(roots, None);
    }

    fn plugin_roots(
        &mut self,
        roots: &mut RootMap,
        plugin: &Path,
        agent: &'static str,
        manifest: &str,
        evidence: &'static str,
    ) {
        let add = |roots: &mut RootMap, path| {
            roots
                .entry(path)
                .or_default()
                .add(agent, evidence, Controller::Plugin, true, false);
        };
        add(roots, plugin.join("skills"));
        let path = plugin.join(manifest);
        let value: serde_json::Value = match local_canonical(&path)
            .and_then(|path| read_small(&path))
            .and_then(|text| serde_json::from_str(&text).map_err(io::Error::other))
        {
            Ok(value) => value,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return,
            Err(error) => {
                self.issue(&path, error);
                return;
            }
        };
        let Some(paths) = value.get("skills") else {
            return;
        };
        let fields = match paths {
            serde_json::Value::Array(paths) => paths.as_slice(),
            path => std::slice::from_ref(path),
        };
        let Ok(canonical_plugin) = local_canonical(plugin) else {
            return;
        };
        for field in fields {
            let Some(relative) = field.as_str().map(Path::new) else {
                continue;
            };
            if relative
                .components()
                .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir))
            {
                self.issue(&path, "Plugin declares a skill outside its directory");
                continue;
            }
            let candidate = plugin.join(relative);
            match local_canonical(&candidate) {
                Ok(target) if target.starts_with(&canonical_plugin) => add(roots, candidate),
                Ok(_) => self.issue(&path, "Plugin skill target points outside its directory"),
                Err(error) => self.issue(&candidate, error),
            }
        }
    }

    fn opencode_roots(&mut self, roots: &mut RootMap, config: &Path, project: Option<&Path>) {
        let parsed = local_canonical(config)
            .and_then(|path| read_small(&path))
            .and_then(|text| {
                serde_json::from_str::<serde_json::Value>(&without_comments(&text))
                    .map_err(io::Error::other)
            });
        let value = match parsed {
            Ok(value) => value,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return,
            Err(error) => {
                self.issue(config, error);
                return;
            }
        };
        let Some(locations) = value.get("skills").and_then(serde_json::Value::as_array) else {
            return;
        };
        for location in locations.iter().filter_map(serde_json::Value::as_str) {
            if location.starts_with("https://") || location.starts_with("http://") {
                continue;
            }
            let relative = Path::new(location);
            let path = if let Some(relative) = location.strip_prefix("~/") {
                self.home.join(relative)
            } else if relative.is_absolute() {
                relative.to_path_buf()
            } else if let Some(project) = project {
                project.join(relative)
            } else {
                self.issue(
                    config,
                    "Relative OpenCode skill paths need an active working directory",
                );
                continue;
            };
            roots.entry(path).or_default().add(
                "OpenCode",
                "Local skill source configured in OpenCode",
                Controller::Unverified,
                true,
                true,
            );
        }
    }

    fn scan_volume(&mut self, root: PathBuf) {
        let mut pending = vec![(root, None::<PathBuf>)];
        while let Some((path, mut project)) = pending.pop() {
            if self.cancelled() {
                return;
            }
            self.visited += 1;
            if self.visited.is_multiple_of(256) {
                self.emit(ScanEvent::Progress {
                    visited: self.visited,
                    path: Some(path.clone()),
                });
            }
            let entries = self.entries(&path, false);
            if entries
                .iter()
                .any(|entry| entry.file_name().eq_ignore_ascii_case(".git"))
            {
                match valid_work_tree(&path) {
                    Ok(true) => {
                        project = Some(path.clone());
                        let mut roots = project_roots(self.home, &path);
                        for filename in ["opencode.json", "opencode.jsonc"] {
                            self.opencode_roots(&mut roots, &path.join(filename), Some(&path));
                        }
                        for entry in self.entries(&path.join("agent/subagents"), true) {
                            if is_plain_directory(&entry.path()) {
                                roots.entry(entry.path().join("skills")).or_default().add(
                                    "Eve",
                                    "Vercel CLI Eve subagent destination",
                                    Controller::User,
                                    false,
                                    true,
                                );
                            }
                        }
                        self.scan_roots(roots, Some(&path));
                    }
                    Ok(false) => self.issue(&path, "Git marker has no valid working tree metadata"),
                    Err(error) => self.issue(&path, error),
                }
            }
            if let Some(project) = project.as_deref() {
                if project != path {
                    let mut roots = RootMap::new();
                    for (marker, agent) in [
                        (".agents", "Universal"),
                        (".agents", "Codex"),
                        (".claude", "Claude Code"),
                        (".agents", "OpenCode"),
                        (".claude", "OpenCode"),
                        (".opencode", "OpenCode"),
                    ] {
                        if let Some(entry) = entries
                            .iter()
                            .find(|entry| entry.file_name().eq_ignore_ascii_case(marker))
                        {
                            let id = match (marker, agent) {
                                (".agents", "Codex") => Some("codex"),
                                (".agents" | ".claude", "OpenCode") => Some("opencode"),
                                _ => None,
                            };
                            if id.is_some_and(|id| {
                                !shared_agent_configured(id, self.home, Some(project))
                            }) {
                                continue;
                            }
                            roots.entry(entry.path().join("skills")).or_default().add(
                                agent,
                                "Nested project skill location",
                                Controller::User,
                                true,
                                agent == "OpenCode",
                            );
                        }
                    }
                    self.scan_roots(roots, Some(project));
                }
            } else if entries.iter().any(|entry| entry.file_name() == "HEAD")
                && path.join("objects").is_dir()
                && path.join("refs").is_dir()
            {
                self.issue(&path, "Bare Git repository has no working tree");
                continue;
            }
            if path
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("gemini-cli-core"))
                && path
                    .parent()
                    .and_then(Path::file_name)
                    .is_some_and(|name| name == "@google")
            {
                let mut roots = RootMap::new();
                roots
                    .entry(path.join("dist/src/skills/builtin"))
                    .or_default()
                    .add(
                        "Gemini CLI",
                        "Bundled Gemini CLI package files",
                        Controller::BuiltIn,
                        true,
                        false,
                    );
                self.scan_roots(roots, None);
            }
            for entry in entries {
                let name = entry.file_name();
                if [".git", ".skill-explorer-recovery"]
                    .iter()
                    .any(|skip| name.eq_ignore_ascii_case(skip))
                {
                    continue;
                }
                // A reparse point can be a loop, a cloud placeholder, a volume mount,
                // or a remote link. Skill roots handle links separately.
                match entry.metadata() {
                    Ok(metadata) if is_redirected(&metadata) && maybe_directory(&metadata) => {
                        self.issue(
                            &entry.path(),
                            "Skipped link or offline placeholder during repository search",
                        );
                    }
                    Ok(metadata) if metadata.is_dir() => {
                        pending.push((entry.path(), project.clone()))
                    }
                    Ok(_) => {}
                    Err(error) => self.issue(&entry.path(), error),
                }
            }
        }
    }

    fn scan_roots(&mut self, roots: RootMap, project: Option<&Path>) {
        for (path, rule) in roots {
            if self.cancelled() {
                return;
            }
            if !is_local(&path) {
                self.issue(&path, "Skipped skill root outside local drives");
                continue;
            }
            let mut pending = vec![(path, true)];
            while let Some((directory, first)) = pending.pop() {
                if self.cancelled() {
                    return;
                }
                match local_canonical(&directory) {
                    Ok(_) => {}
                    Err(error) if first && error.kind() == io::ErrorKind::NotFound => continue,
                    Err(error) => {
                        self.issue(&directory, error);
                        continue;
                    }
                }
                let direct = directory.join("SKILL.md");
                if first
                    && rule
                        .controller
                        .is_some_and(|owner| owner >= Controller::Plugin)
                    && fs::symlink_metadata(&direct).is_ok()
                {
                    self.add_skill(directory, direct, &rule, project);
                    continue;
                }
                for entry in self.entries(&directory, first) {
                    if self.cancelled() {
                        return;
                    }
                    let path = entry.path();
                    let name = entry.file_name();
                    if [".git", ".system", ".skill-explorer-recovery"]
                        .iter()
                        .any(|skip| name.eq_ignore_ascii_case(skip))
                    {
                        continue;
                    }
                    let metadata = match fs::symlink_metadata(&path) {
                        Ok(value) => value,
                        Err(error) => {
                            self.issue(&path, error);
                            continue;
                        }
                    };
                    if is_offline(&metadata) {
                        self.issue(&path, "Offline file");
                        continue;
                    }
                    let linked = is_redirected(&metadata);
                    if linked && local_canonical(&path).is_err() {
                        self.issue(&path, "Broken link or unavailable skill target");
                        continue;
                    }
                    if metadata.is_dir() || linked && path.is_dir() {
                        let file = path.join("SKILL.md");
                        match fs::symlink_metadata(&file) {
                            Ok(_) => self.add_skill(path, file, &rule, project),
                            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                                if rule.deep && !linked {
                                    pending.push((path, false));
                                }
                            }
                            Err(error) => self.issue(&file, error),
                        }
                    } else if project.is_none()
                        && !rule.flat_agents.is_empty()
                        && !name.eq_ignore_ascii_case("README.md")
                        && !name.to_string_lossy().starts_with('.')
                        && (first || rule.flat_agents.contains("Claude Code"))
                        && path
                            .extension()
                            .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
                    {
                        self.add_skill(path.clone(), path, &rule, project);
                    }
                }
            }
        }
    }

    fn add_skill(
        &mut self,
        path: PathBuf,
        skill_file: PathBuf,
        rule: &SkillRoot,
        project: Option<&Path>,
    ) {
        let target = match local_canonical(&path) {
            Ok(target) => target,
            Err(error) => {
                self.issue(&path, error);
                return;
            }
        };
        if self.seen_entries.contains(&path) {
            return;
        }
        let flat = path == skill_file;
        let candidates = if flat {
            &rule.flat_agents
        } else {
            &rule.candidates
        };
        let mut controller = rule.controller.unwrap_or(Controller::Unverified);
        if candidates.contains("Claude Code")
            && path
                .components()
                .any(|component| component.as_os_str().eq_ignore_ascii_case("synced"))
        {
            let candidate = self.home.join(".claude");
            let claude = env_path("CLAUDE_CONFIG_DIR").unwrap_or(candidate);
            if path.starts_with(claude.join("skills/synced")) {
                controller = controller.max(Controller::Account);
            }
        }
        if target
            .components()
            .any(|component| component.as_os_str().eq_ignore_ascii_case("node_modules"))
        {
            controller = controller.max(Controller::Package);
        }
        if target
            .components()
            .any(|component| component.as_os_str().eq_ignore_ascii_case(".system"))
        {
            controller = controller.max(Controller::BuiltIn);
        }
        let fallback_name = if path == skill_file {
            path.file_stem()
        } else {
            path.file_name()
        };
        let mut name = fallback_name
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let mut description = String::new();
        let search_text;
        let mut evidence: Vec<_> = rule
            .evidence
            .iter()
            .map(|evidence| (*evidence).to_owned())
            .collect();
        match local_canonical(&skill_file).and_then(|canonical| {
            if !canonical.starts_with(&target) {
                return Err(io::Error::other(
                    "Skill document points outside its installation",
                ));
            }
            read_small(&canonical)
        }) {
            Ok(contents) => {
                search_text = contents.to_lowercase();
                if let Some((title, summary)) = frontmatter(&contents) {
                    name = title;
                    description = summary;
                } else if flat && candidates.contains("OpenCode") {
                    // A loose document without skill metadata is not an installation.
                    return;
                } else if !flat {
                    evidence.push("Skill has missing or invalid name and description".to_owned());
                    controller = controller.max(Controller::Unverified);
                    self.issue(&skill_file, "Missing or invalid skill header");
                }
            }
            Err(error) => {
                self.issue(&skill_file, error);
                return;
            }
        }
        self.seen_entries.insert(path.clone());
        let outer_alias = path
            .ancestors()
            .skip(1)
            .filter(|ancestor| {
                fs::symlink_metadata(ancestor).is_ok_and(|metadata| is_redirected(&metadata))
            })
            .last();
        let entry_parent = outer_alias.and_then(Path::parent).or_else(|| path.parent());
        let git_tracked =
            project.and_then(|project| crate::git::path_is_tracked(project, &skill_file));
        let git_branch = project.and_then(|project| {
            self.git_branches
                .entry(project.to_path_buf())
                .or_insert_with(|| crate::git::branch(project))
                .clone()
        });
        self.emit(ScanEvent::Skill(Skill {
            identity: file_identity(&target),
            volume: entry_parent.and_then(volumes::volume_at),
            linked: fs::symlink_metadata(&path).is_ok_and(|metadata| is_redirected(&metadata)),
            aliased_ancestor: outer_alias.is_some(),
            path,
            target,
            skill_file,
            agents: candidates
                .iter()
                .filter(|agent| **agent != "Universal")
                .map(|agent| (*agent).to_owned())
                .collect(),
            project: project.map(Path::to_path_buf),
            name,
            description,
            search_text,
            git_tracked,
            git_branch,
            managed: controller != Controller::User,
            controller: controller.label().to_owned(),
            evidence,
        }));
    }
}

fn read_small(path: &Path) -> io::Result<String> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || is_redirected(&metadata) || metadata.len() > MAX_TEXT_BYTES {
        return Err(io::Error::other(
            "Expected a local regular file of at most 2 MiB",
        ));
    }
    let mut text = String::new();
    let bytes = fs::File::open(path)?
        .take(MAX_TEXT_BYTES + 1)
        .read_to_string(&mut text)?;
    if bytes as u64 > MAX_TEXT_BYTES {
        return Err(io::Error::other("File exceeds 2 MiB"));
    }
    Ok(text)
}

fn without_comments(text: &str) -> String {
    let mut stripped = String::with_capacity(text.len());
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    let mut in_string = false;
    let mut pending_comma = false;
    let mut comma_index = 0;
    while let Some(character) = chars.next() {
        if in_string {
            stripped.push(character);
            if character == '\\' {
                if let Some(escaped) = chars.next() {
                    stripped.push(escaped);
                }
            } else if character == '"' {
                in_string = false;
            }
        } else if character == '/' && chars.peek() == Some(&'/') {
            chars.next();
            stripped.push(' ');
            while let Some(next) = chars.next() {
                if next == '\n' {
                    stripped.push(next);
                    break;
                }
            }
        } else if character == '/' && chars.peek() == Some(&'*') {
            chars.next();
            stripped.push(' ');
            while let Some(next) = chars.next() {
                if next == '*' && chars.peek() == Some(&'/') {
                    chars.next();
                    break;
                }
            }
        } else {
            if pending_comma && matches!(character, '}' | ']') {
                stripped.remove(comma_index);
            }
            if !character.is_whitespace() {
                pending_comma = character == ',';
                comma_index = stripped.len();
            }
            in_string = character == '"';
            stripped.push(character);
        }
    }
    stripped
}

fn frontmatter(contents: &str) -> Option<(String, String)> {
    let mut lines = contents.trim_start_matches('\u{feff}').lines();
    if lines.next()?.trim_end() != "---" {
        return None;
    }
    let mut header = String::new();
    for line in lines {
        if matches!(line.trim_end(), "---" | "...") {
            let value = serde_yaml::from_str::<serde_yaml::Value>(&header).ok()?;
            let name = value.get("name")?.as_str()?.trim();
            let description = value.get("description")?.as_str()?.trim();
            return (!name.is_empty() && !description.is_empty())
                .then(|| (name.into(), description.into()));
        }
        header.push_str(line);
        header.push('\n');
    }
    None
}

fn valid_work_tree(project: &Path) -> io::Result<bool> {
    let marker = project.join(".git");
    let metadata = fs::symlink_metadata(&marker)?;
    if is_redirected(&metadata) {
        return Err(io::Error::other("Git marker is a link or placeholder"));
    }
    let git_dir = if metadata.is_dir() {
        marker
    } else if metadata.is_file() {
        let text = read_small(&marker)?;
        let Some(path) = text.trim_end().strip_prefix("gitdir: ") else {
            return Ok(false);
        };
        project.join(path)
    } else {
        return Ok(false);
    };
    let git_dir = local_canonical(&git_dir)?;
    let head = read_small(&git_dir.join("HEAD"))?;
    let head = head.trim();
    let valid_head = head.starts_with("ref: refs/")
        || (matches!(head.len(), 40 | 64) && head.bytes().all(|byte| byte.is_ascii_hexdigit()));
    let common_dir = match read_small(&git_dir.join("commondir")) {
        Ok(text) => local_canonical(&git_dir.join(text.trim_end()))?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => git_dir,
        Err(error) => return Err(error),
    };
    Ok(valid_head && common_dir.join("objects").is_dir() && common_dir.join("refs").is_dir())
}

fn local_canonical(path: &Path) -> io::Result<PathBuf> {
    // Inspect each redirect before following it. A canonicalize call on the
    // original path alone could open a remote target or hydrate a placeholder.
    let mut path = path.to_path_buf();
    for _ in 0..=63 {
        if !is_local(&path) {
            return Err(io::Error::other("Target is outside local drives"));
        }
        let mut parts = path.components();
        let mut checked = PathBuf::new();
        let mut redirected = None;
        while let Some(part) = parts.next() {
            if matches!(
                part,
                Component::Prefix(_) | Component::RootDir | Component::CurDir
            ) {
                checked.push(part.as_os_str());
                continue;
            }
            if part == Component::ParentDir {
                checked.pop();
                continue;
            }
            checked.push(part.as_os_str());
            let metadata = fs::symlink_metadata(&checked)?;
            if is_offline(&metadata) {
                return Err(io::Error::other("Offline file or directory"));
            }
            if is_redirected(&metadata) {
                let destination = fs::read_link(&checked)?;
                checked.pop();
                let mut new_path = checked.join(destination);
                if !parts.as_path().as_os_str().is_empty() {
                    new_path.push(parts.as_path());
                }
                redirected = Some(new_path);
                break;
            }
        }
        if let Some(next) = redirected {
            path = next;
        } else {
            return fs::canonicalize(checked);
        }
    }
    Err(io::Error::other("Too many redirects or a link cycle"))
}

fn is_plain_directory(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir() && !is_redirected(&metadata))
}

fn maybe_directory(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const DIRECTORY: u32 = 0x10;
        metadata.file_attributes() & DIRECTORY != 0
    }
    #[cfg(not(windows))]
    {
        metadata.is_dir() || metadata.file_type().is_symlink()
    }
}

fn is_redirected(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE_POINT: u32 = 0x400;
        metadata.file_attributes() & REPARSE_POINT != 0 || is_offline(metadata)
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

fn is_offline(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const OFFLINE: u32 = 0x1000;
        const RECALL_ON_OPEN: u32 = 0x40000;
        const RECALL_ON_DATA_ACCESS: u32 = 0x400000;
        metadata.file_attributes() & (OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) != 0
    }
    #[cfg(not(windows))]
    {
        let _ = metadata;
        false
    }
}

#[cfg(windows)]
mod platform {
    use super::Identity;
    use std::{
        ffi::{OsString, c_void},
        fs::OpenOptions,
        os::windows::{
            ffi::{OsStrExt, OsStringExt},
            fs::OpenOptionsExt,
            io::AsRawHandle,
        },
        path::{Component, Path, PathBuf, Prefix},
    };

    #[repr(C)]
    struct FileIdInfo {
        volume_serial_number: u64,
        file_id: [u8; 16],
    }

    #[repr(C)]
    #[derive(Default)]
    struct FileInformation {
        attributes: u32,
        created: [u32; 2],
        accessed: [u32; 2],
        written: [u32; 2],
        volume: u32,
        size: [u32; 2],
        links: u32,
        file_high: u32,
        file_low: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLogicalDrives() -> u32;
        fn GetDriveTypeW(root: *const u16) -> u32;
        fn FindFirstVolumeW(volume: *mut u16, size: u32) -> *mut c_void;
        fn FindNextVolumeW(search: *mut c_void, volume: *mut u16, size: u32) -> i32;
        fn FindVolumeClose(search: *mut c_void) -> i32;
        fn GetVolumePathNamesForVolumeNameW(
            volume: *const u16,
            paths: *mut u16,
            size: u32,
            required: *mut u32,
        ) -> i32;
        fn GetFileInformationByHandleEx(
            file: *mut c_void,
            class: i32,
            info: *mut c_void,
            size: u32,
        ) -> i32;
        fn GetFileInformationByHandle(file: *mut c_void, info: *mut FileInformation) -> i32;
    }

    fn local_drive(letter: u8) -> bool {
        let root = [letter as u16, b':' as u16, b'\\' as u16, 0];
        // Root is a NUL-terminated UTF-16 string that lives through the call.
        matches!(unsafe { GetDriveTypeW(root.as_ptr()) }, 2 | 3)
    }

    pub fn system_roots() -> Vec<PathBuf> {
        // This function takes no arguments and returns one bit per drive letter.
        let drives = unsafe { GetLogicalDrives() };
        let mut roots: Vec<_> = (0..26)
            .filter_map(|index| {
                let letter = b'A' + index;
                (drives & (1 << index) != 0 && local_drive(letter))
                    .then(|| PathBuf::from(format!("{}:\\", char::from(letter))))
            })
            .collect();
        let mut name = [0u16; 260];
        // The buffer holds the NUL-terminated volume GUID path. A valid
        // enumeration handle must be closed after FindNextVolumeW completes.
        let search = unsafe { FindFirstVolumeW(name.as_mut_ptr(), name.len() as u32) };
        if search as isize != -1 {
            loop {
                let length = name
                    .iter()
                    .position(|&unit| unit == 0)
                    .unwrap_or(name.len());
                let root = PathBuf::from(OsString::from_wide(&name[..length]));
                if is_local(&root) && mounted_only_in_folders(&name) {
                    roots.push(root);
                }
                // The handle is valid and the name buffer is still the same size.
                if unsafe { FindNextVolumeW(search, name.as_mut_ptr(), name.len() as u32) } == 0 {
                    break;
                }
            }
            // This handle belongs to volume enumeration.
            unsafe { FindVolumeClose(search) };
        }
        roots
    }

    fn mounted_only_in_folders(volume: &[u16]) -> bool {
        let mut paths = vec![0u16; 260];
        let mut required = 0;
        // Both buffers remain valid through the call. The length is measured in UTF-16 units.
        let mut result = unsafe {
            GetVolumePathNamesForVolumeNameW(
                volume.as_ptr(),
                paths.as_mut_ptr(),
                paths.len() as u32,
                &mut required,
            )
        };
        if result == 0 && required as usize > paths.len() {
            paths.resize(required as usize, 0);
            // The resized buffer has the length that Windows requested.
            result = unsafe {
                GetVolumePathNamesForVolumeNameW(
                    volume.as_ptr(),
                    paths.as_mut_ptr(),
                    paths.len() as u32,
                    &mut required,
                )
            };
        }
        if result == 0 {
            return false;
        }
        let mut mounted = false;
        for path in paths
            .split(|&unit| unit == 0)
            .take_while(|path| !path.is_empty())
        {
            mounted = true;
            if path.len() == 3 && path[1] == b':' as u16 {
                return false;
            }
        }
        mounted
    }

    pub fn is_local(path: &Path) -> bool {
        if !path.is_absolute() {
            return false;
        }
        match path.components().next() {
            Some(Component::Prefix(prefix)) => match prefix.kind() {
                Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => local_drive(letter),
                Prefix::Verbatim(name)
                    if name
                        .to_str()
                        .is_some_and(|name| name.starts_with("Volume{") && name.ends_with('}')) =>
                {
                    let mut root: Vec<_> = prefix.as_os_str().encode_wide().collect();
                    root.extend([b'\\' as u16, 0]);
                    // The buffer contains a NUL-terminated GUID volume root.
                    matches!(unsafe { GetDriveTypeW(root.as_ptr()) }, 2 | 3)
                }
                _ => false,
            },
            _ => false,
        }
    }

    pub fn file_identity(path: &Path) -> Identity {
        const FILE_READ_ATTRIBUTES: u32 = 0x80;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x02000000;
        const FILE_ID_INFO: i32 = 18;
        if let Ok(file) = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)
        {
            let mut info = FileIdInfo {
                volume_serial_number: 0,
                file_id: [0; 16],
            };
            // The handle stays open until this call returns. The buffer has the required layout and size.
            let result = unsafe {
                GetFileInformationByHandleEx(
                    file.as_raw_handle(),
                    FILE_ID_INFO,
                    std::ptr::from_mut(&mut info).cast(),
                    std::mem::size_of::<FileIdInfo>() as u32,
                )
            };
            if result != 0 && info.file_id != [0; 16] {
                return Identity::FileId(info.volume_serial_number, info.file_id);
            }
            // Filesystems without FILE_ID_INFO can supply the older file index and serial.
            let mut fallback = FileInformation::default();
            if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut fallback) } != 0 {
                let index = (u128::from(fallback.file_high) << 32) | u128::from(fallback.file_low);
                if index != 0 {
                    return Identity::FileId(u64::from(fallback.volume), index.to_le_bytes());
                }
            }
        }
        Identity::Path(path.to_path_buf())
    }
}

#[cfg(not(windows))]
mod platform {
    use super::Identity;
    use std::path::{Path, PathBuf};

    pub fn system_roots() -> Vec<PathBuf> {
        Vec::new()
    }

    pub fn is_local(path: &Path) -> bool {
        path.is_absolute()
    }

    pub fn file_identity(path: &Path) -> Identity {
        Identity::Path(path.to_path_buf())
    }
}

use platform::is_local;
pub use platform::{file_identity, system_roots};

#[cfg(test)]
mod tests {
    use super::*;

    fn create_git(project: &Path) {
        fs::create_dir_all(project.join(".git/objects")).unwrap();
        fs::create_dir_all(project.join(".git/refs")).unwrap();
        fs::write(project.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    }

    fn create_skill(path: &Path) {
        fs::create_dir_all(path).unwrap();
        fs::write(
            path.join("SKILL.md"),
            "---\nname: sample\ndescription: >\n  A test skill.\n---\n",
        )
        .unwrap();
    }

    #[test]
    fn shared_user_markdown_is_scoped_to_the_agent_and_source_root() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path();
        let root = home.join(".agents/skills");
        fs::create_dir_all(home.join(".codex")).unwrap();
        fs::create_dir_all(home.join(".opencode")).unwrap();
        create_skill(&root.join("sample"));
        fs::create_dir_all(root.join("group")).unwrap();
        fs::write(root.join("README.md"), "docs").unwrap();
        fs::write(root.join("notes.md"), "docs").unwrap();
        let flat = "---\nname: review\ndescription: Review code\n---\n";
        fs::write(root.join("review.md"), flat).unwrap();
        fs::write(root.join("group/review.md"), flat).unwrap();
        let mut found = BTreeMap::new();
        scan(
            vec![],
            home.to_path_buf(),
            &AtomicBool::new(false),
            |event| {
                if let ScanEvent::Skill(skill) = event
                    && skill.path.starts_with(&root)
                {
                    found.insert(skill.path.clone(), skill);
                }
            },
        );
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(found[&root.join("review.md")].agents, ["OpenCode"]);
        let shared = &found[&root.join("sample")];
        for agent in ["OpenCode", "Codex"] {
            assert!(shared.agents.iter().any(|name| name == agent));
        }
    }

    #[test]
    fn user_directory_named_skill_md_is_only_an_issue() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join(".agents/skills");
        fs::create_dir_all(root.join("fake/SKILL.md")).unwrap();
        fs::create_dir_all(root.join("malformed")).unwrap();
        fs::write(root.join("malformed/SKILL.md"), "No header").unwrap();
        let mut found = Vec::new();
        let mut issues = Vec::new();
        scan(
            vec![],
            temp.path().to_path_buf(),
            &AtomicBool::new(false),
            |event| match event {
                ScanEvent::Skill(skill) if skill.path.starts_with(&root) => found.push(skill),
                ScanEvent::Issue(issue) => issues.push(issue),
                _ => {}
            },
        );
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].path, root.join("malformed"));
        assert!(found[0].managed);
        assert!(
            issues
                .iter()
                .any(|issue| issue.contains("fake") && issue.contains("SKILL.md"))
        );
    }

    #[test]
    fn yaml_block_separators_are_description_text() {
        for ending in ["\n", "\r\n"] {
            for (style, expected) in [("|", "start\n---\n...\nend"), (">", "start --- ... end")] {
                let text = format!(
                    "---\nname: sample\ndescription: {style}\n  start\n  ---\n  ...\n  end\n---\nBody"
                ).replace('\n', ending);
                assert_eq!(frontmatter(&text).unwrap().1, expected);
            }
        }
    }

    #[test]
    fn keeps_independent_copies_and_rejects_non_git_project() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        let non_project = temp.path().join("other");
        let home = temp.path().join("home");
        create_git(&project);
        fs::create_dir_all(home.join(".codex")).unwrap();
        create_skill(&project.join(".agents/skills/sample"));
        create_skill(&non_project.join(".agents/skills/sample"));
        create_skill(&home.join(".agents/skills/sample"));
        let mut found = Vec::new();
        scan(
            vec![temp.path().to_path_buf()],
            home,
            &AtomicBool::new(false),
            |event| {
                if let ScanEvent::Skill(skill) = event {
                    found.push(skill);
                }
            },
        );
        assert_eq!(found.len(), 2);
        assert_ne!(found[0].identity, found[1].identity);
        assert_eq!(found[0].project, None);
        assert_eq!(found[1].project.as_deref(), Some(project.as_path()));
        assert_eq!(found[1].description, "A test skill.");
        assert!(found[1].agents.contains(&"Codex".to_owned()));
    }

    #[test]
    fn project_inventory_requires_a_skill_document_in_an_installation_location() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        let home = temp.path().join("home");
        create_git(&project);
        create_skill(&project.join(".windsurf/skills/installed"));
        create_skill(&project.join("skills/source-only"));
        fs::create_dir_all(project.join(".claude/commands")).unwrap();
        fs::write(project.join(".claude/commands/review.md"), "A command.").unwrap();
        fs::create_dir_all(project.join("agent/skills")).unwrap();
        fs::write(
            project.join("agent/skills/README.md"),
            "An ordinary document.",
        )
        .unwrap();
        fs::create_dir_all(project.join(".windsurf/skills/directory/SKILL.md")).unwrap();
        let malformed = project.join(".windsurf/skills/malformed");
        fs::create_dir_all(&malformed).unwrap();
        fs::write(malformed.join("SKILL.md"), "No frontmatter.").unwrap();

        let mut found = BTreeMap::new();
        let mut issues = Vec::new();
        scan(
            vec![project.clone()],
            home,
            &AtomicBool::new(false),
            |event| match event {
                ScanEvent::Skill(skill) if skill.project.is_some() => {
                    found.insert(skill.path.clone(), skill);
                }
                ScanEvent::Issue(issue) => issues.push(issue),
                _ => {}
            },
        );
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(!found[&project.join(".windsurf/skills/installed")].managed);
        assert!(found[&malformed].managed);
        assert!(
            issues
                .iter()
                .any(|issue| issue.contains("Missing or invalid skill header"))
        );
    }

    #[test]
    fn finds_gitfile_for_linked_worktree() {
        let temp = tempfile::tempdir().unwrap();
        let main = temp.path().join("main");
        let project = temp.path().join("project");
        create_git(&main);
        let metadata = main.join(".git/worktrees/project");
        fs::create_dir_all(&metadata).unwrap();
        fs::write(metadata.join("HEAD"), "ref: refs/heads/project\n").unwrap();
        fs::write(metadata.join("commondir"), "../..\n").unwrap();
        fs::create_dir_all(&project).unwrap();
        fs::write(
            project.join(".git"),
            "gitdir: ../main/.git/worktrees/project\n",
        )
        .unwrap();
        assert!(valid_work_tree(&project).unwrap());
    }

    #[test]
    fn discovers_a_configured_local_source_without_claiming_control() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        let home = temp.path().join("home");
        create_git(&project);
        let local = project.join("extra skills/sample");
        create_skill(&local);
        fs::write(
            project.join("opencode.jsonc"),
            r#"{
                "skills": [
                    "https://example.invalid/skills",
                    /* project local */ "./extra skills",
                ],
            }"#,
        )
        .unwrap();
        let mut found = Vec::new();
        scan(vec![project], home, &AtomicBool::new(false), |event| {
            if let ScanEvent::Skill(skill) = event {
                found.push(skill);
            }
        });
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, local);
        assert_eq!(found[0].agents, ["OpenCode"]);
        assert!(found[0].managed);
    }

    #[test]
    fn identifies_account_synced_claude_skill() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().to_path_buf();
        create_skill(&home.join(".claude/skills/synced/sample"));
        let mut found = Vec::new();
        scan(Vec::new(), home, &AtomicBool::new(false), |event| {
            if let ScanEvent::Skill(skill) = event {
                found.push(skill);
            }
        });
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].controller, "Agent account sync");
        assert!(found[0].managed);
    }

    #[cfg(windows)]
    #[test]
    fn groups_a_junction_with_its_target_and_marks_a_linked_parent() {
        use std::process::Command;

        fn junction(path: &Path, target: &Path) {
            let result = Command::new("cmd.exe")
                .args(["/D", "/C", "mklink", "/J"])
                .arg(path)
                .arg(target)
                .output()
                .unwrap();
            assert!(result.status.success(), "{result:?}");
        }

        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        let canonical = home.join(".agents").join("skills").join("sample");
        let alias = home.join(".claude").join("skills").join("sample");
        let parent_alias = home.join(".cursor").join("skills");
        create_skill(&canonical);
        fs::create_dir_all(alias.parent().unwrap()).unwrap();
        fs::create_dir_all(parent_alias.parent().unwrap()).unwrap();
        junction(&alias, &canonical);
        junction(&parent_alias, canonical.parent().unwrap());
        let mut found = Vec::new();
        scan(Vec::new(), home, &AtomicBool::new(false), |event| {
            if let ScanEvent::Skill(skill) = event {
                if skill.name == "sample" {
                    found.push(skill);
                }
            }
        });
        assert_eq!(found.len(), 3);
        assert!(
            found
                .windows(2)
                .all(|pair| pair[0].identity == pair[1].identity)
        );
        let find = |path| found.iter().find(|skill| skill.path == path).unwrap();
        assert!(!find(canonical).linked);
        assert!(find(alias).linked);
        assert!(find(parent_alias.join("sample")).aliased_ancestor);
    }

    #[test]
    fn coverage_matches_reference_table() {
        let expected: HashSet<_> = include_str!("../docs/research/coverage.md")
            .lines()
            .filter(|line| line.starts_with("| ") && line.contains('`'))
            .map(|line| {
                line.split('|')
                    .skip(1)
                    .take(4)
                    .map(|cell| cell.trim().trim_matches('`'))
                    .collect::<Vec<_>>()
            })
            .collect();
        let actual: HashSet<_> = rules()
            .map(|rule| vec![rule.name, rule.id, rule.project, rule.user])
            .collect();
        assert_eq!(actual, expected);
        assert_eq!(actual.len(), 79);
        assert_eq!(agent_names().len(), 78);
    }

    #[test]
    fn reads_every_catalog_project_destination() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        let home = temp.path().join("home");
        create_git(&project);
        // The shared directory needs separate evidence of the reader. Use the
        // markers from the pinned catalog alongside agent-specific skill paths.
        for marker in [
            ".amp",
            ".gemini/antigravity",
            ".gemini/antigravity-cli",
            ".cline",
            ".codex",
            ".cursor",
            ".deepagents",
            ".dexto",
            ".factory",
            ".firebender",
            ".fx",
            ".gemini/skills",
            ".copilot",
            ".goose",
            ".kilo",
            ".kimi-code",
            ".loaf",
            ".opencode",
            ".pi/agent",
            ".sarvam",
            ".warp",
            ".zed",
            ".zencoder",
        ] {
            fs::create_dir_all(home.join(marker)).unwrap();
        }
        for marker in [".replit", "promptscript.yaml"] {
            fs::write(project.join(marker), "").unwrap();
        }
        fs::create_dir(project.join(".openclaw")).unwrap();
        let catalog: Vec<_> = rules().filter(|rule| rule.id != "universal").collect();
        for rule in &catalog {
            create_skill(&project.join(rule.project).join("example"));
        }
        let mut discovered = HashSet::new();
        scan(vec![project], home, &AtomicBool::new(false), |event| {
            if let ScanEvent::Skill(skill) = event {
                for agent in skill.agents {
                    discovered.insert((agent, skill.path.clone()));
                }
            }
        });
        assert_eq!(catalog.len(), 78);
        for rule in catalog {
            let path = temp
                .path()
                .join("project")
                .join(rule.project)
                .join("example");
            assert!(
                discovered.contains(&(rule.name.to_owned(), path)),
                "{} did not find its catalog skill",
                rule.name
            );
        }
    }

    #[test]
    fn shared_skill_needs_agent_evidence_and_stays_in_all_installations() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        let skills = home.join(".agents/skills");
        create_skill(&skills.join("sample"));
        let collect = || {
            let mut found = Vec::new();
            scan(Vec::new(), home.clone(), &AtomicBool::new(false), |event| {
                if let ScanEvent::Skill(skill) = event {
                    if skill.path.starts_with(&skills) {
                        found.push(skill);
                    }
                }
            });
            found
        };
        let first = collect();
        assert_eq!(first.len(), 1);
        assert!(!first[0].agents.iter().any(|name| name == "Cline"));
        fs::create_dir_all(home.join(".cline")).unwrap();
        let next = collect();
        assert_eq!(next.len(), 1);
        assert!(next[0].agents.iter().any(|name| name == "Cline"));
    }
}
