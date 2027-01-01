use crate::english_names::{canonicalize_stash_item_to_english, display_name_for_english};
use crate::ledger::{
    build_ai_context_json_with_tree, build_compact_triage_rubric_json, is_archetype_switch,
    BuildPathOption, CharacterLedger, DropVerdict, EvaluatedDrop, LedgerPatch,
    PassiveRecommendation,
};
use crate::models::{
    CapturedStashItem, DataSource, GearSlot, GemLinkGroup, ItemRarity, LiveCharacterSnapshot,
};
use crate::skilltree::SkillTreeGraph;
use crate::stash::{
    canonicalize_stash_stack_fields, parse_required_level, StashAuditAction, StashDrawer,
    StashStackItem,
};
use crate::store::{load_json_or_default, save_json_atomic, PrivateTempDir, PrivateTempImage};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use chrono::Utc;
use directories::BaseDirs;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use thiserror::Error;
use tokio::process::Command;

const AI_TURN_TIMEOUT_SECS: u64 = 90;
/// Strict latency budget for real-time Drop Triage & Passive Frontier re-analysis.
pub const AI_TRIAGE_TIMEOUT_SECS: u64 = 30;
const AI_TEST_TIMEOUT_SECS: u64 = 35;
const MAX_VISION_IMAGE_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiCallTier {
    /// Fast low-effort pass for real-time Drop Triage (`<=30s`) and Passive Frontier ranking.
    FastTriage,
    /// High-output fast pass for full-tab Vision Stash scans (20-40+ stacks).
    VisionBatch,
    /// Deeper strategic reasoning for full Build Setup & Coaching chat.
    Strategist,
}

const AGY_SHARED_SERVER_CACHE_TTL: Duration = Duration::from_secs(45);

struct AgySharedServerCache {
    running: bool,
    checked_at: Instant,
}

static AGY_SHARED_SERVER_CACHE: Mutex<Option<AgySharedServerCache>> = Mutex::new(None);

pub(crate) fn parse_agy_server_status_running(stdout: &str) -> bool {
    let lower = stdout.to_lowercase();
    if lower.contains("not running") || lower.contains("stopped") || lower.contains("inactive") {
        return false;
    }
    lower.contains("running") || lower.contains("active")
}

fn cached_agy_shared_server_running() -> Option<bool> {
    let guard = AGY_SHARED_SERVER_CACHE.lock().ok()?;
    let entry = guard.as_ref()?;
    if entry.checked_at.elapsed() < AGY_SHARED_SERVER_CACHE_TTL {
        Some(entry.running)
    } else {
        None
    }
}

fn set_agy_shared_server_cache(running: bool) {
    if let Ok(mut guard) = AGY_SHARED_SERVER_CACHE.lock() {
        *guard = Some(AgySharedServerCache {
            running,
            checked_at: Instant::now(),
        });
    }
}

#[derive(Debug, Error)]
pub enum AiError {
    #[error("AI provider is not configured yet. Connect Antigravity, Claude, ChatGPT, or an API key in Setup.")]
    NotConfigured,
    #[error(
        "CLI binary '{binary}' was not found on this machine. Install it or switch to an API key."
    )]
    CliNotFound { binary: String },
    #[error("Missing API key for {provider}. Paste your API key in Settings.")]
    MissingApiKey { provider: String },
    #[error("AI CLI failed ({provider}): {detail}")]
    CliFailed { provider: String, detail: String },
    #[error("AI request timed out after {secs}s ({provider})")]
    TimedOut { provider: String, secs: u64 },
    #[error("AI HTTP error ({status}): {body}")]
    HttpApi { status: u16, body: String },
    #[error("HTTP transport error: {0}")]
    Transport(#[from] reqwest::Error),
    #[error("Could not parse structured AI response: {0}")]
    InvalidResponse(String),
    #[error("Invalid screen image for AI Vision: {0}")]
    InvalidImage(String),
    #[error("Invalid AI model identifier: {0}")]
    InvalidModel(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AiProviderKind {
    #[default]
    AntigravityCli,
    GeminiApi,
    ClaudeCli,
    AnthropicApi,
    CodexCli,
    #[serde(rename = "openai_api")]
    OpenAiApi,
}

impl AiProviderKind {
    pub fn display_name(&self) -> &'static str {
        match self {
            AiProviderKind::AntigravityCli => "Antigravity (Gemini Subscription)",
            AiProviderKind::GeminiApi => "Gemini API Key",
            AiProviderKind::ClaudeCli => "Claude Code (Subscription)",
            AiProviderKind::AnthropicApi => "Anthropic Claude API Key",
            AiProviderKind::CodexCli => "Codex / ChatGPT (Subscription)",
            AiProviderKind::OpenAiApi => "OpenAI ChatGPT API Key",
        }
    }

    pub fn cli_binary_name(&self) -> Option<&'static str> {
        match self {
            AiProviderKind::AntigravityCli => Some("agy"),
            AiProviderKind::ClaudeCli => Some("claude"),
            AiProviderKind::CodexCli => Some("codex"),
            AiProviderKind::GeminiApi
            | AiProviderKind::AnthropicApi
            | AiProviderKind::OpenAiApi => None,
        }
    }

    pub fn cli_env_var_name(&self) -> Option<&'static str> {
        match self {
            AiProviderKind::AntigravityCli => Some("EXILETOME_AGY_BIN"),
            AiProviderKind::ClaudeCli => Some("EXILETOME_CLAUDE_BIN"),
            AiProviderKind::CodexCli => Some("EXILETOME_CODEX_BIN"),
            AiProviderKind::GeminiApi
            | AiProviderKind::AnthropicApi
            | AiProviderKind::OpenAiApi => None,
        }
    }

    pub fn default_model(&self) -> &'static str {
        match self {
            AiProviderKind::AntigravityCli => "",
            AiProviderKind::GeminiApi => "gemini-2.5-flash",
            AiProviderKind::ClaudeCli => "",
            AiProviderKind::AnthropicApi => "claude-sonnet-4-6",
            AiProviderKind::CodexCli => "",
            AiProviderKind::OpenAiApi => "gpt-4.1-mini",
        }
    }
}

/// Validates an optional custom AI model identifier against a strict allowlist:
/// empty (use provider default) or `^[A-Za-z0-9][A-Za-z0-9._:/-]{0,127}$` with no `..` segments.
pub fn validate_model_name(model: &str) -> Result<(), AiError> {
    let trimmed = model.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    if trimmed.len() > 128 {
        return Err(AiError::InvalidModel(
            "Model name must be 128 characters or fewer.".to_string(),
        ));
    }
    if trimmed.contains("..") {
        return Err(AiError::InvalidModel(
            "Model name must not contain '..'.".to_string(),
        ));
    }
    let bytes = trimmed.as_bytes();
    if !bytes[0].is_ascii_alphanumeric() {
        return Err(AiError::InvalidModel(
            "Model name must start with an ASCII letter or digit.".to_string(),
        ));
    }
    if !bytes
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'/' | b'-'))
    {
        return Err(AiError::InvalidModel(
            "Model name contains disallowed characters.".to_string(),
        ));
    }
    Ok(())
}

/// Persisted AI configuration stored at `~/.exiletome/ai-config.json` (0600 on Unix).
/// API keys are NEVER exposed back in plaintext over HTTP.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiConfig {
    #[serde(default)]
    pub provider: AiProviderKind,
    #[serde(default)]
    pub model: String,
    /// Optional dedicated fast model for <30s Drop Triage (e.g. `gemini-2.5-flash`, `claude-haiku-4-5`, `gpt-4.1-mini`).
    #[serde(default)]
    pub triage_model: String,
    #[serde(default)]
    pub gemini_api_key: String,
    #[serde(default)]
    pub anthropic_api_key: String,
    #[serde(default)]
    pub openai_api_key: String,
    #[serde(default = "default_lang")]
    pub response_language: String,
    /// Mirrors PoE 2's in-game `show_english_item_names` & `show_english_skill_names` options:
    /// keeps UI/coaching in `response_language` while displaying all PoE 2 item, gem, currency,
    /// rune, and passive names in official English.
    #[serde(default = "default_english_game_names")]
    pub english_game_names: bool,
}

fn default_lang() -> String {
    "pt-BR".to_string()
}

