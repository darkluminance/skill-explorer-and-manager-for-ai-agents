//! Verified maintenance of Vercel-managed skill folders.

use crate::operations::fingerprint;
use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use sha2::{Digest, Sha256};
use similar::TextDiff;
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::{Builder, TempDir};

const MAX_LOCK_BYTES: u64 = 8 * 1024 * 1024;
const MAX_FILE_BYTES: usize = 16 * 1024 * 1024;
const MAX_SKILL_BYTES: usize = 64 * 1024 * 1024;
const MAX_ENTRIES: usize = 4096;
const BASELINE_HISTORY_DEPTH: usize = 128;
type Files = BTreeMap<String, Vec<u8>>;

pub struct Update {
    pub staged: PathBuf,
    pub expected_target: String,
    pub source: String,
    pub revision: String,
    pub changes: Vec<String>,
    pub has_local_changes: bool,
    pub blocked: Option<String>,
    pub lock_edit: Option<LockEdit>,
    _storage: TempDir,
}

pub struct LockEdit {
    pub path: PathBuf,
    pub staged: PathBuf,
    pub expected: String,
    _storage: TempDir,
}

struct Lock {
    path: PathBuf,
    expected: String,
    key: String,
    json: Value,
    global: bool,
}

pub fn recorded_source(
    target: &Path,
    project: Option<&Path>,
    home: &Path,
) -> Result<Option<String>> {
    Ok(find_lock(target, project, home)?.and_then(|lock| {
        let entry = lock.entry();
        let source = entry["source"].as_str()?;
        let commit = entry["commit"].as_str().filter(|value| is_sha(value));
        let reference = entry["ref"].as_str().filter(|value| !value.is_empty());
        Some(match (reference, commit) {
            (Some(reference), Some(commit)) => format!("{source} @ {reference} ({})", &commit[..8]),
            (Some(reference), None) => format!("{source} @ {reference}"),
            (None, Some(commit)) => format!("{source} @ {}", &commit[..8]),
            (None, None) => source.to_owned(),
        })
    }))
}

pub fn prepare_update(
    target: &Path,
    project: Option<&Path>,
    home: &Path,
    staging_root: &Path,
) -> Result<Update> {
    prepare_with_fetch(
        target,
        project,
        home,
        staging_root,
        |git, source, reference, depth| git.fetch(source, reference, depth),
    )
}

