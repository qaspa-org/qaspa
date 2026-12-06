use duct::cmd;
use std::env;
use std::path::{Path, PathBuf};

struct GitHead {
    watch_paths: Vec<PathBuf>,
    full_hash: String,
    short_hash: String,
}

fn main() {
    println!("cargo:rerun-if-env-changed=RUSTY_KASPA_NO_COMMIT_HASH");
    let success = if env::var("RUSTY_KASPA_NO_COMMIT_HASH").is_err() {
        if let Some(GitHead { watch_paths, full_hash, short_hash }) = try_git_head() {
            for path in watch_paths {
                println!("cargo::rerun-if-changed={}", path.display());
            }
            println!("cargo:rustc-env=RUSTY_KASPA_GIT_FULL_COMMIT_HASH={full_hash}");
            println!("cargo:rustc-env=RUSTY_KASPA_GIT_SHORT_COMMIT_HASH={short_hash}");
            true
        } else {
            false
        }
    } else {
        false
    };

    if !success {
        println!("cargo:rustc-env=RUSTY_KASPA_GIT_FULL_COMMIT_HASH=");
        println!("cargo:rustc-env=RUSTY_KASPA_GIT_SHORT_COMMIT_HASH=");
    }
}

fn try_git_head() -> Option<GitHead> {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    try_git_head_at(&manifest_dir)
}

fn try_git_head_at(manifest_dir: &Path) -> Option<GitHead> {
    if let Some(head) = try_git_head_via_cli(manifest_dir) {
        return Some(head);
    }

    // Only consider the immediate repository, never an unrelated enclosing
    // checkout when a published crate is built from an archive or vendored.
    let git_dir = manifest_dir.parent()?.join(".git");
    let head_path = git_dir.join("HEAD");
    let head = std::fs::read_to_string(&head_path).ok()?;
    let mut watch_paths = vec![head_path];
    let full_hash = if let Some(reference) = head.trim().strip_prefix("ref: ") {
        let path = git_dir.join(reference);
        let hash = std::fs::read_to_string(&path).ok()?;
        watch_paths.push(path);
        hash.trim().to_string()
    } else {
        head.trim().to_string()
    };
    if full_hash.len() != 40 || !full_hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let short_hash = full_hash[..7].to_string();
    Some(GitHead { watch_paths, full_hash, short_hash })
}

/// Resolves HEAD with the git CLI. Returns None unless the manifest's parent directory is the
/// repository top level, so a crate built from inside some unrelated repository (e.g. vendored)
/// does not pick up that repository's hash.
fn try_git_head_via_cli(manifest_dir: &Path) -> Option<GitHead> {
    let git = |args: &[&str]| -> Option<String> {
        cmd("git", args).dir(manifest_dir).stderr_null().read().ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    };
    let top_level = PathBuf::from(git(&["rev-parse", "--show-toplevel"])?).canonicalize().ok()?;
    if manifest_dir.parent()?.canonicalize().ok()? != top_level {
        return None;
    }
    let full_hash = git(&["rev-parse", "HEAD"])?;
    let short_hash = git(&["rev-parse", "--short", "HEAD"])?;
    let git_path = |name: &str| git(&["rev-parse", "--path-format=absolute", "--git-path", name]);
    let mut watch_paths = vec![PathBuf::from(git_path("HEAD")?)];
    if let Some(reference) = git(&["symbolic-ref", "-q", "HEAD"]) {
        let loose = PathBuf::from(git_path(&reference)?);
        if loose.is_file() {
            watch_paths.push(loose);
        } else {
            let packed = PathBuf::from(git_path("packed-refs")?);
            if packed.is_file() {
                watch_paths.push(packed);
            }
            // A commit on a packed branch creates a new loose ref without
            // touching HEAD or packed-refs. Watch the nearest existing ref
            // directory, not a missing file (which would rebuild every time).
            let parent = loose.parent()?.ancestors().find(|path| path.is_dir())?;
            watch_paths.push(parent.to_path_buf());
        }
    }
    Some(GitHead { watch_paths, full_hash, short_hash })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(dir: &Path, args: &[&str]) -> String {
        cmd("git", args).dir(dir).read().unwrap().trim().to_string()
    }

    #[test]
    fn archive_without_git_metadata_has_no_commit_hash() {
        let root = std::env::temp_dir().join(format!("qaspa-build-info-archive-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let manifest = root.join("build-info");
        std::fs::create_dir_all(&manifest).unwrap();
        assert!(try_git_head_at(&manifest).is_none());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn packed_branch_watches_loose_ref_creation_and_detached_head() {
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("qaspa-build-info-{}-{nonce}", std::process::id()));
        std::fs::create_dir_all(root.join("build-info")).unwrap();
        struct Cleanup(PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = Cleanup(root.clone());
        git(&root, &["init", "-b", "fixture"]);
        git(&root, &["config", "user.name", "Build metadata test"]);
        git(&root, &["config", "user.email", "fixture@example.invalid"]);
        git(&root, &["config", "commit.gpgsign", "false"]);
        git(&root, &["commit", "--allow-empty", "-m", "initial"]);
        git(&root, &["pack-refs", "--all", "--prune"]);

        let manifest = root.join("build-info");
        let packed = try_git_head_via_cli(&manifest).unwrap();
        let loose = PathBuf::from(git(&root, &["rev-parse", "--path-format=absolute", "--git-path", "refs/heads/fixture"]));
        assert!(!loose.exists());
        assert!(packed.watch_paths.iter().any(|p| p.ends_with("packed-refs")));
        assert!(packed.watch_paths.iter().any(|p| p.is_dir() && loose.starts_with(p)));

        git(&root, &["commit", "--allow-empty", "-m", "next"]);
        let updated = try_git_head_via_cli(&manifest).unwrap();
        assert_ne!(packed.full_hash, updated.full_hash);
        assert!(updated.watch_paths.contains(&loose));

        git(&root, &["checkout", "--detach"]);
        let detached = try_git_head_via_cli(&manifest).unwrap();
        assert_eq!(detached.full_hash, updated.full_hash);
        assert_eq!(detached.watch_paths.len(), 1);
        assert!(detached.watch_paths[0].ends_with("HEAD"));

        let worktree = root.join("linked");
        git(&root, &["worktree", "add", "--detach", worktree.to_str().unwrap()]);
        let linked_manifest = worktree.join("build-info");
        std::fs::create_dir_all(&linked_manifest).unwrap();
        let linked = try_git_head_via_cli(&linked_manifest).unwrap();
        assert_eq!(linked.full_hash, updated.full_hash);
        assert!(linked.watch_paths.iter().all(|path| path.exists()));
        git(&root, &["worktree", "remove", "--force", worktree.to_str().unwrap()]);

        let nested = manifest.join("vendored");
        std::fs::create_dir_all(&nested).unwrap();
        assert!(try_git_head_via_cli(&nested).is_none());
    }
}
