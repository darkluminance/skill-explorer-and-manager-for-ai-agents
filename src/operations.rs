use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fmt,
    fs::{self, File, Metadata, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Edit {
    pub path: PathBuf,
    pub replacement: Option<PathBuf>,
}

#[derive(Debug)]
pub struct Plan {
    store: PathBuf,
    edits: Vec<Edit>,
    expected: Vec<Expected>,
    label: Option<String>,
    link_only: bool,
    restore_links: bool,
}

impl Plan {
    pub fn describe(&mut self, label: String, link_only: bool) {
        self.label = Some(label);
        self.link_only = link_only;
    }

    pub fn before(&self, path: &Path) -> Option<&str> {
        self.edits
            .iter()
            .position(|edit| edit.path == path)
            .and_then(|index| self.expected[index].before.as_ref())
            .map(|state| state.digest.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Identity {
    volume: u64,
    file: [u8; 16],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct State {
    identity: Identity,
    digest: String,
}

#[derive(Debug)]
struct Expected {
    parent: Identity,
    location: PathBuf,
    before: Option<State>,
    replacement: Option<State>,
}

#[derive(Debug, Serialize, Deserialize)]
struct RecordedEdit {
    path: PathBuf,
    parent: Identity,
    backup: PathBuf,
    staged: PathBuf,
    before: Option<State>,
    after: Option<State>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Record {
    edits: Vec<RecordedEdit>,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    link_only: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Interrupted,
    Applied,
    Restored,
    RolledBack,
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}",
            match self {
                Self::Interrupted => "Interrupted",
                Self::Applied => "Available to restore",
                Self::Restored => "Restored",
                Self::RolledBack => "Rolled back",
            }
        )
    }
}

#[derive(Debug)]
pub struct HistoryEntry {
    pub id: String,
    pub status: Status,
    pub paths: Vec<PathBuf>,
    pub recovery_locations: Vec<PathBuf>,
    pub label: Option<String>,
    pub link_only: bool,
    pub created: Option<SystemTime>,
    pub bytes: u64,
}

pub fn fingerprint(path: &Path) -> Result<Option<String>> {
    state(path).map(|value| value.map(|state| state.digest))
}

pub fn prepare(store: &Path, edits: Vec<Edit>) -> Result<Plan> {
    prepare_edits(store, edits, false)
}

fn prepare_edits(store: &Path, edits: Vec<Edit>, restore_links: bool) -> Result<Plan> {
    ensure!(
        store.is_absolute(),
        "The recovery store must be an absolute path."
    );
    ensure!(!edits.is_empty(), "The operation has no changes.");
    let mut expected: Vec<Expected> = Vec::with_capacity(edits.len());
    for edit in &edits {
        ensure!(edit.path.is_absolute(), "The edit path must be absolute.");
        let leaf = edit
            .path
            .file_name()
            .context("The edit has no file name.")?;
        let parent_path = edit.path.parent().context("The edit has no parent.")?;
        let parent = safe_directory(parent_path)?;
        let location = parent.join(leaf);
        ensure!(
            !overlaps(&location, store),
            "The recovery store overlaps an edit."
        );
        for previous in &expected {
            ensure!(
                !overlaps(&location, &previous.location),
                "The operation contains duplicate or nested paths."
            );
        }
        let before = state(&location)?;
        let replacement = edit
            .replacement
            .as_ref()
            .map(|path| {
                ensure!(path.is_absolute(), "The replacement path must be absolute.");
                for edit in &edits {
                    ensure!(
                        !overlaps(path, &edit.path),
                        "A replacement overlaps an edit path."
                    );
                }
                let metadata = fs::symlink_metadata(path)?;
                ensure!(
                    restore_links || !is_link(&metadata),
                    "A replacement cannot be a link."
                );
                state(path)?.context("The replacement has disappeared.")
            })
            .transpose()?;
        ensure!(
            before.is_some() || replacement.is_some(),
            "The path to remove has disappeared."
        );
        expected.push(Expected {
            parent: identity(&parent)?,
            location,
            before,
            replacement,
        });
    }
    Ok(Plan {
        store: store.to_owned(),
        edits,
        expected,
        label: None,
        link_only: false,
        restore_links,
    })
}

pub fn apply(plan: Plan) -> Result<String> {
    let store = open_store(&plan.store)?;
    let _lock = lock(&store)?;
    recover_locked(&store)?;
    check_plan(&plan)?;
    let id = Uuid::new_v4().to_string();
    let transaction = store.join(&id);
    fs::create_dir(&transaction)?;
    let record = stage(&store, &transaction, &plan)?;
    write_new(
        &transaction.join("manifest.json"),
        &serde_json::to_vec(&record)?,
    )?;
    check_plan(&plan)?;
    mark(&transaction, "intent")?;
    let result = install(&record).and_then(|()| mark(&transaction, "applied"));
    if let Err(error) = result {
        return match undo(&record).and_then(|()| mark(&transaction, "rolled-back")) {
            Ok(()) => Err(error).context("The operation rolled back."),
            Err(recovery) => bail!("{error:#}. Recovery remains pending for {id}. {recovery:#}"),
        };
    }
    Ok(id)
}

pub fn history(store: &Path) -> Result<Vec<HistoryEntry>> {
    if !store.try_exists()? {
        return Ok(Vec::new());
    }
    let store = safe_directory(store)?;
    let _lock = lock(&store)?;
    let mut history = Vec::new();
    for (id, transaction) in transactions(&store)? {
        let Some(status) = status(&transaction)? else {
            continue;
        };
        let record = read_record(&transaction)?;
        let created = fs::metadata(transaction.join("intent"))
            .and_then(|meta| meta.modified())
            .ok();
        let bytes = record
            .edits
            .iter()
            .flat_map(|edit| [&edit.backup, &edit.staged])
            .map(|path| stored_size(path))
            .fold(0_u64, u64::saturating_add);
        history.push(HistoryEntry {
            id,
            status,
            paths: record.edits.iter().map(|edit| edit.path.clone()).collect(),
            recovery_locations: record
                .edits
                .iter()
                .filter(|edit| edit.before.is_some())
                .map(|edit| edit.backup.clone())
                .collect(),
            label: record.label,
            link_only: record.link_only,
            created,
            bytes,
        });
    }
    history.sort_by_key(|entry| std::cmp::Reverse(entry.created));
    Ok(history)
}

fn with_restore_record<T>(
    store: &Path,
    id: &str,
    action: impl FnOnce(&Path, &Record) -> Result<T>,
) -> Result<T> {
    ensure!(valid_id(id), "Invalid operation identifier.");
    let store = safe_directory(store)?;
    let _lock = lock(&store)?;
    let transaction = store.join(id);
    safe_directory(&transaction)?;
    ensure!(
        status(&transaction)? == Some(Status::Applied),
        "This operation is unavailable to restore."
    );
    let record = read_record(&transaction)?;
    for edit in &record.edits {
        check_parent(edit)?;
        ensure!(
            state(&edit.path)? == edit.after && state(&edit.backup)? == edit.before,
            "Restore conflict. A file changed after the approved operation. {}",
            edit.path.display()
        );
    }
    check_undo(&record)?;
    check_record_link_targets(&record)?;
    action(&transaction, &record)
}

pub struct RestoreConflict {
    pub path: PathBuf,
    pub saved_digest: Option<String>,
    pub current_digest: Option<String>,
    pub diff: Vec<String>,
}

pub struct RestoreInspection {
    pub paths: Vec<PathBuf>,
    pub conflicts: Vec<RestoreConflict>,
    pub can_copy: bool,
    pub can_overwrite: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RestoreMode {
    SideBySide,
    Overwrite,
}

pub struct RestoreResolution {
    pub paths: Vec<PathBuf>,
    pub mode: RestoreMode,
    plan: Plan,
}

impl RestoreResolution {
    pub fn apply(self) -> Result<String> {
        apply(self.plan)
    }
}

fn with_saved_record<T>(
    store: &Path,
    id: &str,
    inspect: impl FnOnce(&Path, &Record, Vec<Option<State>>) -> Result<T>,
) -> Result<T> {
    ensure!(valid_id(id), "Invalid operation identifier.");
    let store = safe_directory(store)?;
    let _lock = lock(&store)?;
    let transaction = store.join(id);
    safe_directory(&transaction)?;
    ensure!(
        status(&transaction)? == Some(Status::Applied),
        "This operation is unavailable to restore."
    );
    let record = read_record(&transaction)?;
    let current = record
        .edits
        .iter()
        .map(|edit| {
            check_parent(edit)?;
            ensure!(
                state(&edit.backup)? == edit.before,
                "Saved files are missing or changed. {}",
                edit.backup.display()
            );
            state(&edit.path)
        })
        .collect::<Result<Vec<_>>>()?;
    inspect(&store, &record, current)
}

pub fn inspect_restore(store: &Path, id: &str) -> Result<RestoreInspection> {
    with_saved_record(store, id, |_, record, current| {
        check_record_link_targets(record)?;
        let changes_needed = record.edits.iter().zip(&current).any(|(edit, current)| {
            current.as_ref().map(|state| &state.digest)
                != edit.before.as_ref().map(|state| &state.digest)
        });
        let conflicts: Vec<_> = record
            .edits
            .iter()
            .zip(current)
            .filter_map(|(edit, current)| {
                (current != edit.after).then(|| RestoreConflict {
                    path: edit.path.clone(),
                    saved_digest: edit.before.as_ref().map(|state| state.digest.clone()),
                    current_digest: current.as_ref().map(|state| state.digest.clone()),
                    diff: restore_diff(&edit.path, &edit.backup),
                })
            })
            .collect();
        Ok(RestoreInspection {
            paths: record.edits.iter().map(|edit| edit.path.clone()).collect(),
            can_copy: record.edits.iter().any(side_by_side_eligible),
            can_overwrite: !conflicts.is_empty() && changes_needed,
            conflicts,
        })
    })
}

fn side_by_side_eligible(edit: &RecordedEdit) -> bool {
    let name = edit.path.file_name().map(|name| name.to_string_lossy());
    edit.before.is_some()
        && !name.is_some_and(|name| {
            name.eq_ignore_ascii_case("skills-lock.json")
                || name.eq_ignore_ascii_case(".skill-lock.json")
        })
        && fs::symlink_metadata(&edit.backup).is_ok_and(|metadata| !is_link(&metadata))
}

pub fn prepare_restore_resolution(
    store: &Path,
    id: &str,
    mode: RestoreMode,
) -> Result<RestoreResolution> {
    with_saved_record(store, id, |store, record, current| {
        if mode == RestoreMode::Overwrite {
            check_record_link_targets(record)?;
        }
        let copy_directory = if mode == RestoreMode::SideBySide {
            let mut name = store
                .file_name()
                .context("The recovery store has no name.")?
                .to_os_string();
            name.push(" copies");
            let path = store.with_file_name(name);
            match fs::create_dir(&path) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => {
                    return Err(error).context("Cannot create the recovery copies folder.");
                }
            }
            Some(safe_directory(&path)?)
        } else {
            None
        };
        let mut edits = Vec::new();
        let mut expected = Vec::new();
        let mut expected_backups = Vec::new();
        let suffix = Uuid::new_v4().simple().to_string();
        for (edit, current) in record.edits.iter().zip(current) {
            let (path, before) = match mode {
                RestoreMode::SideBySide if side_by_side_eligible(edit) => {
                    let original_name = edit
                        .path
                        .file_name()
                        .context("The saved path has no name.")?;
                    let mut name = original_name.to_os_string();
                    name.push(format!(".recovered-{}", &suffix[..8]));
                    (
                        copy_directory
                            .as_ref()
                            .context("The recovery copies folder is missing.")?
                            .join(name),
                        None,
                    )
                }
                RestoreMode::SideBySide => continue,
                RestoreMode::Overwrite => {
                    if current.as_ref().map(|state| &state.digest)
                        == edit.before.as_ref().map(|state| &state.digest)
                    {
                        continue;
                    }
                    (edit.path.clone(), current)
                }
            };
            edits.push(Edit {
                path,
                replacement: edit.before.as_ref().map(|_| edit.backup.clone()),
            });
            expected.push(before);
            expected_backups.push(edit.before.clone());
        }
        let paths = edits.iter().map(|edit| edit.path.clone()).collect();
        let mut plan = prepare_edits(store, edits, true)?;
        ensure!(
            plan.expected
                .iter()
                .map(|edit| &edit.before)
                .eq(expected.iter()),
            "A destination changed while preparing recovery. Review it again."
        );
        ensure!(
            plan.expected
                .iter()
                .map(|edit| &edit.replacement)
                .eq(expected_backups.iter()),
            "A saved file changed while preparing recovery. Review it again."
        );
        plan.describe(
            match mode {
                RestoreMode::SideBySide => "Restored as side-by-side copy",
                RestoreMode::Overwrite => "Restored with a new snapshot",
            }
            .to_owned(),
            false,
        );
        Ok(RestoreResolution { paths, mode, plan })
    })
}

fn restore_diff(current: &Path, saved: &Path) -> Vec<String> {
    fn compared_text(path: &Path) -> Option<String> {
        use std::io::Read;
        let metadata = match fs::symlink_metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Some(String::new()),
            Err(_) => return None,
        };
        if is_link(&metadata) {
            return None;
        }
        let file = if metadata.is_dir() {
            path.join("SKILL.md")
        } else {
            path.to_owned()
        };
        let metadata = fs::symlink_metadata(&file).ok()?;
        if is_link(&metadata) || !metadata.is_file() || metadata.len() > 64 * 1024 {
            return None;
        }
        let mut text = String::new();
        let mut reader = File::open(file).ok()?.take(64 * 1024 + 1);
        reader.read_to_string(&mut text).ok()?;
        (reader.limit() != 0).then_some(text)
    }
    let (Some(current), Some(saved)) = (compared_text(current), compared_text(saved)) else {
        return Vec::new();
    };
    similar::TextDiff::configure()
        .timeout(std::time::Duration::from_millis(500))
        .diff_lines(&current, &saved)
        .unified_diff()
        .header("Current disk", "Saved snapshot")
        .to_string()
        .lines()
        .take(1000)
        .map(str::to_owned)
        .collect()
}

pub fn restore(store: &Path, id: &str) -> Result<()> {
    with_restore_record(store, id, |transaction, record| {
        mark(transaction, "restoring")?;
        undo(record)?;
        mark(transaction, "restored")
    })
}

pub fn recover(store: &Path) -> Result<()> {
    if !store.try_exists()? {
        return Ok(());
    }
    let store = safe_directory(store)?;
    let _lock = lock(&store)?;
    recover_locked(&store)
}

fn recover_locked(store: &Path) -> Result<()> {
    for (id, transaction) in transactions(store)? {
        if status(&transaction)? == Some(Status::Interrupted) {
            let record = read_record(&transaction)?;
            undo(&record).with_context(|| format!("Recovery remains pending for {id}."))?;
            let marker = if transaction.join("restoring").try_exists()? {
                "restored"
            } else {
                "rolled-back"
            };
            mark(&transaction, marker)?;
        }
    }
    Ok(())
}

fn stage(store: &Path, transaction: &Path, plan: &Plan) -> Result<Record> {
    let store_identity = identity(store)?;
    let mut edits = Vec::new();
    let mut external_directories = std::collections::HashMap::<u64, PathBuf>::new();
    for (index, (edit, expected)) in plan.edits.iter().zip(&plan.expected).enumerate() {
        let parent = expected.location.parent().context("Invalid parent.")?;
        let directory = if expected.parent.volume == store_identity.volume {
            transaction.to_owned()
        } else if let Some(directory) = external_directories.get(&expected.parent.volume) {
            directory.clone()
        } else {
            let root = volume_root(parent)?.join(".skill-explorer-recovery");
            let root = open_store(&root)?;
            let directory = root.join(transaction.file_name().context("Invalid operation ID.")?);
            fs::create_dir(&directory)?;
            external_directories.insert(expected.parent.volume, directory.clone());
            directory
        };
        ensure!(
            !overlaps(&directory, &expected.location),
            "The edit overlaps recovery storage."
        );
        ensure!(
            identity(&directory)?.volume == expected.parent.volume,
            "Recovery storage must be on the same volume as the edit."
        );
        let backup = directory.join(format!("{index}.original"));
        let staged = directory.join(format!("{index}.replacement"));
        let after = if let Some(source) = &edit.replacement {
            copy_staged(source, &staged, plan.restore_links)?;
            let copied = state(&staged)?.context("Staged replacement is missing.")?;
            ensure!(
                expected.replacement.as_ref().map(|item| &item.digest) == Some(&copied.digest),
                "Replacement files changed while staging."
            );
            Some(copied)
        } else {
            None
        };
        edits.push(RecordedEdit {
            path: expected.location.clone(),
            parent: expected.parent.clone(),
            backup,
            staged,
            before: expected.before.clone(),
            after,
        });
    }
    Ok(Record {
        edits,
        label: plan.label.clone(),
        link_only: plan.link_only,
    })
}

fn check_plan(plan: &Plan) -> Result<()> {
    for (edit, expected) in plan.edits.iter().zip(&plan.expected) {
        let parent = safe_directory(edit.path.parent().context("Invalid parent.")?)?;
        ensure!(
            parent.join(edit.path.file_name().context("Invalid file name.")?) == expected.location
                && identity(&parent)? == expected.parent
                && state(&expected.location)? == expected.before,
            "The installation changed after preview. Preview it again. {}",
            edit.path.display()
        );
        if let Some(replacement) = &edit.replacement {
            ensure!(
                state(replacement)? == expected.replacement,
                "The replacement changed after preview."
            );
        }
    }
    if plan.restore_links {
        check_link_targets(
            plan.edits
                .iter()
                .zip(&plan.expected)
                .map(|(edit, expected)| (expected.location.as_path(), edit.replacement.as_deref())),
        )?;
    }
    Ok(())
}

fn check_record_link_targets(record: &Record) -> Result<()> {
    check_link_targets(record.edits.iter().map(|edit| {
        (
            edit.path.as_path(),
            edit.before.as_ref().map(|_| edit.backup.as_path()),
        )
    }))
}

fn check_link_targets<'a>(
    edits: impl Iterator<Item = (&'a Path, Option<&'a Path>)> + Clone,
) -> Result<()> {
    for (destination, source) in edits.clone() {
        let Some(source) = source else { continue };
        if !is_link(&fs::symlink_metadata(source)?) {
            continue;
        }
        let target = destination
            .parent()
            .context("The saved link has no parent.")?
            .join(fs::read_link(source)?);
        let resolved = target
            .parent()
            .and_then(|parent| Some(parent.canonicalize().ok()?.join(target.file_name()?)));
        // Shared deletion can save the target and its links in one snapshot.
        let target_in_snapshot = resolved.as_ref().and_then(|target| {
            edits
                .clone()
                .find(|(path, _)| comparison_path(path) == comparison_path(target))
        });
        let available = match target_in_snapshot {
            Some((_, Some(saved))) => !is_link(&fs::symlink_metadata(saved)?),
            Some((_, None)) => false,
            None => target.try_exists().with_context(|| {
                format!(
                    "Cannot access the saved link target at {}.",
                    target.display()
                )
            })?,
        };
        ensure!(
            available,
            "Restore the installation at {} before restoring its link at {}.",
            target.display(),
            destination.display(),
        );
    }
    Ok(())
}

fn check_parent(edit: &RecordedEdit) -> Result<()> {
    let parent = safe_directory(edit.path.parent().context("Invalid parent.")?)?;
    ensure!(
        identity(&parent)? == edit.parent,
        "The original directory or drive changed. {}",
        parent.display()
    );
    let recovery = safe_directory(
        edit.backup
            .parent()
            .context("Invalid recovery directory.")?,
    )?;
    ensure!(
        identity(&recovery)?.volume == edit.parent.volume,
        "The original recovery drive is unavailable."
    );
    Ok(())
}

fn install(record: &Record) -> Result<()> {
    for edit in &record.edits {
        check_parent(edit)?;
        ensure!(
            state(&edit.path)? == edit.before && state(&edit.staged)? == edit.after,
            "A file changed during the operation. {}",
            edit.path.display()
        );
        if edit.before.is_some() {
            move_new(&edit.path, &edit.backup)?;
        }
        if edit.after.is_some() {
            move_new(&edit.staged, &edit.path)?;
        }
        ensure!(
            state(&edit.path)? == edit.after && state(&edit.backup)? == edit.before,
            "The operation could not verify its changes. {}",
            edit.path.display()
        );
    }
    Ok(())
}

fn check_undo(record: &Record) -> Result<()> {
    for edit in &record.edits {
        check_parent(edit)?;
        let current = state(&edit.path)?;
        let backup = state(&edit.backup)?;
        if current == edit.before && backup.is_none() {
            continue;
        }
        ensure!(
            backup == edit.before && (current.is_none() || current == edit.after),
            "Recovery conflict. A file has changed or a recovery copy is missing. {}",
            edit.path.display()
        );
        if current.is_some() {
            ensure!(
                state(&edit.staged)?.is_none(),
                "Recovery cannot move the replacement out of the way."
            );
        }
    }
    Ok(())
}

fn undo(record: &Record) -> Result<()> {
    check_undo(record)?;
    for edit in record.edits.iter().rev() {
        check_parent(edit)?;
        let current = state(&edit.path)?;
        let backup = state(&edit.backup)?;
        if current == edit.before && backup.is_none() {
            continue;
        }
        ensure!(
            backup == edit.before && (current.is_none() || current == edit.after),
            "Recovery conflict. {}",
            edit.path.display()
        );
        if current.is_some() {
            move_new(&edit.path, &edit.staged)?;
        }
        if backup.is_some() {
            move_new(&edit.backup, &edit.path)?;
        }
        ensure!(
            state(&edit.path)? == edit.before,
            "The original could not be verified. {}",
            edit.path.display()
        );
    }
    Ok(())
}

fn open_store(path: &Path) -> Result<PathBuf> {
    fs::create_dir_all(path)?;
    safe_directory(path)
}

fn safe_directory(path: &Path) -> Result<PathBuf> {
    for ancestor in path.ancestors().filter(|path| path.file_name().is_some()) {
        let metadata = fs::symlink_metadata(ancestor)
            .with_context(|| format!("Cannot access {}", ancestor.display()))?;
        ensure!(
            metadata.is_dir() && !is_link(&metadata),
            "Expected a physical directory. {}",
            ancestor.display()
        );
    }
    path.canonicalize()
        .with_context(|| format!("Cannot resolve {}", path.display()))
}

fn lock(store: &Path) -> Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(store.join("operations.lock"))?;
    fs2::FileExt::try_lock_exclusive(&file).context("Another file operation is in progress.")?;
    Ok(file)
}

