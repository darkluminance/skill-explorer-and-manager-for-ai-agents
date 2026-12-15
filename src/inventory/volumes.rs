use super::{Identity, Skill, file_identity};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VolumeId(u64);

impl VolumeId {
    fn of(identity: &Identity) -> Option<Self> {
        match identity {
            #[cfg(windows)]
            Identity::FileId(volume, _) => Some(Self(*volume)),
            Identity::Path(_) => None,
        }
    }
}

pub(super) fn volume_at(path: &Path) -> Option<VolumeId> {
    VolumeId::of(&file_identity(path))
}

/// Mounts accessible at the start and end of the same scan prove that a missing
/// cached entry is stale. A missing mount or a changed identity proves neither.
pub struct VolumeSnapshot {
    roots: Vec<Mount>,
    home: Option<Mount>,
    lost_roots: Vec<Mount>,
    lost_home: Option<Mount>,
}

#[derive(Clone, PartialEq, Eq)]
struct Mount {
    path: PathBuf,
    identity: Identity,
}

impl Mount {
    fn at(path: &Path) -> Option<Self> {
        let identity = file_identity(path);
        VolumeId::of(&identity)?;
        Some(Self {
            path: path.into(),
            identity,
        })
    }

    fn volume(&self) -> Option<VolumeId> {
        VolumeId::of(&self.identity)
    }
}

impl VolumeSnapshot {
    pub fn capture(roots: &[PathBuf], home: &Path) -> Self {
        Self {
            roots: roots.iter().filter_map(|path| Mount::at(path)).collect(),
            home: Mount::at(home),
            lost_roots: Vec::new(),
            lost_home: None,
        }
    }

    pub fn unchanged_with(&self, current: &Self) -> Self {
        Self {
            roots: self
                .roots
                .iter()
                .filter(|root| current.roots.contains(root))
                .cloned()
                .collect(),
            home: self
                .home
                .as_ref()
                .filter(|home| current.home.as_ref() == Some(home))
                .cloned(),
            lost_roots: self
                .roots
                .iter()
                .filter(|root| !current.roots.contains(root))
                .cloned()
                .collect(),
            lost_home: self
                .home
                .as_ref()
                .filter(|home| current.home.as_ref() != Some(home))
                .cloned(),
        }
    }

    /// True when an entry emitted during this scan lost its entry mount or its
    /// link target's volume before the scan could complete.
    pub fn became_unavailable(&self, entry: &Skill) -> bool {
        let lost_mounts = self.lost_roots.iter().chain(self.lost_home.iter());
        let target_lost = VolumeId::of(&entry.identity).is_some_and(|target| {
            lost_mounts
                .clone()
                .any(|mount| mount.volume() == Some(target))
                && !self
                    .roots
                    .iter()
                    .chain(self.home.iter())
                    .any(|mount| mount.volume() == Some(target))
        });
        target_lost
            || self
                .lost_roots
                .iter()
                .chain(self.lost_home.iter().filter(|_| entry.project.is_none()))
                .any(|mount| {
                    entry.path.starts_with(&mount.path)
                        && (entry.volume.is_none() || entry.volume == mount.volume())
                })
    }

    pub fn covers(&self, entry: &Skill) -> bool {
        let known_mounts = self.roots.iter().chain(self.home.iter());
        let target_is_online = VolumeId::of(&entry.identity).is_none_or(|target| {
            known_mounts
                .clone()
                .any(|mount| mount.volume() == Some(target))
        });
        if !target_is_online {
            return false;
        }

        self.roots
            .iter()
            .chain(self.home.iter().filter(|_| entry.project.is_none()))
            .filter(|mount| entry.path.starts_with(&mount.path))
            .max_by_key(|mount| mount.path.components().count())
            .is_some_and(|mount| entry.volume.is_none() || entry.volume == mount.volume())
    }
}

