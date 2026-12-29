use crate::models::{DataSource, LiveCharacterSnapshot, PassiveNodeEntry, RecentEvent};
use chrono::Utc;
use regex::Regex;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Maximum bytes read from `Client.txt` in a single bounded streaming pass (128 MiB).
const MAX_CLIENT_LOG_READ_BYTES: u64 = 128 * 1024 * 1024;
/// Maximum bytes buffered for a single log line (64 KiB) to prevent single-line OOM.
const MAX_LOG_LINE_BYTES: usize = 64 * 1024;

struct LogRegexes {
    header: Regex,
    alloc: Regex,
    unalloc: Regex,
    level_en: Regex,
    level_pt: Regex,
    area_gen: Regex,
    scene: Regex,
    death_en: Regex,
    death_pt: Regex,
    passive_reward: Regex,
}

fn regexes() -> &'static LogRegexes {
    static RE: OnceLock<LogRegexes> = OnceLock::new();
    RE.get_or_init(|| LogRegexes {
        // Anchored to official PoE 2 Client.txt prefix:
        // "YYYY/MM/DD HH:MM:SS <uptime> <hex> [<LEVEL> Client <pid>] <payload>"
        header: Regex::new(
            r"^(\d{4}/\d{2}/\d{2}\s+\d{2}:\d{2}:\d{2})\s+\d+\s+[0-9a-fA-F]+\s+\[[A-Za-z]+\s+Client\s+\d+\]\s*(.*)$",
        )
        .unwrap(),
        alloc: Regex::new(
            r"^Successfully allocated passive skill id:\s*([^,]+),\s*name:\s*(.+)$",
        )
        .unwrap(),
        unalloc: Regex::new(
            r"^Successfully unallocated passive skill id:\s*([^,]+),\s*name:\s*(.+)$",
        )
        .unwrap(),
        level_en: Regex::new(r"^:\s*([^\s(]+)\s*\(([^)]+)\)\s+is now level\s+(\d+)").unwrap(),
        level_pt: Regex::new(r"^:\s*([^\s(]+)\s*\(([^)]+)\)\s+chegou ao nível\s+(\d+)").unwrap(),
        area_gen: Regex::new(r#"^Generating level (\d+) area "([^"]+)""#).unwrap(),
        scene: Regex::new(r"^\[SCENE\] Set Source \[([^\]]+)\]").unwrap(),
        death_en: Regex::new(r"^:\s*([^\s]+)\s+has been slain\.").unwrap(),
        death_pt: Regex::new(r"^:\s*([^\s]+)\s+morreu\.").unwrap(),
        passive_reward: Regex::new(
            r"(?i)^:\s*(?:Você recebeu (\d+) pontos? de habilidades? passivas?\.?|You have received (\d+) Passive Skill Points?\.?)\s*$",
        )
        .unwrap(),
    })
}

/// Tracks incremental file offset and identity for tailing `Client.txt` without full re-reads.
#[derive(Debug, Clone, Default)]
pub struct ClientLogCursor {
    pub path: Option<PathBuf>,
    pub offset: u64,
    pub file_id: Option<(u64, u64)>,
}

/// Parsed diff or full-scan result from `Client.txt`, produced off-lock in `spawn_blocking`.
#[derive(Debug, Clone, Default)]
pub struct ParsedClientLog {
    pub is_full_scan: bool,
    pub matched_lines: usize,
    pub character_name: Option<String>,
    pub class_or_ascendancy: Option<String>,
    pub level: Option<u32>,
    pub current_area_code: Option<String>,
    pub current_scene_name: Option<String>,
    pub current_area_level: Option<u32>,
    pub estimated_act: Option<u32>,
    pub deaths: u32,
    pub quest_passive_rewards: u32,
    pub respec_unallocations: u32,
    pub last_log_timestamp: Option<String>,
    /// Chronological passive operations: `Some(entry)` = allocated, `None` = unallocated.
    pub passive_ops: Vec<(String, Option<PassiveNodeEntry>)>,
    pub events: Vec<RecentEvent>,
}

fn estimate_act_from_area(area_code: &str) -> Option<u32> {
    let lower = area_code.to_ascii_lowercase();
    if lower.starts_with("g1_") || lower.starts_with("c1_") {
        Some(1)
    } else if lower.starts_with("g2_") || lower.starts_with("c2_") {
        Some(2)
    } else if lower.starts_with("g3_") || lower.starts_with("c3_") {
        Some(3)
    } else if lower.starts_with("g4_") || lower.starts_with("c4_") {
        Some(4)
    } else if lower.starts_with("map") || lower.contains("endgame") || lower.contains("atlas") {
        Some(5)
    } else {
        None
    }
}