fn transactions(store: &Path) -> Result<Vec<(String, PathBuf)>> {
    let mut transactions = Vec::new();
    for entry in fs::read_dir(store)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if valid_id(&name) {
            transactions.push((name, safe_directory(&entry.path())?));
        }
    }
    Ok(transactions)
}

fn valid_id(id: &str) -> bool {
    Uuid::parse_str(id).is_ok_and(|uuid| uuid.to_string() == id)
}

fn status(transaction: &Path) -> Result<Option<Status>> {
    for (marker, value) in [
        ("restored", Status::Restored),
        ("rolled-back", Status::RolledBack),
        ("restoring", Status::Interrupted),
        ("applied", Status::Applied),
        ("intent", Status::Interrupted),
    ] {
        if transaction.join(marker).try_exists()? {
            return Ok(Some(value));
        }
    }
    Ok(None)
}

fn read_record(transaction: &Path) -> Result<Record> {
    let bytes = fs::read(transaction.join("manifest.json"))?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn mark(transaction: &Path, name: &str) -> Result<()> {
    write_new(&transaction.join(name), &[])
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let temporary = path.with_file_name(Uuid::new_v4().to_string() + ".pending");
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    move_new(&temporary, path)
}

#[cfg(windows)]
fn comparison_path(path: &Path) -> PathBuf {
    PathBuf::from(
        path.to_string_lossy()
            .replace('/', "\\")
            .trim_start_matches("\\\\?\\")
            .to_lowercase(),
    )
}

#[cfg(not(windows))]
fn comparison_path(path: &Path) -> &Path {
    path
}

fn overlaps(left: &Path, right: &Path) -> bool {
    let (left, right) = (comparison_path(left), comparison_path(right));
    left.starts_with(&right) || right.starts_with(&left)
}

fn state(path: &Path) -> Result<Option<State>> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).with_context(|| format!("Cannot read {}", path.display())),
    };
    let physical = identity(path)?;
    let mut hash = Sha256::new();
    hash_entry(path, &metadata, &mut hash)?;
    ensure!(
        identity(path)? == physical,
        "The file changed while it was being read. {}",
        path.display()
    );
    Ok(Some(State {
        identity: physical,
        digest: format!("{:x}", hash.finalize()),
    }))
}

