use crate::models::{
    DataSource, EquippedItem, GearSlot, GemLinkGroup, ItemRarity, LiveCharacterSnapshot,
};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{DateTime, Utc};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use thiserror::Error;

pub const GGG_AUTHORIZE_URL: &str = "https://www.pathofexile.com/oauth/authorize";
pub const GGG_TOKEN_URL: &str = "https://www.pathofexile.com/oauth/token";
pub const GGG_API_BASE: &str = "https://api.pathofexile.com";
pub const PKCE_SESSION_TTL_SECS: i64 = 600;

#[derive(Debug, Error)]
pub enum OAuthError {
    #[error("GGG OAuth Client ID is not configured yet. Request one via oauth@grindinggear.com.")]
    MissingClientId,
    #[error("No GGG OAuth access token available. Complete authorization first.")]
    MissingToken,
    #[error("GGG API HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("GGG API returned status {status}: {body}")]
    ApiError { status: u16, body: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PkceAuthorization {
    pub client_id: String,
    pub authorize_url: String,
    pub state: String,
    pub code_verifier: String,
    pub code_challenge: String,
    pub created_at: DateTime<Utc>,
}

impl PkceAuthorization {
    pub fn is_expired(&self, now: DateTime<Utc>) -> bool {
        now.signed_duration_since(self.created_at).num_seconds() > PKCE_SESSION_TTL_SECS
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GggTokenResponse {
    pub access_token: String,
    pub token_type: Option<String>,
    pub expires_in: Option<u64>,
    pub refresh_token: Option<String>,
    pub scope: Option<String>,
}

/// Formats the official GGG OAuth 2.1 User-Agent header:
/// `OAuth {$clientId}/{$version} (contact: {$contact})`.
pub fn format_ggg_user_agent(client_id: &str, contact_email: &str) -> Result<String, OAuthError> {
    let cid = client_id.trim();
    if cid.is_empty() {
        return Err(OAuthError::MissingClientId);
    }
    Ok(format!(
        "OAuth {cid}/0.2.0 (contact: {})",
        contact_email.trim()
    ))
}

/// Generates an RFC 7636 PKCE S256 verifier, challenge, state, and GGG OAuth 2.1 authorization URL.
pub fn build_pkce_authorization(
    client_id: &str,
    redirect_uri: &str,
    scopes: &[String],
) -> Result<PkceAuthorization, OAuthError> {
    let trimmed_client_id = client_id.trim();
    if trimmed_client_id.is_empty() {
        return Err(OAuthError::MissingClientId);
    }

    let mut verifier_bytes = [0u8; 32];
    let mut state_bytes = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut verifier_bytes);
    rand::thread_rng().fill_bytes(&mut state_bytes);

    let code_verifier = URL_SAFE_NO_PAD.encode(verifier_bytes);
    let state = URL_SAFE_NO_PAD.encode(state_bytes);

    let mut hasher = Sha256::new();
    hasher.update(code_verifier.as_bytes());
    let challenge_digest = hasher.finalize();
    let code_challenge = URL_SAFE_NO_PAD.encode(challenge_digest);

    let scope_joined = if scopes.is_empty() {
        "account:characters".to_string()
    } else {
        scopes.join(" ")
    };

    let authorize_url = format!(
        "{}?client_id={}&response_type=code&scope={}&state={}&redirect_uri={}&code_challenge={}&code_challenge_method=S256",
        GGG_AUTHORIZE_URL,
        url_encode(trimmed_client_id),
        url_encode(&scope_joined),
        url_encode(&state),
        url_encode(redirect_uri),
        url_encode(&code_challenge),
    );

    Ok(PkceAuthorization {
        client_id: trimmed_client_id.to_string(),
        authorize_url,
        state,
        code_verifier,
        code_challenge,
        created_at: Utc::now(),
    })
}

/// Exchanges an authorization code for a GGG OAuth 2.1 Bearer access token.
pub async fn exchange_authorization_code(
    client_id: &str,
    redirect_uri: &str,
    code: &str,
    code_verifier: &str,
    contact_email: &str,
) -> Result<GggTokenResponse, OAuthError> {
    let user_agent = format_ggg_user_agent(client_id, contact_email)?;
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent(user_agent)
        .build()?;

    let resp = client
        .post(GGG_TOKEN_URL)
        .form(&[
            ("client_id", client_id.trim()),
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("code_verifier", code_verifier),
        ])
        .send()
        .await?;

    let status = resp.status().as_u16();
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(OAuthError::ApiError { status, body });
    }

    Ok(resp.json::<GggTokenResponse>().await?)
}

#[derive(Debug, Clone, Deserialize)]
pub struct GggCharacterListResponse {
    pub characters: Vec<GggCharacterSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GggCharacterSummary {
    pub id: Option<String>,
    pub name: String,
    pub realm: Option<String>,
    pub class: String,
    pub league: Option<String>,
    pub level: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GggCharacterDetailWrapper {
    pub character: GggCharacterDetail,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GggCharacterDetail {
    pub name: String,
    pub class: String,
    pub level: u32,
    #[serde(default)]
    pub equipment: Vec<GggApiItem>,
    #[serde(default)]
    pub passives: Option<GggApiPassives>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GggApiPassives {
    #[serde(default)]
    pub hashes: Vec<u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GggApiItem {
    #[serde(default)]
    pub name: String,
    #[serde(rename = "typeLine", default)]
    pub type_line: String,
    #[serde(rename = "baseType", default)]
    pub base_type: String,
    #[serde(rename = "inventoryId", default)]
    pub inventory_id: String,
    #[serde(default)]
    pub x: Option<u32>,
    #[serde(default)]
    pub ilvl: Option<u32>,
    #[serde(rename = "frameType", default)]
    pub frame_type: Option<u32>,
    #[serde(rename = "implicitMods", default)]
    pub implicit_mods: Vec<String>,
    #[serde(rename = "explicitMods", default)]
    pub explicit_mods: Vec<String>,
    #[serde(rename = "enchantMods", default)]
    pub enchant_mods: Vec<String>,
    #[serde(rename = "runeMods", default)]
    pub rune_mods: Vec<String>,
    #[serde(rename = "socketedItems", default)]
    pub socketed_items: Vec<GggSocketedGem>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GggSocketedGem {
    #[serde(rename = "typeLine", default)]
    pub type_line: String,
    #[serde(default)]
    pub support: Option<bool>,
}

/// Fetches the list of PoE 2 characters using the official GGG OAuth 2.1 endpoint
/// `GET https://api.pathofexile.com/character/poe2`.
pub async fn fetch_poe2_characters(
    client_id: &str,
    access_token: &str,
    contact_email: &str,
) -> Result<Vec<GggCharacterSummary>, OAuthError> {
    if access_token.trim().is_empty() {
        return Err(OAuthError::MissingToken);
    }
    let user_agent = format_ggg_user_agent(client_id, contact_email)?;

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent(user_agent)
        .build()?;

    let resp = client
        .get(format!("{GGG_API_BASE}/character/poe2"))
        .bearer_auth(access_token)
        .send()
        .await?;

    let status = resp.status().as_u16();
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(OAuthError::ApiError { status, body });
    }

    let parsed = resp.json::<GggCharacterListResponse>().await?;
    Ok(parsed.characters)
}

/// Fetches a single PoE 2 character detail (`GET /character/poe2/{name}`) without holding
/// any snapshot lock.
pub async fn fetch_poe2_character_detail(
    client_id: &str,
    access_token: &str,
    character_name: &str,
    contact_email: &str,
) -> Result<GggCharacterDetail, OAuthError> {
    if access_token.trim().is_empty() {
        return Err(OAuthError::MissingToken);
    }
    let user_agent = format_ggg_user_agent(client_id, contact_email)?;

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent(user_agent)
        .build()?;

    let resp = client
        .get(format!(
            "{GGG_API_BASE}/character/poe2/{}",
            url_encode(character_name)
        ))
        .bearer_auth(access_token)
        .send()
        .await?;

    let status = resp.status().as_u16();
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(OAuthError::ApiError { status, body });
    }

    let wrapper = resp.json::<GggCharacterDetailWrapper>().await?;
    Ok(wrapper.character)
}

/// Fetches a single PoE 2 character (`GET /character/poe2/{name}`) and merges its gear,
/// gems, and passive hashes into `snapshot`.
pub async fn sync_poe2_character_via_oauth(
    client_id: &str,
    access_token: &str,
    character_name: &str,
    contact_email: &str,
    snapshot: &mut LiveCharacterSnapshot,
) -> Result<usize, OAuthError> {
    let detail =
        fetch_poe2_character_detail(client_id, access_token, character_name, contact_email).await?;
    Ok(apply_ggg_character_detail(detail, snapshot))
}

/// Pure mapper from official GGG API JSON into our unified `LiveCharacterSnapshot`.
pub fn apply_ggg_character_detail(
    detail: GggCharacterDetail,
    snapshot: &mut LiveCharacterSnapshot,
) -> usize {
    snapshot.character.character_name = Some(detail.name);
    snapshot.character.class_or_ascendancy = Some(detail.class);
    snapshot.character.level = Some(detail.level);

    let mut synced_slots: HashSet<String> = HashSet::new();
    let mut gem_groups: Vec<GemLinkGroup> = Vec::new();

    for item in detail.equipment {
        let slot = GearSlot::from_ggg_inventory(
            &item.inventory_id,
            item.x,
            &item.type_line,
            &item.base_type,
        );
        if slot == GearSlot::Unknown {
            continue;
        }

        let rarity = match item.frame_type {
            Some(0) => ItemRarity::Normal,
            Some(1) => ItemRarity::Magic,
            Some(2) => ItemRarity::Rare,
            Some(3) => ItemRarity::Unique,
            Some(4) => ItemRarity::Gem,
            _ => ItemRarity::Unknown,
        };

        let mut runes_and_enchants = item.enchant_mods;
        runes_and_enchants.extend(item.rune_mods);

        let display_name = if item.name.is_empty() {
            item.type_line.clone()
        } else {
            item.name.clone()
        };
        let base_type = if item.base_type.is_empty() {
            item.type_line.clone()
        } else {
            item.base_type.clone()
        };

        // Extract socketed gems if present
        let actives: Vec<&GggSocketedGem> = item
            .socketed_items
            .iter()
            .filter(|g| !g.support.unwrap_or(false))
            .collect();
        let supports: Vec<String> = item
            .socketed_items
            .iter()
            .filter(|g| g.support.unwrap_or(false))
            .map(|g| g.type_line.clone())
            .collect();
        for act in actives {
            gem_groups.push(GemLinkGroup {
                slot: slot.as_key().to_string(),
                active_gem: act.type_line.clone(),
                level: None,
                quality: None,
                enabled: true,
                supports: supports.clone(),
                source: DataSource::GggOAuth,
            });
        }

        let slot_key = slot.as_key().to_string();
        snapshot.equipped_items.insert(
            slot_key.clone(),
            EquippedItem {
                slot,
                item_class: item.inventory_id,
                rarity,
                name: display_name,
                base_type,
                item_level: item.ilvl,
                quality: None,
                sockets: None,
                requirements: Vec::new(),
                implicits: item.implicit_mods,
                explicits: item.explicit_mods,
                runes_and_enchants,
                raw_text: None,
                source: DataSource::GggOAuth,
                captured_at: Utc::now(),
            },
        );
        synced_slots.insert(slot_key);
    }

    if !gem_groups.is_empty() {
        snapshot.skill_groups = gem_groups;
    }

    if let Some(passives) = detail.passives {
        let mut hashes = passives.hashes;
        hashes.sort_unstable();
        hashes.dedup();
        snapshot.oauth_passive_hashes = hashes;
    }

    snapshot.record_source(DataSource::GggOAuth);
    snapshot.updated_at = Utc::now();
    synced_slots.len()
}

/// Generates a ready-to-send GGG OAuth 2.1 application registration email template.
pub fn ggg_registration_email_template() -> String {
    [
        "To: oauth@grindinggear.com",
        "Subject: OAuth 2.1 Public Client Registration — ExileTome (PoE 2 Companion)",
        "",
        "Hello Grinding Gear Games API Team,",
        "",
        "I would like to register a public OAuth 2.1 (PKCE) desktop/mobile companion app for Path of Exile 2:",
        "",
        "- Application Name: ExileTome",
        "- Client Type: Public Client (Native Desktop via Tauri v2 + Companion Mobile App, PKCE S256)",
        "- Redirect URI: http://127.0.0.1:48721/api/oauth/callback",
        "- Requested Scopes: account:characters",
        "- Description: Free, non-commercial, read-only character build and progression companion. Strictly ToS-compliant (no memory reading, no client modification, no gameplay automation).",
        "- Expected Request Rate: Low personal usage (manual user-triggered character sync only).",
        "",
        "Thank you!",
    ]
    .join("\n")
}

fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}