/// Compare a path with its cached form after a drive letter change. The
/// caller must already have verified the two entries' target identities.
pub fn same_cached_entry(previous: &Skill, current: &Skill) -> bool {
    if previous.path == current.path {
        return previous.volume.is_none()
            || current.volume.is_none()
            || previous.volume == current.volume;
    }
    #[cfg(windows)]
    {
        fn path_after_drive(path: &Path) -> Option<impl Iterator<Item = std::path::Component<'_>>> {
            use std::path::{Component, Prefix};
            let mut components = path.components();
            match components.next()? {
                Component::Prefix(prefix)
                    if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) =>
                {
                    Some(components)
                }
                _ => None,
            }
        }
        previous.volume.is_some()
            && previous.volume == current.volume
            && path_after_drive(&previous.path)
                .zip(path_after_drive(&current.path))
                .is_some_and(|(previous, current)| previous.eq(current))
    }
    #[cfg(not(windows))]
    false
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    fn mount(path: &str, serial: u64, root_file: u8) -> Mount {
        Mount {
            path: path.into(),
            identity: Identity::FileId(serial, [root_file; 16]),
        }
    }

    fn snapshot(disk: Option<Mount>) -> VolumeSnapshot {
        VolumeSnapshot {
            roots: disk.into_iter().collect(),
            home: Some(mount(r"C:\Users\tester", 10, 10)),
            lost_roots: Vec::new(),
            lost_home: None,
        }
    }

    fn skill(path: &str, entry_volume: u64, target_volume: u64, project: bool) -> Skill {
        Skill {
            path: path.into(),
            target: path.into(),
            skill_file: PathBuf::from(path).join("SKILL.md"),
            volume: Some(VolumeId(entry_volume)),
            identity: Identity::FileId(target_volume, [4; 16]),
            agents: vec!["Codex".into()],
            project: project.then(|| PathBuf::from(r"R:\work")),
            name: "example".into(),
            description: "Example".into(),
            search_text: String::new(),
            git_tracked: None,
            git_branch: None,
            controller: "User or project files".into(),
            managed: false,
            linked: entry_volume != target_volume,
            aliased_ancestor: false,
            evidence: Vec::new(),
        }
    }

    #[test]
    fn retains_cached_entries_after_disconnect_and_drive_letter_reuse() {
        let before = snapshot(Some(mount(r"R:\", 12, 1)));
        let unplugged = snapshot(None);
        let different_disk_at_r = snapshot(Some(mount(r"R:\", 13, 1)));
        let installed = skill(r"R:\work\.agents\skills\example", 12, 12, true);
        assert!(!before.unchanged_with(&unplugged).covers(&installed));
        assert!(
            before
                .unchanged_with(&unplugged)
                .became_unavailable(&installed)
        );
        assert!(
            !before
                .unchanged_with(&different_disk_at_r)
                .covers(&installed)
        );
        assert!(
            !different_disk_at_r
                .unchanged_with(&different_disk_at_r)
                .covers(&installed)
        );
        assert!(before.unchanged_with(&before).covers(&installed));
    }

    #[test]
    fn cached_link_is_retained_when_its_target_drive_disappears() {
        let online = snapshot(Some(mount(r"R:\", 12, 1)));
        let unplugged = snapshot(None);
        let link = skill(r"C:\Users\tester\.agents\skills\example", 10, 12, false);
        assert!(!online.unchanged_with(&unplugged).covers(&link));
        assert!(online.unchanged_with(&unplugged).became_unavailable(&link));
        assert!(!unplugged.unchanged_with(&unplugged).covers(&link));
        assert!(online.unchanged_with(&online).covers(&link));
    }

    #[test]
    fn rediscovery_under_a_different_letter_retires_the_cached_path() {
        let before = skill(r"R:\work\.agents\skills\example", 12, 12, true);
        let after = skill(r"S:\work\.agents\skills\example", 12, 12, true);
        let replacement = skill(r"R:\work\.agents\skills\example", 13, 12, true);
        assert!(same_cached_entry(&before, &after));
        assert!(!same_cached_entry(&before, &replacement));
    }

    #[test]
    fn live_probe_distinguishes_existing_and_disappeared_scan_roots() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("usb-fixture");
        std::fs::create_dir(&root).unwrap();
        let before = VolumeSnapshot::capture(&[root.clone()], temp.path());
        assert_eq!(before.roots.len(), 1);
        std::fs::rename(&root, temp.path().join("unmounted-fixture")).unwrap();
        let after = VolumeSnapshot::capture(&[root], temp.path());
        assert!(before.unchanged_with(&after).roots.is_empty());
    }
}