fn hash_entry(path: &Path, metadata: &Metadata, hash: &mut Sha256) -> Result<()> {
    if is_link(metadata) {
        hash.update(b"L");
        hash_field(hash, fs::read_link(path)?.as_os_str().as_encoded_bytes());
        return Ok(());
    }
    if metadata.is_dir() {
        hash.update(b"D");
        for entry in children(path)? {
            hash_field(hash, entry.file_name().as_encoded_bytes());
            hash_entry(&entry.path(), &fs::symlink_metadata(entry.path())?, hash)?;
        }
        hash.update(b"E");
        return Ok(());
    }
    ensure!(
        metadata.is_file(),
        "Unsupported file type. {}",
        path.display()
    );
    hash.update(b"F");
    let mut file = File::open(path)?;
    let expected = file.metadata()?;
    hash.update(expected.len().to_le_bytes());
    let read = io::copy(&mut file, hash)?;
    let actual = file.metadata()?;
    ensure!(
        expected.len() == actual.len()
            && expected.len() == read
            && expected.modified()? == actual.modified()?,
        "The file changed while it was being read. {}",
        path.display()
    );
    Ok(())
}

fn hash_field(hash: &mut Sha256, bytes: &[u8]) {
    hash.update((bytes.len() as u64).to_le_bytes());
    hash.update(bytes);
}