fn prepare_with_fetch(
    target: &Path,
    project: Option<&Path>,
    home: &Path,
    staging_root: &Path,
    fetch: impl Fn(&Git<'_>, &str, &str, usize) -> Result<()>,
) -> Result<Update> {
    let expected_target = fingerprint(target)?.context("The installation disappeared")?;
    let mut lock = find_lock(target, project, home)?
        .context("No Vercel installation record matches this folder")?;
    let entry = lock.entry();
    ensure!(
        entry["installMode"].as_str() != Some("copy")
            && entry.get("eveHash").is_none()
            && entry.get("via").is_none()
            && entry.get("subagents").is_none(),
        "This record also controls other copies or belongs to a package. Use its installer."
    );
    let source = github_source(entry)?;
    let baseline_revision = match entry.get("commit") {
        Some(_) => {
            let revision = locked_string(entry, "commit")?;
            ensure!(is_sha(revision), "The installed revision is invalid");
            Some(revision)
        }
        None if lock.global => None,
        None => bail!("The installation record has no commit"),
    };
    let recorded_hash = locked_string(
        entry,
        if lock.global {
            "skillFolderHash"
        } else {
            "computedHash"
        },
    )?;
    let git_tree_hash = lock.global && is_sha(recorded_hash);
    ensure!(
        git_tree_hash || is_sha256(recorded_hash),
        "The installation record has no supported baseline hash"
    );
    let skill_path = locked_string(entry, "skillPath")?.replace('\\', "/");
    validate_path(&skill_path)?;
    let (folder, file) = skill_path.rsplit_once('/').unwrap_or(("", &skill_path));
    ensure!(
        file.eq_ignore_ascii_case("SKILL.md"),
        "The installation record must identify SKILL.md"
    );
    let single_file = match entry.get("computedHashScope") {
        None => false,
        Some(value) if value.as_str() == Some("skill-file") => true,
        _ => bail!("The installation uses an unsupported hash scope"),
    };
    let mut installed = read_installation(target)?;
    let preserved = installed
        .extract_if(.., |path, _| excluded(path))
        .collect::<Files>();
    fs::create_dir_all(staging_root)?;
    let storage = Builder::new()
        .prefix("skill-update-")
        .tempdir_in(staging_root)?;
    let git = Git {
        store: storage.path(),
    };
    git.run(&["init", "--bare", "--template="])?;
    let requested = entry["ref"].as_str().unwrap_or("HEAD");
    validate_ref(requested)?;
    let (baseline, revision) = if let Some(baseline_revision) = baseline_revision {
        fetch(&git, &source, baseline_revision, 1)?;
        ensure!(
            git.revision()? == baseline_revision,
            "The server returned a different baseline revision"
        );
        let baseline = git.files(baseline_revision, folder, file, single_file)?;
        let actual_hash = if git_tree_hash {
            git.tree(baseline_revision, folder)?
        } else {
            portable_hash(&baseline)
        };
        ensure!(
            recorded_hash == actual_hash,
            "The baseline does not match the installation record"
        );
        fetch(&git, &source, requested, 1)?;
        (baseline, git.revision()?)
    } else {
        if !git_tree_hash {
            ensure!(
                recorded_hash == portable_hash(&installed),
                "Local files do not match the recorded baseline hash and the installation has no commit. Use the original installer to verify the baseline."
            );
        }
        fetch(&git, &source, requested, 1)?;
        let mut revision = git.revision()?;
        let baseline = if git_tree_hash {
            if git.tree(&revision, folder).ok().as_deref() != Some(recorded_hash) {
                fetch(&git, &source, requested, BASELINE_HISTORY_DEPTH)?;
                revision = git.revision()?;
            }
            let original = git.find_skill_tree(&revision, folder, recorded_hash)?;
            git.files(&original, folder, file, single_file)?
        } else {
            installed.clone()
        };
        (baseline, revision)
    };
    let mut proposed = git.files(&revision, folder, file, single_file)?;
    let original_name = skill_name(&baseline[file])?;
    ensure!(
        skill_name(&proposed[file])? == original_name,
        "The source skill changed its identity. Use its installer to migrate it."
    );
    let has_local_changes = !equivalent(&installed, &baseline);
    for (path, data) in &mut proposed {
        if let Some(existing) = installed
            .get(path)
            .filter(|old| normalized(old) == normalized(data))
        {
            data.clone_from(existing);
        }
    }
    let mut changes = if equivalent(&baseline, &proposed) {
        Vec::new()
    } else {
        diff(&installed, &proposed)?
    };
    if changes.is_empty() {
        return Ok(Update {
            staged: storage.path().join("proposed"),
            expected_target,
            source,
            revision,
            changes,
            has_local_changes,
            blocked: None,
            lock_edit: None,
            _storage: storage,
        });
    }
    if has_local_changes {
        let mut context = vec!["Local changes since the verified installation".to_owned()];
        context.extend(diff(&baseline, &installed)?);
        context.push("Upstream changes since the verified installation".to_owned());
        context.extend(diff(&baseline, &proposed)?);
        context.push("Changes applied after stashing local files".to_owned());
        context.extend(changes);
        changes = context;
    }

    let updated_hash = if git_tree_hash {
        git.tree(&revision, folder)?
    } else {
        portable_hash(&proposed)
    };
    let staged = storage.path().join("proposed");
    proposed.extend(preserved);
    write_files(&staged, &proposed)?;
    ensure!(
        fingerprint(target)?.as_deref() == Some(&expected_target),
        "The installation changed during the update check"
    );
    let global = lock.global;
    let entry = lock.entry_mut()?;
    entry["commit"] = Value::String(revision.clone());
    if global {
        entry["skillFolderHash"] = Value::String(updated_hash);
        entry["updatedAt"] = Value::String(
            time::OffsetDateTime::now_utc()
                .format(&time::format_description::well_known::Rfc3339)?,
        );
    } else {
        entry["computedHash"] = Value::String(updated_hash);
    }
    let lock_edit = lock.stage(staging_root)?;
    Ok(Update {
        staged,
        expected_target,
        source,
        revision,
        changes,
        has_local_changes,
        blocked: has_local_changes.then(|| {
            "Local edits differ from the verified installation. Stash the current files to Recovery to apply this update.".to_owned()
        }),
        lock_edit: Some(lock_edit),
        _storage: storage,
    })
}

fn skill_name(content: &[u8]) -> Result<String> {
    let text = std::str::from_utf8(content)?.trim_start_matches('\u{feff}');
    let mut lines = text.lines();
    ensure!(lines.next() == Some("---"), "SKILL.md has no YAML header");
    let mut header = String::new();
    for line in lines {
        if line == "---" {
            let data: serde_yaml::Value = serde_yaml::from_str(&header)?;
            let name = data["name"]
                .as_str()
                .filter(|value| !value.trim().is_empty());
            let description = data["description"]
                .as_str()
                .filter(|value| !value.trim().is_empty());
            ensure!(description.is_some(), "The source skill has no description");
            return Ok(name.context("The source skill has no name")?.to_owned());
        }
        header.push_str(line);
        header.push('\n');
    }
    bail!("SKILL.md has an incomplete YAML header")
}

/// Remove the record for a canonical installation after the caller has checked
/// that the delete includes all entries controlled by this record.
pub fn prepare_remove_lock(
    target: &Path,
    project: Option<&Path>,
    home: &Path,
    staging_root: &Path,
) -> Result<Option<LockEdit>> {
    let Some(mut lock) = find_lock(target, project, home)? else {
        return Ok(None);
    };
    ensure!(
        lock.entry()["installMode"].as_str() != Some("copy")
            && !["via", "subagents", "eveHash"]
                .iter()
                .any(|key| lock.entry().get(key).is_some())
            && (lock.entry().get("pluginName").is_none()
                || lock.entry()["sourceType"].as_str() == Some("github"))
            && !matches!(
                lock.entry()["sourceType"].as_str(),
                Some("node_modules" | "plugin")
            ),
        "This record also controls other copies or belongs to a package. Use its installer."
    );
    lock.json["skills"]
        .as_object_mut()
        .context("Invalid Vercel skill records")?
        .remove(&lock.key);
    Ok(Some(lock.stage(staging_root)?))
}

impl Lock {
    fn entry(&self) -> &Value {
        &self.json["skills"][&self.key]
    }

    fn entry_mut(&mut self) -> Result<&mut Value> {
        self.json["skills"]
            .get_mut(&self.key)
            .context("The skill record is missing")
    }

    fn stage(self, staging_root: &Path) -> Result<LockEdit> {
        ensure!(
            fingerprint(&self.path)?.as_deref() == Some(&self.expected),
            "The installation record changed during preview"
        );
        fs::create_dir_all(staging_root)?;
        let storage = Builder::new()
            .prefix("skill-record-")
            .tempdir_in(staging_root)?;
        let staged = storage.path().join("lock.json");
        let mut out = fs::File::create(&staged)?;
        serde_json::to_writer_pretty(&mut out, &self.json)?;
        out.write_all(b"\n")?;
        out.sync_all()?;
        Ok(LockEdit {
            path: self.path,
            staged,
            expected: self.expected,
            _storage: storage,
        })
    }
}

fn find_lock(target: &Path, project: Option<&Path>, home: &Path) -> Result<Option<Lock>> {
    let target = target.canonicalize()?;
    let global_root = home.join(".agents").join("skills");
    let local_root = project.map(|path| path.join(".agents").join("skills"));
    let canonical_project = local_root
        .as_ref()
        .and_then(|root| root.canonicalize().ok())
        .as_deref()
        == target.parent();
    let canonical_global = global_root.canonicalize().ok().as_deref() == target.parent();
    let (candidate, global, version) =
        if let Some(project) = project.filter(|_| canonical_project || !canonical_global) {
            (project.join("skills-lock.json"), false, 2)
        } else {
            let state = env::var_os("XDG_STATE_HOME").filter(|value| !value.is_empty());
            let path = state.map_or_else(
                || home.join(".agents").join(".skill-lock.json"),
                |root| PathBuf::from(root).join("skills").join(".skill-lock.json"),
            );
            ensure!(
                path.is_absolute(),
                "The global lock must have an absolute path"
            );
            (path, true, 3)
        };
    let metadata = match fs::symlink_metadata(&candidate) {
        Ok(value) => value,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    ensure!(
        metadata.is_file() && !is_reparse(&metadata),
        "The installation record is a link or special file"
    );
    ensure!(
        metadata.len() <= MAX_LOCK_BYTES,
        "The installation record exceeds the supported size"
    );
    let path = candidate.canonicalize()?;
    let expected = fingerprint(&path)?.context("The installation record disappeared")?;
    let json: Value = serde_json::from_slice(&fs::read(&path)?)?;
    let name = target
        .file_name()
        .and_then(|name| name.to_str())
        .context("The installation path is not Unicode")?;
    let skills = json["skills"]
        .as_object()
        .context("The installation record has no skill map")?;
    let mut keys = skills.keys().filter(|key| key.eq_ignore_ascii_case(name));
    let Some(key) = keys.next() else {
        return Ok(None);
    };
    ensure!(
        keys.next().is_none(),
        "Several installation records have the same name"
    );
    ensure!(
        json["version"].as_u64() == Some(version),
        "Unsupported Vercel lock version"
    );
    ensure!(skills[key].is_object(), "Invalid Vercel skill record");
    ensure!(
        canonical_project || canonical_global,
        "An installer record uses this name, but this folder is not its verified target. Use the original installer."
    );
    Ok(Some(Lock {
        path,
        expected,
        key: key.clone(),
        json,
        global,
    }))
}

fn locked_string<'a>(entry: &'a Value, key: &str) -> Result<&'a str> {
    entry[key]
        .as_str()
        .filter(|value| !value.is_empty())
        .with_context(|| format!("The installation record has no {key}"))
}

