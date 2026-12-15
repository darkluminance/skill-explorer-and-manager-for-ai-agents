use std::{
    collections::{BTreeMap, BTreeSet},
    io::Write,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use gpui::{prelude::*, *};

use crate::{
    inventory::{self, Identity, ScanEvent, Skill, VolumeSnapshot},
    operations::{self, HistoryEntry},
    workflow::{self, Action, Preview},
};

mod decision_design;
mod inventory_design;
mod shell;
mod theme;

use theme::*;

actions!(
    explorer,
    [
        Tab,
        PreviousTab,
        Search,
        Escape,
        Rescan,
        ToggleRail,
        PreviewRemoval
    ]
);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Inventory,
    Details,
    History,
    Issues,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    All,
    User,
    Project,
}

enum ScanMessage {
    Cached(Vec<Skill>),
    Event(ScanEvent),
    Finished {
        roots: Vec<PathBuf>,
        stable: VolumeSnapshot,
    },
}

pub struct Explorer {
    paths: Option<(PathBuf, PathBuf)>,
    roots: Vec<PathBuf>,
    root_focus: FocusHandle,
    search_focus: FocusHandle,
    list_focus: FocusHandle,
    history_focus: FocusHandle,
    stop_focus: FocusHandle,
    history_selection: usize,
    scroll: UniformListScrollHandle,
    entries: Vec<Skill>,
    groups: BTreeMap<Identity, Vec<usize>>,
    visible: Vec<Identity>,
    agents: BTreeMap<String, usize>,
    selected: Option<Identity>,
    agent: Option<String>,
    scope: Scope,
    drives: BTreeSet<String>,
    drive: Option<String>,
    query: String,
    search_selected: bool,
    issues: Vec<String>,
    issue_count: usize,
    offline: BTreeMap<Identity, Vec<Skill>>,
    scan: Option<Arc<AtomicBool>>,
    visited: usize,
    scanning_path: Option<PathBuf>,
    complete: bool,
    page: Page,
    busy: bool,
    status: String,
    history: Vec<HistoryEntry>,
    preview: Option<Preview>,
    preview_action: Option<Action>,
    installation_status: BTreeMap<Identity, &'static str>,
    change_error: Option<String>,
    decision_generation: u64,
    inspected_document: Option<(String, Vec<String>)>,
    detail_error: Option<String>,
    restore: Option<usize>,
    restore_inspection: Option<operations::RestoreInspection>,
    restore_resolution: Option<operations::RestoreResolution>,
    restore_conflict: Option<String>,
    restore_diff: bool,
    decision_diff: bool,
    decision_local_diff: bool,
    inspect_fixture_snapshot: bool,
    compact: bool,
    collapsed: Option<bool>,
    appearance: Appearance,
}

impl Explorer {
    pub fn new(roots: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let paths = workflow::app_paths();
        let appearance = paths
            .as_ref()
            .map(|(_, store)| Appearance::load(store))
            .unwrap_or(Appearance::System);
        let inspect_fixture_snapshot = cfg!(debug_assertions)
            && !roots.is_empty()
            && std::env::var_os("SKILL_EXPLORER_TEST_RECOVERY").is_some();
        let status = paths
            .as_ref()
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        let mut view = Self {
            paths: paths.ok().map(|(home, store)| {
                let store = if roots.is_empty() {
                    store
                } else {
                    store.join("Scoped scan")
                };
                (home, store)
            }),
            roots,
            root_focus: cx.focus_handle(),
            search_focus: cx.focus_handle().tab_stop(true),
            list_focus: cx.focus_handle().tab_stop(true),
            history_focus: cx.focus_handle().tab_stop(true),
            stop_focus: cx.focus_handle().tab_stop(true),
            history_selection: 0,
            scroll: UniformListScrollHandle::new(),
            entries: Vec::new(),
            groups: BTreeMap::new(),
            visible: Vec::new(),
            agents: BTreeMap::new(),
            selected: None,
            agent: None,
            scope: Scope::All,
            drives: BTreeSet::new(),
            drive: None,
            query: String::new(),
            search_selected: false,
            issues: Vec::new(),
            issue_count: 0,
            offline: BTreeMap::new(),
            scan: None,
            visited: 0,
            scanning_path: None,
            complete: false,
            page: if inspect_fixture_snapshot {
                Page::History
            } else {
                Page::Inventory
            },
            busy: false,
            status,
            history: Vec::new(),
            preview: None,
            preview_action: None,
            installation_status: BTreeMap::new(),
            change_error: None,
            decision_generation: 0,
            inspected_document: None,
            detail_error: None,
            restore: None,
            restore_inspection: None,
            restore_resolution: None,
            restore_conflict: None,
            restore_diff: false,
            decision_diff: false,
            decision_local_diff: false,
            inspect_fixture_snapshot,
            compact: false,
            collapsed: None,
            appearance,
        };
        view.start_scan(cx);
        view.recover(cx);
        window.focus(&view.root_focus, cx);
        view
    }