fn children(path: &Path) -> Result<Vec<fs::DirEntry>> {
    let mut entries = fs::read_dir(path)?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    Ok(entries)
}

fn stored_size(path: &Path) -> u64 {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return 0;
    };
    if is_link(&metadata) || !metadata.is_dir() {
        return metadata.len();
    }
    children(path)
        .unwrap_or_default()
        .iter()
        .map(|entry| stored_size(&entry.path()))
        .fold(0, u64::saturating_add)
}

fn copy_staged(source: &Path, destination: &Path, restore_links: bool) -> Result<()> {
    let metadata = fs::symlink_metadata(source)?;
    if is_link(&metadata) {
        ensure!(
            restore_links,
            "A replacement contains a link or reparse point. {}",
            source.display()
        );
        return copy_saved_link(source, destination);
    }
    if metadata.is_dir() {
        fs::create_dir(destination)?;
        for entry in children(source)? {
            copy_staged(
                &entry.path(),
                &destination.join(entry.file_name()),
                restore_links,
            )?;
        }
    } else {
        ensure!(
            metadata.is_file(),
            "The replacement contains an unsupported file."
        );
        let mut input = File::open(source)?;
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(destination)?;
        io::copy(&mut input, &mut output)?;
        output.sync_all()?;
    }
    #[cfg(unix)]
    if metadata.is_dir() {
        File::open(destination)?.sync_all()?;
    }
    Ok(())
}