fn github_source(entry: &Value) -> Result<String> {
    ensure!(
        entry["sourceType"].as_str() == Some("github"),
        "Updates require a verified GitHub installation record"
    );
    let source = locked_string(entry, "source")?;
    let parts: Vec<_> = source.split('/').collect();
    ensure!(
        parts.len() == 2
            && parts.iter().all(|part| {
                !part.is_empty()
                    && *part != "."
                    && *part != ".."
                    && part
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b"-._".contains(&byte))
            }),
        "The GitHub repository identifier is invalid"
    );
    if let Some(url) = entry["sourceUrl"]
        .as_str()
        .filter(|value| !value.is_empty())
    {
        let prefix = format!("https://github.com/{source}");
        ensure!(
            url.eq_ignore_ascii_case(&prefix)
                || url.eq_ignore_ascii_case(&format!("{prefix}.git"))
                || url
                    .get(..prefix.len())
                    .is_some_and(|root| root.eq_ignore_ascii_case(&prefix))
                    && url.get(prefix.len()..).is_some_and(
                        |suffix| suffix.starts_with("/tree/") || suffix.starts_with("/blob/")
                    ),
            "The recorded source URL conflicts with the GitHub repository"
        );
    }
    Ok(format!("https://github.com/{source}.git"))
}