#[cfg(unix)]
fn file_identity(meta: &std::fs::Metadata) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    Some((meta.dev(), meta.ino()))
}

#[cfg(not(unix))]
fn file_identity(_meta: &std::fs::Metadata) -> Option<(u64, u64)> {
    None
}

/// Reads and parses `Client.txt` incrementally using bounded streaming I/O.
/// Automatically falls back to a full scan on first read, file rotation (inode change), or truncation.
pub fn read_client_log_incremental(
    path: &Path,
    cursor: &mut ClientLogCursor,
) -> io::Result<ParsedClientLog> {
    read_client_log_incremental_with_cap(path, cursor, MAX_CLIENT_LOG_READ_BYTES)
}

pub(crate) fn read_client_log_incremental_with_cap(
    path: &Path,
    cursor: &mut ClientLogCursor,
    max_read_bytes: u64,
) -> io::Result<ParsedClientLog> {
    let mut file = File::open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Client.txt path must be a regular file",
        ));
    }

    let file_len = meta.len();
    let fid = file_identity(&meta);
    let same_file =
        cursor.path.as_deref() == Some(path) && (fid.is_none() || cursor.file_id == fid);

    let (is_full_scan, start_offset, skip_partial_first_line) =
        if same_file && file_len >= cursor.offset {
            if file_len == cursor.offset {
                return Ok(ParsedClientLog {
                    is_full_scan: false,
                    ..Default::default()
                });
            }
            (false, cursor.offset, false)
        } else if file_len > max_read_bytes {
            (true, file_len - max_read_bytes, true)
        } else {
            (true, 0, false)
        };

    if start_offset > 0 {
        file.seek(SeekFrom::Start(start_offset))?;
    }

    let mut parsed = ParsedClientLog {
        is_full_scan,
        ..Default::default()
    };

    let limited = file.take(max_read_bytes);
    let mut reader = BufReader::with_capacity(64 * 1024, limited);
    let mut line_buf: Vec<u8> = Vec::with_capacity(512);
    let mut total_consumed: u64 = 0;
    let mut skip_first = skip_partial_first_line;

    loop {
        line_buf.clear();
        let (consumed, truncated, hit_newline) =
            read_line_bounded(&mut reader, &mut line_buf, MAX_LOG_LINE_BYTES)?;
        if consumed == 0 {
            break;
        }

        // During incremental tailing, or if the read hit the byte cap before true EOF,
        // never advance past or parse a trailing fragment without a terminating '\n'.
        let hit_read_cap = reader.get_ref().limit() == 0;
        if !hit_newline && (!is_full_scan || hit_read_cap) {
            break;
        }

        total_consumed = total_consumed.saturating_add(consumed as u64);

        if skip_first {
            skip_first = false;
            continue;
        }
        if truncated {
            continue;
        }

        // Trim trailing CR/LF
        while matches!(line_buf.last(), Some(b'\n' | b'\r')) {
            line_buf.pop();
        }
        if line_buf.is_empty() {
            continue;
        }

        let line = String::from_utf8_lossy(&line_buf);
        parse_client_log_line(&line, &mut parsed);
    }

    cursor.path = Some(path.to_path_buf());
    cursor.file_id = fid;
    cursor.offset = start_offset.saturating_add(total_consumed);

    Ok(parsed)
}

fn read_line_bounded<R: BufRead>(
    reader: &mut R,
    out: &mut Vec<u8>,
    max_line_bytes: usize,
) -> io::Result<(usize, bool, bool)> {
    let mut total = 0usize;
    let mut truncated = false;

    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            return Ok((total, truncated, false));
        }

        let (take_len, hit_newline) = match available.iter().position(|&b| b == b'\n') {
            Some(pos) => (pos + 1, true),
            None => (available.len(), false),
        };

        if !truncated {
            let remaining = max_line_bytes.saturating_sub(out.len());
            if take_len <= remaining {
                out.extend_from_slice(&available[..take_len]);
            } else {
                truncated = true;
            }
        }

        reader.consume(take_len);
        total += take_len;

        if hit_newline {
            return Ok((total, truncated, true));
        }
    }
}

