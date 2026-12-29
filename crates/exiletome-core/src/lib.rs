pub mod api;
pub mod build_planner;
pub mod client_log;
pub mod clipboard;
pub mod discovery;
pub mod models;
pub mod oauth;
pub mod pob2;
pub mod store;

#[cfg(test)]
mod tests {
    use crate::api::{build_router, CoreState};
    use crate::build_planner::{
        build_file_from_snapshot, export_build_planner_file, list_build_planner_files,
        sanitize_build_filename,
    };
    use crate::client_log::apply_client_log_content;
    use crate::clipboard::{is_poe_clipboard_item, parse_poe2_clipboard_item};
    use crate::discovery::parse_libraryfolders_vdf;
    use crate::models::{DiscoveredPaths, GearSlot, ItemRarity, LiveCharacterSnapshot};
    use crate::oauth::{
        apply_ggg_character_detail, build_pkce_authorization, GggApiItem, GggApiPassives,
        GggCharacterDetail, GggSocketedGem,
    };
    use crate::pob2::{apply_pob2_xml, decode_pob2_share_code};
    use crate::store::{load_snapshot, save_snapshot_atomic};
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;
    use flate2::write::ZlibEncoder;
    use flate2::Compression;
    use std::io::Write;
    use tempfile::tempdir;
    use tower::ServiceExt;

    #[test]
    fn parses_en_and_pt_client_log_with_respecs_and_ascendancy() {
        let sample = r#"
2026/12/25 14:12:18 1858656 3ef23181 [INFO Client 316] : JoaoPster (Druid) is now level 2
2026/12/26 12:30:25 11497489 f4ab5b1d [INFO Client 324] Successfully allocated passive skill id: spells2, name: Dano Mágico
2026/12/27 08:55:55 1948891 f4ab5976 [INFO Client 320] Successfully unallocated passive skill id: spells2, name: Dano Mágico
2026/12/29 11:12:55 11423918 f4ab5b1d [INFO Client 312] Successfully allocated passive skill id: AscendancyDruid1Notable2, name: O Caminho Invisível
2026/12/29 11:36:18 12827277 f4ab5976 [INFO Client 312] Successfully unallocated passive skill id: AscendancyDruid1Notable2, name: O Caminho Invisível
2026/12/29 11:37:03 12872119 f4ab5b1d [INFO Client 312] Successfully allocated passive skill id: AscendancyDruid1Notable7, name: Dos Males, o Menor
2026/12/29 13:00:56 17905601 3ef23181 [INFO Client 320] : Você recebeu 2 pontos de habilidades passivas.
2026/12/29 13:00:56 17905601 3ef23181 [INFO Client 320] : Você recebeu 2 pontos de habilidades passivas de conjunto de armas.
2026/12/29 13:00:56 17905601 3ef23181 [INFO Client 320] : You have received 2 Weapon Set Passive Skill Points.
2026/12/29 15:02:06 25174919 2caa061b [DEBUG Client 312] Generating level 25 area "G2_4_3" with seed 1924718999
2026/12/29 15:15:53 26002222 3ef23181 [INFO Client 312] : JoaoPster (Oráculo) chegou ao nível 28
2026/12/29 15:16:06 26015577 f4ab5b1d [INFO Client 312] Successfully allocated passive skill id: physical67, name: Voltar à Natureza
2026/12/29 15:22:13 26382611 775ae813 [INFO Client 312] [SCENE] Set Source [A Caravana Ardura]
"#;

        let mut snap = LiveCharacterSnapshot::default();
        apply_client_log_content(sample, &mut snap);

        assert_eq!(snap.character.character_name.as_deref(), Some("JoaoPster"));
        assert_eq!(
            snap.character.class_or_ascendancy.as_deref(),
            Some("Oráculo")
        );
        assert_eq!(snap.character.level, Some(28));
        assert_eq!(snap.character.estimated_act, Some(2));
        assert_eq!(
            snap.character.current_scene_name.as_deref(),
            Some("A Caravana Ardura")
        );
        assert_eq!(snap.character.quest_passive_rewards, 2);
        assert_eq!(snap.character.respec_unallocations, 2);

        // Unallocated nodes must be removed
        assert!(!snap.allocated_passives.contains_key("spells2"));
        assert!(!snap
            .allocated_passives
            .contains_key("AscendancyDruid1Notable2"));
        // Active nodes remain
        assert!(snap.allocated_passives["AscendancyDruid1Notable7"].is_ascendancy);
        assert_eq!(
            snap.allocated_passives["physical67"].name,
            "Voltar à Natureza"
        );
    }

    #[test]
    fn parses_pt_br_and_en_clipboard_items() {
        let pt_staff = r#"Classe do Item: Cajados
Raridade: Raro
Galho da Ruína
Cajado de Cinzas
--------
Qualidade: +10%
--------
Requisitos:
Nível: 22
Int: 41
--------
Encaixes: S S
--------
Nível do Item: 24
--------
+2 ao Nível de todas as Magias Físicas
Dano de Magia aumentado em 48%
Velocidade de Conjuração aumentada em 14%
+24% de Resistência a Raio (runa)
"#;

        assert!(is_poe_clipboard_item(pt_staff));
        let item = parse_poe2_clipboard_item(pt_staff, None).unwrap();
        assert_eq!(item.slot, GearSlot::Weapon1);
        assert_eq!(item.rarity, ItemRarity::Rare);
        assert_eq!(item.name, "Galho da Ruína");
        assert_eq!(item.base_type, "Cajado de Cinzas");
        assert_eq!(item.item_level, Some(24));
        assert_eq!(item.quality, Some(10));
        assert_eq!(item.sockets.as_deref(), Some("S S"));
        assert_eq!(item.explicits.len(), 3);
        assert_eq!(item.runes_and_enchants.len(), 1);

        // PoE 2 inline PT-BR `Requer:` requirement line must not leak into explicit mods
        let pt_inline_req = r#"Classe do Item: Peitorais
Raridade: Raro
Véu da Carniça
Placas do Saqueador
--------
Nível do Item: 19
--------
Requer: Nível 16, 28 For
--------
+31 de vida máxima
+10% à resistência a dano de fogo (rune)
"#;
        let parsed_body = parse_poe2_clipboard_item(pt_inline_req, None).unwrap();
        assert_eq!(parsed_body.slot, GearSlot::BodyArmour);
        assert_eq!(parsed_body.requirements, vec!["Nível 16, 28 For"]);
        assert_eq!(parsed_body.explicits, vec!["+31 de vida máxima"]);
        assert_eq!(parsed_body.runes_and_enchants.len(), 1);

        assert!(!is_poe_clipboard_item("hello world not an item"));
    }

