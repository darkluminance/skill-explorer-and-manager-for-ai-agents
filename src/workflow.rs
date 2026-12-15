use std::{
    collections::BTreeSet,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};

use crate::{
    inventory::{self, Skill},
    operations::{self, Edit, Plan},
    sources,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Update,
    Remove,
    Delete,
}

pub struct AffectedPath {
    pub path: PathBuf,
    pub agents: Vec<String>,
    pub effect: &'static str,
}

pub struct Preview {
    pub action: Action,
    pub title: String,
    pub lines: Vec<String>,
    pub affected: Vec<AffectedPath>,
    pub diff: Vec<String>,
    pub blocker: Option<String>,
    pub plan: Option<Plan>,
    stash_plan: Option<Plan>,
    observed: Vec<(PathBuf, inventory::Identity)>,
    _update: Option<sources::Update>,
    _lock: Option<sources::LockEdit>,
}

impl Preview {
    pub fn can_stash(&self) -> bool {
        self.stash_plan.is_some()
    }

    pub fn accept_stash(&mut self) -> bool {
        let Some(mut plan) = self.stash_plan.take() else {
            return false;
        };
        plan.describe("Updated after stashing local edits".to_owned(), false);
        self.plan = Some(plan);
        self.blocker = None;
        self.title = "Stash local changes and update".to_owned();
        true
    }

    pub fn apply(mut self) -> Result<String> {
        let plan = self
            .plan
            .take()
            .context("This preview has no change to apply.")?;
        for (path, identity) in &self.observed {
            ensure!(
                inventory::file_identity(path) == *identity,
                "An agent entry changed. Scan again. {}",
                path.display()
            );
        }
        operations::apply(plan)
    }
}

pub fn removable_entry<'a>(entries: &'a [Skill], agent: &str) -> Option<&'a Skill> {
    let mut matches = entries
        .iter()
        .filter(|entry| entry.agents.iter().any(|a| a == agent));
    let entry = matches.next()?;
    (matches.next().is_none()
        && entry.agents.len() == 1
        && !entry.managed
        && (entry.linked || entries.len() == 1)
        && !entry.aliased_ancestor)
        .then_some(entry)
}