    fn start_scan(&mut self, cx: &mut Context<Self>) {
        let Some((home, store)) = self.paths.clone() else {
            return;
        };
        if let Some(cancel) = self.scan.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        for (target, indices) in &self.groups {
            let cached = self.offline.entry(target.clone()).or_default();
            for entry in workflow::group(&self.entries, indices) {
                cached.retain(|old| !inventory::same_cached_entry(old, &entry));
                cached.push(entry);
            }
        }
        self.groups.clear();
        self.entries.clear();
        self.agents.clear();
        self.installation_status.clear();
        self.visited = 0;
        self.scanning_path = None;
        self.issues.clear();
        self.issue_count = 0;
        self.complete = false;
        let cancel = Arc::new(AtomicBool::new(false));
        self.scan = Some(cancel.clone());
        let (tx, rx) = async_channel::bounded(512);
        let stop = cancel.clone();
        let cache = store.join("inventory-v3.json");
        let saved_cache = cache.clone();
        let scan_roots = self.roots.clone();
        cx.background_spawn(async move {
            let roots = if scan_roots.is_empty() {
                inventory::system_roots()
            } else {
                scan_roots
            };
            if let Ok(saved) = std::fs::File::open(cache).and_then(|file| {
                if file.metadata()?.len() > 64 * 1024 * 1024 {
                    return Err(std::io::Error::other("Inventory cache exceeds size limit."));
                }
                serde_json::from_reader::<_, Vec<Skill>>(std::io::BufReader::new(file))
                    .map_err(std::io::Error::other)
            }) {
                let _ = tx.send_blocking(ScanMessage::Cached(saved));
            }
            let initial_volumes = VolumeSnapshot::capture(&roots, &home);
            inventory::scan(roots.clone(), home.clone(), &stop, |event| {
                if tx.send_blocking(ScanMessage::Event(event)).is_err() {
                    stop.store(true, Ordering::Relaxed);
                }
            });
            if !stop.load(Ordering::Relaxed) {
                let stable =
                    initial_volumes.unchanged_with(&VolumeSnapshot::capture(&roots, &home));
                let _ = tx.send_blocking(ScanMessage::Finished { roots, stable });
            }
        })
        .detach();

        cx.spawn(async move |view, cx| {
            while let Ok(first) = rx.recv().await {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(65))
                    .await;
                let result = view.update(cx, |this, cx| {
                    if !this
                        .scan
                        .as_ref()
                        .is_some_and(|current| Arc::ptr_eq(current, &cancel))
                    {
                        return false;
                    }
                    for event in std::iter::once(first)
                        .chain(std::iter::from_fn(|| rx.try_recv().ok()).take(511))
                    {
                        match event {
                            ScanMessage::Cached(entries) => {
                                if this.offline.is_empty() {
                                    for entry in entries {
                                        this.offline
                                            .entry(entry.identity.clone())
                                            .or_default()
                                            .push(entry);
                                    }
                                }
                            }
                            ScanMessage::Event(ScanEvent::Skill(skill)) => this.add_skill(skill),
                            ScanMessage::Event(ScanEvent::Progress { visited, path }) => {
                                this.visited = visited;
                                this.scanning_path = path;
                            }
                            ScanMessage::Event(ScanEvent::OmittedIssues(count)) => {
                                this.issue_count += count
                            }
                            ScanMessage::Event(ScanEvent::Issue(issue)) => {
                                this.issue_count += 1;
                                if this.issues.len() < 1000 {
                                    this.issues.push(issue);
                                }
                            }
                            ScanMessage::Finished { roots, stable } => {
                                this.finish_scan(&roots, &stable);
                            }
                        }
                    }
                    this.filter();
                    cx.notify();
                    true
                });
                if !result.unwrap_or(false) {
                    return;
                }
            }
            let _ = view.update(cx, |this, cx| {
                if this
                    .scan
                    .as_ref()
                    .is_some_and(|current| Arc::ptr_eq(current, &cancel))
                {
                    this.scan = None;
                    if this
                        .agent
                        .as_ref()
                        .is_some_and(|agent| !this.sidebar_agents().contains_key(agent))
                    {
                        this.agent = None;
                    }
                    if this.complete {
                        let rows = this
                            .entries
                            .iter()
                            .chain(this.offline.values().flatten())
                            .cloned()
                            .collect::<Vec<_>>();
                        cx.background_spawn(async move {
                            save_cache(&saved_cache, &rows).ok();
                        })
                        .detach();
                    }
                    this.filter();
                    cx.notify();
                }
            });
        })
        .detach();
        self.filter();
        cx.notify();
    }

    fn add_skill(&mut self, skill: Skill) {
        self.drives.extend(drive_name(&skill.path));
        let known = self.groups.get(&skill.identity);
        for agent in skill.agents.iter().collect::<BTreeSet<_>>() {
            if !known.is_some_and(|indices| {
                indices
                    .iter()
                    .any(|&index| self.entries[index].agents.contains(agent))
            }) {
                *self.agents.entry(agent.clone()).or_default() += 1;
            }
        }
        if let Some(cached) = self.offline.get_mut(&skill.identity) {
            cached.retain(|entry| !inventory::same_cached_entry(entry, &skill));
            if cached.is_empty() {
                self.offline.remove(&skill.identity);
            }
        }
        self.groups
            .entry(skill.identity.clone())
            .or_default()
            .push(self.entries.len());
        self.entries.push(skill);
    }

    fn finish_scan(&mut self, roots: &[PathBuf], stable: &VolumeSnapshot) {
        self.offline.retain(|_, entries| {
            entries.retain(|entry| !stable.covers(entry));
            !entries.is_empty()
        });
        if self
            .entries
            .iter()
            .any(|entry| stable.became_unavailable(entry))
        {
            self.groups.clear();
            self.agents.clear();
            for entry in std::mem::take(&mut self.entries) {
                if stable.became_unavailable(&entry) {
                    let cached = self.offline.entry(entry.identity.clone()).or_default();
                    cached.retain(|old| !inventory::same_cached_entry(old, &entry));
                    cached.push(entry);
                } else {
                    self.add_skill(entry);
                }
            }
        }
        self.drives = roots
            .iter()
            .filter_map(|root| drive_name(root))
            .chain(
                self.entries
                    .iter()
                    .chain(self.offline.values().flatten())
                    .filter_map(|entry| drive_name(&entry.path)),
            )
            .collect();
        self.complete = true;
    }

    fn matches(&self, skill: &Skill, query: &str) -> bool {
        self.agent
            .as_ref()
            .is_none_or(|agent| skill.agents.contains(agent))
            && self
                .drive
                .as_ref()
                .is_none_or(|drive| drive_name(&skill.path).as_ref() == Some(drive))
            && match self.scope {
                Scope::All => true,
                Scope::User => skill.project.is_none(),
                Scope::Project => skill.project.is_some(),
            }
            && (query.is_empty()
                || skill.name.to_lowercase().contains(query)
                || skill.description.to_lowercase().contains(query)
                || skill.search_text.contains(query)
                || skill.path.to_string_lossy().to_lowercase().contains(query))
    }

    fn sidebar_agents(&self) -> BTreeMap<String, usize> {
        let mut agents = self.agents.clone();
        for (identity, entries) in &self.offline {
            for agent in entries
                .iter()
                .flat_map(|entry| &entry.agents)
                .collect::<BTreeSet<_>>()
            {
                let already_counted = self.groups.get(identity).is_some_and(|indices| {
                    indices
                        .iter()
                        .any(|&index| self.entries[index].agents.contains(agent))
                });
                if !already_counted {
                    *agents.entry(agent.clone()).or_default() += 1;
                }
            }
        }
        agents
    }

    fn visible_agent_count(&self) -> usize {
        let query = self.query.trim().to_lowercase();
        self.entries
            .iter()
            .chain(self.offline.values().flatten())
            .filter(|entry| self.matches(entry, &query))
            .flat_map(|entry| &entry.agents)
            .filter(|agent| self.agent.as_ref().is_none_or(|active| active == *agent))
            .collect::<BTreeSet<_>>()
            .len()
    }

    fn filter(&mut self) {
        let query = self.query.trim().to_lowercase();
        self.visible = self
            .groups
            .iter()
            .filter(|(_, indices)| {
                indices
                    .iter()
                    .any(|&i| self.matches(&self.entries[i], &query))
            })
            .map(|(target, _)| target.clone())
            .chain(
                self.offline
                    .iter()
                    .filter(|(identity, entries)| {
                        let live_matches = self.groups.get(*identity).is_some_and(|indices| {
                            indices
                                .iter()
                                .any(|&i| self.matches(&self.entries[i], &query))
                        });
                        !live_matches && entries.iter().any(|e| self.matches(e, &query))
                    })
                    .map(|(target, _)| target.clone()),
            )
            .collect();
        let groups = &self.groups;
        let entries = &self.entries;
        let offline = &self.offline;
        self.visible.sort_by_cached_key(|key| {
            let row = groups
                .get(key)
                .map(|indices| &entries[indices[0]])
                .or_else(|| offline.get(key).and_then(|rows| rows.first()));
            row.map(|entry| {
                (
                    entry.name.to_lowercase(),
                    entry.project.is_some(),
                    entry.path.clone(),
                )
            })
        });
        if !self
            .selected
            .as_ref()
            .is_some_and(|key| self.visible.contains(key))
        {
            self.selected = self.visible.first().cloned();
        }
    }

    fn selected_entries(&self) -> Vec<Skill> {
        let Some(key) = &self.selected else {
            return Vec::new();
        };
        let mut live = self
            .groups
            .get(key)
            .map(|indices| workflow::group(&self.entries, indices))
            .unwrap_or_default();
        live.extend(self.offline.get(key).into_iter().flatten().cloned());
        live
    }

    fn recover(&mut self, cx: &mut Context<Self>) {
        self.perform(
            "Checking recovery history…",
            cx,
            |store| {
                operations::recover(store)?;
                Ok("Recovery history checked.".into())
            },
            false,
        );
    }

    fn perform(
        &mut self,
        status: &str,
        cx: &mut Context<Self>,
        operation: impl FnOnce(&std::path::Path) -> anyhow::Result<String> + Send + 'static,
        rescan: bool,
    ) {
        let Some((_, store)) = self.paths.clone() else {
            return;
        };
        if self.busy {
            return;
        }
        self.busy = true;
        self.status = status.into();
        let task = cx.background_spawn(async move {
            let result = operation(&store);
            (result, operations::history(&store))
        });
        cx.spawn(async move |view, cx| {
            let (result, history) = task.await;
            let _ = view.update(cx, |this, cx| {
                this.busy = false;
                this.status = result.unwrap_or_else(|e| format!("{e:#}"));
                match history {
                    Ok(history) => this.history = history,
                    Err(error) => this
                        .status
                        .push_str(&format!(" History unavailable: {error:#}")),
                }
                if std::mem::take(&mut this.inspect_fixture_snapshot) && !this.history.is_empty() {
                    this.preview_restore(0, cx);
                }
                if rescan {
                    this.start_scan(cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn prepare(&mut self, action: Action, cx: &mut Context<Self>) {
        let Some((home, store)) = self.paths.clone() else {
            return;
        };
        if self.busy || self.selected.is_none() {
            return;
        }
        self.preview_action = Some(action);
        self.preview = None;
        self.change_error = None;
        self.decision_diff = false;
        self.decision_local_diff = false;
        self.decision_generation = self.decision_generation.wrapping_add(1);
        let generation = self.decision_generation;
        if self.offline_selection() || !self.complete || !self.roots.is_empty() {
            self.change_error = Some(
                if self.offline_selection() {
                    "Reconnect the drive with an unavailable entry before making changes."
                } else if !self.roots.is_empty() {
                    "This scan was opened for read-only inspection."
                } else {
                    "Finish a scan before changing installations."
                }
                .into(),
            );
            cx.notify();
            return;
        }
        let entries = self.selected_entries();
        let identity = self.selected.clone();
        let inventory = self.entries.clone();
        let agent = self.agent.clone();
        self.busy = true;
        self.status = "Preparing change preview…".into();
        let task = cx.background_spawn(async move {
            workflow::preview(
                &store,
                &home,
                &inventory,
                &entries,
                agent.as_deref(),
                action,
            )
        });
        cx.spawn(async move |view, cx| {
            let result = task.await;
            let _ = view.update(cx, |this, cx| {
                this.busy = false;
                if this.decision_generation != generation {
                    cx.notify();
                    return;
                }
                match result {
                    Ok(preview) => {
                        if let Some(identity) = identity
                            && action == Action::Update
                        {
                            let status = if preview.can_stash() {
                                "Edited"
                            } else if preview.plan.is_none() && preview.blocker.is_none() {
                                "Up to date"
                            } else {
                                "Update available"
                            };
                            this.installation_status.insert(identity, status);
                        }
                        this.preview = Some(preview);
                        this.status.clear();
                    }
                    Err(error) => {
                        this.status.clear();
                        this.change_error = Some(format!("{error:#}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn confirm(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if let Some(resolution) = self.restore_resolution.take() {
            self.cancel_decision(cx);
            self.perform(
                "Restoring the selected snapshot…",
                cx,
                move |_| {
                    resolution
                        .apply()
                        .map(|id| format!("Restore recorded as {id}."))
                },
                true,
            );
        } else if self
            .preview
            .as_ref()
            .is_some_and(|preview| preview.plan.is_some())
        {
            let preview = self.preview.take().unwrap();
            self.cancel_decision(cx);
            self.perform(
                "Applying approved changes…",
                cx,
                move |_| {
                    preview
                        .apply()
                        .map(|id| format!("Change recorded as {id}."))
                },
                true,
            );
        } else if self
            .restore_inspection
            .as_ref()
            .is_some_and(|inspection| inspection.conflicts.is_empty())
            && let Some(index) = self.restore.take()
        {
            let id = self.history[index].id.clone();
            self.cancel_decision(cx);
            self.perform(
                "Restoring files and records…",
                cx,
                move |store| {
                    operations::restore(store, &id)?;
                    Ok(format!("Restored operation {id}."))
                },
                true,
            );
        }
    }

    fn open_details(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.page = Page::Details;
        window.focus(&self.root_focus, cx);
        self.load_document(cx);
        cx.notify();
    }

    fn select_installation(&mut self, identity: Identity, cx: &mut Context<Self>) {
        self.selected = Some(identity);
        if self.page == Page::Details {
            self.load_document(cx);
        }
        cx.notify();
    }

    fn load_document(&mut self, cx: &mut Context<Self>) {
        self.inspected_document = None;
        self.detail_error = None;
        let Some(first) = self.selected_entries().into_iter().next() else {
            return;
        };
        let Some((home, _)) = self.paths.clone() else {
            return;
        };
        let identity = first.identity.clone();
        let task = cx.background_spawn(async move { workflow::describe(&first, &home) });
        cx.spawn(async move |view, cx| {
            let result = task.await;
            let _ = view.update(cx, |this, cx| {
                if this.selected.as_ref() != Some(&identity) {
                    return;
                }
                match result {
                    Ok(document) => this.inspected_document = Some(document),
                    Err(error) => this.detail_error = Some(format!("{error:#}")),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn preview_restore(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some((_, store)) = self.paths.clone() else {
            return;
        };
        let Some(item) = self.history.get(index) else {
            return;
        };
        let id = item.id.clone();
        if self.busy {
            return;
        }
        self.busy = true;
        self.status = "Checking recovery files…".into();
        self.cancel_decision(cx);
        self.restore = Some(index);
        let generation = self.decision_generation;
        let task = cx.background_spawn(async move { operations::inspect_restore(&store, &id) });
        cx.spawn(async move |view, cx| {
            let result = task.await;
            let _ = view.update(cx, |this, cx| {
                this.busy = false;
                if this.decision_generation != generation {
                    cx.notify();
                    return;
                }
                match result {
                    Ok(inspection) => {
                        this.status.clear();
                        this.restore_inspection = Some(inspection);
                    }
                    Err(error) => {
                        this.status.clear();
                        this.restore_conflict = Some(format!("{error:#}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn search_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        match (key.modifiers.control, key.key.as_str()) {
            (true, "a") => {
                self.search_selected = !self.query.is_empty();
                cx.notify();
                return;
            }
            (true, "c" | "x") if self.search_selected => {
                cx.write_to_clipboard(ClipboardItem::new_string(self.query.clone()));
                if key.key == "c" {
                    return;
                }
                self.query.clear();
            }
            (false, "backspace" | "delete") => {
                if self.search_selected {
                    self.query.clear();
                } else if key.key == "backspace" {
                    self.query.pop();
                }
            }
            _ => {
                let text = if key.modifiers.control && key.key == "v" {
                    cx.read_from_clipboard().and_then(|clip| clip.text())
                } else if !key.modifiers.control && !key.modifiers.alt {
                    key.key_char.clone()
                } else {
                    None
                };
                let Some(text) = text else {
                    return;
                };
                if self.search_selected {
                    self.query.clear();
                }
                self.query
                    .extend(text.chars().filter(|ch| !ch.is_control()).take(512));
            }
        }
        self.search_selected = false;
        self.filter();
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    fn list_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "enter" {
            if self.selected.is_some() {
                self.open_details(window, cx);
            }
            return;
        }
        let Some(last) = self.visible.len().checked_sub(1) else {
            return;
        };
        let current = self
            .selected
            .as_ref()
            .and_then(|key| self.visible.iter().position(|target| target == key))
            .unwrap_or(0);
        let next = match event.keystroke.key.as_str() {
            "down" => (current + 1).min(last),
            "up" => current.saturating_sub(1),
            "home" => 0,
            "end" => last,
            _ => return,
        };
        self.selected = Some(self.visible[next].clone());
        self.scroll.scroll_to_item(next, ScrollStrategy::Center);
        cx.notify();
    }
}

fn heading(label: impl Into<SharedString>) -> Div {
    div()
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(tone(ACCENT))
        .child(label.into())
}

fn display_path(path: &std::path::Path) -> String {
    let text = path.display().to_string();
    if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else {
        text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned()
    }
}

impl Explorer {
    fn history_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(last) = self.history.len().checked_sub(1) else {
            return;
        };
        match event.keystroke.key.as_str() {
            "down" => self.history_selection = (self.history_selection + 1).min(last),
            "up" => self.history_selection = self.history_selection.saturating_sub(1),
            "enter" => self.preview_restore(self.history_selection.min(last), cx),
            _ => return,
        }
        cx.notify();
    }

    fn cancel_decision(&mut self, cx: &mut Context<Self>) {
        self.preview = None;
        self.preview_action = None;
        self.change_error = None;
        self.restore = None;
        self.restore_inspection = None;
        self.restore_resolution = None;
        self.restore_conflict = None;
        self.restore_diff = false;
        self.decision_diff = false;
        self.decision_local_diff = false;
        self.decision_generation = self.decision_generation.wrapping_add(1);
        cx.notify();
    }

    fn accept_stash(&mut self, cx: &mut Context<Self>) {
        if let Some(preview) = &mut self.preview {
            preview.accept_stash();
            cx.notify();
        }
    }

    fn prepare_restore_action(&mut self, mode: operations::RestoreMode, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some((_, store)) = self.paths.clone() else {
            return;
        };
        let Some(id) = self
            .restore
            .and_then(|index| self.history.get(index))
            .map(|entry| entry.id.clone())
        else {
            return;
        };
        let generation = self.decision_generation;
        self.busy = true;
        let task = cx.background_spawn(async move {
            operations::prepare_restore_resolution(&store, &id, mode)
        });
        cx.spawn(async move |view, cx| {
            let result = task.await;
            let _ = view.update(cx, |this, cx| {
                this.busy = false;
                if this.decision_generation == generation {
                    match result {
                        Ok(resolution) => this.restore_resolution = Some(resolution),
                        Err(error) => this.restore_conflict = Some(format!("{error:#}")),
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn offline_selection(&self) -> bool {
        self.selected
            .as_ref()
            .is_some_and(|key| self.offline.contains_key(key))
    }

    fn retry_offline(&mut self, cx: &mut Context<Self>) {
        self.cancel_decision(cx);
        self.page = Page::Inventory;
        self.start_scan(cx);
    }

    fn can_forget_offline(&self) -> bool {
        self.selected
            .as_ref()
            .is_some_and(|key| self.offline.contains_key(key) && !self.groups.contains_key(key))
    }

    fn forget_offline(&mut self, cx: &mut Context<Self>) {
        if !self.can_forget_offline() {
            return;
        }
        if let Some(key) = &self.selected
            && !self.groups.contains_key(key)
        {
            self.offline.remove(key);
            self.filter();
            if let Some((_, store)) = &self.paths {
                let cache = store.join("inventory-v3.json");
                let rows = self
                    .entries
                    .iter()
                    .chain(self.offline.values().flatten())
                    .cloned()
                    .collect::<Vec<_>>();
                cx.background_spawn(async move {
                    save_cache(&cache, &rows).ok();
                })
                .detach();
            }
        }
        self.cancel_decision(cx);
    }
}

fn drive_name(path: &std::path::Path) -> Option<String> {
    use std::path::{Component, Prefix};
    match path.components().next()? {
        Component::Prefix(prefix) => match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
                Some(format!("{}:", char::from(letter.to_ascii_uppercase())))
            }
            _ => None,
        },
        _ => None,
    }
}

fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    enabled: bool,
    cx: &Context<Explorer>,
    action: impl Fn(&mut Explorer, &mut Window, &mut Context<Explorer>) + Copy + 'static,
) -> Stateful<Div> {
    button_with_colors(id, label, enabled, cx, action, None)
}

fn button_with_colors(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    enabled: bool,
    cx: &Context<Explorer>,
    action: impl Fn(&mut Explorer, &mut Window, &mut Context<Explorer>) + Copy + 'static,
    filled: Option<(Rgba, Rgba)>,
) -> Stateful<Div> {
    let label = label.into();
    let filled = filled.filter(|_| enabled);
    let background = filled.map_or(tone(PANEL), |colors| colors.0);
    let foreground = filled.map_or(tone(if enabled { TEXT } else { MUTED }), |colors| colors.1);
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .tab_stop(enabled)
        .border_1()
        .border_color(filled.map_or(tone(BORDER), |colors| colors.0))
        .rounded_md()
        .px_3()
        .py_1()
        .bg(background)
        .text_sm()
        .text_color(foreground)
        .child(label)
        .when(enabled, |button| {
            button
                .cursor_pointer()
                .hover(move |style| {
                    style.bg(if filled.is_some() {
                        background.opacity(0.84)
                    } else {
                        tone(ACTIVE)
                    })
                })
                .focus(move |style| {
                    style.border_2().border_color(tone(if filled.is_some() {
                        TEXT
                    } else {
                        ACCENT
                    }))
                })
                .on_click(cx.listener(move |this, _, window, cx| action(this, window, cx)))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                        action(this, window, cx);
                        cx.stop_propagation();
                    }
                }))
        })
}

impl Render for Explorer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.render_app(window, cx)
    }
}

impl Explorer {
    fn render_issues(&self) -> AnyElement {
        div()
            .id("scan-issues")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_5()
            .flex()
            .flex_col()
            .gap_2()
            .child(heading("Scan issues"))
            .when(self.issues.is_empty(), |page| {
                page.child("The scanner has reported no access or discovery errors.")
            })
            .when(self.issue_count > self.issues.len(), |page| {
                page.child(format!("Showing the first {} issues.", self.issues.len()))
            })
            .children(
                self.issues
                    .iter()
                    .map(|issue| div().text_sm().text_color(tone(MUTED)).child(issue.clone())),
            )
            .into_any_element()
    }
}

fn save_cache(path: &std::path::Path, rows: &[Skill]) -> anyhow::Result<()> {
    let directory = path
        .parent()
        .expect("Cache is stored in the app data directory.");
    std::fs::create_dir_all(directory)?;
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    serde_json::to_writer(&mut file, rows)?;
    file.flush()?;
    file.persist(path)?;
    Ok(())
}
