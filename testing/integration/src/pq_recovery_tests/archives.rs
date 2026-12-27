use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    name: PathBuf,
    bytes: u64,
    sha256: String,
}

fn inspect(root: &Path) -> io::Result<Vec<Entry>> {
    fn walk(root: &Path, dir: &Path, entries: &mut Vec<Entry>) -> io::Result<()> {
        for item in fs::read_dir(dir)? {
            let item = item?;
            let path = item.path();
            let kind = item.file_type()?;
            if kind.is_dir() {
                walk(root, &path, entries)?;
            } else if kind.is_file() {
                let mut digest = Sha256::new();
                let bytes = io::copy(&mut File::open(&path)?, &mut digest)?;
                let name = path.strip_prefix(root).expect("path inside archive").to_owned();
                entries.push(Entry { name, bytes, sha256: format!("{:x}", digest.finalize()) });
            } else {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "archive contains an unsupported entry"));
            }
        }
        Ok(())
    }
    let mut entries = Vec::new();
    walk(root, root, &mut entries)?;
    entries.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    if entries.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "empty archive"));
    }
    Ok(entries)
}

fn copy_set(source: &Path, dest: &Path, entries: &[Entry]) -> io::Result<()> {
    if fs::read_dir(dest)?.next().is_some() {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, "archive target directory must be empty"));
    }
    for entry in entries {
        let dest = dest.join(&entry.name);
        fs::create_dir_all(dest.parent().expect("archive file parent"))?;
        let mut output = File::options().write(true).create_new(true).open(&dest)?;
        io::copy(&mut File::open(source.join(&entry.name))?, &mut output)?;
        output.sync_all()?;
    }
    // Sync child directories before their parents to retain all names on restart.
    fn sync_directories(dir: &Path) -> io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                sync_directories(&entry.path())?;
            }
        }
        File::open(dir)?.sync_all()
    }
    sync_directories(dest)?;
    if inspect(dest)? != entries {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "archive copy changed bytes"));
    }
    Ok(())
}

/// Both callers own their roots. The source node must be fully stopped.
pub(super) fn backup(source: &Path, target: &Path) -> io::Result<(String, usize)> {
    let entries = inspect(source)?;
    fs::create_dir(target)?;
    let data = target.join("data");
    fs::create_dir(&data)?;
    copy_set(source, &data, &entries)?;
    let encoded = serde_json::to_vec(&entries)?;
    let mut manifest = File::options().write(true).create_new(true).open(target.join("manifest.json"))?;
    manifest.write_all(&encoded)?;
    manifest.sync_all()?;
    File::open(target)?.sync_all()?;
    File::open(target.parent().expect("backup parent"))?.sync_all()?;
    Ok((format!("{:x}", Sha256::digest(&encoded)), entries.len()))
}

pub(super) fn restore(source: &Path, target: &Path, digest: &str) -> io::Result<()> {
    let encoded = fs::read(source.join("manifest.json"))?;
    let data = source.join("data");
    let entries = inspect(&data)?;
    // Never use paths from an unverified manifest to write files.
    if format!("{:x}", Sha256::digest(&encoded)) != digest || serde_json::to_vec(&entries)? != encoded {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "archive manifest mismatch"));
    }
    copy_set(&data, target, &entries)
}

#[test]
fn private_archive_restore_rechecks_files_and_refuses_existing_data() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    let stored = root.path().join("backup");
    let target = root.path().join("restored");
    fs::create_dir_all(source.join("db")).unwrap();
    fs::write(source.join("db/sst"), b"archive").unwrap();
    fs::create_dir(&target).unwrap();
    let (digest, files) = backup(&source, &stored).unwrap();
    assert_eq!(files, 1);
    restore(&stored, &target, &digest).unwrap();
    assert_eq!(fs::read(target.join("db/sst")).unwrap(), b"archive");
    assert!(restore(&stored, &target, &digest).is_err());
    fs::write(stored.join("data/db/sst"), b"different").unwrap();
    let empty = root.path().join("empty");
    fs::create_dir(&empty).unwrap();
    assert!(restore(&stored, &empty, &digest).is_err());
    assert!(fs::read_dir(&empty).unwrap().next().is_none());
}