fn default_english_game_names() -> bool {
    true
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            provider: AiProviderKind::AntigravityCli,
            model: String::new(),
            triage_model: String::new(),
            gemini_api_key: String::new(),
            anthropic_api_key: String::new(),
            openai_api_key: String::new(),
            response_language: default_lang(),
            english_game_names: default_english_game_names(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CliDetectionInfo {
    pub installed: bool,
    pub path: Option<String>,
}

/// Safe public projection of `AiConfig` returned to the UI (no raw secrets!).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiPublicStatus {
    pub provider: AiProviderKind,
    pub provider_label: String,
    /// Raw custom model override (empty string when using the provider's default model).
    pub model: String,
    /// Optional dedicated fast triage model override.
    #[serde(default)]
    pub triage_model: String,
    /// Default model used by `provider` when `model` is empty.
    pub default_model: String,
    pub response_language: String,
    #[serde(default = "default_english_game_names")]
    pub english_game_names: bool,
    pub configured: bool,
    pub has_gemini_key: bool,
    pub has_anthropic_key: bool,
    pub has_openai_key: bool,
    pub agy_cli: CliDetectionInfo,
    pub claude_cli: CliDetectionInfo,
    pub codex_cli: CliDetectionInfo,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AiConfigUpdate {
    pub provider: Option<AiProviderKind>,
    pub model: Option<String>,
    pub triage_model: Option<String>,
    pub gemini_api_key: Option<String>,
    pub anthropic_api_key: Option<String>,
    pub openai_api_key: Option<String>,
    pub response_language: Option<String>,
    pub english_game_names: Option<bool>,
}

impl AiConfig {
    pub fn apply_update(&mut self, upd: AiConfigUpdate) -> Result<(), AiError> {
        let next_model = match upd.model {
            Some(m) => {
                let trimmed = m.trim().to_string();
                validate_model_name(&trimmed)?;
                Some(trimmed)
            }
            None => None,
        };
        let next_triage_model = match upd.triage_model {
            Some(m) => {
                let trimmed = m.trim().to_string();
                validate_model_name(&trimmed)?;
                Some(trimmed)
            }
            None => None,
        };

        let provider_changed = upd.provider.is_some_and(|p| p != self.provider);

        if let Some(p) = upd.provider {
            self.provider = p;
        }
        if let Some(m) = next_model {
            self.model = m;
        } else if provider_changed {
            self.model.clear();
        }
        if let Some(tm) = next_triage_model {
            self.triage_model = tm;
        } else if provider_changed {
            self.triage_model.clear();
        }
        if let Some(k) = upd.gemini_api_key {
            let trimmed = k.trim();
            if !trimmed.is_empty() {
                self.gemini_api_key = trimmed.to_string();
            }
        }
        if let Some(k) = upd.anthropic_api_key {
            let trimmed = k.trim();
            if !trimmed.is_empty() {
                self.anthropic_api_key = trimmed.to_string();
            }
        }
        if let Some(k) = upd.openai_api_key {
            let trimmed = k.trim();
            if !trimmed.is_empty() {
                self.openai_api_key = trimmed.to_string();
            }
        }
        if let Some(lang) = upd.response_language {
            let trimmed = lang.trim();
            if matches!(trimmed, "en" | "pt-BR") {
                self.response_language = trimmed.to_string();
            }
        }
        if let Some(en_names) = upd.english_game_names {
            self.english_game_names = en_names;
        }
        Ok(())
    }

    pub fn effective_model(&self) -> String {
        let trimmed = self.model.trim();
        if trimmed.is_empty() {
            self.provider.default_model().to_string()
        } else {
            trimmed.to_string()
        }
    }

    pub fn effective_model_for_tier(&self, tier: AiCallTier) -> String {
        if matches!(tier, AiCallTier::FastTriage | AiCallTier::VisionBatch) {
            let tm = self.triage_model.trim();
            if !tm.is_empty() {
                return tm.to_string();
            }
        }
        self.effective_model()
    }

    pub fn resolve_cli_path(&self, kind: AiProviderKind) -> Option<PathBuf> {
        let env_var = kind.cli_env_var_name()?;
        if let Ok(raw) = std::env::var(env_var) {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                let p = PathBuf::from(trimmed);
                if is_executable_file(&p) {
                    return Some(p);
                }
            }
        }
        let bin = kind.cli_binary_name()?;
        find_executable(bin)
    }

    pub fn public_status(&self) -> AiPublicStatus {
        let agy_path = self.resolve_cli_path(AiProviderKind::AntigravityCli);
        let claude_path = self.resolve_cli_path(AiProviderKind::ClaudeCli);
        let codex_path = self.resolve_cli_path(AiProviderKind::CodexCli);

        let configured = match self.provider {
            AiProviderKind::AntigravityCli => agy_path.is_some(),
            AiProviderKind::ClaudeCli => claude_path.is_some(),
            AiProviderKind::CodexCli => codex_path.is_some(),
            AiProviderKind::GeminiApi => !self.gemini_api_key.trim().is_empty(),
            AiProviderKind::AnthropicApi => !self.anthropic_api_key.trim().is_empty(),
            AiProviderKind::OpenAiApi => !self.openai_api_key.trim().is_empty(),
        };

        AiPublicStatus {
            provider: self.provider,
            provider_label: self.provider.display_name().to_string(),
            model: self.model.trim().to_string(),
            triage_model: self.triage_model.trim().to_string(),
            default_model: self.provider.default_model().to_string(),
            response_language: self.response_language.clone(),
            english_game_names: self.english_game_names,
            configured,
            has_gemini_key: !self.gemini_api_key.trim().is_empty(),
            has_anthropic_key: !self.anthropic_api_key.trim().is_empty(),
            has_openai_key: !self.openai_api_key.trim().is_empty(),
            agy_cli: CliDetectionInfo {
                installed: agy_path.is_some(),
                path: agy_path.map(|p| p.to_string_lossy().to_string()),
            },
            claude_cli: CliDetectionInfo {
                installed: claude_path.is_some(),
                path: claude_path.map(|p| p.to_string_lossy().to_string()),
            },
            codex_cli: CliDetectionInfo {
                installed: codex_path.is_some(),
                path: codex_path.map(|p| p.to_string_lossy().to_string()),
            },
        }
    }
}

pub(crate) fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        (meta.permissions().mode() & 0o111) != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

pub fn load_ai_config(path: &Path) -> AiConfig {
    load_json_or_default(path)
}

pub fn save_ai_config_atomic(path: &Path, config: &AiConfig) -> std::io::Result<()> {
    save_json_atomic(path, config, true)
}

/// Passively searches standard PATH and user install locations for a CLI executable
/// (`agy`, `claude`, `codex`) without invoking it.
pub fn find_executable(name: &str) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    let exe_names: Vec<String> = if cfg!(windows) {
        vec![
            format!("{name}.exe"),
            format!("{name}.cmd"),
            name.to_string(),
        ]
    } else {
        vec![name.to_string()]
    };

    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for exe in &exe_names {
                candidates.push(dir.join(exe));
            }
        }
    }

    if let Some(base) = BaseDirs::new() {
        let home = base.home_dir();
        let extra_dirs = [
            home.join(".local/bin"),
            home.join(".npm-global/bin"),
            home.join(".cargo/bin"),
            home.join("bin"),
            PathBuf::from("/usr/local/bin"),
            PathBuf::from("/opt/homebrew/bin"),
        ];
        for dir in extra_dirs {
            for exe in &exe_names {
                candidates.push(dir.join(exe));
            }
        }
    }

    candidates.into_iter().find(|p| is_executable_file(p))
}

/// Spawns the official CLI sign-in command (`agy login` / `claude auth login` / `codex login`)
/// so the user completes subscription authentication directly in their browser (same pattern as Harpia).
pub fn launch_cli_login(config: &AiConfig, kind: AiProviderKind) -> Result<String, AiError> {
    let Some(bin_name) = kind.cli_binary_name() else {
        return Err(AiError::InvalidResponse(
            "API key providers do not use browser CLI login.".to_string(),
        ));
    };
    let exe = config
        .resolve_cli_path(kind)
        .ok_or_else(|| AiError::CliNotFound {
            binary: bin_name.to_string(),
        })?;

    let args: &[&str] = match kind {
        AiProviderKind::AntigravityCli => &["login"],
        AiProviderKind::ClaudeCli => &["auth", "login"],
        AiProviderKind::CodexCli => &["login"],
        _ => &[],
    };

    std::process::Command::new(&exe)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()?;

    Ok(format!(
        "Started '{} {}' — complete sign-in in your browser, then click Test Connection.",
        bin_name,
        args.join(" ")
    ))
}