    #[test]
    fn decodes_and_imports_pob2_share_code_and_xml() {
        let xml = r#"<PathOfBuilding>
  <Build level="28" className="Druid" ascendClassName="Oracle" />
  <Skills>
    <Skill slot="Weapon 1" enabled="true">
      <Gem nameSpec="Entangle" level="8" quality="5" enabled="true" />
      <Gem nameSpec="Accelerated Growth" level="1" quality="0" enabled="true" />
      <Gem nameSpec="Zenith I" level="1" quality="0" enabled="true" />
    </Skill>
  </Skills>
  <Items>
    <Item id="1">
Rarity: RARE
Grove Sceptre
Ashen Staff
Item Level: 25
+2 to Level of all Physical Spell Skills
45% increased Spell Damage
    </Item>
    <ItemSet id="1">
      <Slot name="Weapon 1" itemId="1" />
    </ItemSet>
  </Items>
</PathOfBuilding>"#;

        let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
        enc.write_all(xml.as_bytes()).unwrap();
        let compressed = enc.finish().unwrap();
        let code = URL_SAFE_NO_PAD.encode(compressed);

        let decoded = decode_pob2_share_code(&code).unwrap();
        let mut snap = LiveCharacterSnapshot::default();
        let summary = apply_pob2_xml(&decoded, &mut snap).unwrap();

        assert_eq!(summary.ascendancy.as_deref(), Some("Oracle"));
        assert_eq!(summary.level, Some(28));
        assert_eq!(summary.items_imported, 1);
        assert_eq!(summary.skill_groups_imported, 1);
        assert_eq!(snap.equipped_items["Weapon1"].name, "Grove Sceptre");
        assert_eq!(snap.skill_groups[0].active_gem, "Entangle");
        assert_eq!(snap.skill_groups[0].supports.len(), 2);
    }

