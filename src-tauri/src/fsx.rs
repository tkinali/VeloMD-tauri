//! Writing files so that a crash never leaves half of one.

use std::{fs, io::{self, Write}, path::Path};

/// Writes `bytes` to `path` via a temp file + rename, preserving permissions
/// of an existing file. Resolves symlinks so the link itself survives.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let tmp = target.with_file_name(format!(
        ".{}.velomd-tmp",
        target.file_name().and_then(|n| n.to_str()).unwrap_or("file")
    ));
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    if let Ok(meta) = fs::metadata(&target) {
        let _ = fs::set_permissions(&tmp, meta.permissions());
    }
    rename_replacing(&tmp, &target).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

/// `fs::rename` (which replaces an existing target on every platform), with a few retries on
/// Windows: a virus scanner or the search indexer may hold the file just written for a moment,
/// and the rename then fails with "Access is denied".
fn rename_replacing(from: &Path, to: &Path) -> io::Result<()> {
    let mut tries = 0u64;
    loop {
        match fs::rename(from, to) {
            Err(e) if cfg!(windows) && e.kind() == io::ErrorKind::PermissionDenied && tries < 6 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(50 * tries));
            }
            other => return other,
        }
    }
}

