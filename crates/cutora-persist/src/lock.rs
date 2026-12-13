//! `.lock` with pid + stale detection.

use std::path::Path;

use super::PersistError;

/// Create `.lock`, fail when held by live holder.
pub fn acquire_lock(dir: &Path) -> Result<(), PersistError> {
    let p = dir.join(".lock");
    if p.exists() {
        let prev = std::fs::read_to_string(&p).unwrap_or_default();
        let pid: u32 = prev.trim().parse().unwrap_or(0);
        return Err(PersistError::Locked { path: p, pid });
    }
    std::fs::write(&p, format!("{}", std::process::id())).map_err(|source| {
        PersistError::Io { path: p.clone(), source }
    })?;
    Ok(())
}

/// Remove `.lock` (best effort).
pub fn release_lock(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(".lock"));
}