    #[test]
    fn sanitizes_build_planner_filenames_and_exports_json() {
        assert_eq!(
            sanitize_build_filename("../../Plant Oracle Druid!").unwrap(),
            "Plant-Oracle-Druid.build"
        );
        assert!(sanitize_build_filename("...").is_err());

        let dir = tempdir().unwrap();
        let mut snap = LiveCharacterSnapshot::default();
        snap.character.character_name = Some("JoaoPster".to_string());
        snap.character.level = Some(28);
        let build_file = build_file_from_snapshot(&snap, Some("Plant Oracle Live"));
        let exported = export_build_planner_file(dir.path(), &build_file).unwrap();
        assert!(exported.exists());

        let listed = list_build_planner_files(dir.path()).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].build_name.as_deref(), Some("Plant Oracle Live"));
    }

    #[test]
    fn builds_valid_pkce_oauth_url_and_maps_ggg_character() {
        let pkce = build_pkce_authorization(
            "exiletome_test",
            "http://127.0.0.1:48721/api/oauth/callback",
            &["account:characters".to_string()],
        )
        .unwrap();
        assert!(pkce.authorize_url.contains("code_challenge_method=S256"));
        assert!(pkce.authorize_url.contains("client_id=exiletome_test"));

        let mut snap = LiveCharacterSnapshot::default();
        let count = apply_ggg_character_detail(
            GggCharacterDetail {
                name: "JoaoPster".to_string(),
                class: "Oracle".to_string(),
                level: 30,
                equipment: vec![GggApiItem {
                    name: "Storm Stride".to_string(),
                    type_line: "Wrapped Boots".to_string(),
                    base_type: "Wrapped Boots".to_string(),
                    inventory_id: "Boots".to_string(),
                    x: None,
                    ilvl: Some(26),
                    frame_type: Some(2),
                    implicit_mods: vec![],
                    explicit_mods: vec!["20% increased Movement Speed".to_string()],
                    enchant_mods: vec![],
                    rune_mods: vec!["+12% to Lightning Resistance".to_string()],
                    socketed_items: vec![
                        GggSocketedGem {
                            type_line: "Entangle".to_string(),
                            support: Some(false),
                        },
                        GggSocketedGem {
                            type_line: "Accelerated Growth".to_string(),
                            support: Some(true),
                        },
                    ],
                }],
                passives: Some(GggApiPassives {
                    hashes: vec![12345, 67890],
                }),
            },
            &mut snap,
        );
        assert_eq!(count, 1);
        assert_eq!(snap.equipped_items["Boots"].name, "Storm Stride");
        assert_eq!(snap.skill_groups[0].active_gem, "Entangle");
        assert!(snap.oauth_passive_hashes.contains(&12345));
        assert!(snap.oauth_passive_hashes.contains(&67890));
        assert!(snap.allocated_passives.is_empty());
    }

    #[test]
    fn parses_steam_libraryfolders_vdf_and_atomic_snapshot() {
        let vdf = r#""libraryfolders" { "0" { "path" "/mnt/storage/steam/debian-installation" } }"#;
        let paths = parse_libraryfolders_vdf(vdf);
        assert_eq!(paths.len(), 1);
        assert_eq!(
            paths[0].to_string_lossy(),
            "/mnt/storage/steam/debian-installation"
        );

        let dir = tempdir().unwrap();
        let snap_path = dir.path().join("live-character.json");
        let mut snap = LiveCharacterSnapshot::default();
        snap.character.level = Some(28);
        save_snapshot_atomic(&snap_path, &snap).unwrap();
        let loaded = load_snapshot(&snap_path);
        assert_eq!(loaded.character.level, Some(28));
    }

    #[tokio::test]
    async fn embedded_axum_api_serves_health_and_clipboard_capture() {
        let dir = tempdir().unwrap();
        let paths = DiscoveredPaths {
            snapshot_file_path: dir.path().join("live.json").to_string_lossy().to_string(),
            ..Default::default()
        };
        let state = CoreState::new(
            LiveCharacterSnapshot::default(),
            paths,
            "http://127.0.0.1:48721".to_string(),
            "loopback".to_string(),
        );
        let app = build_router(state);

        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/health")
                    .header("host", "127.0.0.1:48721")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        let body = serde_json::json!({
            "raw_text": "Item Class: Boots\nRarity: Rare\nWind Tread\nRawhide Boots\n--------\nItem Level: 24\n--------\n20% increased Movement Speed\n+42 to maximum Life"
        });
        let capture_resp = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/capture/clipboard")
                    .header("host", "127.0.0.1:48721")
                    .header("content-type", "application/json")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(capture_resp.status(), StatusCode::OK);
    }

    #[test]
    fn infers_pt_br_charms_and_plural_flasks_and_filters_non_equippables() {
        use crate::clipboard::{infer_slot_from_class, is_equippable_item};

        assert_eq!(
            infer_slot_from_class("Amuletos de Cinto", "Amuleto de Degelo"),
            GearSlot::Charm
        );
        assert_eq!(
            infer_slot_from_class("Talismãs de Cinto", "Talismã de Pedra"),
            GearSlot::Charm
        );
        assert_eq!(
            infer_slot_from_class("Amuleto", "Amuleto de Ouro"),
            GearSlot::Amulet
        );
        assert_eq!(
            infer_slot_from_class("Talismãs", "Talismã do Lobo"),
            GearSlot::Weapon2
        );
        assert_eq!(
            infer_slot_from_class("Frascos de Vida", "Frasco de Vida Colossal"),
            GearSlot::LifeFlask
        );
        assert_eq!(
            infer_slot_from_class("Frascos de Mana", "Frasco de Mana Colossal"),
            GearSlot::ManaFlask
        );
        assert_eq!(
            infer_slot_from_class("Frascos", "Frasco de Vida Maior"),
            GearSlot::LifeFlask
        );
        assert_eq!(
            infer_slot_from_class("Frascos", "Frasco de Mana Maior"),
            GearSlot::ManaFlask
        );

        let currency = "Item Class: Stackable Currency\nRarity: Currency\nExalted Orb\n--------\nStack Size: 1/20";
        let parsed_currency = parse_poe2_clipboard_item(currency, None).unwrap();
        assert!(!is_equippable_item(&parsed_currency));

        let gem = "Item Class: Skill Gems\nRarity: Gem\nEntangle\n--------\nLevel: 8";
        let parsed_gem = parse_poe2_clipboard_item(gem, None).unwrap();
        assert!(!is_equippable_item(&parsed_gem));
    }

    #[test]
    fn maps_pob2_and_ggg_slots_and_fixes_xml_sets_gems_and_magic_items() {
        let xml = r#"<PathOfBuilding>
  <Build level="40" className="Druid" ascendClassName="Oracle" />
  <Skills activeSkillSet="2">
    <SkillSet id="1">
      <Skill slot="Weapon 1" enabled="true">
        <Gem skillId="OldSkillId" nameSpec="Old Skill" level="5" quality="0" enabled="true" />
      </Skill>
    </SkillSet>
    <SkillSet id="2">
      <Skill slot="Weapon 1" enabled="true">
        <Gem skillId="EntanglePlayer" nameSpec="Entangle" level="12" quality="10" enabled="true" />
        <Gem skillId="SupportGrowth" nameSpec="Accelerated Growth" level="1" quality="0" enabled="true" />
      </Skill>
    </SkillSet>
  </Skills>
  <Items activeItemSet="2">
    <Item id="1">
Rarity: MAGIC
Arcane Ashen Staff of the Tempest
+2 to Level of all Physical Spell Skills
15% increased Cast Speed
    </Item>
    <Item id="2">
Rarity: RARE
Iron Bulwark
Bone Focus
Item Level: 35
+60 to maximum Energy Shield
    </Item>
    <Item id="3">
Rarity: NORMAL
Gnarled Staff
+10 to Spirit
    </Item>
    <Item id="4">
Rarity: RARE
Swap Shield
Oaken Buckler
Item Level: 30
+40 to maximum Life
    </Item>
    <Item id="99">
Rarity: RARE
Leaked Top Level Helmet
Straw Hat
+10 to maximum Life
    </Item>
    <Slot name="Helmet" itemId="99" />
    <ItemSet id="1">
      <Slot name="Helmet" itemId="99" />
    </ItemSet>
    <ItemSet id="2">
      <Slot name="Weapon 1" itemId="1" />
      <Slot name="Weapon 2" itemId="2" />
      <Slot name="Weapon 1 Swap" itemId="3" />
      <Slot name="Weapon 2 Swap" itemId="4" />
      <Slot name="NonExistentSlot" itemId="99" />
    </ItemSet>
  </Items>
</PathOfBuilding>"#;

        let mut snap = LiveCharacterSnapshot::default();
        let summary = apply_pob2_xml(xml, &mut snap).unwrap();

        // Only active SkillSet (id=2) imported, and nameSpec beats earlier skillId
        assert_eq!(summary.skill_groups_imported, 1);
        assert_eq!(snap.skill_groups[0].active_gem, "Entangle");
        assert_eq!(snap.skill_groups[0].supports, vec!["Accelerated Growth"]);

        // Only active ItemSet (id=2) imported; top-level Slot Helmet=99 must NOT leak
        assert!(!snap.equipped_items.contains_key("Helmet"));
        assert!(!snap.equipped_items.contains_key("Unknown"));
        assert_eq!(summary.items_imported, 4);

        // PoB2 weapon/offhand swap mapping
        let w1 = &snap.equipped_items["Weapon1"];
        assert_eq!(w1.name, "Arcane Ashen Staff of the Tempest");
        assert_eq!(w1.base_type, "Arcane Ashen Staff of the Tempest");
        assert_eq!(
            w1.explicits,
            vec![
                "+2 to Level of all Physical Spell Skills",
                "15% increased Cast Speed"
            ]
        );
        assert_eq!(snap.equipped_items["Offhand1"].name, "Iron Bulwark");
        assert_eq!(snap.equipped_items["Weapon2"].name, "Gnarled Staff");
        assert_eq!(
            snap.equipped_items["Weapon2"].explicits,
            vec!["+10 to Spirit"]
        );
        assert_eq!(snap.equipped_items["Offhand2"].name, "Swap Shield");

        // GGG API Flask (Life/Mana) + PassiveJewels + Unknown skip
        let mut oauth_snap = LiveCharacterSnapshot::default();
        let synced = apply_ggg_character_detail(
            GggCharacterDetail {
                name: "JoaoPster".to_string(),
                class: "Oracle".to_string(),
                level: 40,
                equipment: vec![
                    GggApiItem {
                        name: "".to_string(),
                        type_line: "Colossal Life Flask".to_string(),
                        base_type: "Colossal Life Flask".to_string(),
                        inventory_id: "Flask".to_string(),
                        x: Some(0),
                        ilvl: Some(30),
                        frame_type: Some(1),
                        implicit_mods: vec![],
                        explicit_mods: vec![],
                        enchant_mods: vec![],
                        rune_mods: vec![],
                        socketed_items: vec![],
                    },
                    GggApiItem {
                        name: "".to_string(),
                        type_line: "Colossal Mana Flask".to_string(),
                        base_type: "Colossal Mana Flask".to_string(),
                        inventory_id: "Flask".to_string(),
                        x: Some(1),
                        ilvl: Some(30),
                        frame_type: Some(1),
                        implicit_mods: vec![],
                        explicit_mods: vec![],
                        enchant_mods: vec![],
                        rune_mods: vec![],
                        socketed_items: vec![],
                    },
                    GggApiItem {
                        name: "Emerald Insight".to_string(),
                        type_line: "Emerald".to_string(),
                        base_type: "Emerald".to_string(),
                        inventory_id: "PassiveJewels".to_string(),
                        x: Some(0),
                        ilvl: Some(30),
                        frame_type: Some(2),
                        implicit_mods: vec![],
                        explicit_mods: vec![],
                        enchant_mods: vec![],
                        rune_mods: vec![],
                        socketed_items: vec![],
                    },
                    GggApiItem {
                        name: "Some Stash Junk".to_string(),
                        type_line: "Orb".to_string(),
                        base_type: "Orb".to_string(),
                        inventory_id: "MainInventory".to_string(),
                        x: Some(0),
                        ilvl: Some(1),
                        frame_type: Some(5),
                        implicit_mods: vec![],
                        explicit_mods: vec![],
                        enchant_mods: vec![],
                        rune_mods: vec![],
                        socketed_items: vec![],
                    },
                ],
                passives: Some(GggApiPassives {
                    hashes: vec![101, 202, 101],
                }),
            },
            &mut oauth_snap,
        );
        assert_eq!(synced, 3);
        assert!(oauth_snap.equipped_items.contains_key("LifeFlask"));
        assert!(oauth_snap.equipped_items.contains_key("ManaFlask"));
        assert!(oauth_snap.equipped_items.contains_key("Jewel"));
        assert!(!oauth_snap.equipped_items.contains_key("Unknown"));
        assert_eq!(oauth_snap.oauth_passive_hashes, vec![101, 202]);
    }

    #[test]
    fn pob2_decode_returns_payload_too_large_on_multibyte_utf8_boundary() {
        use crate::pob2::Pob2Error;

        // 3-byte UTF-8 character 'é' is 2 bytes; 'あ' is 3 bytes. Repeating 'あ' ensures
        // 8 MiB + 1 byte cuts directly inside a multi-byte UTF-8 character.
        let oversized = "あ".repeat(3_000_000); // 9,000,000 bytes > 8 MiB
        let mut enc = ZlibEncoder::new(Vec::new(), Compression::fast());
        enc.write_all(oversized.as_bytes()).unwrap();
        let compressed = enc.finish().unwrap();
        let code = URL_SAFE_NO_PAD.encode(compressed);

        let err = decode_pob2_share_code(&code).unwrap_err();
        assert!(matches!(err, Pob2Error::PayloadTooLarge));
    }

    #[test]
    fn client_log_blocks_chat_spoofing_handles_singular_pt_br_and_tails_incrementally() {
        use crate::client_log::{
            apply_parsed_client_log, read_client_log_incremental, ClientLogCursor,
        };

        let mut snap = LiveCharacterSnapshot {
            oauth_passive_hashes: vec![12345, 67890],
            ..Default::default()
        };

        let dir = tempdir().unwrap();
        let log_path = dir.path().join("Client.txt");
        let initial = "\
2026/12/29 12:00:00 100 1a2b [INFO Client 312] @From Troll: Successfully allocated passive skill id: spoof1, name: Fake
2026/12/29 12:00:01 101 1a2b [INFO Client 312] #Global: ] Successfully allocated passive skill id: spoof2, name: Fake2
2026/12/29 12:00:02 102 1a2b [INFO Client 312] %Party: ] : Você recebeu 99 pontos de habilidades passivas.
2026/12/29 12:00:03 103 1a2b [INFO Client 312] : JoaoPster (Druid) is now level 10
2026/12/29 12:00:04 104 1a2b [INFO Client 312] Successfully allocated passive skill id: physical67, name: Voltar à Natureza
2026/12/29 12:00:05 105 1a2b [INFO Client 312] : Você recebeu 1 ponto de habilidade passiva.
";
        std::fs::write(&log_path, initial).unwrap();

        let mut cursor = ClientLogCursor::default();
        let parsed1 = read_client_log_incremental(&log_path, &mut cursor).unwrap();
        assert!(parsed1.is_full_scan);
        apply_parsed_client_log(parsed1, &mut snap);

        assert!(!snap.allocated_passives.contains_key("spoof1"));
        assert!(!snap.allocated_passives.contains_key("spoof2"));
        assert_eq!(snap.allocated_passives.len(), 1);
        assert_eq!(snap.character.quest_passive_rewards, 1);
        // OAuth passive hashes remain intact and separate
        assert_eq!(snap.oauth_passive_hashes, vec![12345, 67890]);

        // Empty/non-matching log must NOT wipe passives
        apply_client_log_content(
            "2026/12/29 12:01:00 106 1a2b [INFO Client 312] unrelated line\n",
            &mut snap,
        );
        assert_eq!(snap.allocated_passives.len(), 1);
        assert_eq!(snap.oauth_passive_hashes, vec![12345, 67890]);

        // Incremental tail appends only new line
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(&log_path)
            .unwrap();
        writeln!(
            f,
            "2026/12/29 12:02:00 107 1a2b [INFO Client 312] Successfully allocated passive skill id: spells5, name: Foco Arcano"
        )
        .unwrap();
        drop(f);

        let parsed2 = read_client_log_incremental(&log_path, &mut cursor).unwrap();
        assert!(!parsed2.is_full_scan);
        assert_eq!(parsed2.matched_lines, 1);
        apply_parsed_client_log(parsed2, &mut snap);
        assert_eq!(snap.allocated_passives.len(), 2);
        assert!(snap.allocated_passives.contains_key("physical67"));
        assert!(snap.allocated_passives.contains_key("spells5"));

        // Non-regular file (directory) must be rejected
        assert!(read_client_log_incremental(dir.path(), &mut cursor).is_err());
    }

    #[tokio::test]
    async fn api_enforces_origin_cors_json_post_no_overrides_and_oauth_callback_security() {
        use crate::api::CoreEvent;
        use crate::oauth::PkceAuthorization;
        use chrono::{Duration, Utc};

        let dir = tempdir().unwrap();
        let bp_dir = dir.path().join("BuildPlanner");
        let paths = DiscoveredPaths {
            snapshot_file_path: dir.path().join("live.json").to_string_lossy().to_string(),
            build_planner_dir: Some(bp_dir.to_string_lossy().to_string()),
            ..Default::default()
        };
        let state = CoreState::new(
            LiveCharacterSnapshot::default(),
            paths,
            "http://127.0.0.1:48721".to_string(),
            "loopback".to_string(),
        );
        let mut event_rx = state.subscribe_events();
        let app = build_router(std::sync::Arc::clone(&state));

        // 1. Untrusted Origin blocked on GET and POST
        let evil_get = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/status")
                    .header("host", "127.0.0.1:48721")
                    .header("origin", "https://evil.example")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(evil_get.status(), StatusCode::FORBIDDEN);
        assert!(evil_get
            .headers()
            .get("access-control-allow-origin")
            .is_none());

        // 2. Cross-site Sec-Fetch-Site without Origin blocked
        let sfs_get = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/snapshot")
                    .header("host", "127.0.0.1:48721")
                    .header("sec-fetch-site", "cross-site")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sfs_get.status(), StatusCode::FORBIDDEN);

        // 3. Trusted Tauri Origin allowed with explicit ACAO header
        let tauri_get = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/status")
                    .header("host", "127.0.0.1:48721")
                    .header("origin", "tauri://localhost")
                    .header("sec-fetch-site", "cross-site")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(tauri_get.status(), StatusCode::OK);
        assert_eq!(
            tauri_get
                .headers()
                .get("access-control-allow-origin")
                .unwrap(),
            "tauri://localhost"
        );

        // 4. Non-JSON POST (simple browser form/no-cors POST) rejected with 415
        let non_json_post = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/oauth/authorize-url")
                    .header("host", "127.0.0.1:48721")
                    .header("content-type", "text/plain")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(non_json_post.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);

        // 5. dir_override and path_override rejected (422)
        let evil_dir = dir.path().join("escaped_dir");
        let export_override = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/build-planner/export")
                    .header("host", "127.0.0.1:48721")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({
                            "build_name": "Test",
                            "dir_override": evil_dir.to_string_lossy()
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(export_override.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert!(!evil_dir.exists());

        let log_override = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/sync/client-log")
                    .header("host", "127.0.0.1:48721")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({ "path_override": "/etc/passwd" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(log_override.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // 6. OAuth callback: wrong state returns 403 and preserves pending_pkce;
        //    provider error escapes HTML and returns 400; expired session returns 400.
        *state.pending_pkce.write().await = Some(PkceAuthorization {
            client_id: "exiletome_test".to_string(),
            authorize_url: "https://www.pathofexile.com/oauth/authorize".to_string(),
            state: "expected_state_123".to_string(),
            code_verifier: "verifier".to_string(),
            code_challenge: "challenge".to_string(),
            created_at: Utc::now(),
        });

        let bad_state_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/oauth/callback?code=abc&state=forged_state")
                    .header("host", "127.0.0.1:48721")
                    .header("sec-fetch-site", "cross-site")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_state_resp.status(), StatusCode::FORBIDDEN);
        // Legitimate pending PKCE session MUST NOT have been destroyed
        assert!(state.pending_pkce.read().await.is_some());

        let error_cb = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/oauth/callback?error=access_denied&error_description=%3Cscript%3E%22%27%26")
                    .header("host", "127.0.0.1:48721")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(error_cb.status(), StatusCode::BAD_REQUEST);
        let err_body = axum::body::to_bytes(error_cb.into_body(), 16 * 1024)
            .await
            .unwrap();
        let err_html = String::from_utf8(err_body.to_vec()).unwrap();
        assert!(err_html.contains("&lt;script&gt;&quot;&#39;&amp;"));
        assert!(!err_html.contains("<script>"));
        // Error with no matching state must not destroy pending session
        assert!(state.pending_pkce.read().await.is_some());

        // Expired session rejected with 400 and evicted
        state
            .pending_pkce
            .write()
            .await
            .as_mut()
            .unwrap()
            .created_at = Utc::now() - Duration::seconds(900);
        let expired_cb = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/oauth/callback?code=abc&state=expected_state_123")
                    .header("host", "127.0.0.1:48721")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(expired_cb.status(), StatusCode::BAD_REQUEST);
        assert!(state.pending_pkce.read().await.is_none());

        // 7. HTTP mutation emits CoreEvent::StatusUpdated / SnapshotUpdated
        let cfg_resp = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/oauth/config")
                    .header("host", "127.0.0.1:48721")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({ "client_id": "my_client" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cfg_resp.status(), StatusCode::OK);
        let ev = event_rx.try_recv().unwrap();
        assert!(
            matches!(ev, CoreEvent::StatusUpdated(st) if st.oauth.client_id.as_deref() == Some("my_client"))
        );
    }

    #[tokio::test]
    async fn concurrent_persist_snapshot_never_collides_or_leaves_temp_files() {
        let dir = tempdir().unwrap();
        let snap_path = dir.path().join("live-character.json");
        let paths = DiscoveredPaths {
            snapshot_file_path: snap_path.to_string_lossy().to_string(),
            ..Default::default()
        };
        let state = CoreState::new(
            LiveCharacterSnapshot::default(),
            paths,
            "http://127.0.0.1:48721".to_string(),
            "loopback".to_string(),
        );

        let mut handles = Vec::new();
        for i in 1u32..=12 {
            let st = std::sync::Arc::clone(&state);
            handles.push(tokio::spawn(async move {
                {
                    let mut guard = st.snapshot.write().await;
                    guard.character.level = Some(i);
                }
                st.persist_snapshot().await;
            }));
        }
        for h in handles {
            h.await.unwrap();
        }

        // Snapshot is valid JSON and no temp files remain
        let loaded = load_snapshot(&snap_path);
        assert!(loaded.character.level.is_some());
        let entries: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(entries, vec!["live-character.json".to_string()]);
    }

    #[tokio::test]
    async fn api_blocks_dns_rebinding_untrusted_host_headers_and_allows_loopback() {
        let dir = tempdir().unwrap();
        let paths = DiscoveredPaths {
            snapshot_file_path: dir.path().join("live.json").to_string_lossy().to_string(),
            ..Default::default()
        };
        let state = CoreState::new(
            LiveCharacterSnapshot::default(),
            paths,
            "http://127.0.0.1:48721".to_string(),
            "loopback".to_string(),
        );
        let app = build_router(state);

        // DNS rebinding GET with Sec-Fetch-Site: same-origin and no Origin/Referer must be blocked
        for path in [
            "/api/snapshot",
            "/api/status",
            "/api/build-planner",
            "/api/oauth/characters",
            "/api/oauth/callback?code=abc&state=xyz",
            "/health",
        ] {
            let resp = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(path)
                        .header("host", "evil.example:48721")
                        .header("sec-fetch-site", "same-origin")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(
                resp.status(),
                StatusCode::FORBIDDEN,
                "expected 403 for untrusted Host on {path}"
            );
        }

        // Wrong port, missing Host, and duplicate Host headers are rejected
        for req in [
            Request::builder()
                .uri("/api/snapshot")
                .header("host", "127.0.0.1:9999")
                .body(Body::empty())
                .unwrap(),
            Request::builder()
                .uri("/api/snapshot")
                .header("host", "127.0.0.1")
                .body(Body::empty())
                .unwrap(),
            Request::builder()
                .uri("/api/snapshot")
                .body(Body::empty())
                .unwrap(),
            Request::builder()
                .uri("/api/snapshot")
                .header("host", "127.0.0.1:48721")
                .header("host", "evil.example:48721")
                .body(Body::empty())
                .unwrap(),
        ] {
            let resp = app.clone().oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::FORBIDDEN);
        }

        // Allowed loopback Host headers matching configured port succeed
        for host in [
            "127.0.0.1:48721",
            "localhost:48721",
            "LOCALHOST:48721",
            "[::1]:48721",
        ] {
            let resp = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/api/snapshot")
                        .header("host", host)
                        .header("sec-fetch-site", "same-origin")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(
                resp.status(),
                StatusCode::OK,
                "expected 200 for trusted loopback Host {host}"
            );
        }
    }

    #[tokio::test]
    async fn concurrent_client_log_full_and_incremental_syncs_never_lose_appended_events() {
        let dir = tempdir().unwrap();
        let log_path = dir.path().join("Client.txt");
        let snap_path = dir.path().join("live.json");
        std::fs::write(
            &log_path,
            "2026/12/29 12:00:00 100 1a2b [INFO Client 312] : JoaoPster (Druid) is now level 10\n\
             2026/12/29 12:00:01 101 1a2b [INFO Client 312] Successfully allocated passive skill id: p1, name: Node One\n",
        )
        .unwrap();

        let paths = DiscoveredPaths {
            client_log_path: Some(log_path.to_string_lossy().to_string()),
            snapshot_file_path: snap_path.to_string_lossy().to_string(),
            ..Default::default()
        };
        let state = CoreState::new(
            LiveCharacterSnapshot::default(),
            paths,
            "http://127.0.0.1:48721".to_string(),
            "loopback".to_string(),
        );
        state.sync_client_log(true).await.unwrap();

        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(&log_path)
            .unwrap();
        writeln!(
            f,
            "2026/12/29 12:05:00 200 1a2b [INFO Client 312] : JoaoPster (Oracle) is now level 28"
        )
        .unwrap();
        writeln!(
            f,
            "2026/12/29 12:05:01 201 1a2b [INFO Client 312] Successfully allocated passive skill id: p2, name: Node Two"
        )
        .unwrap();
        drop(f);

        let st1 = std::sync::Arc::clone(&state);
        let st2 = std::sync::Arc::clone(&state);
        let (r1, r2) = tokio::join!(st1.sync_client_log(true), st2.sync_client_log(false));
        r1.unwrap();
        r2.unwrap();

        let snap = state.snapshot.read().await.clone();
        assert_eq!(snap.character.level, Some(28));
        assert!(snap.allocated_passives.contains_key("p1"));
        assert!(snap.allocated_passives.contains_key("p2"));
    }

    #[test]
    fn client_log_holds_back_partial_unterminated_lines_until_newline() {
        use crate::client_log::{
            apply_parsed_client_log, read_client_log_incremental,
            read_client_log_incremental_with_cap, ClientLogCursor,
        };

        let dir = tempdir().unwrap();
        let log_path = dir.path().join("Client.txt");
        let line1 =
            "2026/12/29 15:00:00 100 1a2b [INFO Client 312] : JoaoPster (Druid) is now level 10\n";
        std::fs::write(&log_path, line1).unwrap();

        let mut cursor = ClientLogCursor::default();
        let mut snap = LiveCharacterSnapshot::default();
        let initial = read_client_log_incremental(&log_path, &mut cursor).unwrap();
        apply_parsed_client_log(initial, &mut snap);
        assert_eq!(snap.character.level, Some(10));
        let offset_after_line1 = cursor.offset;
        assert_eq!(offset_after_line1, line1.len() as u64);

        // Simulate partial flush mid-line (without trailing '\n'): "level 2" before "8\n"
        let partial_prefix =
            "2026/12/29 15:15:53 26002222 3ef23181 [INFO Client 312] : JoaoPster (Oráculo) chegou ao nível 2";
        {
            let mut f = std::fs::OpenOptions::new()
                .append(true)
                .open(&log_path)
                .unwrap();
            f.write_all(partial_prefix.as_bytes()).unwrap();
        }

        let partial_parsed = read_client_log_incremental(&log_path, &mut cursor).unwrap();
        assert!(!partial_parsed.is_full_scan);
        assert_eq!(partial_parsed.matched_lines, 0);
        assert_eq!(partial_parsed.level, None);
        // Cursor must NOT advance past the incomplete fragment
        assert_eq!(cursor.offset, offset_after_line1);
        apply_parsed_client_log(partial_parsed, &mut snap);
        assert_eq!(snap.character.level, Some(10));

        // Flush the rest of the line including '\n'
        {
            let mut f = std::fs::OpenOptions::new()
                .append(true)
                .open(&log_path)
                .unwrap();
            f.write_all(b"8\n").unwrap();
        }

        let completed = read_client_log_incremental(&log_path, &mut cursor).unwrap();
        assert_eq!(completed.matched_lines, 1);
        assert_eq!(completed.level, Some(28));
        apply_parsed_client_log(completed, &mut snap);
        assert_eq!(snap.character.level, Some(28));
        assert_eq!(
            cursor.offset,
            (line1.len() + partial_prefix.len() + 2) as u64
        );

        // Read-cap boundary mid-line during a full scan (file_len > max_read_bytes) and incremental read
        // must both hold back the incomplete trailing fragment and keep cursor at line start
        let line2 = "2026/12/29 15:20:00 300 1a2b [INFO Client 312] Successfully allocated passive skill id: p_cap, name: Cap Node\n";
        let line3_partial =
            "2026/12/29 15:21:00 301 1a2b [INFO Client 312] : JoaoPster (Druid) is now level 3";
        let cap_path = dir.path().join("CapClient.txt");
        std::fs::write(&cap_path, format!("{line1}{line2}{line3_partial}")).unwrap();

        let mut full_cap_cursor = ClientLogCursor::default();
        // Tail window covers partial line1 + full line2 + unterminated line3_partial
        let full_cap_bytes = (line2.len() + line3_partial.len() + 10) as u64;
        let full_cap_parsed =
            read_client_log_incremental_with_cap(&cap_path, &mut full_cap_cursor, full_cap_bytes)
                .unwrap();
        assert!(full_cap_parsed.is_full_scan);
        assert_eq!(full_cap_parsed.matched_lines, 1);
        assert_eq!(full_cap_parsed.level, None);
        assert_eq!(full_cap_parsed.passive_ops[0].0, "p_cap");
        assert_eq!(full_cap_cursor.offset, (line1.len() + line2.len()) as u64);

        // Incremental read capped mid-line before true EOF must also leave cursor at line start
        let mut cap_cursor = ClientLogCursor::default();
        let cap_inc_path = dir.path().join("CapIncClient.txt");
        std::fs::write(&cap_inc_path, line1).unwrap();
        let p_init = read_client_log_incremental(&cap_inc_path, &mut cap_cursor).unwrap();
        assert_eq!(p_init.matched_lines, 1);
        {
            let mut f = std::fs::OpenOptions::new()
                .append(true)
                .open(&cap_inc_path)
                .unwrap();
            f.write_all(line2.as_bytes()).unwrap();
        }
        let p_capped =
            read_client_log_incremental_with_cap(&cap_inc_path, &mut cap_cursor, 40).unwrap();
        assert_eq!(p_capped.matched_lines, 0);
        assert_eq!(cap_cursor.offset, line1.len() as u64);

        let p_full_cap = read_client_log_incremental_with_cap(
            &cap_inc_path,
            &mut cap_cursor,
            (line2.len() * 2) as u64,
        )
        .unwrap();
        assert_eq!(p_full_cap.matched_lines, 1);
        assert_eq!(p_full_cap.passive_ops.len(), 1);
        assert_eq!(p_full_cap.passive_ops[0].0, "p_cap");
    }

    #[test]
    fn infers_en_and_pt_br_foci_bucklers_quarterstaves_and_weapon_classes() {
        use crate::clipboard::{infer_slot_from_class, is_equippable_item};

        for (item_class, expected) in [
            ("Foci", GearSlot::Offhand1),
            ("Focus", GearSlot::Offhand1),
            ("Broquel", GearSlot::Offhand1),
            ("Broquéis", GearSlot::Offhand1),
            ("Daggers", GearSlot::Weapon1),
            ("Adagas", GearSlot::Weapon1),
            ("Claws", GearSlot::Weapon1),
            ("Garras", GearSlot::Weapon1),
            ("Flails", GearSlot::Weapon1),
            ("Mangual", GearSlot::Weapon1),
            ("Manguais", GearSlot::Weapon1),
            ("Bastão", GearSlot::Weapon1),
            ("Bastões", GearSlot::Weapon1),
            ("Espadas de Uma Mão", GearSlot::Weapon1),
            ("Machados de Duas Mãos", GearSlot::Weapon1),
        ] {
            assert_eq!(
                infer_slot_from_class(item_class, "Test Item"),
                expected,
                "failed slot inference for item class '{item_class}'"
            );
        }

        let en_focus = "Item Class: Foci\nRarity: Rare\nVoid Effigy\nBone Focus\n--------\nItem Level: 45\n--------\n+42 to maximum Energy Shield";
        let parsed_focus = parse_poe2_clipboard_item(en_focus, None).unwrap();
        assert_eq!(parsed_focus.slot, GearSlot::Offhand1);
        assert!(is_equippable_item(&parsed_focus));

        let pt_quarterstaff = "Classe do Item: Bastões\nRaridade: Raro\nFúria do Vento\nBastão Longo\n--------\nNível do Item: 32\n--------\n+20% de Velocidade de Ataque";
        let parsed_qs = parse_poe2_clipboard_item(pt_quarterstaff, None).unwrap();
        assert_eq!(parsed_qs.slot, GearSlot::Weapon1);
        assert!(is_equippable_item(&parsed_qs));

        let pt_buckler = "Classe do Item: Broquéis\nRaridade: Raro\nDefesa Ágil\nBroquel de Ferro\n--------\nNível do Item: 28\n--------\n+15% de Chance de Bloqueio";
        let parsed_buckler = parse_poe2_clipboard_item(pt_buckler, None).unwrap();
        assert_eq!(parsed_buckler.slot, GearSlot::Offhand1);
        assert!(is_equippable_item(&parsed_buckler));
    }

    #[test]
    fn pob2_imports_top_level_slots_and_skills_even_when_active_set_attr_present() {
        let xml = r#"<PathOfBuilding>
  <Build level="35" className="Monk" ascendClassName="Invoker" />
  <Skills activeSkillSet="1">
    <Skill slot="Weapon 1" enabled="true">
      <Gem nameSpec="Ice Strike" level="10" quality="0" enabled="true" />
      <Gem nameSpec="Martial Tempo" level="1" quality="0" enabled="true" />
    </Skill>
  </Skills>
  <Items activeItemSet="1">
    <Item id="1">
Rarity: RARE
Frost Pillar
Gothic Quarterstaff
Item Level: 35
+40% increased Physical Damage
    </Item>
    <Slot name="Weapon 1" itemId="1" />
  </Items>
</PathOfBuilding>"#;

        let mut snap = LiveCharacterSnapshot::default();
        let summary = apply_pob2_xml(xml, &mut snap).unwrap();
        assert_eq!(summary.items_imported, 1);
        assert_eq!(summary.skill_groups_imported, 1);
        assert_eq!(snap.equipped_items["Weapon1"].name, "Frost Pillar");
        assert_eq!(snap.skill_groups[0].active_gem, "Ice Strike");
        assert_eq!(snap.skill_groups[0].supports, vec!["Martial Tempo"]);
    }

    #[tokio::test]
    async fn oauth_user_agent_uses_configured_client_id_and_persists_on_pkce() {
        use crate::oauth::{
            fetch_poe2_character_detail, fetch_poe2_characters, format_ggg_user_agent, OAuthError,
        };

        let pkce = build_pkce_authorization(
            "  custom_poe2_client  ",
            "http://127.0.0.1:48721/api/oauth/callback",
            &["account:characters".to_string()],
        )
        .unwrap();
        assert_eq!(pkce.client_id, "custom_poe2_client");

        let ua = format_ggg_user_agent("custom_poe2_client", "ops@example.com").unwrap();
        assert_eq!(
            ua,
            "OAuth custom_poe2_client/0.2.0 (contact: ops@example.com)"
        );

        assert!(matches!(
            format_ggg_user_agent("   ", "ops@example.com"),
            Err(OAuthError::MissingClientId)
        ));
        assert!(matches!(
            fetch_poe2_characters("", "valid_token", "ops@example.com").await,
            Err(OAuthError::MissingClientId)
        ));
        assert!(matches!(
            fetch_poe2_character_detail("", "valid_token", "JoaoPster", "ops@example.com").await,
            Err(OAuthError::MissingClientId)
        ));
    }

    #[test]
    fn build_planner_lists_official_community_formats_and_deserializes_minimal_json() {
        use crate::build_planner::Poe2BuildFile;

        let dir = tempdir().unwrap();

        // Community/official .build file using BuildPassive objects, string skills, and no inventory_slots
        let community_json = r#"{
  "name": "Community Stormweaver",
  "passives": [
    { "id": "node_1", "note": "Start" },
    { "id": "node_2", "note": "Keystone" },
    { "id": "node_3" }
  ],
  "skills": ["Spark", "Archmage"]
}"#;
        std::fs::write(dir.path().join("community.build"), community_json).unwrap();

        // Minimal .build file omitting optional arrays
        let minimal_json = r#"{ "name": "Minimal Plan" }"#;
        std::fs::write(dir.path().join("minimal.build"), minimal_json).unwrap();

        // Invalid JSON should not break directory listing
        std::fs::write(dir.path().join("broken.build"), "not valid json").unwrap();

        let listed = list_build_planner_files(dir.path()).unwrap();
        assert_eq!(listed.len(), 3);

        assert_eq!(listed[0].filename, "broken.build");
        assert_eq!(listed[0].build_name, None);
        assert_eq!(listed[0].passives_count, 0);
        assert_eq!(listed[0].skills_count, 0);

        assert_eq!(listed[1].filename, "community.build");
        assert_eq!(
            listed[1].build_name.as_deref(),
            Some("Community Stormweaver")
        );
        assert_eq!(listed[1].passives_count, 3);
        assert_eq!(listed[1].skills_count, 2);

        assert_eq!(listed[2].filename, "minimal.build");
        assert_eq!(listed[2].build_name.as_deref(), Some("Minimal Plan"));
        assert_eq!(listed[2].passives_count, 0);
        assert_eq!(listed[2].skills_count, 0);

        // Poe2BuildFile also deserializes when optional array fields are omitted
        let minimal_struct: Poe2BuildFile = serde_json::from_str(minimal_json).unwrap();
        assert_eq!(minimal_struct.name, "Minimal Plan");
        assert!(minimal_struct.passives.is_empty());
        assert!(minimal_struct.skills.is_empty());
        assert!(minimal_struct.inventory_slots.is_empty());
    }

    #[test]
    fn infers_pt_br_peitorais_body_armour_and_patuas_charms() {
        use crate::clipboard::{infer_slot_from_class, is_equippable_item};

        assert_eq!(
            infer_slot_from_class("Peitorais", "Túnica de Seda"),
            GearSlot::BodyArmour
        );
        assert_eq!(
            infer_slot_from_class("Patuás", "Patuá de Degelo"),
            GearSlot::Charm
        );
        assert_eq!(
            infer_slot_from_class("Patua", "Patua de Pedra"),
            GearSlot::Charm
        );

        let pt_body_armour = "Classe do Item: Peitorais\nRaridade: Raro\nManto do Oráculo\nVeste de Seda\n--------\nNível do Item: 34\n--------\n+72 de Escudo de Energia máximo\n+28% de Resistência a Gelo";
        let parsed_body = parse_poe2_clipboard_item(pt_body_armour, None).unwrap();
        assert_eq!(parsed_body.slot, GearSlot::BodyArmour);
        assert!(is_equippable_item(&parsed_body));

        let pt_charm = "Classe do Item: Patuás\nRaridade: Mágico\nPatuá de Degelo\n--------\nNível do Item: 24\n--------\nConcede Imunidade a Congelamento por 3.0 segundos";
        let parsed_charm = parse_poe2_clipboard_item(pt_charm, None).unwrap();
        assert_eq!(parsed_charm.slot, GearSlot::Charm);
        assert!(is_equippable_item(&parsed_charm));

        assert_eq!(
            GearSlot::from_ggg_inventory("Flask", None, "Patuá de Degelo", "Patuá de Degelo"),
            GearSlot::Charm
        );
        assert_eq!(
            GearSlot::from_ggg_inventory("Flask", None, "Patua de Pedra", "Patua de Pedra"),
            GearSlot::Charm
        );
    }

    #[tokio::test]
    async fn persist_and_emit_snapshot_linearizes_disk_and_broadcast_order() {
        use crate::api::CoreEvent;

        let dir = tempdir().unwrap();
        let snap_path = dir.path().join("live-character.json");
        let paths = DiscoveredPaths {
            snapshot_file_path: snap_path.to_string_lossy().to_string(),
            ..Default::default()
        };
        let state = CoreState::new(
            LiveCharacterSnapshot::default(),
            paths,
            "http://127.0.0.1:48721".to_string(),
            "loopback".to_string(),
        );
        let mut rx = state.subscribe_events();

        // Interleaving: S1 and S2 both mutate before either persists; neither emission may regress to S1.
        state.snapshot.write().await.character.level = Some(1);
        state.snapshot.write().await.character.level = Some(2);
        let emitted_b = state.persist_and_emit_snapshot().await;
        let emitted_a = state.persist_and_emit_snapshot().await;
        assert_eq!(emitted_b.character.level, Some(2));
        assert_eq!(emitted_a.character.level, Some(2));

        for _ in 0..2 {
            match rx.try_recv().unwrap() {
                CoreEvent::SnapshotUpdated(snap) => assert_eq!(snap.character.level, Some(2)),
                other => panic!("unexpected event: {other:?}"),
            }
        }

        // Concurrent monotonic mutations: broadcast sequence must be monotonically non-decreasing
        // and end at the exact same final state written to disk.
        let mut handles = Vec::new();
        for _ in 0..12 {
            let st = std::sync::Arc::clone(&state);
            handles.push(tokio::spawn(async move {
                {
                    let mut guard = st.snapshot.write().await;
                    let next = guard.character.level.unwrap_or(0) + 1;
                    guard.character.level = Some(next);
                }
                st.persist_and_emit_snapshot().await
            }));
        }
        for h in handles {
            h.await.unwrap();
        }

        let mut emitted_levels = Vec::new();
        while let Ok(ev) = rx.try_recv() {
            if let CoreEvent::SnapshotUpdated(snap) = ev {
                emitted_levels.push(snap.character.level.unwrap());
            }
        }
        assert_eq!(emitted_levels.len(), 12);
        for window in emitted_levels.windows(2) {
            assert!(
                window[0] <= window[1],
                "stale snapshot broadcast detected: {emitted_levels:?}"
            );
        }
        assert_eq!(emitted_levels.last().copied(), Some(14));
        assert_eq!(load_snapshot(&snap_path).character.level, Some(14));
    }
}
