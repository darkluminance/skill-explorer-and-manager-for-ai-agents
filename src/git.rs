use std::{env, path::Path, process::Command};

pub fn command(directory: &Path) -> Option<Command> {
    let search = env::var_os("PATH")?;
    let executable = env::split_paths(&search)
        .filter(|candidate| candidate.is_absolute())
        .map(|directory| directory.join(if cfg!(windows) { "git.exe" } else { "git" }))
        .find(|path| path.is_file())?;
    let mut command = Command::new(executable);
    command.current_dir(directory);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    for (key, _) in env::vars_os() {
        if key
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("GIT_")
        {
            command.env_remove(key);
        }
    }
    let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
    command
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", null)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .args([
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.untrackedCache=false",
        ]);
    Some(command)
}

pub fn path_is_tracked(project: &Path, entry: &Path) -> Option<bool> {
    let relative = entry.strip_prefix(project).ok()?;
    let output = command(project)?
        .args(["--literal-pathspecs", "ls-files", "--error-unmatch", "--"])
        .arg(relative)
        .output()
        .ok()?;
    match output.status.code() {
        Some(0) => Some(true),
        Some(1) => Some(false),
        _ => None,
    }
}

pub fn branch(project: &Path) -> Option<String> {
    let output = command(project)?
        .args(["symbolic-ref", "--quiet", "--short", "HEAD"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let name = String::from_utf8(output.stdout).ok()?;
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_branch_and_distinguishes_indexed_skill_documents() -> anyhow::Result<()> {
        let fixture = tempfile::tempdir()?;
        let project = fixture.path();
        let git = |args: &[&str]| -> anyhow::Result<()> {
            let output = command(project)
                .expect("Git is needed for the fixture")
                .args(args)
                .output()?;
            anyhow::ensure!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            Ok(())
        };
        git(&["init", "--initial-branch=fixture"])?;
        let tracked = project.join("tracked/SKILL.md");
        let untracked = project.join("local/SKILL.md");
        for file in [&tracked, &untracked] {
            std::fs::create_dir_all(file.parent().unwrap())?;
            std::fs::write(file, "# Fixture\n")?;
        }
        git(&["add", "--", "tracked/SKILL.md"])?;
        assert_eq!(branch(project).as_deref(), Some("fixture"));
        assert_eq!(path_is_tracked(project, &tracked), Some(true));
        assert_eq!(path_is_tracked(project, &untracked), Some(false));
        Ok(())
    }
}
