use crate::models::LiveCharacterSnapshot;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Generates a unique temp filename inside `dir` using PID, an atomic counter, and random bits
/// so concurrent writers can never collide on the same temp file.
pub(crate) fn unique_temp_path(dir: &Path, prefix: &str) -> PathBuf {
    let pid = std::process::id();
    let seq = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let rand_bits: u64 = rand::random();
    dir.join(format!("{prefix}.{pid}.{seq}.{rand_bits:016x}.tmp"))
}

/// Loads the persisted snapshot from disk, returning a fresh default snapshot if missing or unreadable.
pub fn load_snapshot(path: &Path) -> LiveCharacterSnapshot {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<LiveCharacterSnapshot>(&raw).ok())
        .unwrap_or_default()
}

/// Atomically writes `live-character.json` using a unique sibling temp file + rename,
/// ensuring external consumers (mobile app or AI tools) never observe a partial write.
pub fn save_snapshot_atomic(path: &Path, snapshot: &LiveCharacterSnapshot) -> std::io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;

    let base_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("live-character.json");
    let tmp_path = unique_temp_path(parent, &format!(".{base_name}"));
    let serialized = serde_json::to_string_pretty(snapshot)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;

    if let Err(e) = fs::write(&tmp_path, serialized).and_then(|()| fs::rename(&tmp_path, path)) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }
    Ok(())
}