/// Extracts the outermost balanced JSON object `{ ... }` from an AI text response,
/// cleanly handling optional markdown ```json fences or surrounding prose.
fn scan_balanced_json_object(input: &str) -> Option<serde_json::Value> {
    let bytes = input.as_bytes();
    let mut start_idx: Option<usize> = None;
    let mut depth = 0i32;
    let mut in_str = false;
    let mut escaped = false;

    for (i, &b) in bytes.iter().enumerate() {
        if in_str {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => {
                if depth == 0 {
                    start_idx = Some(i);
                }
                depth += 1;
            }
            b'}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    if let Some(s) = start_idx {
                        let slice = &input[s..=i];
                        if let Ok(val) = serde_json::from_str::<serde_json::Value>(slice) {
                            if val.is_object() {
                                return Some(val);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    None
}

pub fn extract_json_object(raw: &str) -> Result<serde_json::Value, AiError> {
    let trimmed = raw.trim();
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
        if val.is_object() {
            return Ok(val);
        }
    }

    // Strip fenced markdown block if present
    let candidate = if let Some(start) = trimmed.find("```") {
        let rest = &trimmed[start + 3..];
        let after_lang = rest.find('\n').map(|i| &rest[i + 1..]).unwrap_or(rest);
        if let Some(end) = after_lang.rfind("```") {
            after_lang[..end].trim()
        } else {
            after_lang.trim()
        }
    } else {
        trimmed
    };

    if let Ok(val) = serde_json::from_str::<serde_json::Value>(candidate) {
        if val.is_object() {
            return Ok(val);
        }
    }

    if let Some(val) = scan_balanced_json_object(candidate) {
        return Ok(val);
    }
    if candidate != trimmed {
        if let Some(val) = scan_balanced_json_object(trimmed) {
            return Ok(val);
        }
    }

    Err(AiError::InvalidResponse(format!(
        "Expected JSON object in AI output, received: {}",
        trimmed.chars().take(240).collect::<String>()
    )))
}

fn validate_vision_image(path: &Path) -> Result<(Vec<u8>, &'static str), AiError> {
    let meta = std::fs::metadata(path)
        .map_err(|e| AiError::InvalidImage(format!("Cannot read image file: {e}")))?;
    if !meta.is_file() {
        return Err(AiError::InvalidImage("Not a regular file".to_string()));
    }
    if meta.len() == 0 || meta.len() > MAX_VISION_IMAGE_BYTES {
        return Err(AiError::InvalidImage(
            "Image size must be between 1 byte and 8 MB".to_string(),
        ));
    }
    let bytes = std::fs::read(path)?;
    let mime = if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else {
        return Err(AiError::InvalidImage(
            "Only PNG, JPEG, and WebP images are supported".to_string(),
        ));
    };
    Ok((bytes, mime))
}

fn is_inside_private_vision_dir(img: &Path) -> bool {
    if !img.is_absolute() {
        return false;
    }
    let Some(parent) = img.parent() else {
        return false;
    };
    let Ok(parent_meta) = std::fs::symlink_metadata(parent) else {
        return false;
    };
    if !parent_meta.is_dir() || parent_meta.file_type().is_symlink() {
        return false;
    }
    let Some(grandparent) = parent.parent() else {
        return false;
    };
    let expected_root = crate::discovery::default_exiletome_dir().join("tmp");
    let (Ok(gp_canon), Ok(root_canon)) = (
        std::fs::canonicalize(grandparent),
        std::fs::canonicalize(&expected_root),
    ) else {
        return false;
    };
    if gp_canon != root_canon {
        return false;
    }
    std::fs::read_dir(parent)
        .ok()
        .map(|it| it.filter_map(Result::ok).count() == 1)
        .unwrap_or(false)
}

fn ext_for_mime(mime: &str) -> &'static str {
    match mime {
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        _ => "png",
    }
}

/// Ensures the vision image passed to CLI `--add-dir` / `-i` resides inside a dedicated single-file
/// private directory under `~/.exiletome/tmp/`, staging it into a RAII `PrivateTempImage` if not.
fn prepare_cli_vision_image(
    img: &Path,
) -> Result<(PathBuf, PathBuf, Option<PrivateTempImage>), AiError> {
    let (bytes, mime) = validate_vision_image(img)?;
    if is_inside_private_vision_dir(img) {
        if let Some(parent) = img.parent() {
            return Ok((img.to_path_buf(), parent.to_path_buf(), None));
        }
    }
    let staged = PrivateTempImage::create_with_bytes(ext_for_mime(mime), &bytes)?;
    let file_path = staged.path().to_path_buf();
    let dir_path = staged.dir().to_path_buf();
    Ok((file_path, dir_path, Some(staged)))
}

enum CliWorkDirGuard {
    StagedImage(PrivateTempImage),
    EmptyDir(PrivateTempDir),
    Borrowed(PathBuf),
}

impl CliWorkDirGuard {
    fn dir(&self) -> &Path {
        match self {
            CliWorkDirGuard::StagedImage(img) => img.dir(),
            CliWorkDirGuard::EmptyDir(dir) => dir.path(),
            CliWorkDirGuard::Borrowed(path) => path.as_path(),
        }
    }
}

/// Allocates or validates an isolated `0700` working directory under `~/.exiletome/tmp/` for a
/// spawned AI CLI so it can never inherit `$HOME` or another workspace directory.
fn prepare_cli_workdir(
    image_path: Option<&Path>,
) -> Result<(Option<PathBuf>, CliWorkDirGuard), AiError> {
    if let Some(img) = image_path {
        let (effective_img, private_dir, staged) = prepare_cli_vision_image(img)?;
        let guard = match staged {
            Some(s) => CliWorkDirGuard::StagedImage(s),
            None => CliWorkDirGuard::Borrowed(private_dir),
        };
        Ok((Some(effective_img), guard))
    } else {
        let scratch = PrivateTempDir::create("cli")?;
        Ok((None, CliWorkDirGuard::EmptyDir(scratch)))
    }
}

pub(crate) fn is_batch_script(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("cmd") || ext.eq_ignore_ascii_case("bat"))
}

/// Collapses `\r` and `\n` into single spaces so CLI flag arguments never trigger Windows
/// Rust CVE-2024-24576 `InvalidInput` rejections when spawning `.cmd`/`.bat` wrappers.
pub(crate) fn collapse_cli_arg_single_line(input: &str) -> String {
    input
        .split(['\r', '\n'])
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn absolutize_exe_path(exe: &Path) -> PathBuf {
    if exe.is_absolute() {
        exe.to_path_buf()
    } else if let Ok(cwd) = std::env::current_dir() {
        cwd.join(exe)
    } else {
        exe.to_path_buf()
    }
}

fn join_windows_rel_path(base: &Path, rel: &str) -> PathBuf {
    let mut path = base.to_path_buf();
    for segment in rel.split(['\\', '/']).filter(|s| !s.is_empty()) {
        path.push(segment);
    }
    path
}

fn strip_dp0_prefix(raw: &str) -> Option<&str> {
    let lower = raw.to_ascii_lowercase();
    for prefix in ["%dp0%\\", "%dp0%/", "%~dp0\\", "%~dp0/", "%dp0%", "%~dp0"] {
        if lower.starts_with(prefix) {
            return Some(&raw[prefix.len()..]);
        }
    }
    None
}

fn is_standard_npm_shim_set_line(trimmed_line: &str) -> bool {
    let upper = trimmed_line.to_ascii_uppercase();
    let Some(rest) = upper
        .strip_prefix("SET ")
        .or_else(|| upper.strip_prefix("@SET "))
    else {
        return true;
    };
    let rest = rest.trim_start().trim_start_matches('"');
    rest.starts_with("DP0=") || rest.starts_with("_PROG=") || rest.starts_with("PATHEXT=")
}

/// Attempts to unwrap a standard npm/pnpm `.cmd` node shim (e.g. `claude.cmd`, `codex.cmd`)
/// into `(node_exe, entrypoint_js)` so Rust spawns `node` directly instead of routing through
/// `cmd.exe` (avoiding Windows CVE-2024-24576 batch-arg restrictions and 8191-char cmd limits).
pub(crate) fn resolve_npm_cmd_shim(shim_path: &Path) -> Option<(PathBuf, PathBuf)> {
    if !is_batch_script(shim_path) {
        return None;
    }
    let meta = std::fs::metadata(shim_path).ok()?;
    if !meta.is_file() || meta.len() > 16 * 1024 {
        return None;
    }
    let content = std::fs::read_to_string(shim_path).ok()?;
    let shim_dir = shim_path.parent()?;

    // Bail out if the batch script sets any custom environment variables beyond npm shim boilerplate
    for line in content.lines() {
        if !is_standard_npm_shim_set_line(line.trim()) {
            return None;
        }
    }

    let mut script_path: Option<PathBuf> = None;
    for raw_line in content.lines() {
        let trimmed = raw_line.trim();
        let Some(before_args) = trimmed.strip_suffix("%*") else {
            continue;
        };
        let before_args = before_args.trim_end();
        let Some(without_end_quote) = before_args.strip_suffix('"') else {
            continue;
        };
        let Some(open_quote_idx) = without_end_quote.rfind('"') else {
            continue;
        };
        let quoted_target = &without_end_quote[open_quote_idx + 1..];
        let Some(rel_script) = strip_dp0_prefix(quoted_target) else {
            continue;
        };
        let target_lower = rel_script.to_ascii_lowercase();
        if !(target_lower.ends_with(".js")
            || target_lower.ends_with(".mjs")
            || target_lower.ends_with(".cjs"))
        {
            continue;
        }

        let prefix_part = without_end_quote[..open_quote_idx].trim_end();
        let runner_token = prefix_part
            .rsplit(|c: char| c.is_whitespace() || c == '&' || c == '|')
            .next()
            .unwrap_or("")
            .trim_matches('"')
            .to_ascii_lowercase();
        let is_node_runner = runner_token == "%_prog%"
            || runner_token == "node"
            || runner_token == "node.exe"
            || runner_token.ends_with("\\node.exe")
            || runner_token.ends_with("/node.exe");
        if !is_node_runner {
            continue;
        }

        let candidate = join_windows_rel_path(shim_dir, rel_script);
        if candidate.is_file() {
            script_path = Some(candidate);
            break;
        }
    }

    let script = script_path?;
    let sibling_node = if cfg!(windows) {
        shim_dir.join("node.exe")
    } else {
        shim_dir.join("node")
    };
    let node_exe = if is_executable_file(&sibling_node) {
        sibling_node
    } else {
        find_executable("node")?
    };
    if is_batch_script(&node_exe) {
        return None;
    }
    Some((node_exe, script))
}

/// Builds a `tokio::process::Command` for a CLI executable, absolutizing relative paths before
/// `current_dir` is changed and unwrapping standard npm `.cmd` shims to `node <script.js>` when
/// available. Returns `(command, is_batch_script)`.
fn build_cli_command(exe: &Path) -> (Command, bool) {
    let abs_exe = absolutize_exe_path(exe);
    if let Some((node_exe, script_path)) = resolve_npm_cmd_shim(&abs_exe) {
        let mut cmd = Command::new(node_exe);
        cmd.arg(script_path);
        return (cmd, false);
    }
    let batch = is_batch_script(&abs_exe);
    (Command::new(abs_exe), batch)
}

async fn run_cli_command(
    mut cmd: Command,
    stdin_payload: Option<&str>,
    provider: &str,
    timeout_secs: u64,
) -> Result<std::process::Output, AiError> {
    cmd.kill_on_drop(true);
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());
    if stdin_payload.is_some() {
        cmd.stdin(std::process::Stdio::piped());
    } else {
        cmd.stdin(std::process::Stdio::null());
    }

    let mut child = cmd.spawn()?;
    let payload = stdin_payload.map(str::to_owned);
    let stdin_opt = child.stdin.take();

    let fut = async move {
        let write_fut = async move {
            if let (Some(mut stdin), Some(text)) = (stdin_opt, payload) {
                use tokio::io::AsyncWriteExt;
                if let Err(e) = stdin.write_all(text.as_bytes()).await {
                    if e.kind() != std::io::ErrorKind::BrokenPipe {
                        return Err(e);
                    }
                }
                let _ = stdin.shutdown().await;
            }
            Ok::<(), std::io::Error>(())
        };
        let output_fut = child.wait_with_output();
        let (write_res, output_res) = tokio::join!(write_fut, output_fut);
        let output = output_res?;
        if output.status.success() {
            write_res?;
        }
        Ok::<std::process::Output, std::io::Error>(output)
    };

    tokio::time::timeout(Duration::from_secs(timeout_secs), fut)
        .await
        .map_err(|_| AiError::TimedOut {
            provider: provider.to_string(),
            secs: timeout_secs,
        })?
        .map_err(AiError::from)
}

fn build_api_http_client(timeout_secs: u64) -> Result<reqwest::Client, AiError> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(AiError::from)
}

async fn run_ai_raw(
    config: &AiConfig,
    system_prompt: &str,
    user_prompt: &str,
    image_path: Option<&Path>,
    timeout_secs: u64,
    tier: AiCallTier,
) -> Result<String, AiError> {
    validate_model_name(config.model.trim())?;
    validate_model_name(config.triage_model.trim())?;
    validate_model_name(&config.effective_model_for_tier(tier))?;

    match config.provider {
        AiProviderKind::AntigravityCli => {
            run_antigravity_cli(
                config,
                system_prompt,
                user_prompt,
                image_path,
                timeout_secs,
                tier,
            )
            .await
        }
        AiProviderKind::ClaudeCli => {
            run_claude_cli(
                config,
                system_prompt,
                user_prompt,
                image_path,
                timeout_secs,
                tier,
            )
            .await
        }
        AiProviderKind::CodexCli => {
            run_codex_cli(
                config,
                system_prompt,
                user_prompt,
                image_path,
                timeout_secs,
                tier,
            )
            .await
        }
        AiProviderKind::GeminiApi => {
            run_gemini_api(
                config,
                system_prompt,
                user_prompt,
                image_path,
                timeout_secs,
                tier,
            )
            .await
        }
        AiProviderKind::AnthropicApi => {
            run_anthropic_api(
                config,
                system_prompt,
                user_prompt,
                image_path,
                timeout_secs,
                tier,
            )
            .await
        }
        AiProviderKind::OpenAiApi => {
            run_openai_api(
                config,
                system_prompt,
                user_prompt,
                image_path,
                timeout_secs,
                tier,
            )
            .await
        }
    }
}

