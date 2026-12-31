use crate::models::LiveCharacterSnapshot;
use serde::{de::DeserializeOwned, Serialize};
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

/// Loads any persisted JSON document from disk, returning `Default::default()` if missing/unreadable.
pub fn load_json_or_default<T: DeserializeOwned + Default>(path: &Path) -> T {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<T>(&raw).ok())
        .unwrap_or_default()
}

/// Atomically writes a JSON document using a unique sibling temp file + rename.
/// When `restrict_permissions` is true on Unix, restricts mode to `0600` before rename.
pub fn save_json_atomic<T: Serialize>(
    path: &Path,
    value: &T,
    restrict_permissions: bool,
) -> std::io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;

    let base_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("exiletome-data.json");
    let tmp_path = unique_temp_path(parent, &format!(".{base_name}"));
    let serialized = serde_json::to_string_pretty(value)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;

    if let Err(e) = write_and_rename(&tmp_path, path, serialized.as_bytes(), restrict_permissions) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }
    Ok(())
}

fn write_and_rename(
    tmp_path: &Path,
    final_path: &Path,
    bytes: &[u8],
    restrict_permissions: bool,
) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create_new(true);
        if restrict_permissions {
            opts.mode(0o600);
        }
        let mut file = opts.open(tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        if restrict_permissions {
            let _ = fs::set_permissions(tmp_path, fs::Permissions::from_mode(0o600));
        }
        drop(file);
        fs::rename(tmp_path, final_path)
    }
    #[cfg(not(unix))]
    {
        let _ = restrict_permissions;
        fs::write(tmp_path, bytes)?;
        fs::rename(tmp_path, final_path)
    }
}

/// Loads the persisted snapshot from disk, returning a fresh default snapshot if missing or unreadable.
pub fn load_snapshot(path: &Path) -> LiveCharacterSnapshot {
    load_json_or_default(path)
}

/// Atomically writes `live-character.json` using a unique sibling temp file + rename,
/// ensuring external consumers never observe a partial write.
pub fn save_snapshot_atomic(path: &Path, snapshot: &LiveCharacterSnapshot) -> std::io::Result<()> {
    save_json_atomic(path, snapshot, false)
}

/// RAII temporary vision screenshot stored inside a per-request private directory
/// under `~/.exiletome/tmp/` (`0700` dir, `0600` file on Unix).
/// Automatically removes both the image file and its private directory on `Drop`,
/// preventing screenshot leaks even when async tasks are cancelled.
#[derive(Debug)]
pub struct PrivateTempImage {
    dir: PathBuf,
    file: PathBuf,
}

impl PrivateTempImage {
    /// Allocates a unique per-request `0700` directory under `~/.exiletome/tmp/`
    /// and returns a RAII guard pointing at `<dir>/capture.<ext>`.
    pub fn allocate_path(ext: &str) -> std::io::Result<Self> {
        let safe_ext = match ext {
            "png" | "jpg" | "webp" => ext,
            _ => "png",
        };
        let base_tmp = crate::discovery::default_exiletome_dir().join("tmp");
        create_private_dir(&base_tmp)?;

        let pid = std::process::id();
        for _ in 0..8 {
            let seq = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
            let rand_bits: u64 = rand::random();
            let dir = base_tmp.join(format!("vision-{pid}-{seq}-{rand_bits:016x}"));
            match create_unique_private_dir(&dir) {
                Ok(()) => {
                    let file = dir.join(format!("capture.{safe_ext}"));
                    return Ok(Self { dir, file });
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "Failed to allocate unique private temporary vision directory",
        ))
    }

    /// Creates a per-request `0700` directory under `~/.exiletome/tmp/` and writes `bytes`
    /// into a `create_new(true)` `0600` file inside it.
    pub fn create_with_bytes(ext: &str, bytes: &[u8]) -> std::io::Result<Self> {
        let guard = Self::allocate_path(ext)?;
        write_private_new_file(&guard.file, bytes)?;
        Ok(guard)
    }

    pub fn path(&self) -> &Path {
        &self.file
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Enforces `0600` permissions on the captured file (Unix) after an external tool writes it.
    pub fn enforce_file_permissions(&self) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&self.file, fs::Permissions::from_mode(0o600));
        }
    }
}

impl Drop for PrivateTempImage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// RAII empty per-request private directory under `~/.exiletome/tmp/` (`0700` on Unix).
/// Used as an isolated working directory for spawned AI CLIs so they never inherit `$HOME`
/// or another workspace directory. Automatically removed on `Drop`.
#[derive(Debug)]
pub struct PrivateTempDir {
    dir: PathBuf,
}

impl PrivateTempDir {
    /// Allocates a unique empty `0700` directory under `~/.exiletome/tmp/`.
    pub fn create(prefix: &str) -> std::io::Result<Self> {
        let safe_prefix: String = prefix
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .take(24)
            .collect();
        let safe_prefix = if safe_prefix.is_empty() {
            "cli"
        } else {
            safe_prefix.as_str()
        };
        let base_tmp = crate::discovery::default_exiletome_dir().join("tmp");
        create_private_dir(&base_tmp)?;

        let pid = std::process::id();
        for _ in 0..8 {
            let seq = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
            let rand_bits: u64 = rand::random();
            let dir = base_tmp.join(format!("{safe_prefix}-{pid}-{seq}-{rand_bits:016x}"));
            match create_unique_private_dir(&dir) {
                Ok(()) => return Ok(Self { dir }),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "Failed to allocate unique private temporary directory",
        ))
    }

    pub fn path(&self) -> &Path {
        &self.dir
    }
}

impl Drop for PrivateTempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        if let Some(parent) = dir.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        match fs::DirBuilder::new().mode(0o700).create(dir) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let meta = fs::symlink_metadata(dir)?;
                if !meta.is_dir() || meta.file_type().is_symlink() {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        "Private temp root is not a regular directory",
                    ));
                }
            }
            Err(e) => return Err(e),
        }
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
    }
    #[cfg(not(unix))]
    {
        fs::create_dir_all(dir)
    }
}

fn create_unique_private_dir(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        fs::DirBuilder::new().mode(0o700).create(dir)?;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
    }
    #[cfg(not(unix))]
    {
        fs::DirBuilder::new().create(dir)
    }
}

fn write_private_new_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        opts.mode(0o600);
        let mut file = opts.open(path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        Ok(())
    }
    #[cfg(not(unix))]
    {
        let mut file = opts.open(path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    }
}
