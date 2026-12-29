use crate::models::DiscoveredPaths;
use directories::{BaseDirs, UserDirs};
use regex::Regex;
use std::path::{Path, PathBuf};

const POE2_STEAM_APP_ID: &str = "2694490";

/// Cross-platform discovery of official Path of Exile 2 user/log directories.
/// Strictly read-only inspection of standard Steam / Standalone / Proton paths.
pub fn discover_poe2_paths() -> DiscoveredPaths {
    let snapshot_file_path = default_snapshot_path().to_string_lossy().to_string();
    let mut client_log_path: Option<PathBuf> = None;
    let mut build_planner_dir: Option<PathBuf> = None;
    let mut pob2_builds_dir: Option<PathBuf> = None;

    // 1. Check explicit environment overrides first (great for custom installs & tests)
    if let Ok(env_log) = std::env::var("EXILETOME_CLIENT_LOG") {
        let p = PathBuf::from(env_log);
        if p.exists() {
            client_log_path = Some(p);
        }
    }
    if let Ok(env_bp) = std::env::var("EXILETOME_BUILD_PLANNER_DIR") {
        let p = PathBuf::from(env_bp);
        if p.exists() {
            build_planner_dir = Some(p);
        }
    }

    let steam_roots = collect_steam_library_roots();

    for root in &steam_roots {
        if client_log_path.is_none() {
            let candidate = root.join("steamapps/common/Path of Exile 2/logs/Client.txt");
            if candidate.exists() {
                client_log_path = Some(candidate);
            }
        }
        if build_planner_dir.is_none() {
            // Linux Steam Proton prefix path
            let proton_bp = root
                .join("steamapps/compatdata")
                .join(POE2_STEAM_APP_ID)
                .join(
                    "pfx/drive_c/users/steamuser/Documents/My Games/Path of Exile 2/BuildPlanner",
                );
            if proton_bp.exists() {
                build_planner_dir = Some(proton_bp);
            } else {
                // If PoE 2 My Games folder exists without BuildPlanner subfolder yet
                let proton_mygames = root
                    .join("steamapps/compatdata")
                    .join(POE2_STEAM_APP_ID)
                    .join("pfx/drive_c/users/steamuser/Documents/My Games/Path of Exile 2");
                if proton_mygames.exists() {
                    build_planner_dir = Some(proton_mygames.join("BuildPlanner"));
                }
            }
        }
    }

    // 2. Native Windows / macOS / standalone fallback paths
    if let Some(user_dirs) = UserDirs::new() {
        if let Some(docs) = user_dirs.document_dir() {
            if build_planner_dir.is_none() {
                let native_bp = docs.join("My Games/Path of Exile 2/BuildPlanner");
                let native_poe2 = docs.join("My Games/Path of Exile 2");
                if native_bp.exists() || native_poe2.exists() {
                    build_planner_dir = Some(native_bp);
                }
            }

            let pob2_docs = docs.join("Path of Building (PoE2)/Builds");
            if pob2_docs.exists() {
                pob2_builds_dir = Some(pob2_docs);
            }
        }
    }

    if let Some(base) = BaseDirs::new() {
        let home = base.home_dir();
        if client_log_path.is_none() {
            // Windows standalone default
            let win_standalone = PathBuf::from(
                "C:/Program Files (x86)/Grinding Gear Games/Path of Exile 2/logs/Client.txt",
            );
            if win_standalone.exists() {
                client_log_path = Some(win_standalone);
            }
            // macOS Steam / standalone
            let mac_log = home.join("Library/Application Support/Steam/steamapps/common/Path of Exile 2/logs/Client.txt");
            if mac_log.exists() {
                client_log_path = Some(mac_log);
            }
        }
        if pob2_builds_dir.is_none() {
            // Common Linux PoB2 Wine/Flatpak/native locations
            let candidates = [
                home.join(".local/share/Path of Building (PoE2)/Builds"),
                home.join(".var/app/community.pathofbuilding.PathOfBuilding/data/Path of Building (PoE2)/Builds"),
                home.join("Documents/Path of Building (PoE2)/Builds"),
            ];
            for c in candidates {
                if c.exists() {
                    pob2_builds_dir = Some(c);
                    break;
                }
            }
        }
    }

    DiscoveredPaths {
        client_log_path: client_log_path.map(|p| p.to_string_lossy().to_string()),
        build_planner_dir: build_planner_dir.map(|p| p.to_string_lossy().to_string()),
        pob2_builds_dir: pob2_builds_dir.map(|p| p.to_string_lossy().to_string()),
        snapshot_file_path,
        os: std::env::consts::OS.to_string(),
    }
}

pub fn default_exiletome_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("EXILETOME_DATA_DIR") {
        return PathBuf::from(custom);
    }
    if let Some(base) = BaseDirs::new() {
        return base.home_dir().join(".exiletome");
    }
    PathBuf::from(".exiletome")
}

pub fn default_snapshot_path() -> PathBuf {
    default_exiletome_dir().join("live-character.json")
}

/// Parses Steam `libraryfolders.vdf` across Linux, Flatpak, Windows, and macOS
/// to locate secondary disks (e.g., `/mnt/storage/steam/debian-installation`).
pub fn collect_steam_library_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut vdf_candidates: Vec<PathBuf> = Vec::new();

    if let Some(base) = BaseDirs::new() {
        let home = base.home_dir();
        let default_steam_dirs = [
            home.join(".local/share/Steam"),
            home.join(".steam/steam"),
            home.join(".steam/debian-installation"),
            home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
            home.join("Library/Application Support/Steam"),
            PathBuf::from("C:/Program Files (x86)/Steam"),
            PathBuf::from("C:/Program Files/Steam"),
        ];

        for dir in default_steam_dirs {
            if dir.exists() {
                vdf_candidates.push(dir.join("steamapps/libraryfolders.vdf"));
                if !roots.contains(&dir) {
                    roots.push(dir);
                }
            }
        }
    }

    for vdf in vdf_candidates {
        if let Ok(content) = std::fs::read_to_string(&vdf) {
            for parsed in parse_libraryfolders_vdf(&content) {
                if !roots.contains(&parsed) {
                    roots.push(parsed);
                }
            }
        }
    }

    roots
}

pub fn parse_libraryfolders_vdf(content: &str) -> Vec<PathBuf> {
    let re = Regex::new(r#""path"\s+"([^"]+)""#).expect("valid vdf regex");
    let mut out = Vec::new();
    for cap in re.captures_iter(content) {
        if let Some(m) = cap.get(1) {
            let unescaped = m.as_str().replace("\\\\", "\\");
            let p = Path::new(&unescaped).to_path_buf();
            if !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}