/// Parses a single PoE 2 `Client.txt` line (must match the anchored PoE 2 log prefix).
fn parse_client_log_line(line: &str, out: &mut ParsedClientLog) {
    let re = regexes();
    let Some(header_cap) = re.header.captures(line) else {
        return;
    };

    let ts = header_cap
        .get(1)
        .map(|m| m.as_str().to_string())
        .unwrap_or_default();
    let payload = header_cap.get(2).map(|m| m.as_str()).unwrap_or_default();

    if !ts.is_empty() {
        out.last_log_timestamp = Some(ts.clone());
    }

    // Fast prefix dispatch avoids running unnecessary regexes on unrelated log lines
    if payload.starts_with("Successfully ") {
        if let Some(cap) = re.alloc.captures(payload) {
            let id = cap[1].trim().to_string();
            let name = cap[2].trim().to_string();
            let is_asc = id.to_ascii_lowercase().contains("ascendancy");
            out.passive_ops.push((
                id.clone(),
                Some(PassiveNodeEntry {
                    id: id.clone(),
                    name: name.clone(),
                    is_ascendancy: is_asc,
                    allocated_at: if ts.is_empty() {
                        None
                    } else {
                        Some(ts.clone())
                    },
                }),
            ));
            out.events.push(RecentEvent {
                timestamp: ts,
                kind: if is_asc { "ascendancy" } else { "passive" }.to_string(),
                message: format!("Allocated {} ({})", name, id),
            });
            out.matched_lines += 1;
            return;
        }

        if let Some(cap) = re.unalloc.captures(payload) {
            let id = cap[1].trim().to_string();
            let name = cap[2].trim();
            out.passive_ops.push((id.clone(), None));
            out.respec_unallocations += 1;
            out.events.push(RecentEvent {
                timestamp: ts,
                kind: "respec".to_string(),
                message: format!("Unallocated {} ({})", name, id),
            });
            out.matched_lines += 1;
        }
    } else if payload.starts_with(':') {
        if let Some(cap) = re
            .level_pt
            .captures(payload)
            .or_else(|| re.level_en.captures(payload))
        {
            let char_name = cap[1].trim().to_string();
            let cls = cap[2].trim().to_string();
            let lvl = cap[3].parse::<u32>().ok();
            out.character_name = Some(char_name.clone());
            out.class_or_ascendancy = Some(cls.clone());
            if let Some(l) = lvl {
                out.level = Some(l);
                out.events.push(RecentEvent {
                    timestamp: ts,
                    kind: "level".to_string(),
                    message: format!("{} ({}) reached level {}", char_name, cls, l),
                });
            }
            out.matched_lines += 1;
            return;
        }

        if let Some(cap) = re.passive_reward.captures(payload) {
            let pts = cap
                .get(1)
                .or_else(|| cap.get(2))
                .and_then(|m| m.as_str().parse::<u32>().ok())
                .unwrap_or(1);
            out.quest_passive_rewards += pts;
            out.events.push(RecentEvent {
                timestamp: ts,
                kind: "quest_reward".to_string(),
                message: format!("+{} Passive Skill Points reward", pts),
            });
            out.matched_lines += 1;
            return;
        }

        if re.death_pt.is_match(payload) || re.death_en.is_match(payload) {
            out.deaths += 1;
            out.events.push(RecentEvent {
                timestamp: ts,
                kind: "death".to_string(),
                message: "Character slain".to_string(),
            });
            out.matched_lines += 1;
        }
    } else if payload.starts_with("Generating level ") {
        if let Some(cap) = re.area_gen.captures(payload) {
            let area_lvl = cap[1].parse::<u32>().ok();
            let area_code = cap[2].trim().to_string();
            out.current_area_level = area_lvl;
            out.current_area_code = Some(area_code.clone());
            if let Some(act) = estimate_act_from_area(&area_code) {
                out.estimated_act = Some(act);
            }
            out.matched_lines += 1;
        }
    } else if payload.starts_with("[SCENE]") {
        if let Some(cap) = re.scene.captures(payload) {
            let scene = cap[1].trim();
            if scene != "(unknown)" && scene != "(null)" && !scene.is_empty() {
                out.current_scene_name = Some(scene.to_string());
            }
        }
    }
}

/// Parses an in-memory `Client.txt` string into a `ParsedClientLog` (full scan).
pub fn parse_client_log_str(content: &str) -> ParsedClientLog {
    let mut parsed = ParsedClientLog {
        is_full_scan: true,
        ..Default::default()
    };
    for raw_line in content.lines() {
        let line = raw_line.trim_end_matches('\r');
        parse_client_log_line(line, &mut parsed);
    }
    parsed
}