pub fn preview(
    store: &Path,
    home: &Path,
    all: &[Skill],
    entries: &[Skill],
    agent: Option<&str>,
    action: Action,
) -> Result<Preview> {
    let first = entries.first().context("The installation is missing")?;
    let direct = entries
        .iter()
        .find(|entry| !entry.linked && !entry.aliased_ancestor);
    let skill = direct.unwrap_or(first);
    ensure!(
        !entries.iter().any(|entry| entry.managed),
        "Use the controller shown in the installation details."
    );
    let mut update = None;
    let mut lock = None;
    let mut lines = Vec::new();
    let mut edits = Vec::new();
    let title = match action {
        Action::Remove => {
            let entry = agent
                .and_then(|agent| removable_entry(entries, agent))
                .context("Select an agent with independent access to this installation.")?;
            ensure!(
                entry.path.canonicalize()? == skill.target.canonicalize()?,
                "The link target changed. Scan again."
            );
            edits.push(Edit {
                path: entry.path.clone(),
                replacement: None,
            });
            if entry.linked {
                lines.push(format!(
                    "Remove link for {}. The target stays at {}.",
                    entry.agents[0],
                    skill.target.display()
                ));
            } else {
                lock = removal_record(store, home, all, skill)?;
                lines.push(format!(
                    "Move the private copy for {} to recovery storage.",
                    entry.agents[0]
                ));
            }
            format!("Remove access to {}", skill.name)
        }
        Action::Delete | Action::Update => {
            ensure!(
                direct.is_some(),
                "Find the target in a recognized skill folder before changing it."
            );
            let target = &skill.target;
            if matches!(action, Action::Update) {
                update = Some(sources::prepare_update(
                    target,
                    skill.project.as_deref(),
                    home,
                    &store.join("preview"),
                )?);
                let candidate = update.as_ref().unwrap();
                lines.push(format!(
                    "Source {} at {}",
                    candidate.source, candidate.revision
                ));
                if candidate.changes.is_empty() {
                    if candidate.has_local_changes {
                        lines.push("The update check kept your local edits.".into());
                    }
                    return Ok(Preview {
                        action,
                        title: format!("{} is up to date", skill.name),
                        lines,
                        affected: Vec::new(),
                        diff: Vec::new(),
                        blocker: None,
                        plan: None,
                        stash_plan: None,
                        observed: Vec::new(),
                        _update: update,
                        _lock: None,
                    });
                }
                edits.push(Edit {
                    path: target.clone(),
                    replacement: Some(candidate.staged.clone()),
                });
            } else {
                let paths = entries
                    .iter()
                    .filter(|entry| entry.linked && !entry.aliased_ancestor)
                    .map(|entry| entry.path.clone())
                    .chain([skill.path.clone()])
                    .collect::<BTreeSet<_>>();
                for path in paths {
                    ensure!(
                        path.canonicalize()? == target.canonicalize()?,
                        "An entry changed. Scan again."
                    );
                    edits.push(Edit {
                        path,
                        replacement: None,
                    });
                }
                lock = removal_record(store, home, all, skill)?;
            }
            for entry in entries {
                lines.push(format!(
                    "{} · {}",
                    entry.agents.join(", "),
                    entry.path.display()
                ));
            }
            if matches!(action, Action::Update) {
                format!("Update {}", skill.name)
            } else {
                format!("Delete {} for all agents", skill.name)
            }
        }
    };
    let lock_edit = update
        .as_ref()
        .and_then(|u| u.lock_edit.as_ref())
        .or(lock.as_ref());
    if let Some(edit) = lock_edit {
        lines.push(format!(
            "Update installation record at {}",
            edit.path.display()
        ));
        edits.push(Edit {
            path: edit.path.clone(),
            replacement: Some(edit.staged.clone()),
        });
    }
    let mut affected = Vec::new();
    for entry in entries {
        let effect = if action == Action::Update {
            "Updates"
        } else if edits.iter().any(|edit| edit.path == entry.path) {
            if entry.linked {
                "Unlink"
            } else {
                "Move to Recovery"
            }
        } else if action == Action::Delete {
            "Target removed"
        } else {
            "Unchanged"
        };
        affected.push(AffectedPath {
            path: entry.path.clone(),
            agents: entry.agents.clone(),
            effect,
        });
    }
    let mut copies = BTreeSet::new();
    for entry in all.iter().filter(|entry| {
        entry.identity != skill.identity && entry.name.eq_ignore_ascii_case(&skill.name)
    }) {
        if copies.insert(entry.target.clone()) {
            affected.push(AffectedPath {
                path: entry.target.clone(),
                agents: entry.agents.clone(),
                effect: "Unchanged copy",
            });
        }
    }
    if let Some(edit) = lock_edit {
        affected.push(AffectedPath {
            path: edit.path.clone(),
            agents: Vec::new(),
            effect: "Update installation record",
        });
    }
    lines.extend(edits.iter().map(|edit| {
        format!(
            "{} {}",
            if edit.replacement.is_some() {
                "Replace"
            } else {
                "Move to recovery"
            },
            edit.path.display()
        )
    }));
    let mut plan = operations::prepare(store, edits)?;
    let link_only = action == Action::Remove
        && agent
            .and_then(|agent| removable_entry(entries, agent))
            .is_some_and(|entry| entry.linked);
    plan.describe(title.clone(), link_only);
    if let Some(candidate) = &update {
        ensure!(
            plan.before(&skill.target) == Some(candidate.expected_target.as_str()),
            "The installation changed. Prepare the update again."
        );
    }
    if let Some(edit) = lock_edit {
        ensure!(
            plan.before(&edit.path) == Some(edit.expected.as_str()),
            "The installation record changed. Prepare the preview again."
        );
    }
    let diff = update
        .as_ref()
        .map(|candidate| candidate.changes.clone())
        .unwrap_or_default();
    let blocker = update
        .as_ref()
        .and_then(|candidate| candidate.blocked.clone());
    let (plan, stash_plan) = if blocker.is_some() {
        (None, Some(plan))
    } else {
        (Some(plan), None)
    };
    lines.extend(diff.iter().cloned());
    Ok(Preview {
        action,
        title,
        lines,
        affected,
        diff,
        blocker,
        plan,
        stash_plan,
        observed: entries
            .iter()
            .map(|entry| (entry.path.clone(), entry.identity.clone()))
            .collect(),
        _update: update,
        _lock: lock,
    })
}

