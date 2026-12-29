use crate::models::LiveCharacterSnapshot;
use crate::store::unique_temp_path;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Component, Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum BuildPlannerError {
    #[error("PoE 2 BuildPlanner directory is not configured or could not be found")]
    DirectoryNotFound,
    #[error("Invalid build filename")]
    InvalidFilename,
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Official Path of Exile 2 in-game Build Planner `.build` JSON format.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Poe2BuildFile {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ascendancy: Option<String>,
    #[serde(default)]
    pub passives: Vec<String>,
    #[serde(default)]
    pub skills: Vec<Poe2BuildSkill>,
    #[serde(default)]
    pub inventory_slots: Vec<Poe2BuildSlotNote>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Poe2BuildSkill {
    pub slot: String,
    pub gem_name: String,
    #[serde(default)]
    pub level: u32,
    #[serde(default)]
    pub quality: u32,
    #[serde(default)]
    pub supports: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Poe2BuildSlotNote {
    pub slot_id: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildPlannerFileEntry {
    pub filename: String,
    pub path: String,
    pub build_name: Option<String>,
    pub passives_count: usize,
    pub skills_count: usize,
}

/// Sanitizes a user-provided build name into a safe `<slug>.build` filename (prevents path traversal).
pub fn sanitize_build_filename(name: &str) -> Result<String, BuildPlannerError> {
    let slug: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else if c.is_whitespace() {
                '-'
            } else {
                '_'
            }
        })
        .collect();

    let clean = slug.trim_matches(|c| c == '-' || c == '_' || c == '.');
    if clean.is_empty() || clean.len() > 80 {
        return Err(BuildPlannerError::InvalidFilename);
    }
    Ok(format!("{clean}.build"))
}

/// Converts the current `LiveCharacterSnapshot` into an official PoE 2 `.build` JSON document.
pub fn build_file_from_snapshot(
    snapshot: &LiveCharacterSnapshot,
    custom_name: Option<&str>,
) -> Poe2BuildFile {
    let char_name = snapshot
        .character
        .character_name
        .as_deref()
        .unwrap_or("ExileTome");
    let asc = snapshot.character.class_or_ascendancy.clone();

    let name = custom_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("{char_name} — ExileTome Live Export"));

    let passives: Vec<String> = if !snapshot.allocated_passives.is_empty() {
        snapshot.allocated_passives.keys().cloned().collect()
    } else {
        snapshot
            .oauth_passive_hashes
            .iter()
            .map(ToString::to_string)
            .collect()
    };

    let skills: Vec<Poe2BuildSkill> = snapshot
        .skill_groups
        .iter()
        .map(|g| Poe2BuildSkill {
            slot: g.slot.clone(),
            gem_name: g.active_gem.clone(),
            level: g.level.unwrap_or(1),
            quality: g.quality.unwrap_or(0),
            supports: g.supports.clone(),
        })
        .collect();

    let inventory_slots: Vec<Poe2BuildSlotNote> = snapshot
        .equipped_items
        .values()
        .map(|item| {
            let mut summary = format!("{} ({})", item.name, item.base_type);
            if !item.explicits.is_empty() {
                summary.push_str(" — ");
                summary.push_str(&item.explicits.join("; "));
            }
            Poe2BuildSlotNote {
                slot_id: item.slot.as_key().to_string(),
                notes: summary,
            }
        })
        .collect();

    Poe2BuildFile {
        name,
        author: Some("ExileTome Desktop".to_string()),
        link: None,
        description: Some(format!(
            "Exported by ExileTome from Lv. {} {} ({} passives, {} equipped items).",
            snapshot.character.level.unwrap_or(1),
            asc.as_deref().unwrap_or("Exile"),
            passives.len(),
            inventory_slots.len(),
        )),
        ascendancy: asc,
        passives,
        skills,
        inventory_slots,
    }
}

/// Lists all `.build` files currently inside the PoE 2 `BuildPlanner/` folder.
pub fn list_build_planner_files(
    dir: &Path,
) -> Result<Vec<BuildPlannerFileEntry>, BuildPlannerError> {
    if !dir.exists() {
        return Ok(Vec::new());
    }

    let mut entries = Vec::new();
    for entry in fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some("build") {
            let filename = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string();
            let parsed = fs::read_to_string(&path)
                .ok()
                .and_then(|txt| serde_json::from_str::<serde_json::Value>(&txt).ok());
            let build_name = parsed
                .as_ref()
                .and_then(|v| v.get("name"))
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);
            let passives_count = parsed
                .as_ref()
                .and_then(|v| v.get("passives"))
                .and_then(serde_json::Value::as_array)
                .map(Vec::len)
                .unwrap_or(0);
            let skills_count = parsed
                .as_ref()
                .and_then(|v| v.get("skills"))
                .and_then(serde_json::Value::as_array)
                .map(Vec::len)
                .unwrap_or(0);
            entries.push(BuildPlannerFileEntry {
                filename,
                path: path.to_string_lossy().to_string(),
                build_name,
                passives_count,
                skills_count,
            });
        }
    }
    entries.sort_by(|a, b| a.filename.cmp(&b.filename));
    Ok(entries)
}

/// Atomically writes a `.build` JSON file into PoE 2's official `BuildPlanner/` directory,
/// verifying canonical parent containment and using a unique temp file.
pub fn export_build_planner_file(
    dir: &Path,
    build_file: &Poe2BuildFile,
) -> Result<PathBuf, BuildPlannerError> {
    fs::create_dir_all(dir)?;
    let canonical_dir = fs::canonicalize(dir)?;
    if !canonical_dir.is_dir() {
        return Err(BuildPlannerError::DirectoryNotFound);
    }

    let filename = sanitize_build_filename(&build_file.name)?;
    let mut components = Path::new(&filename).components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(_)), None) => {}
        _ => return Err(BuildPlannerError::InvalidFilename),
    }

    let target = canonical_dir.join(&filename);
    if target.parent() != Some(canonical_dir.as_path()) {
        return Err(BuildPlannerError::InvalidFilename);
    }
    if let Ok(meta) = fs::symlink_metadata(&target) {
        if meta.file_type().is_symlink() {
            return Err(BuildPlannerError::InvalidFilename);
        }
    }

    let tmp = unique_temp_path(&canonical_dir, &format!(".{filename}"));
    let json = serde_json::to_string_pretty(build_file)?;
    if let Err(e) = fs::write(&tmp, json).and_then(|()| fs::rename(&tmp, &target)) {
        let _ = fs::remove_file(&tmp);
        return Err(BuildPlannerError::Io(e));
    }
    Ok(target)
}