#[cfg(unix)]
fn is_link(metadata: &Metadata) -> bool {
    metadata.file_type().is_symlink()
}

#[cfg(unix)]
fn copy_saved_link(source: &Path, destination: &Path) -> Result<()> {
    std::os::unix::fs::symlink(fs::read_link(source)?, destination)?;
    Ok(())
}

#[cfg(windows)]
fn is_link(metadata: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    metadata.file_attributes() & 0x400 != 0
}

#[cfg(unix)]
fn identity(path: &Path) -> Result<Identity> {
    use std::os::unix::fs::MetadataExt;
    let metadata = fs::symlink_metadata(path)?;
    Ok(Identity {
        volume: metadata.dev(),
        file: u128::from(metadata.ino()).to_le_bytes(),
    })
}

#[cfg(unix)]
fn volume_root(path: &Path) -> Result<PathBuf> {
    let volume = identity(path)?.volume;
    let mut root = path;
    for parent in path.ancestors().skip(1) {
        if identity(parent)?.volume != volume {
            break;
        }
        root = parent;
    }
    Ok(root.to_owned())
}

#[cfg(unix)]
fn move_new(source: &Path, destination: &Path) -> Result<()> {
    ensure!(
        fs::symlink_metadata(destination)
            .is_err_and(|error| error.kind() == io::ErrorKind::NotFound),
        "The destination already exists or is unavailable. {}",
        destination.display()
    );
    fs::rename(source, destination)?;
    for path in [source, destination] {
        File::open(path.parent().context("Missing parent.")?)?.sync_all()?;
    }
    Ok(())
}