fn removal_record(
    store: &Path,
    home: &Path,
    all: &[Skill],
    skill: &Skill,
) -> Result<Option<sources::LockEdit>> {
    let lock = sources::prepare_remove_lock(
        &skill.target,
        skill.project.as_deref(),
        home,
        &store.join("preview"),
    )?;
    if lock.is_some() {
        ensure!(
            !all.iter().any(|candidate| {
                candidate.identity != skill.identity
                    && candidate.project == skill.project
                    && candidate.path.file_name() == skill.path.file_name()
            }),
            "Another copy could use this installation record. Deletion would change its record."
        );
    }
    Ok(lock)
}

pub fn group(entries: &[Skill], indices: &[usize]) -> Vec<Skill> {
    indices
        .iter()
        .map(|&index| entries[index].clone())
        .collect()
}

pub fn describe(skill: &Skill, home: &Path) -> Result<(String, Vec<String>)> {
    let target = skill.target.canonicalize()?;
    let path = skill.skill_file.canonicalize()?;
    ensure!(
        path.starts_with(&target),
        "The skill document moved outside the installation."
    );
    let mut lines = vec![format!("Controller: {}", skill.controller)];
    let source = match sources::recorded_source(&target, skill.project.as_deref(), home) {
        Ok(Some(source)) => format!("Recorded source: {source}"),
        Ok(None) => "There is no supported installation source record.".into(),
        Err(error) => format!("Source record: {error:#}"),
    };
    lines.push(source);
    let mut text = String::new();
    let mut file = File::open(path)?.take(2 * 1024 * 1024);
    file.read_to_string(&mut text)?;
    if file.limit() == 0 {
        lines.push("Showing the first 2 MiB.".into());
    }
    lines.push(String::new());
    lines.extend(text.lines().map(str::to_owned));
    Ok((skill.name.clone(), lines))
}