fn validate_ref(reference: &str) -> Result<()> {
    ensure!(
        !reference.is_empty()
            && !reference.starts_with('-')
            && !reference.contains("..")
            && reference
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"/._-".contains(&byte)),
        "Invalid Git ref in the installation record"
    );
    Ok(())
}

fn is_sha(value: &str) -> bool {
    value.len() == 40 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn validate_path(path: &str) -> Result<()> {
    for component in path.split('/') {
        ensure!(
            !component.is_empty()
                && !component.ends_with(['.', ' '])
                && !component
                    .chars()
                    .any(|c| c.is_control() || "\\:<>\"|?*".contains(c))
                && !component.eq_ignore_ascii_case(".git"),
            "The skill contains an unsupported path"
        );
        let stem = component
            .split('.')
            .next()
            .unwrap_or("")
            .trim_end()
            .to_ascii_uppercase();
        ensure!(
            !matches!(
                stem.as_str(),
                "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
            ) && !["COM", "LPT"]
                .iter()
                .any(
                    |prefix| stem.strip_prefix(prefix).is_some_and(|number| matches!(
                        number,
                        "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                    ))
                ),
            "The skill contains a Windows device name"
        );
    }
    Ok(())
}

fn is_reparse(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

fn excluded(path: &str) -> bool {
    let mut parts = path.split('/').peekable();
    while let Some(part) = parts.next() {
        if part == "metadata.json"
            || parts.peek().is_some() && matches!(part, ".git" | "__pycache__" | "__pypackages__")
        {
            return true;
        }
    }
    false
}

fn read_installation(root: &Path) -> Result<Files> {
    ensure!(
        !is_reparse(&fs::symlink_metadata(root)?),
        "Select the physical installation for update"
    );
    let mut files = BTreeMap::new();
    let mut bytes = 0;
    for entry in walkdir::WalkDir::new(root)
        .follow_links(false)
        .min_depth(1)
        .max_depth(33)
    {
        let entry = entry?;
        ensure!(
            entry.depth() <= 32,
            "The skill folder exceeds the supported depth"
        );
        let meta = fs::symlink_metadata(entry.path())?;
        ensure!(
            !is_reparse(&meta),
            "Installed skill contains a link or reparse point"
        );
        let path = entry
            .path()
            .strip_prefix(root)?
            .to_str()
            .context("Unsupported file name")?
            .replace('\\', "/");
        validate_path(&path)?;
        ensure!(
            !excluded(&path)
                || meta.is_file()
                    && entry.file_name() == "metadata.json"
                    && !path.rsplit_once('/').is_some_and(|(parent, _)| {
                        parent.split('/').any(|part| {
                            matches!(
                                part,
                                ".git" | "__pycache__" | "__pypackages__" | "metadata.json"
                            )
                        })
                    }),
            "The installation contains extra local files or metadata"
        );
        if meta.is_dir() {
            ensure!(
                fs::read_dir(entry.path())?.next().is_some(),
                "The installation contains an extra empty directory"
            );
            continue;
        }
        ensure!(
            meta.is_file() && meta.len() <= MAX_FILE_BYTES as u64,
            "Unsupported installed skill file"
        );
        let content = fs::read(entry.path())?;
        bytes += content.len();
        ensure!(
            files.len() < MAX_ENTRIES && bytes <= MAX_SKILL_BYTES,
            "The installed skill exceeds the supported size"
        );
        files.insert(path, content);
    }
    Ok(files)
}

fn normalized(input: &[u8]) -> std::borrow::Cow<'_, [u8]> {
    if input.contains(&0) || !input.windows(2).any(|pair| pair == b"\r\n") {
        return std::borrow::Cow::Borrowed(input);
    }
    let mut result = Vec::with_capacity(input.len());
    let mut bytes = input.iter().peekable();
    while let Some(byte) = bytes.next() {
        if *byte != b'\r' || bytes.peek() != Some(&&b'\n') {
            result.push(*byte);
        }
    }
    std::borrow::Cow::Owned(result)
}

fn portable_hash(files: &Files) -> String {
    let mut hash = Sha256::new();
    for (path, data) in files {
        let data = normalized(data);
        hash.update(path.as_bytes());
        hash.update(b"\0");
        hash.update(data.len().to_string().as_bytes());
        hash.update(b"\0");
        hash.update(data.as_ref());
    }
    format!("{hash:x}", hash = hash.finalize())
}

fn equivalent(left: &Files, right: &Files) -> bool {
    left.len() == right.len()
        && left.iter().all(|(path, data)| {
            right
                .get(path)
                .is_some_and(|other| normalized(data) == normalized(other))
        })
}

fn diff(old: &Files, new: &Files) -> Result<Vec<String>> {
    let mut changes = Vec::new();
    let paths: BTreeSet<_> = old.keys().chain(new.keys()).collect();
    for path in paths {
        let before = old.get(path);
        let after = new.get(path);
        if before
            .zip(after)
            .is_some_and(|(a, b)| normalized(a) == normalized(b))
        {
            continue;
        }
        let label = match (before, after) {
            (None, Some(_)) => "Added",
            (Some(_), None) => "Removed",
            _ => "Changed",
        };
        let before = before.map_or(&[][..], Vec::as_slice);
        let after = after.map_or(&[][..], Vec::as_slice);
        if !before.contains(&0) && !after.contains(&0) {
            if let (Ok(a), Ok(b)) = (std::str::from_utf8(before), std::str::from_utf8(after)) {
                ensure!(
                    a.len() + b.len() <= 256_000,
                    "A changed text file is too large to preview"
                );
                let patch = TextDiff::from_lines(a, b)
                    .unified_diff()
                    .header("Installed", "Proposed")
                    .to_string();
                changes.push(format!("{label} {path}\n{patch}"));
                continue;
            }
        }
        changes.push(format!(
            "{label} {path}\nBinary or non-UTF-8 content\nInstalled: {} bytes, SHA-256 {:x}\nProposed: {} bytes, SHA-256 {:x}",
            before.len(), Sha256::digest(before), after.len(), Sha256::digest(after)
        ));
    }
    ensure!(
        changes.iter().map(String::len).sum::<usize>() <= 2_000_000,
        "The complete update diff is too large to preview"
    );
    Ok(changes)
}

fn write_files(root: &Path, files: &Files) -> Result<()> {
    fs::create_dir(root)?;
    for (relative, data) in files {
        validate_path(relative)?;
        let path = root.join(relative);
        fs::create_dir_all(path.parent().context("Invalid staging path")?)?;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        file.write_all(data)?;
        file.sync_all()?;
    }
    Ok(())
}

struct Git<'a> {
    store: &'a Path,
}

impl Git<'_> {
    fn run(&self, args: &[&str]) -> Result<Vec<u8>> {
        let mut process = crate::git::command(self.store).context("Git was not found on PATH.")?;
        let output = process
            .env("GIT_PROTOCOL_FROM_USER", "0")
            .args([
                "-c",
                "protocol.allow=never",
                "-c",
                "protocol.https.allow=always",
                "-c",
                "http.followRedirects=false",
                "-c",
                "http.lowSpeedLimit=1",
                "-c",
                "http.lowSpeedTime=30",
                "-c",
                "core.protectNTFS=true",
                "-c",
                "gc.auto=0",
                "-c",
                "maintenance.auto=false",
            ])
            .args(args)
            .output()
            .context("Git is required to check the installation source")?;
        ensure!(
            output.status.success(),
            "Git {} failed: {}",
            args[0],
            String::from_utf8_lossy(&output.stderr)
                .chars()
                .take(600)
                .collect::<String>()
                .trim()
        );
        Ok(output.stdout)
    }

    fn fetch(&self, source: &str, reference: &str, depth: usize) -> Result<()> {
        self.run(&[
            "fetch",
            &format!("--depth={depth}"),
            "--no-tags",
            "--no-recurse-submodules",
            "--",
            source,
            reference,
        ])?;
        Ok(())
    }

    fn find_skill_tree(&self, revision: &str, folder: &str, hash: &str) -> Result<String> {
        if self.tree(revision, folder).ok().as_deref() == Some(hash) {
            return Ok(revision.to_owned());
        }
        let mut arguments = vec!["--literal-pathspecs", "log", "--format=%H", revision, "--"];
        if !folder.is_empty() {
            arguments.push(folder);
        }
        for commit in String::from_utf8(self.run(&arguments)?)?
            .lines()
            .take(BASELINE_HISTORY_DEPTH)
        {
            ensure!(is_sha(commit), "Git returned an invalid revision");
            if commit != revision && self.tree(commit, folder).ok().as_deref() == Some(hash) {
                return Ok(commit.to_owned());
            }
        }
        bail!(
            "The recorded skill tree was not found in the latest {BASELINE_HISTORY_DEPTH} commits. Use the original installer to verify the baseline."
        )
    }

    fn revision(&self) -> Result<String> {
        let revision =
            String::from_utf8(self.run(&["rev-parse", "--verify", "FETCH_HEAD^{commit}"])?)?;
        let revision = revision.trim();
        ensure!(is_sha(revision), "Git returned an invalid revision");
        Ok(revision.to_owned())
    }

    fn tree(&self, revision: &str, folder: &str) -> Result<String> {
        let object = if folder.is_empty() {
            format!("{revision}^{{tree}}")
        } else {
            format!("{revision}:{folder}")
        };
        let hash = String::from_utf8(self.run(&["rev-parse", "--verify", &object])?)?;
        let hash = hash.trim();
        ensure!(is_sha(hash), "Git returned an invalid tree identifier");
        Ok(hash.to_owned())
    }

    fn files(&self, revision: &str, folder: &str, file: &str, single_file: bool) -> Result<Files> {
        let mut args = vec!["--literal-pathspecs", "ls-tree", "-r", "-z", revision, "--"];
        let exact = if folder.is_empty() {
            file.to_owned()
        } else {
            format!("{folder}/{file}")
        };
        if single_file {
            args.push(&exact);
        } else if !folder.is_empty() {
            args.push(folder);
        }
        let tree = self.run(&args)?;
        let mut files = BTreeMap::new();
        let mut unique = BTreeSet::new();
        let mut total_bytes = 0;
        for record in tree
            .split(|byte| *byte == 0)
            .filter(|record| !record.is_empty())
        {
            let (header, relative) = std::str::from_utf8(record)?
                .split_once('\t')
                .context("Git returned an invalid tree entry")?;
            let relative = if folder.is_empty() {
                relative
            } else {
                relative
                    .strip_prefix(folder)
                    .and_then(|path| path.strip_prefix('/'))
                    .context("Git returned a path outside the skill")?
            };
            if excluded(relative) {
                continue;
            }
            validate_path(relative)?;
            ensure!(
                unique.insert(relative.to_lowercase()),
                "The skill contains conflicting Windows paths"
            );
            let header = header.split_ascii_whitespace().collect::<Vec<_>>();
            let [mode, "blob", sha] = header.as_slice() else {
                bail!("The skill contains a submodule or unsupported Git object");
            };
            ensure!(
                matches!(*mode, "100644" | "100755") && is_sha(sha),
                "The skill contains a link or unsupported file"
            );
            let size = String::from_utf8(self.run(&["cat-file", "-s", sha])?)?
                .trim()
                .parse::<usize>()?;
            total_bytes += size;
            ensure!(
                size <= MAX_FILE_BYTES
                    && total_bytes <= MAX_SKILL_BYTES
                    && files.len() < MAX_ENTRIES,
                "The source skill exceeds the supported size"
            );
            let content = self.run(&["cat-file", "blob", sha])?;
            ensure!(content.len() == size, "Git returned an inconsistent blob");
            files.insert(relative.to_owned(), content);
        }
        ensure!(
            files.contains_key(file),
            "The recorded skill file is missing at this revision"
        );
        Ok(files)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn portable_hash_uses_utf8_path_order_and_normalizes_text_only() {
        let files = BTreeMap::from([
            ("é.txt".into(), b"a\r\nb".to_vec()),
            ("x.bin".into(), b"\0\r\n".to_vec()),
        ]);
        let framed = b"x.bin\x003\x00\x00\r\n\xc3\xa9.txt\x003\x00a\nb";
        assert_eq!(
            portable_hash(&files),
            format!("{:x}", Sha256::digest(framed))
        );
    }

    #[test]
    fn rejects_windows_escape_paths_and_conflicting_sources() {
        for path in [
            "../SKILL.md",
            "foo/COM1.md",
            "C:/SKILL.md",
            "foo/way:ads",
            "foo/.git/hooks",
            "foo/dir.",
        ] {
            assert!(validate_path(path).is_err(), "{path}");
        }
        let mut record = json!({"sourceType":"github","source":"owner/repo","sourceUrl":"https://github.com/owner/repo/tree/main/examples"});
        assert_eq!(
            github_source(&record).unwrap(),
            "https://github.com/owner/repo.git"
        );
        record["sourceUrl"] = json!("https://github.com/owner/repo-else/tree/main");
        assert!(github_source(&record).is_err());
    }

    #[test]
    fn missing_baseline_does_not_download_or_write() {
        let root = tempfile::tempdir().unwrap();
        let target = root.path().join(".agents/skills/example");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("SKILL.md"), "# Example").unwrap();
        let lock = root.path().join("skills-lock.json");
        fs::write(&lock, br#"{"version":2,"skills":{"example":{"sourceType":"github","source":"owner/repo","skillPath":"skills/example/SKILL.md"}}}"#).unwrap();
        let staging = root.path().join("staging");
        let error = prepare_update(&target, Some(root.path()), root.path(), &staging)
            .err()
            .unwrap();
        assert!(error.to_string().contains("commit"));
        assert!(!staging.exists());
    }

    #[test]
    fn protects_an_installer_record_when_the_selected_path_is_a_copy() {
        let root = tempfile::tempdir().unwrap();
        let copy = root.path().join(".cursor/skills/example");
        fs::create_dir_all(&copy).unwrap();
        let lock = root.path().join("skills-lock.json");
        let contents = br#"{"version":2,"skills":{"example":{"source":"owner/example","installMode":"copy"}}}"#;
        fs::write(&lock, contents).unwrap();
        let result = prepare_remove_lock(&copy, Some(root.path()), root.path(), root.path());
        assert!(result.is_err());
        assert!(copy.is_dir());
        assert_eq!(fs::read(lock).unwrap(), contents);
    }

    #[test]
    fn stages_only_the_selected_canonical_lock_record() {
        let root = tempfile::tempdir().unwrap();
        let target = root.path().join(".agents/skills/example");
        fs::create_dir_all(&target).unwrap();
        let lock = root.path().join("skills-lock.json");
        fs::write(&lock, br#"{"version":2,"skills":{"example":{"source":"owner/example"},"other":{"source":"owner/other"}},"otherField":true}"#).unwrap();
        let staged = prepare_remove_lock(&target, Some(root.path()), root.path(), root.path())
            .unwrap()
            .unwrap();
        let original: Value = serde_json::from_slice(&fs::read(lock).unwrap()).unwrap();
        let result: Value = serde_json::from_slice(&fs::read(staged.staged).unwrap()).unwrap();
        assert_eq!(result["skills"]["other"], original["skills"]["other"]);
        assert!(original["skills"]["example"].is_object());
        assert!(result["skills"].get("example").is_none());
        assert_eq!(result["otherField"], true);
    }

    #[test]
    fn verifies_and_previews_changes_from_a_real_git_repository() {
        let root = tempfile::tempdir().unwrap();
        let upstream = root.path().join("upstream");
        let project = root.path().join("project");
        fs::create_dir(&upstream).unwrap();
        let repository = Git { store: &upstream };
        repository
            .run(&["init", "--initial-branch=main", "--template="])
            .unwrap();
        fs::create_dir(upstream.join("example")).unwrap();
        let first = b"---\nname: example\ndescription: Test skill\n---\nold\n";
        let second = b"---\nname: example\ndescription: Test skill\n---\nnew\n";
        let commit = |content: &[u8]| {
            fs::write(upstream.join("example/SKILL.md"), content).unwrap();
            repository.run(&["add", "example/SKILL.md"]).unwrap();
            repository
                .run(&[
                    "-c",
                    "user.name=Fixture",
                    "-c",
                    "user.email=fixture@example.test",
                    "commit",
                    "-m",
                    "Fixture revision",
                ])
                .unwrap();
            String::from_utf8(repository.run(&["rev-parse", "HEAD"]).unwrap())
                .unwrap()
                .trim()
                .to_owned()
        };
        let baseline = commit(first);
        let target = project.join(".agents/skills/example");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("SKILL.md"), first).unwrap();
        let lock = project.join("skills-lock.json");
        let initial = json!({"version":2,"skills":{"example":{
            "source": "owner/example", "sourceType": "github", "ref": "main",
            "commit": baseline, "skillPath": "example/SKILL.md",
            "computedHash": portable_hash(&BTreeMap::from([("SKILL.md".into(),first.to_vec())])),
        }}});
        fs::write(&lock, serde_json::to_vec(&initial).unwrap()).unwrap();
        let preview = || {
            prepare_with_fetch(
                &target,
                Some(&project),
                root.path(),
                root.path(),
                |git, _, reference, depth| {
                    git.run(&[
                        "-c",
                        "protocol.file.allow=always",
                        "fetch",
                        &format!("--depth={depth}"),
                        "--",
                        upstream.to_str().unwrap(),
                        reference,
                    ])?;
                    Ok(())
                },
            )
            .unwrap()
        };
        let local_edit = b"---\nname: example\ndescription: Test skill\n---\nlocal\n";
        fs::write(target.join("SKILL.md"), local_edit).unwrap();
        for advance_revision in [false, true] {
            if advance_revision {
                repository
                    .run(&[
                        "-c",
                        "user.name=Fixture",
                        "-c",
                        "user.email=fixture@example.test",
                        "commit",
                        "--allow-empty",
                        "-m",
                        "No skill changes",
                    ])
                    .unwrap();
            }
            let update = preview();
            assert!(update.has_local_changes);
            assert!(update.changes.is_empty());
            assert!(update.lock_edit.is_none());
            assert!(!update.staged.exists());
            assert_eq!(fs::read(target.join("SKILL.md")).unwrap(), local_edit);
            assert_eq!(
                serde_json::from_slice::<Value>(&fs::read(&lock).unwrap()).unwrap(),
                initial
            );
        }
        fs::write(target.join("SKILL.md"), first).unwrap();
        let latest = commit(second);
        let update = preview();
        assert_eq!(update.revision, latest);
        assert_eq!(fs::read(update.staged.join("SKILL.md")).unwrap(), second);
        assert_eq!(fs::read(target.join("SKILL.md")).unwrap(), first);
        assert!(update.changes[0].contains("-old\n+new"));
        let lock_edit = update.lock_edit.as_ref().unwrap();
        let staged: Value = serde_json::from_slice(&fs::read(&lock_edit.staged).unwrap()).unwrap();
        assert_eq!(staged["skills"]["example"]["commit"], latest);
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(&lock).unwrap()).unwrap(),
            initial
        );
        let store = root.path().join("recovery");
        let plan = crate::operations::prepare(
            &store,
            vec![
                crate::operations::Edit {
                    path: target.clone(),
                    replacement: Some(update.staged.clone()),
                },
                crate::operations::Edit {
                    path: lock_edit.path.clone(),
                    replacement: Some(lock_edit.staged.clone()),
                },
            ],
        )
        .unwrap();
        assert_eq!(plan.before(&target), Some(update.expected_target.as_str()));
        assert_eq!(
            plan.before(&lock_edit.path),
            Some(lock_edit.expected.as_str())
        );
        let operation = crate::operations::apply(plan).unwrap();
        assert_eq!(fs::read(target.join("SKILL.md")).unwrap(), second);
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(&lock).unwrap()).unwrap(),
            staged
        );
        crate::operations::restore(&store, &operation).unwrap();
        assert_eq!(fs::read(target.join("SKILL.md")).unwrap(), first);
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(&lock).unwrap()).unwrap(),
            initial
        );
        fs::write(target.join("SKILL.md"), local_edit).unwrap();
        let conflict = preview();
        assert!(conflict.blocked.is_some());
        assert!(
            conflict
                .changes
                .iter()
                .any(|change| change.contains("+local\n"))
        );
        assert!(
            conflict
                .changes
                .iter()
                .any(|change| change.contains("+new\n"))
        );
        assert_eq!(fs::read(target.join("SKILL.md")).unwrap(), local_edit);
        let lock_edit = conflict.lock_edit.as_ref().unwrap();
        let recovery = root.path().join("recovery");
        let explicitly_accepted = crate::operations::prepare(
            &recovery,
            vec![
                crate::operations::Edit {
                    path: target.clone(),
                    replacement: Some(conflict.staged.clone()),
                },
                crate::operations::Edit {
                    path: lock_edit.path.clone(),
                    replacement: Some(lock_edit.staged.clone()),
                },
            ],
        )
        .unwrap();
        let id = crate::operations::apply(explicitly_accepted).unwrap();
        assert_eq!(fs::read(target.join("SKILL.md")).unwrap(), second);
        crate::operations::restore(&recovery, &id).unwrap();
        assert_eq!(fs::read(target.join("SKILL.md")).unwrap(), local_edit);

        let home = root.path().join("user");
        let target = home.join(".agents/skills/example");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("SKILL.md"), first).unwrap();
        fs::write(target.join("metadata.json"), br#"{"preserved":true}"#).unwrap();
        let lock = home.join(".agents/.skill-lock.json");
        let tree = repository.tree(&baseline, "example").unwrap();
        let initial = json!({"version":3,"skills":{"example":{
            "source": "owner/example", "sourceType": "github", "ref": "main",
            "skillPath": "example/SKILL.md", "skillFolderHash": tree, "pluginName": "example-bundle",
        }}});
        fs::write(&lock, serde_json::to_vec(&initial).unwrap()).unwrap();
        let legacy = prepare_with_fetch(
            &target,
            None,
            &home,
            root.path(),
            |git, _, reference, depth| {
                git.run(&[
                    "-c",
                    "protocol.file.allow=always",
                    "fetch",
                    &format!("--depth={depth}"),
                    "--",
                    upstream.to_str().unwrap(),
                    reference,
                ])?;
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(legacy.revision, latest);
        assert_eq!(fs::read(legacy.staged.join("SKILL.md")).unwrap(), second);
        assert_eq!(
            fs::read(legacy.staged.join("metadata.json")).unwrap(),
            br#"{"preserved":true}"#
        );
        assert_eq!(fs::read(target.join("SKILL.md")).unwrap(), first);
        let staged_lock = legacy.lock_edit.as_ref().unwrap();
        let staged: Value =
            serde_json::from_slice(&fs::read(&staged_lock.staged).unwrap()).unwrap();
        assert_eq!(staged["skills"]["example"]["commit"], latest);
        assert_eq!(staged["skills"]["example"]["pluginName"], "example-bundle");
        assert_ne!(
            staged["skills"]["example"]["skillFolderHash"],
            initial["skills"]["example"]["skillFolderHash"]
        );
    }
}