#[cfg(windows)]
use windows::{copy_saved_link, identity, move_new, volume_root};

#[cfg(windows)]
mod windows {
    use super::*;
    use std::{
        ffi::OsString,
        os::windows::{
            ffi::{OsStrExt, OsStringExt},
            fs::OpenOptionsExt,
            io::AsRawHandle,
        },
    };

    // Field order and widths match Win32 BY_HANDLE_FILE_INFORMATION.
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

    #[repr(C)]
    #[derive(Default)]
    struct FileIdInformation {
        volume: u64,
        file: [u8; 16],
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileInformationByHandle(
            handle: *mut std::ffi::c_void,
            result: *mut FileInformation,
        ) -> i32;
        fn GetFileInformationByHandleEx(
            handle: *mut std::ffi::c_void,
            class: i32,
            result: *mut std::ffi::c_void,
            bytes: u32,
        ) -> i32;
        fn GetVolumePathNameW(path: *const u16, output: *mut u16, size: u32) -> i32;
        fn MoveFileExW(source: *const u16, destination: *const u16, flags: u32) -> i32;
        fn DeviceIoControl(
            handle: *mut std::ffi::c_void,
            code: u32,
            input: *const u8,
            input_len: u32,
            output: *mut u8,
            output_len: u32,
            transferred: *mut u32,
            overlapped: *mut std::ffi::c_void,
        ) -> i32;
    }

    pub(super) fn copy_saved_link(source: &Path, destination: &Path) -> Result<()> {
        const OPEN_REPARSE_POINT: u32 = 0x00200000;
        const BACKUP_SEMANTICS: u32 = 0x02000000;
        const GET_REPARSE_POINT: u32 = 0x000900A8;
        const SET_REPARSE_POINT: u32 = 0x000900A4;
        const MOUNT_POINT: u32 = 0xA0000003;
        const SYMBOLIC_LINK: u32 = 0xA000000C;
        let mut bytes = [0u8; 16 * 1024];
        let input = OpenOptions::new()
            .access_mode(0)
            .share_mode(7)
            .custom_flags(OPEN_REPARSE_POINT | BACKUP_SEMANTICS)
            .open(source)?;
        let mut size = 0;
        // The file handle and fixed buffer outlive this synchronous control call.
        let ok = unsafe {
            DeviceIoControl(
                input.as_raw_handle(),
                GET_REPARSE_POINT,
                std::ptr::null(),
                0,
                bytes.as_mut_ptr(),
                bytes.len() as u32,
                &mut size,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error()).context("Cannot read the saved link.");
        }
        let tag = u32::from_le_bytes(bytes[..4].try_into().unwrap());
        ensure!(
            (8..=bytes.len()).contains(&(size as usize))
                && matches!(tag, MOUNT_POINT | SYMBOLIC_LINK),
            "The saved entry is not a supported junction or symbolic link."
        );
        use std::os::windows::fs::MetadataExt;
        if tag == MOUNT_POINT || fs::symlink_metadata(source)?.file_attributes() & 0x10 != 0 {
            fs::create_dir(destination)?;
        } else {
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(destination)?;
        }
        let output = OpenOptions::new()
            .write(true)
            .share_mode(7)
            .custom_flags(OPEN_REPARSE_POINT | BACKUP_SEMANTICS)
            .open(destination)?;
        let mut transferred = 0;
        // Only data from the verified saved reparse point reaches the destination.
        let ok = unsafe {
            DeviceIoControl(
                output.as_raw_handle(),
                SET_REPARSE_POINT,
                bytes.as_ptr(),
                size,
                std::ptr::null_mut(),
                0,
                &mut transferred,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error()).context("Cannot recreate the saved link.");
        }
        Ok(())
    }