async fn check_agy_shared_server_running(exe: &Path) -> bool {
    let (mut cmd, _) = build_cli_command(exe);
    cmd.args(["server", "status"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    let ok = match tokio::time::timeout(Duration::from_secs(2), cmd.output()).await {
        Ok(Ok(out)) if out.status.success() => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            parse_agy_server_status_running(&stdout)
        }
        _ => false,
    };
    set_agy_shared_server_cache(ok);
    ok
}

async fn run_antigravity_cli(
    config: &AiConfig,
    system_prompt: &str,
    user_prompt: &str,
    image_path: Option<&Path>,
    timeout_secs: u64,
    tier: AiCallTier,
) -> Result<String, AiError> {
    let exe = config
        .resolve_cli_path(AiProviderKind::AntigravityCli)
        .ok_or_else(|| AiError::CliNotFound {
            binary: "agy".to_string(),
        })?;
    let model = if matches!(tier, AiCallTier::FastTriage | AiCallTier::VisionBatch)
        && !config.triage_model.trim().is_empty()
    {
        config.triage_model.trim()
    } else {
        config.model.trim()
    };
    let use_shared_server = match cached_agy_shared_server_running() {
        Some(cached) => cached,
        None => check_agy_shared_server_running(&exe).await,
    };
    let effort = match tier {
        AiCallTier::FastTriage | AiCallTier::VisionBatch => Some("low"),
        AiCallTier::Strategist => Some("medium"),
    };
    let res = run_antigravity_cli_with_opts(
        &exe,
        model,
        system_prompt,
        user_prompt,
        image_path,
        timeout_secs,
        effort,
        use_shared_server,
    )
    .await;
    if use_shared_server && res.is_err() {
        set_agy_shared_server_cache(false);
    }
    res
}

#[cfg(test)]
pub(crate) async fn run_antigravity_cli_with_exe(
    exe: &Path,
    model: &str,
    system_prompt: &str,
    user_prompt: &str,
    image_path: Option<&Path>,
    timeout_secs: u64,
) -> Result<String, AiError> {
    run_antigravity_cli_with_opts(
        exe,
        model,
        system_prompt,
        user_prompt,
        image_path,
        timeout_secs,
        None,
        false,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn run_antigravity_cli_with_opts(
    exe: &Path,
    model: &str,
    system_prompt: &str,
    user_prompt: &str,
    image_path: Option<&Path>,
    timeout_secs: u64,
    effort: Option<&str>,
    use_shared_server: bool,
) -> Result<String, AiError> {
    let (vision_img, work_dir_guard) = prepare_cli_workdir(image_path)?;
    let work_dir = work_dir_guard.dir();
    let mut prompt = format!("{system_prompt}\n\n{user_prompt}");
    let (mut cmd, is_batch_script) = build_cli_command(exe);
    cmd.current_dir(work_dir);
    cmd.args([
        "--output-format",
        "json",
        "--disable-slash-commands",
        "--print-timeout",
        &format!("{timeout_secs}s"),
    ]);
    if !use_shared_server {
        cmd.arg("--no-server");
    }
    if let Some(eff) = effort {
        cmd.args(["--effort", eff]);
    }

    if let Some(effective_img) = vision_img {
        cmd.arg("--add-dir").arg(work_dir);
        prompt.push_str(&format!(
            "\n\nInspect the Path of Exile 2 screenshot image file at: {}",
            effective_img.display()
        ));
    }

    if !model.is_empty() {
        cmd.arg("--model").arg(model);
    }
    let cli_prompt = if is_batch_script {
        collapse_cli_arg_single_line(&prompt)
    } else {
        prompt
    };
    cmd.arg("-p").arg(cli_prompt);

    let output = run_cli_command(cmd, None, "Antigravity CLI", timeout_secs + 5).await?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    // Parse agy JSON envelope: {"status":"DONE"|"ERROR","response":"...","error":"..."}
    if let Ok(env) = extract_json_object(&stdout) {
        let status = env.get("status").and_then(|v| v.as_str()).unwrap_or("");
        if status.eq_ignore_ascii_case("ERROR") {
            let err_msg = env
                .get("error")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("Antigravity CLI returned an error");
            return Err(AiError::CliFailed {
                provider: "Antigravity CLI".to_string(),
                detail: err_msg.to_string(),
            });
        }
        if let Some(resp) = env.get("response").and_then(|v| v.as_str()) {
            if !resp.trim().is_empty() {
                return Ok(resp.to_string());
            }
        }
    }

    if !output.status.success() {
        let detail = if !stderr.trim().is_empty() {
            stderr.trim().to_string()
        } else {
            stdout.trim().to_string()
        };
        return Err(AiError::CliFailed {
            provider: "Antigravity CLI".to_string(),
            detail: if detail.is_empty() {
                format!("Exit code {:?}", output.status.code())
            } else {
                detail
            },
        });
    }

    Ok(stdout)
}

async fn run_claude_cli(
    config: &AiConfig,
    system_prompt: &str,
    user_prompt: &str,
    image_path: Option<&Path>,
    timeout_secs: u64,
    tier: AiCallTier,
) -> Result<String, AiError> {
    let exe = config
        .resolve_cli_path(AiProviderKind::ClaudeCli)
        .ok_or_else(|| AiError::CliNotFound {
            binary: "claude".to_string(),
        })?;
    let model = if matches!(tier, AiCallTier::FastTriage | AiCallTier::VisionBatch)
        && !config.triage_model.trim().is_empty()
    {
        config.triage_model.trim()
    } else {
        config.model.trim()
    };
    run_claude_cli_with_exe(
        &exe,
        model,
        system_prompt,
        user_prompt,
        image_path,
        timeout_secs,
    )
    .await
}

pub(crate) async fn run_claude_cli_with_exe(
    exe: &Path,
    model: &str,
    system_prompt: &str,
    user_prompt: &str,
    image_path: Option<&Path>,
    timeout_secs: u64,
) -> Result<String, AiError> {
    let (vision_img, work_dir_guard) = prepare_cli_workdir(image_path)?;
    let work_dir = work_dir_guard.dir();
    let mut prompt = user_prompt.to_string();
    let single_line_system = collapse_cli_arg_single_line(system_prompt);
    let (mut cmd, _is_batch_script) = build_cli_command(exe);
    cmd.current_dir(work_dir);
    cmd.args([
        "-p",
        "--output-format",
        "json",
        "--system-prompt",
        &single_line_system,
    ]);

    if let Some(effective_img) = vision_img {
        cmd.args(["--tools", "Read", "--allowedTools", "Read"]);
        cmd.arg("--add-dir").arg(work_dir);
        prompt.push_str(&format!(
            "\n\nInspect the Path of Exile 2 screenshot image file at: {}",
            effective_img.display()
        ));
    } else {
        cmd.args(["--tools", ""]);
    }

    if !model.is_empty() {
        cmd.arg("--model").arg(model);
    }

    let output = run_cli_command(cmd, Some(&prompt), "Claude Code CLI", timeout_secs).await?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    if let Ok(env) = extract_json_object(&stdout) {
        let is_err = env
            .get("is_error")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if let Some(res) = env.get("result").and_then(|v| v.as_str()) {
            if is_err {
                return Err(AiError::CliFailed {
                    provider: "Claude Code CLI".to_string(),
                    detail: res.to_string(),
                });
            }
            return Ok(res.to_string());
        }
    }

    if !output.status.success() {
        return Err(AiError::CliFailed {
            provider: "Claude Code CLI".to_string(),
            detail: if !stderr.trim().is_empty() {
                stderr.trim().to_string()
            } else {
                stdout.trim().to_string()
            },
        });
    }
    Ok(stdout)
}

async fn run_codex_cli(
    config: &AiConfig,
    system_prompt: &str,
    user_prompt: &str,
    image_path: Option<&Path>,
    timeout_secs: u64,
    tier: AiCallTier,
) -> Result<String, AiError> {
    let exe = config
        .resolve_cli_path(AiProviderKind::CodexCli)
        .ok_or_else(|| AiError::CliNotFound {
            binary: "codex".to_string(),
        })?;
    let model = if matches!(tier, AiCallTier::FastTriage | AiCallTier::VisionBatch)
        && !config.triage_model.trim().is_empty()
    {
        config.triage_model.trim()
    } else {
        config.model.trim()
    };
    run_codex_cli_with_exe(
        &exe,
        model,
        system_prompt,
        user_prompt,
        image_path,
        timeout_secs,
    )
    .await
}

pub(crate) async fn run_codex_cli_with_exe(
    exe: &Path,
    model: &str,
    system_prompt: &str,
    user_prompt: &str,
    image_path: Option<&Path>,
    timeout_secs: u64,
) -> Result<String, AiError> {
    let (vision_img, work_dir_guard) = prepare_cli_workdir(image_path)?;
    let combined = format!("{system_prompt}\n\n{user_prompt}");
    let (mut cmd, _is_batch_script) = build_cli_command(exe);
    cmd.current_dir(work_dir_guard.dir());
    cmd.args(["exec", "--skip-git-repo-check", "--sandbox", "read-only"]);

    if !model.is_empty() {
        cmd.arg("-m").arg(model);
    }
    if let Some(effective_img) = vision_img {
        cmd.arg("-i").arg(&effective_img);
    }
    cmd.arg("-");

    let output = run_cli_command(cmd, Some(&combined), "Codex CLI", timeout_secs).await?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    if !output.status.success() {
        return Err(AiError::CliFailed {
            provider: "Codex CLI".to_string(),
            detail: if !stderr.trim().is_empty() {
                stderr.trim().to_string()
            } else {
                stdout.trim().to_string()
            },
        });
    }
    Ok(stdout)
}

async fn run_gemini_api(
    config: &AiConfig,
    system_prompt: &str,
    user_prompt: &str,
    image_path: Option<&Path>,
    timeout_secs: u64,
    tier: AiCallTier,
) -> Result<String, AiError> {
    let key = config.gemini_api_key.trim();
    if key.is_empty() {
        return Err(AiError::MissingApiKey {
            provider: "Gemini".to_string(),
        });
    }
    let model = config.effective_model_for_tier(tier);
    let url =
        format!("https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent");

    let mut parts = vec![serde_json::json!({ "text": user_prompt })];
    if let Some(img) = image_path {
        let (bytes, mime) = validate_vision_image(img)?;
        parts.push(serde_json::json!({
            "inline_data": {
                "mime_type": mime,
                "data": STANDARD.encode(bytes),
            }
        }));
    }

    let body = serde_json::json!({
        "system_instruction": { "parts": [{ "text": system_prompt }] },
        "contents": [{ "role": "user", "parts": parts }],
        "generationConfig": {
            "responseMimeType": "application/json",
            "temperature": 0.2,
        }
    });

    let client = build_api_http_client(timeout_secs)?;
    let resp = client
        .post(&url)
        .header("x-goog-api-key", key)
        .json(&body)
        .send()
        .await?;

    let status = resp.status().as_u16();
    let text = resp.text().await.unwrap_or_default();
    if !(200..300).contains(&status) {
        return Err(AiError::HttpApi { status, body: text });
    }
    let parsed: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| AiError::InvalidResponse(e.to_string()))?;
    parsed["candidates"][0]["content"]["parts"][0]["text"]
        .as_str()
        .map(ToString::to_string)
        .ok_or_else(|| {
            AiError::InvalidResponse("Gemini response missing text candidate".to_string())
        })
}

pub(crate) fn anthropic_max_tokens(tier: AiCallTier, has_image: bool) -> u32 {
    match tier {
        AiCallTier::VisionBatch => 4096,
        AiCallTier::FastTriage if has_image => 2048,
        AiCallTier::FastTriage => 900,
        AiCallTier::Strategist => 2048,
    }
}

async fn run_anthropic_api(
    config: &AiConfig,
    system_prompt: &str,
    user_prompt: &str,
    image_path: Option<&Path>,
    timeout_secs: u64,
    tier: AiCallTier,
) -> Result<String, AiError> {
    let key = config.anthropic_api_key.trim();
    if key.is_empty() {
        return Err(AiError::MissingApiKey {
            provider: "Anthropic Claude".to_string(),
        });
    }
    let model = config.effective_model_for_tier(tier);
    let max_tokens = anthropic_max_tokens(tier, image_path.is_some());
    let mut content = vec![serde_json::json!({ "type": "text", "text": user_prompt })];
    if let Some(img) = image_path {
        let (bytes, mime) = validate_vision_image(img)?;
        content.push(serde_json::json!({
            "type": "image",
            "source": {
                "type": "base64",
                "media_type": mime,
                "data": STANDARD.encode(bytes),
            }
        }));
    }

    let body = serde_json::json!({
        "model": model,
        "max_tokens": max_tokens,
        "system": system_prompt,
        "messages": [{ "role": "user", "content": content }],
    });

    let client = build_api_http_client(timeout_secs)?;
    let resp = client
        .post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", key)
        .header("anthropic-version", "2023-06-01")
        .json(&body)
        .send()
        .await?;

    let status = resp.status().as_u16();
    let text = resp.text().await.unwrap_or_default();
    if !(200..300).contains(&status) {
        return Err(AiError::HttpApi { status, body: text });
    }
    let parsed: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| AiError::InvalidResponse(e.to_string()))?;
    parsed["content"][0]["text"]
        .as_str()
        .map(ToString::to_string)
        .ok_or_else(|| {
            AiError::InvalidResponse("Anthropic response missing text block".to_string())
        })
}

async fn run_openai_api(
    config: &AiConfig,
    system_prompt: &str,
    user_prompt: &str,
    image_path: Option<&Path>,
    timeout_secs: u64,
    tier: AiCallTier,
) -> Result<String, AiError> {
    let key = config.openai_api_key.trim();
    if key.is_empty() {
        return Err(AiError::MissingApiKey {
            provider: "OpenAI".to_string(),
        });
    }
    let model = config.effective_model_for_tier(tier);
    let user_content: serde_json::Value = if let Some(img) = image_path {
        let (bytes, mime) = validate_vision_image(img)?;
        let data_uri = format!("data:{mime};base64,{}", STANDARD.encode(bytes));
        serde_json::json!([
            { "type": "text", "text": user_prompt },
            { "type": "image_url", "image_url": { "url": data_uri } },
        ])
    } else {
        serde_json::Value::String(user_prompt.to_string())
    };

    let body = serde_json::json!({
        "model": model,
        "response_format": { "type": "json_object" },
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": user_content },
        ],
    });

    let client = build_api_http_client(timeout_secs)?;
    let resp = client
        .post("https://api.openai.com/v1/chat/completions")
        .bearer_auth(key)
        .json(&body)
        .send()
        .await?;

    let status = resp.status().as_u16();
    let text = resp.text().await.unwrap_or_default();
    if !(200..300).contains(&status) {
        return Err(AiError::HttpApi { status, body: text });
    }
    let parsed: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| AiError::InvalidResponse(e.to_string()))?;
    parsed["choices"][0]["message"]["content"]
        .as_str()
        .map(ToString::to_string)
        .ok_or_else(|| AiError::InvalidResponse("OpenAI response missing message".to_string()))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiTestResult {
    pub ok: bool,
    pub provider: String,
    pub latency_ms: u64,
    pub message: String,
}

