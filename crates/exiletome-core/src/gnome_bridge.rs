use crate::models::GnomeBridgeStatus;
use directories::BaseDirs;
use std::path::PathBuf;

const EXTENSION_UUID: &str = "exiletome-overlay@exiletome";
const EXT_METADATA_JSON: &str =
    include_str!("../../../gnome-extension/exiletome-overlay@exiletome/metadata.json");
const EXT_EXTENSION_JS: &str =
    include_str!("../../../gnome-extension/exiletome-overlay@exiletome/extension.js");
const EXT_STYLESHEET_CSS: &str =
    include_str!("../../../gnome-extension/exiletome-overlay@exiletome/stylesheet.css");

fn extension_install_dir() -> Option<PathBuf> {
    let base = BaseDirs::new()?;
    Some(
        base.home_dir()
            .join(".local/share/gnome-shell/extensions")
            .join(EXTENSION_UUID),
    )
}

/// Detects whether this session is GNOME on Wayland and whether the bundled
/// `exiletome-overlay@exiletome` Shell extension is installed, enabled, and currently ACTIVE.
pub fn detect_gnome_bridge_status() -> GnomeBridgeStatus {
    #[cfg(not(target_os = "linux"))]
    {
        GnomeBridgeStatus::default()
    }

    #[cfg(target_os = "linux")]
    {
        let session_type = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        let is_gnome_wayland = session_type.eq_ignore_ascii_case("wayland")
            && desktop.to_ascii_lowercase().contains("gnome");

        let ext_dir = extension_install_dir();
        let installed = ext_dir
            .as_ref()
            .is_some_and(|d| d.join("extension.js").is_file() && d.join("metadata.json").is_file());

        let mut enabled = false;
        let mut active = false;

        if is_gnome_wayland && installed {
            if let Ok(out) = std::process::Command::new("gnome-extensions")
                .env("LC_ALL", "C")
                .env("LANG", "C")
                .env("LANGUAGE", "C")
                .args(["info", EXTENSION_UUID])
                .output()
            {
                if out.status.success() {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    for line in stdout.lines() {
                        let trimmed = line.trim();
                        if let Some(val) = trimmed.strip_prefix("Enabled:") {
                            enabled = val.trim().eq_ignore_ascii_case("yes");
                        } else if let Some(val) = trimmed.strip_prefix("State:") {
                            let st = val.trim();
                            active = st.eq_ignore_ascii_case("ACTIVE")
                                || st.eq_ignore_ascii_case("ENABLED");
                        }
                    }
                }
            }
        }

        GnomeBridgeStatus {
            is_gnome_wayland,
            installed,
            enabled,
            active,
            needs_relogin: is_gnome_wayland && installed && !active,
            extension_dir: ext_dir.map(|p| p.to_string_lossy().to_string()),
        }
    }
}

/// Installs (or updates) `exiletome-overlay@exiletome` into `~/.local/share/gnome-shell/extensions/`
/// and runs `gnome-extensions enable` so GNOME Shell activates the `Main.uiGroup` overlay HUD.
pub fn install_gnome_overlay_bridge_extension() -> Result<GnomeBridgeStatus, String> {
    #[cfg(not(target_os = "linux"))]
    {
        Err("GNOME Wayland Overlay Bridge is only needed on Linux GNOME Wayland.".to_string())
    }

    #[cfg(target_os = "linux")]
    {
        let dir = extension_install_dir()
            .ok_or_else(|| "Could not resolve home directory for GNOME extensions.".to_string())?;
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("Failed creating extension directory: {e}"))?;
        std::fs::write(dir.join("metadata.json"), EXT_METADATA_JSON)
            .map_err(|e| format!("Failed writing metadata.json: {e}"))?;
        std::fs::write(dir.join("extension.js"), EXT_EXTENSION_JS)
            .map_err(|e| format!("Failed writing extension.js: {e}"))?;
        std::fs::write(dir.join("stylesheet.css"), EXT_STYLESHEET_CSS)
            .map_err(|e| format!("Failed writing stylesheet.css: {e}"))?;

        let _ = std::process::Command::new("gnome-extensions")
            .args(["enable", EXTENSION_UUID])
            .output();

        // Also ensure UUID is appended to GNOME's enabled-extensions dconf key in case GNOME Shell
        // hasn't indexed the brand-new extension folder yet on this Wayland session.
        if let Ok(out) = std::process::Command::new("gsettings")
            .args(["get", "org.gnome.shell", "enabled-extensions"])
            .output()
        {
            if out.status.success() {
                let current = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !current.contains(EXTENSION_UUID) {
                    let next = if current == "@as []" || current == "[]" {
                        format!("['{EXTENSION_UUID}']")
                    } else if let Some(inner) = current.strip_suffix(']') {
                        format!("{inner}, '{EXTENSION_UUID}']")
                    } else {
                        current
                    };
                    let _ = std::process::Command::new("gsettings")
                        .args(["set", "org.gnome.shell", "enabled-extensions", &next])
                        .output();
                }
            }
        }

        Ok(detect_gnome_bridge_status())
    }
}