pub fn app_paths() -> Result<(PathBuf, PathBuf)> {
    let home = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .context("USERPROFILE is unavailable")?;
    let local = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join("AppData/Local"));
    Ok((home, local.join("Skill Explorer")))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::inventory::ScanEvent;
    use std::{fs, process::Command, sync::atomic::AtomicBool};

    fn fixture_skill(path: &Path) {
        fs::create_dir_all(path).unwrap();
        fs::write(
            path.join("SKILL.md"),
            "---\nname: review\ndescription: Review a change.\n---\nReview it.\n",
        )
        .unwrap();
    }

    fn junction(link: &Path, target: &Path) {
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        let status = Command::new("cmd.exe")
            .args(["/D", "/C", "mklink", "/J"])
            .arg(link.components().collect::<PathBuf>())
            .arg(target.components().collect::<PathBuf>())
            .output()
            .unwrap();
        assert!(
            status.status.success(),
            "{}",
            String::from_utf8_lossy(&status.stderr)
        );
    }

    fn scan(home: &Path, projects: &Path) -> Vec<Skill> {
        let mut entries = Vec::new();
        inventory::scan(
            vec![projects.into()],
            home.into(),
            &AtomicBool::new(false),
            |event| {
                if let ScanEvent::Skill(skill) = event {
                    entries.push(skill);
                }
            },
        );
        entries
    }

    #[test]
    fn removes_one_entry_and_recovers_the_shared_installation_and_record() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        let projects = root.path().join("projects");
        let store = root.path().join("recovery");
        let target = home.join(".agents/skills/review");
        let roo = home.join(".roo/skills/review");
        let windsurf = home.join(".codeium/windsurf/skills/review");
        let independent = projects.join("sample/.agents/skills/review");
        fixture_skill(&target);
        fixture_skill(&independent);
        let git = projects.join("sample/.git");
        fs::create_dir_all(git.join("objects")).unwrap();
        fs::create_dir_all(git.join("refs")).unwrap();
        fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        junction(&roo, &target);
        junction(&windsurf, &target);
        let lock = home.join(".agents/.skill-lock.json");
        let initial = r#"{"version":3,"skills":{"review":{"source":"owner/repo","sourceType":"github"},"other":{"source":"owner/other"}}}"#;
        fs::write(&lock, initial).unwrap();
        let all = scan(&home, &projects);
        let identity = inventory::file_identity(&target);
        let shared = all
            .iter()
            .filter(|entry| entry.identity == identity)
            .cloned()
            .collect::<Vec<_>>();
        assert_eq!(shared.len(), 3, "{shared:?}");
        assert!(all.iter().any(|entry| entry.path == independent));
        let remove = preview(
            &store,
            &home,
            &all,
            &shared,
            Some("Windsurf"),
            Action::Remove,
        )
        .unwrap();
        assert!(windsurf.exists());
        let id = remove.apply().unwrap();
        assert!(roo.exists() && !windsurf.exists() && target.exists());
        assert_eq!(fs::read_to_string(&lock).unwrap(), initial);
        operations::restore(&store, &id).unwrap();
        let delete = preview(&store, &home, &all, &shared, None, Action::Delete).unwrap();
        let id = delete.apply().unwrap();
        assert!(!roo.exists() && !windsurf.exists() && !target.exists());
        assert!(independent.exists());
        let remaining: serde_json::Value =
            serde_json::from_slice(&fs::read(&lock).unwrap()).unwrap();
        assert!(remaining["skills"]["review"].is_null());
        assert_eq!(remaining["skills"]["other"]["source"], "owner/other");
        operations::restore(&store, &id).unwrap();
        assert!(roo.exists() && windsurf.exists() && target.exists() && independent.exists());
        assert_eq!(fs::read_to_string(&lock).unwrap(), initial);

        let link_snapshot = preview(
            &store,
            &home,
            &all,
            &shared,
            Some("Roo Code"),
            Action::Remove,
        )
        .unwrap()
        .apply()
        .unwrap();
        // The target is available during the first restore preview.
        operations::inspect_restore(&store, &link_snapshot).unwrap();

        let without_roo = scan(&home, &projects);
        let remaining = without_roo
            .iter()
            .filter(|entry| entry.identity == identity)
            .cloned()
            .collect::<Vec<_>>();
        let target_snapshot = preview(
            &store,
            &home,
            &without_roo,
            &remaining,
            None,
            Action::Delete,
        )
        .unwrap()
        .apply()
        .unwrap();
        let check = operations::inspect_restore(&store, &link_snapshot);
        assert!(
            matches!(check, Err(error) if error.to_string().contains("Restore the installation"))
        );
        let apply = operations::restore(&store, &link_snapshot);
        assert!(
            matches!(apply, Err(error) if error.to_string().contains("Restore the installation"))
        );
        assert!(fs::symlink_metadata(&roo).is_err());
        operations::restore(&store, &target_snapshot).unwrap();
        operations::restore(&store, &link_snapshot).unwrap();
        assert_eq!(roo.canonicalize().unwrap(), target.canonicalize().unwrap());
        assert_eq!(
            fs::read(roo.join("SKILL.md")).unwrap(),
            fs::read(target.join("SKILL.md")).unwrap()
        );
    }
}