/// Runs a tiny live probe against the currently selected AI provider.
pub async fn test_ai_connection(config: &AiConfig) -> Result<AiTestResult, AiError> {
    let start = Instant::now();
    let raw = run_ai_raw(
        config,
        "Return strictly valid JSON: {\"ok\": true, \"message\": \"Ready\"}.",
        "Ping ExileTome AI connection check.",
        None,
        AI_TEST_TIMEOUT_SECS,
        AiCallTier::FastTriage,
    )
    .await?;
    let val = extract_json_object(&raw)?;
    let msg = val
        .get("message")
        .and_then(|v| v.as_str())
        .unwrap_or("Connected")
        .to_string();

    Ok(AiTestResult {
        ok: true,
        provider: config.provider.display_name().to_string(),
        latency_ms: start.elapsed().as_millis() as u64,
        message: msg,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategistReply {
    pub reply: String,
    #[serde(default)]
    pub suggested_paths: Vec<BuildPathOption>,
    #[serde(default)]
    pub ledger_patch: Option<LedgerPatch>,
    #[serde(default)]
    pub ready_to_lock: bool,
}

fn english_names_prompt_rule(config: &AiConfig) -> &'static str {
    if !config.english_game_names {
        return "";
    }
    if config.response_language == "pt-BR" {
        "CRITICAL TERMINOLOGY RULE (matching PoE 2's Show English Item & Skill Names option): Write all explanations/prose in Brazilian Portuguese (pt-BR), BUT ALWAYS write EVERY PoE 2 item name, base type, unique name, skill/support/spirit gem name, currency/rune/soul core name, and passive/ascendancy node name in EXACT OFFICIAL ENGLISH (e.g. 'Entangle', 'Thrashing Vines', 'Thunderstorm', 'Vulnerability', 'Keelhaul', 'Bone Wand', 'Changeling Talisman', 'Storm Rune', 'Forest Bastion', 'Forced Outcome'). Never translate item, gem, or passive names into Portuguese."
    } else {
        "Always use exact official English PoE 2 item, base type, gem, currency, rune, and passive node names."
    }
}

/// Runs a strategic build coaching / onboarding turn using the character's live state,
/// real official PoE 2 passive skill tree frontier, and persistent Ledger.
pub async fn run_strategist_chat(
    config: &AiConfig,
    snapshot: &LiveCharacterSnapshot,
    ledger: &CharacterLedger,
    tree: &SkillTreeGraph,
    user_message: &str,
    is_initial_setup: bool,
) -> Result<StrategistReply, AiError> {
    let lang_rule = if config.response_language == "pt-BR" {
        if config.english_game_names {
            "Respond in crisp, direct Brazilian Portuguese (pt-BR)."
        } else {
            "Respond in crisp, direct Brazilian Portuguese (pt-BR). Keep canonical PoE 2 node/gem names clear."
        }
    } else {
        "Respond in crisp, direct English."
    };
    let names_rule = english_names_prompt_rule(config);

    let system_prompt = format!(
        r#"You are ExileTome's Path of Exile 2 Build Strategist. {lang_rule}
{names_rule}
You ALWAYS reason from the player's actual live character state (real GGG passive graph, ascendancy, socketed jewels, gear, resistances, gems) and persistent Build Ledger.
CRITICAL GROUNDING RULES:
1. NEVER invent or hallucinate passive node names!
2. EVERY entry in `passive_roadmap` MUST use an EXACT `node_id` from `live_context.passive_graph.reachable_unallocated_main` (strictly within 1–6 hops of the player's current tree!), `live_context.passive_graph.immediate_1_hop_connected_nodes`, or `live_context.passive_graph.reachable_unallocated_ascendancy` (within 1–4 hops)! Nodes farther than 6 hops away are AUTOMATICALLY REJECTED!
3. NEVER recommend a passive node across the tree or already in `allocated_ascendancy`, `allocated_notables_and_jewels`, or `planned_passive_ids`!
4. Check `live_context.passive_graph.estimated_unspent_main_points` (usually 1 pt per level-up!). Prioritize the CLOSEST high-impact connected Main Tree nodes FIRST (1–4 hops preferred, max 6 hops), and ALWAYS tell the player which exact 1-hop connected node (`next_1_hop_step` / `path[0]`) to click first!
5. Give 4-5 real, connected Main Tree next options PLUS at most 1 Ascendancy (Trial) option — clearly distinguish normal level-up points from Ascendancy Trial points.

Return ONLY a single valid JSON object matching this exact schema:
{{
  "reply": "Direct strategic advice (concise, markdown bullets/bold OK).",
  "suggested_paths": [
    {{
      "id": "slug",
      "title": "Build path name",
      "summary": "1-sentence core loop & endgame ceiling",
      "pros": ["short pro"],
      "cons": ["short con"]
    }}
  ],
  "ready_to_lock": true,
  "ledger_patch": {{
    "setup_completed": true,
    "archetype": "Chosen archetype name (or null if undecided)",
    "goal": "Player's stated goal (or null)",
    "strategy_summary": "3-sentence durable memory note for future sessions",
    "passive_roadmap": [
      {{
        "id": "EXACT node_id from reachable_unallocated_* (e.g. AscendancyDruid1Notable8 or area_of_effect23)",
        "name_pt": "Portuguese passive/ascendancy name (or canonical EN if untranslated)",
        "name_en": "EXACT English name_en from reachable_unallocated_*",
        "kind": "notable | keystone | jewel | ascendancy",
        "reason": "Short concrete reason why next",
        "priority": 1,
        "completed": false
      }}
    ],
    "slot_priorities": [
      {{
        "slot": "Weapon1",
        "target_mods": ["+2/+3 Physical Spell Skills", "Spell Damage", "Cast Speed"],
        "urgency": "high",
        "notes": "Short upgrade guidance"
      }}
    ],
    "gem_plan": [
      {{
        "active_gem": "Entangle",
        "supports": ["Accelerated Growth", "Concentrated Area"],
        "notes": "Primary clear & boss weave"
      }}
    ],
    "new_decision": "1-sentence log of what was decided this turn (or null)"
  }}
}}

Rules:
- If `is_initial_setup` is true and no build path is locked yet, diagnose the player's exact current build, propose 3 viable build paths in `suggested_paths`, and ask which path/goal they want (set `setup_completed: false` until they confirm).
- Once the player confirms a path or asks to lock/update the plan, populate `passive_roadmap` (4-6 real reachable unallocated `node_id`s from `passive_graph`), `slot_priorities` (top 4-6 weakest slots), `gem_plan`, `strategy_summary`, and set `setup_completed: true`.
- Omit or set null on any `ledger_patch` fields that should stay unchanged."#
    );

    let ctx = build_ai_context_json_with_tree(snapshot, ledger, tree);
    let recent_chat: Vec<serde_json::Value> = ledger
        .chat_history
        .iter()
        .rev()
        .take(6)
        .rev()
        .map(|m| serde_json::json!({ "role": m.role, "content": m.content }))
        .collect();

    let user_prompt = serde_json::json!({
        "is_initial_setup": is_initial_setup,
        "live_context": ctx,
        "recent_chat": recent_chat,
        "user_message": user_message,
    })
    .to_string();

    let raw = run_ai_raw(
        config,
        &system_prompt,
        &user_prompt,
        None,
        AI_TURN_TIMEOUT_SECS,
        AiCallTier::Strategist,
    )
    .await?;
    let val = extract_json_object(&raw)?;
    let mut parsed: StrategistReply = serde_json::from_value(val)
        .map_err(|e| AiError::InvalidResponse(format!("Strategist JSON shape mismatch: {e}")))?;

    if let Some(ref mut patch) = parsed.ledger_patch {
        validate_strategist_roadmap_patch(patch, snapshot, ledger, tree);
    }

    Ok(parsed)
}

pub(crate) fn validate_strategist_roadmap_patch(
    patch: &mut LedgerPatch,
    snapshot: &LiveCharacterSnapshot,
    ledger: &CharacterLedger,
    tree: &SkillTreeGraph,
) {
    if let Some(mut raw_roadmap) = patch.passive_roadmap.take() {
        if !raw_roadmap.is_empty() {
            for rec in &mut raw_roadmap {
                rec.completed = false;
            }
            let planned_ids: &[String] =
                if is_archetype_switch(&ledger.archetype, patch.archetype.as_deref()) {
                    &[]
                } else {
                    &ledger.planned_passive_ids
                };
            patch.passive_roadmap =
                Some(tree.validate_recommendations(raw_roadmap, snapshot, planned_ids, 4));
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
struct PassiveOptionsAiPayload {
    #[serde(default)]
    options: Vec<PassiveRecommendation>,
    #[serde(default)]
    decision_note: Option<String>,
}

/// Fast (<30s) passive frontier re-analysis: given the player's updated tree (e.g. right after
/// choosing a passive option or allocating a node in-game), ranks the top 4-6 REAL reachable
/// unallocated Notables/Keystones/Jewel Sockets/Ascendancy nodes from the official GGG graph.
pub async fn run_passive_options_reanalysis(
    config: &AiConfig,
    snapshot: &LiveCharacterSnapshot,
    ledger: &CharacterLedger,
    tree: &SkillTreeGraph,
    chosen_node_ids: &[String],
    note: Option<&str>,
) -> Result<(Vec<PassiveRecommendation>, Option<String>), AiError> {
    let lang_rule = if config.response_language == "pt-BR" {
        "Write each `reason` and `decision_note` in crisp Brazilian Portuguese (pt-BR)."
    } else {
        "Write each `reason` and `decision_note` in crisp English."
    };
    let names_rule = english_names_prompt_rule(config);

    let frontier = tree.compute_frontier(
        snapshot,
        chosen_node_ids,
        crate::skilltree::MAX_NEXT_MAIN_HOPS,
        crate::skilltree::MAX_NEXT_ASC_HOPS,
    );
    let rubric = build_compact_triage_rubric_json(snapshot, ledger);

    let immediate_1_hop: Vec<serde_json::Value> = frontier
        .adjacent_1_hop_main
        .iter()
        .take(18)
        .map(|r| {
            serde_json::json!({
                "node_id": r.node_id,
                "kind": r.kind,
                "name_en": r.name_en,
                "hop_cost": 1,
                "stats": r.stats,
            })
        })
        .collect();
    let asc_candidates: Vec<serde_json::Value> = frontier
        .reachable_ascendancy
        .iter()
        .take(6)
        .map(|r| {
            serde_json::json!({
                "node_id": r.node_id,
                "name_en": r.name_en,
                "hop_cost": r.hop_cost,
                "path": r.path_names,
                "stats": r.stats,
            })
        })
        .collect();
    let main_candidates: Vec<serde_json::Value> = frontier
        .reachable_main
        .iter()
        .take(28)
        .map(|r| {
            serde_json::json!({
                "node_id": r.node_id,
                "kind": r.kind,
                "name_en": r.name_en,
                "hop_cost": r.hop_cost,
                "next_1_hop_step": r.path_names.first(),
                "path": r.path_names,
                "stats": r.stats,
            })
        })
        .collect();

    let system_prompt = format!(
        r#"You are ExileTome's fast PoE 2 Passive Tree Planner. {lang_rule}
{names_rule}
Pick the 5 best NEXT CONNECTED passive options strictly from `reachable_main` (1–6 hops), `immediate_1_hop_connected_nodes` (1 hop clickable right now), and at most 1 from `reachable_ascendancy` (Trial points only).
STRICT PROXIMITY RULES:
- Use EXACT `node_id` and `name_en` from the candidate lists — NEVER invent nodes or pick anything outside these lists!
- The player typically spends 1 passive point at a time on level-up (check `estimated_unspent_main_points`). Prioritize the CLOSEST connected Main Tree upgrades (1–4 hops) FIRST!
- Include at least 4 Main Tree connected options and at most 1 Ascendancy (Trial) option.
- In each `reason`, mention the exact 1st connected step (`next_1_hop_step`) if `hop_cost > 1`.

Return ONLY valid JSON:
{{
  "options": [
    {{
      "id": "EXACT node_id",
      "name_pt": "EXACT name_en (or localized if english_game_names is false)",
      "name_en": "EXACT name_en",
      "kind": "notable | keystone | jewel | small | ascendancy",
      "reason": "1 concise sentence explaining impact & immediate 1st connected step",
      "priority": 1,
      "completed": false
    }}
  ],
  "decision_note": "Optional 1-sentence note on the updated passive direction"
}}"#
    );

    let user_prompt = serde_json::json!({
        "rubric": rubric,
        "estimated_unspent_main_points": frontier.estimated_unspent_points,
        "recently_chosen": chosen_node_ids,
        "trigger_note": note,
        "jewel_sockets": frontier.jewel_sockets.iter().map(|js| serde_json::json!({
            "node_id": js.node_id,
            "socketed": js.socketed_jewel.as_ref().map(|j| &j.name),
        })).collect::<Vec<_>>(),
        "immediate_1_hop_connected_nodes": immediate_1_hop,
        "reachable_main": main_candidates,
        "reachable_ascendancy": asc_candidates,
    })
    .to_string();

    let raw = run_ai_raw(
        config,
        &system_prompt,
        &user_prompt,
        None,
        AI_TRIAGE_TIMEOUT_SECS,
        AiCallTier::FastTriage,
    )
    .await?;
    let val = extract_json_object(&raw)?;
    let mut parsed: PassiveOptionsAiPayload = serde_json::from_value(val)
        .map_err(|e| AiError::InvalidResponse(format!("Passive reanalysis JSON mismatch: {e}")))?;

    for rec in &mut parsed.options {
        rec.completed = false;
    }
    let validated = tree.validate_recommendations(parsed.options, snapshot, chosen_node_ids, 4);
    Ok((validated, parsed.decision_note))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DropEvalAiPayload {
    verdict: DropVerdict,
    score: u8,
    headline: String,
    #[serde(default)]
    comparison: Vec<String>,
    reasoning: String,
    #[serde(default)]
    english_name: Option<String>,
    #[serde(default)]
    english_base_type: Option<String>,
    #[serde(default)]
    ledger_patch: Option<LedgerPatch>,
}

pub(crate) fn equipped_context_and_label(
    snapshot: &LiveCharacterSnapshot,
    slot: &GearSlot,
    english_game_names: bool,
) -> (serde_json::Value, Option<String>) {
    let label_for = |name: &str| display_name_for_english(name, english_game_names);
    match slot {
        GearSlot::Ring1 | GearSlot::Ring2 => {
            let r1 = snapshot.equipped_items.get("Ring1");
            let r2 = snapshot.equipped_items.get("Ring2");
            let lbl = match (r1, r2) {
                (Some(a), Some(b)) => {
                    Some(format!("{} / {}", label_for(&a.name), label_for(&b.name)))
                }
                (Some(a), None) => Some(label_for(&a.name)),
                (None, Some(b)) => Some(label_for(&b.name)),
                (None, None) => None,
            };
            (serde_json::json!({ "Ring1": r1, "Ring2": r2 }), lbl)
        }
        GearSlot::Charm | GearSlot::Charm2 | GearSlot::Charm3 => {
            let charms: Vec<(&String, &crate::models::EquippedItem)> = snapshot
                .equipped_items
                .iter()
                .filter(|(k, _)| k.starts_with("Charm"))
                .collect();
            let lbl = if charms.is_empty() {
                None
            } else {
                Some(
                    charms
                        .iter()
                        .map(|(_, v)| label_for(&v.name))
                        .collect::<Vec<_>>()
                        .join(" / "),
                )
            };
            (
                serde_json::json!({ "equipped_charms": charms, "charm_slot_capacity": snapshot.charm_slot_capacity() }),
                lbl,
            )
        }
        GearSlot::Jewel => {
            let lbl = if snapshot.socketed_jewels.is_empty() {
                None
            } else {
                Some(
                    snapshot
                        .socketed_jewels
                        .values()
                        .map(|j| label_for(&j.name))
                        .collect::<Vec<_>>()
                        .join(" / "),
                )
            };
            (
                serde_json::json!({ "socketed_jewels": snapshot.socketed_jewels }),
                lbl,
            )
        }
        GearSlot::Unknown => (serde_json::Value::Null, None),
        other => {
            let eq = snapshot.equipped_items.get(other.as_key());
            (serde_json::json!(eq), eq.map(|it| label_for(&it.name)))
        }
    }
}

pub(crate) fn build_vision_scan_user_prompt(
    snapshot: &LiveCharacterSnapshot,
    ledger: &CharacterLedger,
) -> String {
    let rubric = build_compact_triage_rubric_json(snapshot, ledger);
    let equipped_compact: BTreeMap<&str, serde_json::Value> = snapshot
        .equipped_items
        .iter()
        .map(|(slot, it)| {
            (
                slot.as_str(),
                serde_json::json!({
                    "name": it.name,
                    "base_type": it.base_type,
                    "rarity": it.rarity,
                    "item_level": it.item_level,
                    "quality": it.quality,
                    "sockets": it.sockets,
                    "implicits": it.implicits,
                    "explicits": it.explicits,
                    "runes": it.runes_and_enchants,
                }),
            )
        })
        .collect();
    let jewels_compact: BTreeMap<&str, serde_json::Value> = snapshot
        .socketed_jewels
        .iter()
        .map(|(socket_id, j)| {
            (
                socket_id.as_str(),
                serde_json::json!({
                    "name": j.name,
                    "base_type": j.base_type,
                    "rarity": j.rarity,
                    "item_level": j.item_level,
                    "implicits": j.implicits,
                    "explicits": j.explicits,
                }),
            )
        })
        .collect();

    serde_json::json!({
        "rubric": rubric,
        "equipped_items": equipped_compact,
        "socketed_jewels": jewels_compact,
        "task": "Extract the visible PoE 2 hovered item/gem tooltip from the screenshot and evaluate it for this build against the matching slot in equipped_items or socketed_jewels."
    })
    .to_string()
}

/// Fast (<30s) strategic drop evaluation against the player's compact Build Rubric and
/// matching equipped slot(s) (handles Rings, multi-Charms, and socketed Jewels).
pub async fn run_ai_evaluate_drop(
    config: &AiConfig,
    snapshot: &LiveCharacterSnapshot,
    ledger: &CharacterLedger,
    candidate: &CapturedStashItem,
) -> Result<(EvaluatedDrop, Option<LedgerPatch>), AiError> {
    let lang_rule = if config.response_language == "pt-BR" {
        "Write headline, comparison bullets, and reasoning in concise Brazilian Portuguese (pt-BR)."
    } else {
        "Write headline, comparison bullets, and reasoning in concise English."
    };
    let names_rule = english_names_prompt_rule(config);

    let (equipped_context, equipped_label) =
        equipped_context_and_label(snapshot, &candidate.slot, config.english_game_names);

    let system_prompt = format!(
        r#"You are ExileTome's fast strategic Path of Exile 2 item evaluator. {lang_rule}
{names_rule}
Compare the candidate item (equipment, gem, jewel, rune, or currency) against the player's Build Rubric, resistance/life gaps, and currently equipped item(s) in the matching slot.
Verdict meaning:
- "UPGRADE": worth equipping or using right now on this character.
- "KEEP": worth storing in the player's Stash (Baú) for later level, boss swap, or future build use.
- "CRAFT": strong base worth storing in Stash to craft with owned orbs.
- "SELL": NOT worth using or stashing for this build. Explain simply why it is not worth it; NEVER prescribe what to do with it (do not tell the player to vendor, disenchant, or salvage — let them decide).
Flag dead mods (e.g. attack-only mods on spell builds) and note empty charm/jewel sockets.

Return ONLY valid JSON:
{{
  "verdict": "UPGRADE" | "CRAFT" | "KEEP" | "SELL",
  "score": 0..100,
  "headline": "Short 5-9 word verdict headline",
  "comparison": ["+2 Physical Spells vs +1 equipped", "+24% Lightning Res fixes hole", "Loses 12% Mana Regen"],
  "reasoning": "1-2 crisp sentences explaining the exact call.",
  "english_name": "Exact official English unique/gem/currency/charm/flask name if localized (null if already English or for a Rare item's generated title)",
  "english_base_type": "Exact official English PoE 2 base type if localized (or null if already English)",
  "ledger_patch": null
}}"#
    );

    let rubric = build_compact_triage_rubric_json(snapshot, ledger);
    let user_prompt = serde_json::json!({
        "rubric": rubric,
        "currently_equipped_in_slot": equipped_context,
        "candidate_item": {
            "category": candidate.category,
            "slot": candidate.slot,
            "item_class": candidate.item_class,
            "rarity": candidate.rarity,
            "name": candidate.name,
            "base_type": candidate.base_type,
            "item_level": candidate.item_level,
            "quality": candidate.quality,
            "sockets": candidate.sockets,
            "requirements": candidate.requirements,
            "implicits": candidate.implicits,
            "explicits": candidate.explicits,
            "runes": candidate.runes_and_enchants,
        }
    })
    .to_string();

    let raw = run_ai_raw(
        config,
        &system_prompt,
        &user_prompt,
        None,
        AI_TRIAGE_TIMEOUT_SECS,
        AiCallTier::FastTriage,
    )
    .await?;
    let val = extract_json_object(&raw)?;
    let payload: DropEvalAiPayload = serde_json::from_value(val)
        .map_err(|e| AiError::InvalidResponse(format!("Drop evaluation JSON mismatch: {e}")))?;

    let mut resolved_item = candidate.clone();
    if config.english_game_names {
        canonicalize_stash_item_to_english(&mut resolved_item);
        if let Some(en_name) = payload
            .english_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            resolved_item.name = en_name.to_string();
        }
        if let Some(en_base) = payload
            .english_base_type
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            resolved_item.base_type = en_base.to_string();
        }
    }
    let eval = EvaluatedDrop {
        id: format!("eval-{:08x}", rand::random::<u32>()),
        item: resolved_item,
        verdict: payload.verdict,
        score: payload.score.min(100),
        headline: payload.headline,
        comparison: payload.comparison,
        reasoning: payload.reasoning,
        equipped_item_name: equipped_label,
        evaluated_by: config.provider.display_name().to_string(),
        evaluated_at: Utc::now(),
        from_cache: false,
        stash_tag: None,
        required_level: parse_required_level(
            &candidate.requirements,
            candidate.raw_text.as_deref(),
        ),
        audit_action: None,
        audit_note: None,
    };

    Ok((eval, payload.ledger_patch))
}

#[derive(Debug, Clone, Deserialize)]
struct VisionScanAiPayload {
    #[serde(default)]
    item_detected: bool,
    #[serde(default)]
    category: String,
    #[serde(default)]
    slot: String,
    #[serde(default)]
    item_class: String,
    #[serde(default)]
    rarity: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    base_type: String,
    #[serde(default)]
    item_level: Option<u32>,
    #[serde(default)]
    implicits: Vec<String>,
    #[serde(default)]
    explicits: Vec<String>,
    #[serde(default)]
    runes: Vec<String>,
    verdict: DropVerdict,
    score: u8,
    headline: String,
    #[serde(default)]
    comparison: Vec<String>,
    reasoning: String,
}

/// Controller / Couch / Sunshine Screen Vision Scan:
/// Reads a passive screenshot of a hovered PoE 2 item or gem tooltip and evaluates it
/// against the player's current build + Ledger in a SINGLE multimodal AI call.
pub async fn run_ai_vision_scan(
    config: &AiConfig,
    snapshot: &LiveCharacterSnapshot,
    ledger: &CharacterLedger,
    image_path: &Path,
) -> Result<EvaluatedDrop, AiError> {
    let lang_rule = if config.response_language == "pt-BR" {
        "Write headline, comparison bullets, and reasoning in concise Brazilian Portuguese (pt-BR)."
    } else {
        "Write headline, comparison bullets, and reasoning in concise English."
    };
    let names_rule = english_names_prompt_rule(config);

    let system_prompt = format!(
        r#"You are ExileTome's multimodal Path of Exile 2 Vision Strategist. {lang_rule}
{names_rule}
Look at the attached Path of Exile 2 screenshot, read the hovered item or gem tooltip accurately, and evaluate it against the player's live character & Build Ledger.
Verdict meaning: "UPGRADE" = worth equipping/using now; "KEEP" = worth storing in Stash; "CRAFT" = good crafting base to stash; "SELL" = not worth it for this build (say why it isn't worth it without prescribing vendor/disenchant).

Return ONLY a valid JSON object matching this exact schema:
{{
  "item_detected": true,
  "category": "equipment" | "gem" | "currency" | "waystone" | "rune" | "relic" | "other",
  "slot": "Weapon1" | "Offhand1" | "Helmet" | "BodyArmour" | "Gloves" | "Boots" | "Amulet" | "Ring1" | "Ring2" | "Belt" | "LifeFlask" | "ManaFlask" | "Charm" | "Jewel" | "Unknown",
  "item_class": "Visible class or empty string",
  "rarity": "Normal" | "Magic" | "Rare" | "Unique" | "Gem" | "Currency" | "Unknown",
  "name": "Exact item or gem name on tooltip",
  "base_type": "Base type if shown",
  "item_level": 30,
  "implicits": [],
  "explicits": ["Visible mod lines"],
  "runes": [],
  "verdict": "UPGRADE" | "CRAFT" | "KEEP" | "SELL",
  "score": 0..100,
  "headline": "Short 5-9 word verdict",
  "comparison": ["Delta vs current equipped slot"],
  "reasoning": "2 crisp sentences explaining why."
}}
If no PoE 2 tooltip is visible in the screenshot, set `item_detected: false`, `verdict: "KEEP"`, `score: 0`, and explain briefly in `headline`."#
    );

    let user_prompt = build_vision_scan_user_prompt(snapshot, ledger);

    let raw = run_ai_raw(
        config,
        &system_prompt,
        &user_prompt,
        Some(image_path),
        AI_TRIAGE_TIMEOUT_SECS + 15,
        AiCallTier::FastTriage,
    )
    .await?;
    let val = extract_json_object(&raw)?;
    let parsed: VisionScanAiPayload = serde_json::from_value(val)
        .map_err(|e| AiError::InvalidResponse(format!("Vision scan JSON mismatch: {e}")))?;

    if !parsed.item_detected || parsed.name.trim().is_empty() {
        return Err(AiError::InvalidResponse(
            if parsed.headline.trim().is_empty() {
                "No Path of Exile 2 item tooltip detected in screenshot.".to_string()
            } else {
                parsed.headline
            },
        ));
    }

    let slot = GearSlot::from_key(&parsed.slot);
    let rarity = match parsed.rarity.trim().to_lowercase().as_str() {
        "normal" => ItemRarity::Normal,
        "magic" => ItemRarity::Magic,
        "rare" => ItemRarity::Rare,
        "unique" => ItemRarity::Unique,
        "gem" => ItemRarity::Gem,
        "currency" => ItemRarity::Currency,
        _ => ItemRarity::Unknown,
    };

    let category = if parsed.category.trim().is_empty() {
        if slot != GearSlot::Unknown {
            "equipment".to_string()
        } else {
            "other".to_string()
        }
    } else {
        parsed.category.trim().to_lowercase()
    };

    let mut item = CapturedStashItem {
        id: format!("vision-{:08x}", rand::random::<u32>()),
        category,
        slot: slot.clone(),
        item_class: parsed.item_class,
        rarity,
        name: parsed.name.trim().to_string(),
        base_type: if parsed.base_type.trim().is_empty() {
            parsed.name.trim().to_string()
        } else {
            parsed.base_type.trim().to_string()
        },
        item_level: parsed.item_level,
        quality: None,
        sockets: None,
        requirements: Vec::new(),
        implicits: parsed.implicits,
        explicits: parsed.explicits,
        runes_and_enchants: parsed.runes,
        raw_text: None,
        source: DataSource::ScreenVision,
        captured_at: Utc::now(),
    };
    if config.english_game_names {
        canonicalize_stash_item_to_english(&mut item);
    }

    let (_, equipped_name) = equipped_context_and_label(snapshot, &slot, config.english_game_names);

    Ok(EvaluatedDrop {
        id: format!("eval-{:08x}", rand::random::<u32>()),
        item,
        verdict: parsed.verdict,
        score: parsed.score.min(100),
        headline: parsed.headline,
        comparison: parsed.comparison,
        reasoning: parsed.reasoning,
        equipped_item_name: equipped_name,
        evaluated_by: format!("{} (Vision)", config.provider.display_name()),
        evaluated_at: Utc::now(),
        from_cache: false,
        stash_tag: None,
        required_level: None,
        audit_action: None,
        audit_note: None,
    })
}

#[derive(Debug, Clone, Deserialize)]
struct StashVisionItemPayload {
    #[serde(default)]
    drawer: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    canonical_en: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    quantity: u32,
    #[serde(default)]
    level: Option<u32>,
    #[serde(default)]
    effect: String,
}

#[derive(Debug, Clone, Deserialize)]
struct StashVisionAiPayload {
    #[serde(default)]
    tab_detected: bool,
    #[serde(default)]
    detected_tab: String,
    #[serde(default)]
    replace_drawer: bool,
    #[serde(default)]
    items: Vec<StashVisionItemPayload>,
    #[serde(default)]
    summary: String,
}

#[derive(Debug, Clone)]
pub struct StashVisionScanResult {
    pub detected_tab: String,
    pub replace_drawer: Option<StashDrawer>,
    pub items: Vec<StashStackItem>,
    pub summary: String,
}

fn parse_stash_drawer_str(raw: &str) -> Option<StashDrawer> {
    match raw.trim().to_lowercase().as_str() {
        "currency" | "moedas" | "craft" | "essence" | "essences" | "ritual" => {
            Some(StashDrawer::Currency)
        }
        "socketables" | "socketable" | "runes" | "rune" | "encaixaveis" | "encaixáveis" => {
            Some(StashDrawer::Socketables)
        }
        "gems" | "gem" | "gemas" => Some(StashDrawer::Gems),
        "gear" | "equipment" | "equipamentos" => Some(StashDrawer::Gear),
        _ => None,
    }
}

/// 1-Click Hybrid Stash Tab Vision Scan:
/// Reads an open PoE 2 Currency, Socketable/Rune, Essence, or Gem Stash Tab screenshot
/// in a single multimodal AI call and returns canonicalized `StashStackItem` counts.
pub async fn run_ai_stash_tab_scan(
    config: &AiConfig,
    image_path: &Path,
    drawer_hint: Option<&str>,
) -> Result<StashVisionScanResult, AiError> {
    let lang_rule = if config.response_language == "pt-BR" {
        "Write `summary` and `effect` descriptions in concise Brazilian Portuguese (pt-BR), and keep `canonical_en` in exact English PoE 2 item names."
    } else {
        "Write `summary`, `name`, `canonical_en`, and `effect` in concise English using exact PoE 2 item names."
    };
    let names_rule = english_names_prompt_rule(config);

    let hint_text = drawer_hint
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "auto")
        .unwrap_or("auto-detect");

    let system_prompt = format!(
        r#"You are ExileTome's Path of Exile 2 Stash Tab Vision Reader. {lang_rule}
{names_rule}
Inspect the screenshot of the player's open PoE 2 stash tab (Currency tab, Socketables/Runes tab, Essence tab, Ritual tab, or Gem tab) and extract every visible NON-ZERO item stack accurately.
Skip empty/dimmed slots with quantity 0.
For Uncut Gems, ALWAYS read the visible gem level number (e.g. Uncut Skill Gem level 8, Uncut Support Gem level 2, Uncut Spirit Gem level 7) and count how many of each level are visible.
For Currency Orbs, Essences, Omens, Runes, and Soul Cores, read the exact stack number badge shown on each slot icon.

Return ONLY valid JSON:
{{
  "tab_detected": true,
  "detected_tab": "currency" | "socketables" | "gems" | "mixed",
  "replace_drawer": true,
  "items": [
    {{
      "drawer": "currency" | "socketables" | "gems",
      "name": "Item name (localized or English)",
      "canonical_en": "Exact English PoE 2 name (e.g. Exalted Orb, Storm Rune, Uncut Skill Gem)",
      "kind": "currency" | "essence" | "omen" | "rune" | "soul_core" | "catalyst" | "uncut_skill" | "uncut_support" | "uncut_spirit" | "cut_gem",
      "quantity": 3,
      "level": null,
      "effect": "Short 4-8 word effect"
    }}
  ],
  "summary": "1 concise sentence summarizing what was read."
}}
Set `replace_drawer: true` ONLY when the full specialty tab (e.g. entire Currency or Socketables tab) is clearly visible; set `false` for partial/mixed tabs. If no PoE 2 stash tab is visible, set `tab_detected: false`."#
    );

    let user_prompt = serde_json::json!({
        "drawer_hint": hint_text,
        "task": "Extract every visible non-zero item stack from this Path of Exile 2 stash tab screenshot."
    })
    .to_string();

    let raw = run_ai_raw(
        config,
        &system_prompt,
        &user_prompt,
        Some(image_path),
        AI_TRIAGE_TIMEOUT_SECS + 15,
        AiCallTier::VisionBatch,
    )
    .await?;
    let val = extract_json_object(&raw)?;
    let parsed: StashVisionAiPayload = serde_json::from_value(val)
        .map_err(|e| AiError::InvalidResponse(format!("Stash Vision scan JSON mismatch: {e}")))?;

    if !parsed.tab_detected || parsed.items.is_empty() {
        return Err(AiError::InvalidResponse(
            if parsed.summary.trim().is_empty() {
                "No visible PoE 2 stash items detected in screenshot.".to_string()
            } else {
                parsed.summary
            },
        ));
    }

    let now = Utc::now();
    let mut items: Vec<StashStackItem> = Vec::new();
    let tab_drawer = parse_stash_drawer_str(&parsed.detected_tab);

    for raw_item in parsed.items {
        if raw_item.quantity == 0 {
            continue;
        }
        let name = raw_item.name.trim().to_string();
        let canonical_raw = if raw_item.canonical_en.trim().is_empty() {
            name.clone()
        } else {
            raw_item.canonical_en.trim().to_string()
        };
        if name.is_empty() && canonical_raw.is_empty() {
            continue;
        }
        let display_name = if name.is_empty() {
            canonical_raw.clone()
        } else {
            name
        };

        let drawer = parse_stash_drawer_str(&raw_item.drawer)
            .or(tab_drawer)
            .unwrap_or(StashDrawer::Currency);
        if drawer == StashDrawer::Gear {
            // Equipment with hidden affixes should enter via Ctrl+C; skip ambiguous bare icons
            continue;
        }

        let spec = canonicalize_stash_stack_fields(
            drawer,
            &display_name,
            Some(&canonical_raw),
            Some(&raw_item.kind),
            raw_item.level,
            Some(&raw_item.effect),
            &config.response_language,
        );
        if spec.drawer == StashDrawer::Gear {
            continue;
        }

        let stored_name = if config.english_game_names && !spec.canonical_en.is_empty() {
            spec.canonical_en.clone()
        } else {
            spec.name
        };

        items.push(StashStackItem {
            id: spec.id,
            drawer: spec.drawer,
            name: stored_name,
            canonical_en: spec.canonical_en,
            kind: spec.kind,
            quantity: raw_item.quantity.clamp(1, 999_999),
            level: spec.level,
            effect: spec.effect,
            mods: Vec::new(),
            stash_tag: None,
            source: DataSource::ScreenVision,
            updated_at: now,
        });
    }

    if items.is_empty() {
        return Err(AiError::InvalidResponse(
            "No stackable stash items (currency, runes, or gems) detected in screenshot."
                .to_string(),
        ));
    }

    let replace_drawer = if parsed.replace_drawer {
        match tab_drawer {
            Some(d) if d != StashDrawer::Gear => Some(d),
            _ => None,
        }
    } else {
        None
    };

    Ok(StashVisionScanResult {
        detected_tab: if parsed.detected_tab.trim().is_empty() {
            "mixed".to_string()
        } else {
            parsed.detected_tab.trim().to_lowercase()
        },
        replace_drawer,
        items,
        summary: parsed.summary,
    })
}

#[derive(Debug, Clone, Deserialize)]
pub struct StashGearAuditItem {
    pub id: String,
    pub action: StashAuditAction,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StashAuditResult {
    pub summary: String,
    #[serde(default)]
    pub gear_verdicts: Vec<StashGearAuditItem>,
}

/// Audits the player's entire Smart Stash against their live character, equipped gear,
/// resistance holes, gems, and passive tree:
/// - Flags stored equipment as `equip_now` | `keep_later` | `craft_base` | `sell_disenchant`
/// - Gives a crisp action plan using ONLY orbs, runes, and uncut gems the player already owns!
pub async fn run_ai_stash_audit(
    config: &AiConfig,
    snapshot: &LiveCharacterSnapshot,
    ledger: &CharacterLedger,
    tree: &SkillTreeGraph,
    focus: Option<&str>,
) -> Result<StashAuditResult, AiError> {
    let lang_rule = if config.response_language == "pt-BR" {
        "Write `summary` and every item `note` in concise, actionable Brazilian Portuguese (pt-BR)."
    } else {
        "Write `summary` and every item `note` in concise, actionable English."
    };
    let names_rule = english_names_prompt_rule(config);

    let focus_mode = focus.unwrap_or("all");
    let system_prompt = format!(
        r#"You are ExileTome's PoE 2 Quartermaster & Build Auditor. {lang_rule}
{names_rule}
Audit the player's `smart_stash` (stored equipment/bases, uncut gems, runes/socketables, and currency orbs) against their live character, equipped gear, resistance/life gaps, and build strategy.
ONLY recommend actions using items, runes, uncut gems, and crafting orbs actually present in `smart_stash`!

Return ONLY valid JSON:
{{
  "summary": "Short Markdown bullets (max 5 bullets): 1) Free immediate upgrades using owned runes/gear, 2) Best Uncut Gem to cut/upgrade now (if any), 3) Exact craft move using owned orbs (if worthwhile), 4) What can safely be sold/disenchanted.",
  "gear_verdicts": [
    {{
      "id": "exact held_equipment_and_bases[].id",
      "action": "equip_now" | "keep_later" | "craft_base" | "sell_disenchant",
      "note": "Short 5-10 word reason"
    }}
  ]
}}"#
    );

    let mut ctx = build_ai_context_json_with_tree(snapshot, ledger, tree);
    if let Some(obj) = ctx.as_object_mut() {
        obj.insert("audit_focus".to_string(), serde_json::json!(focus_mode));
    }

    let raw = run_ai_raw(
        config,
        &system_prompt,
        &ctx.to_string(),
        None,
        AI_TURN_TIMEOUT_SECS,
        AiCallTier::Strategist,
    )
    .await?;
    let val = extract_json_object(&raw)?;
    let parsed: StashAuditResult = serde_json::from_value(val)
        .map_err(|e| AiError::InvalidResponse(format!("Stash audit JSON mismatch: {e}")))?;

    Ok(parsed)
}

#[derive(Debug, Clone, Deserialize)]
struct SkillsScreenSkillPayload {
    #[serde(default)]
    active_gem: String,
    #[serde(default)]
    level: Option<u32>,
    #[serde(default)]
    quality: Option<u32>,
    #[serde(default)]
    slot: String,
    #[serde(default)]
    supports: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct SkillsScreenAiPayload {
    #[serde(default)]
    skills_detected: bool,
    #[serde(default)]
    skills: Vec<SkillsScreenSkillPayload>,
    #[serde(default)]
    summary: String,
}

#[derive(Debug, Clone)]
pub struct SkillsScreenScanResult {
    pub groups: Vec<GemLinkGroup>,
    pub summary: String,
}

/// 1-Click Vision Scan of the Path of Exile 2 Skills panel (`G` key / controller Skills menu):
/// Extracts every visible Active/Spirit skill gem, its exact level (`Nv. 5`, `Lv. 8`, etc.),
/// weapon set (`I` / `II`) or Spirit slot, and any clearly identifiable linked support gems.
pub async fn run_ai_skills_screen_scan(
    config: &AiConfig,
    image_path: &Path,
) -> Result<SkillsScreenScanResult, AiError> {
    let lang_rule = if config.response_language == "pt-BR" {
        "Write `summary` in concise Brazilian Portuguese (pt-BR)."
    } else {
        "Write `summary` in concise English."
    };
    let names_rule = english_names_prompt_rule(config);

    let system_prompt = format!(
        r#"You are ExileTome's Path of Exile 2 Skills Panel Vision Reader. {lang_rule}
{names_rule}
Inspect the attached screenshot of the player's Path of Exile 2 Skills screen (`G` panel).
Extract EVERY visible skill row accurately:
- `active_gem`: Exact official English PoE 2 Skill or Spirit Gem name (e.g. "Entangle", "Volcano", "Thunderstorm", "Vulnerability", "Ravenous Swarm", "Pounce").
- `level`: Exact integer gem level shown (`Nv.: 8` / `Lv.: 8` -> `8`).
- `quality`: Integer quality percentage if shown, else null.
- `slot`: `"spirit"` for persistent Spirit skills (like Ravenous Swarm / Herald / Cast on Crit / Blasphemy), `"weapon2"` if tagged with `II` (Weapon Set II), otherwise `"active"`.
- `supports`: Array of exact English Support Gem names ONLY if their names are visible in a tooltip or you are >=95% certain from the icon; otherwise return `[]` (NEVER hallucinate support names!).

Return ONLY valid JSON:
{{
  "skills_detected": true,
  "skills": [
    {{
      "active_gem": "Entangle",
      "level": 8,
      "quality": null,
      "slot": "active",
      "supports": []
    }}
  ],
  "summary": "1 concise sentence summarizing the skills read and reminding that Ctrl+C on supports fills exact links."
}}
If no PoE 2 Skills panel is visible, set `skills_detected: false`."#
    );

    let user_prompt = serde_json::json!({
        "task": "Extract every visible PoE 2 skill gem, its exact level, slot/weapon set, and any clearly visible support gems from this Skills panel screenshot."
    })
    .to_string();

    let raw = run_ai_raw(
        config,
        &system_prompt,
        &user_prompt,
        Some(image_path),
        AI_TRIAGE_TIMEOUT_SECS + 15,
        AiCallTier::VisionBatch,
    )
    .await?;
    let val = extract_json_object(&raw)?;
    let parsed: SkillsScreenAiPayload = serde_json::from_value(val)
        .map_err(|e| AiError::InvalidResponse(format!("Skills screen scan JSON mismatch: {e}")))?;

    if !parsed.skills_detected || parsed.skills.is_empty() {
        return Err(AiError::InvalidResponse(
            if parsed.summary.trim().is_empty() {
                "No Path of Exile 2 Skills panel detected in screenshot.".to_string()
            } else {
                parsed.summary
            },
        ));
    }

    let mut groups = Vec::new();
    for sk in parsed.skills {
        let raw_name = sk.active_gem.trim();
        if raw_name.is_empty() {
            continue;
        }
        let active_gem = display_name_for_english(raw_name, config.english_game_names);
        let slot = match sk.slot.trim().to_lowercase().as_str() {
            "spirit" => "spirit".to_string(),
            "weapon2" | "set2" => "weapon2".to_string(),
            _ => "active".to_string(),
        };
        let mut supports = Vec::new();
        for sup in sk.supports {
            let trimmed = sup.trim();
            if trimmed.is_empty() {
                continue;
            }
            let norm_sup = display_name_for_english(trimmed, config.english_game_names);
            if !supports
                .iter()
                .any(|s: &String| s.eq_ignore_ascii_case(&norm_sup))
            {
                supports.push(norm_sup);
            }
            if supports.len() >= 5 {
                break;
            }
        }
        groups.push(GemLinkGroup {
            slot,
            active_gem,
            level: sk.level.map(|l| l.clamp(1, 40)),
            quality: sk.quality.map(|q| q.min(30)),
            enabled: true,
            supports,
            source: DataSource::ScreenVision,
        });
    }

    if groups.is_empty() {
        return Err(AiError::InvalidResponse(
            "No valid skill rows detected in screenshot.".to_string(),
        ));
    }

    Ok(SkillsScreenScanResult {
        groups,
        summary: parsed.summary,
    })
}