    fn wide(path: &Path) -> Result<Vec<u16>> {
        let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        ensure!(!wide.contains(&0), "A path contains a null character.");
        wide.push(0);
        Ok(wide)
    }

    pub(super) fn identity(path: &Path) -> Result<Identity> {
        let file = OpenOptions::new()
            .access_mode(0x80)
            .share_mode(7)
            .custom_flags(0x02000000 | 0x00200000)
            .open(path)?;
        let mut file_id = FileIdInformation::default();
        // The class value selects FILE_ID_INFO. Its buffer is valid for the call.
        let ok = unsafe {
            GetFileInformationByHandleEx(
                file.as_raw_handle(),
                18,
                std::ptr::from_mut(&mut file_id).cast(),
                std::mem::size_of::<FileIdInformation>() as u32,
            )
        };
        if ok != 0 {
            return Ok(Identity {
                volume: file_id.volume,
                file: file_id.file,
            });
        }
        // Use the older volume and file index for filesystems without FILE_ID_INFO.
        let mut result = FileInformation::default();
        // The open file and output buffer outlive the call.
        let ok = unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut result) };
        if ok == 0 {
            return Err(io::Error::last_os_error()).context("Cannot identify the file.");
        }
        Ok(Identity {
            volume: u64::from(result.volume),
            file: ((u128::from(result.file_high) << 32) | u128::from(result.file_low))
                .to_le_bytes(),
        })
    }

    pub(super) fn volume_root(path: &Path) -> Result<PathBuf> {
        let path = wide(path)?;
        let mut buffer = vec![0; 32768];
        // The input is null terminated and the output capacity is given in wide characters.
        let ok =
            unsafe { GetVolumePathNameW(path.as_ptr(), buffer.as_mut_ptr(), buffer.len() as u32) };
        if ok == 0 {
            return Err(io::Error::last_os_error()).context("Cannot find the recovery volume.");
        }
        let end = buffer
            .iter()
            .position(|&value| value == 0)
            .context("Invalid volume path.")?;
        Ok(PathBuf::from(OsString::from_wide(&buffer[..end])))
    }

    pub(super) fn move_new(source: &Path, destination: &Path) -> Result<()> {
        let source_wide = wide(source)?;
        let destination_wide = wide(destination)?;
        // Do not allow replacement of another file or a copy to another volume.
        let ok = unsafe { MoveFileExW(source_wide.as_ptr(), destination_wide.as_ptr(), 8) };
        if ok == 0 {
            return Err(io::Error::last_os_error()).with_context(|| {
                format!(
                    "Cannot move {} to {}",
                    source.display(),
                    destination.display()
                )
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_and_restores_a_directory_and_its_lock_file() -> Result<()> {
        let fixture = tempfile::tempdir()?;
        let store = fixture.path().join("history");
        let skill = fixture.path().join("skill");
        let replacement = fixture.path().join("replacement");
        let lock = fixture.path().join("skills-lock.json");
        let new_lock = fixture.path().join("proposed-lock.json");
        fs::create_dir(&skill)?;
        fs::create_dir(&replacement)?;
        fs::write(skill.join("SKILL.md"), "old")?;
        fs::write(replacement.join("SKILL.md"), "new")?;
        fs::write(&lock, "old record")?;
        fs::write(&new_lock, "new record")?;
        let original = state(&skill)?;
        let plan = prepare(
            &store,
            vec![
                Edit {
                    path: skill.clone(),
                    replacement: Some(replacement),
                },
                Edit {
                    path: lock.clone(),
                    replacement: Some(new_lock),
                },
            ],
        )?;
        assert_eq!(
            plan.before(&skill),
            original.as_ref().map(|value| value.digest.as_str())
        );
        let id = apply(plan)?;
        assert_eq!(fs::read_to_string(skill.join("SKILL.md"))?, "new");
        assert_eq!(fs::read_to_string(&lock)?, "new record");
        assert_eq!(history(&store)?[0].status, Status::Applied);
        restore(&store, &id)?;
        assert_eq!(state(&skill)?, original);
        assert_eq!(fs::read_to_string(&lock)?, "old record");
        assert_eq!(history(&store)?[0].status, Status::Restored);
        Ok(())
    }

    #[test]
    fn rejects_stale_preview_and_a_conflicting_restore() -> Result<()> {
        let fixture = tempfile::tempdir()?;
        let store = fixture.path().join("history");
        let skill = fixture.path().join("SKILL.md");
        fs::write(&skill, "original")?;
        let edit = Edit {
            path: skill.clone(),
            replacement: None,
        };
        let preview = prepare(&store, vec![edit.clone()])?;
        fs::write(&skill, "new edits")?;
        assert!(apply(preview).is_err());
        assert_eq!(fs::read_to_string(&skill)?, "new edits");
        let id = apply(prepare(&store, vec![edit])?)?;
        fs::write(&skill, "new file")?;
        assert!(restore(&store, &id).is_err());
        assert_eq!(fs::read_to_string(&skill)?, "new file");
        assert_eq!(history(&store)?[0].status, Status::Applied);
        Ok(())
    }

    #[test]
    fn compares_restore_conflicts_and_preserves_current_files_in_both_resolutions() -> Result<()> {
        let fixture = tempfile::tempdir()?;
        let store = fixture.path().join("history");
        let skill = fixture.path().join("example");
        fs::create_dir(&skill)?;
        fs::write(skill.join("SKILL.md"), "saved document")?;
        let id = apply(prepare(
            &store,
            vec![Edit {
                path: skill.clone(),
                replacement: None,
            }],
        )?)?;
        fs::create_dir(&skill)?;
        fs::write(skill.join("SKILL.md"), "current edits")?;

        let inspection = inspect_restore(&store, &id)?;
        assert!(inspection.can_copy && inspection.can_overwrite);
        assert_eq!(inspection.conflicts.len(), 1);
        let conflict = &inspection.conflicts[0];
        assert_ne!(conflict.current_digest, conflict.saved_digest);
        assert!(conflict.diff.iter().any(|line| line == "+saved document"));

        let copy = prepare_restore_resolution(&store, &id, RestoreMode::SideBySide)?;
        let new_path = copy.paths[0].clone();
        assert!(!new_path.exists());
        copy.apply()?;
        assert_eq!(
            fs::read_to_string(new_path.join("SKILL.md"))?,
            "saved document"
        );
        assert_eq!(fs::read_to_string(skill.join("SKILL.md"))?, "current edits");

        let preview = prepare_restore_resolution(&store, &id, RestoreMode::Overwrite)?;
        fs::write(skill.join("SKILL.md"), "edits after preview")?;
        assert!(preview.apply().is_err());
        let overwrite = prepare_restore_resolution(&store, &id, RestoreMode::Overwrite)?.apply()?;
        assert_eq!(
            fs::read_to_string(skill.join("SKILL.md"))?,
            "saved document"
        );
        restore(&store, &overwrite)?;
        assert_eq!(
            fs::read_to_string(skill.join("SKILL.md"))?,
            "edits after preview"
        );
        Ok(())
    }

    #[test]
    fn resumes_recovery_after_each_rename() -> Result<()> {
        for installed in [false, true] {
            let fixture = tempfile::tempdir()?;
            let store = open_store(&fixture.path().join("history"))?;
            let skill = fixture.path().join("SKILL.md");
            let replacement = fixture.path().join("replacement.md");
            fs::write(&skill, "original")?;
            fs::write(&replacement, "replacement")?;
            let original = state(&skill)?;
            let plan = prepare(
                &store,
                vec![Edit {
                    path: skill.clone(),
                    replacement: Some(replacement),
                }],
            )?;
            let transaction = store.join(Uuid::new_v4().to_string());
            fs::create_dir(&transaction)?;
            let record = stage(&store, &transaction, &plan)?;
            write_new(
                &transaction.join("manifest.json"),
                &serde_json::to_vec(&record)?,
            )?;
            mark(&transaction, "intent")?;
            let edit = &record.edits[0];
            move_new(&edit.path, &edit.backup)?;
            if installed {
                move_new(&edit.staged, &edit.path)?;
            }
            recover(&store)?;
            assert_eq!(state(&skill)?, original);
            assert_eq!(history(&store)?[0].status, Status::RolledBack);
        }
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn restores_a_junction_without_modifying_its_target() -> Result<()> {
        use std::process::Command;
        let fixture = tempfile::tempdir()?;
        let target = fixture.path().join("target");
        let junction = fixture.path().join("junction");
        let store = fixture.path().join("history");
        fs::create_dir(&target)?;
        fs::write(target.join("SKILL.md"), "original")?;
        // Use only fixture paths as literal arguments. The fixture owns both paths.
        let result = Command::new("cmd.exe")
            .args(["/D", "/C", "mklink", "/J"])
            .arg(&junction)
            .arg(&target)
            .output()?;
        ensure!(
            result.status.success(),
            "Cannot create test junction: {:?}",
            result
        );
        let original = state(&junction)?;
        let id = apply(prepare(
            &store,
            vec![Edit {
                path: junction.clone(),
                replacement: None,
            }],
        )?)?;
        assert!(!junction.exists());
        assert_eq!(fs::read_to_string(target.join("SKILL.md"))?, "original");
        restore(&store, &id)?;
        assert_eq!(state(&junction)?, original);
        assert_eq!(junction.canonicalize()?, target.canonicalize()?);

        let deleted = apply(prepare(
            &store,
            vec![Edit {
                path: junction.clone(),
                replacement: None,
            }],
        )?)?;
        fs::create_dir(&junction)?;
        fs::write(junction.join("SKILL.md"), "a newer independent copy")?;
        let inspection = inspect_restore(&store, &deleted)?;
        assert!(!inspection.can_copy);
        assert!(inspection.can_overwrite);
        let overwritten =
            prepare_restore_resolution(&store, &deleted, RestoreMode::Overwrite)?.apply()?;
        assert_eq!(junction.canonicalize()?, target.canonicalize()?);
        restore(&store, &overwritten)?;
        assert_eq!(
            fs::read_to_string(junction.join("SKILL.md"))?,
            "a newer independent copy"
        );
        assert_eq!(fs::read_to_string(target.join("SKILL.md"))?, "original");

        let installation = fixture.path().join("installation");
        fs::create_dir(&installation)?;
        fs::write(installation.join("SKILL.md"), "installation")?;
        let nested = installation.join("reference");
        let result = Command::new("cmd.exe")
            .args(["/D", "/C", "mklink", "/J"])
            .arg(&nested)
            .arg(&target)
            .output()?;
        ensure!(
            result.status.success(),
            "Cannot create nested test junction."
        );
        let deleted = apply(prepare(
            &store,
            vec![Edit {
                path: installation,
                replacement: None,
            }],
        )?)?;
        let copy = prepare_restore_resolution(&store, &deleted, RestoreMode::SideBySide)?;
        let saved = copy.paths[0].clone();
        copy.apply()?;
        assert_eq!(
            saved.join("reference").canonicalize()?,
            target.canonicalize()?
        );
        Ok(())
    }
}