/// Merges a `ParsedClientLog` (either full scan or incremental tail) into `snapshot`.
/// Never clears `allocated_passives` when `matched_lines == 0` and never touches
/// `oauth_passive_hashes`.
pub fn apply_parsed_client_log(
    parsed: ParsedClientLog,
    snapshot: &mut LiveCharacterSnapshot,
) -> usize {
    if parsed.matched_lines == 0 {
        if !parsed.is_full_scan {
            if let Some(scene) = parsed.current_scene_name {
                snapshot.character.current_scene_name = Some(scene);
                if let Some(ts) = parsed.last_log_timestamp {
                    snapshot.character.last_log_timestamp = Some(ts);
                }
                snapshot.updated_at = Utc::now();
                return 1;
            }
        }
        return 0;
    }

    if parsed.is_full_scan {
        snapshot.allocated_passives.clear();
        snapshot.character.deaths = parsed.deaths;
        snapshot.character.quest_passive_rewards = parsed.quest_passive_rewards;
        snapshot.character.respec_unallocations = parsed.respec_unallocations;
        snapshot.character.current_area_code = parsed.current_area_code;
        snapshot.character.current_area_level = parsed.current_area_level;
        snapshot.character.estimated_act = parsed.estimated_act;
        snapshot.character.current_scene_name = parsed.current_scene_name;
        snapshot.character.last_log_timestamp = parsed.last_log_timestamp;

        let has_external_char_source = snapshot.active_sources.contains(&DataSource::GggOAuth)
            || snapshot
                .active_sources
                .contains(&DataSource::PathOfBuilding2);
        if parsed.character_name.is_some() || !has_external_char_source {
            snapshot.character.character_name = parsed.character_name;
        }
        if parsed.class_or_ascendancy.is_some() || !has_external_char_source {
            snapshot.character.class_or_ascendancy = parsed.class_or_ascendancy;
        }
        if parsed.level.is_some() || !has_external_char_source {
            snapshot.character.level = parsed.level;
        }

        let mut events = parsed.events;
        events.reverse();
        events.truncate(40);
        snapshot.recent_events = events;
    } else {
        snapshot.character.deaths = snapshot.character.deaths.saturating_add(parsed.deaths);
        snapshot.character.quest_passive_rewards = snapshot
            .character
            .quest_passive_rewards
            .saturating_add(parsed.quest_passive_rewards);
        snapshot.character.respec_unallocations = snapshot
            .character
            .respec_unallocations
            .saturating_add(parsed.respec_unallocations);

        if let Some(name) = parsed.character_name {
            snapshot.character.character_name = Some(name);
        }
        if let Some(cls) = parsed.class_or_ascendancy {
            snapshot.character.class_or_ascendancy = Some(cls);
        }
        if let Some(lvl) = parsed.level {
            snapshot.character.level = Some(lvl);
        }
        if let Some(area) = parsed.current_area_code {
            snapshot.character.current_area_code = Some(area);
        }
        if let Some(area_lvl) = parsed.current_area_level {
            snapshot.character.current_area_level = Some(area_lvl);
        }
        if let Some(act) = parsed.estimated_act {
            snapshot.character.estimated_act = Some(act);
        }
        if let Some(scene) = parsed.current_scene_name {
            snapshot.character.current_scene_name = Some(scene);
        }
        if let Some(ts) = parsed.last_log_timestamp {
            snapshot.character.last_log_timestamp = Some(ts);
        }

        if !parsed.events.is_empty() {
            let mut new_events = parsed.events;
            new_events.reverse();
            new_events.append(&mut snapshot.recent_events);
            new_events.truncate(40);
            snapshot.recent_events = new_events;
        }
    }

    for (id, entry) in parsed.passive_ops {
        match entry {
            Some(node) => {
                snapshot.allocated_passives.insert(id, node);
            }
            None => {
                snapshot.allocated_passives.remove(&id);
            }
        }
    }

    snapshot.record_source(DataSource::ClientLog);
    snapshot.updated_at = Utc::now();
    parsed.matched_lines
}

/// Parses a PoE 2 `Client.txt` file (read-only, bounded streaming) and updates the character summary,
/// reconstructed passive tree (allocations - unallocations), current zone, and events.
pub fn sync_from_client_log_file(
    path: &Path,
    snapshot: &mut LiveCharacterSnapshot,
) -> io::Result<usize> {
    let mut cursor = ClientLogCursor::default();
    let parsed = read_client_log_incremental(path, &mut cursor)?;
    Ok(apply_parsed_client_log(parsed, snapshot))
}

/// Pure parser over `Client.txt` contents. Replays every passive allocation/unallocation
/// in chronological order so the resulting passive map matches the player's current tree.
pub fn apply_client_log_content(content: &str, snapshot: &mut LiveCharacterSnapshot) -> usize {
    let parsed = parse_client_log_str(content);
    apply_parsed_client_log(parsed, snapshot)
}
