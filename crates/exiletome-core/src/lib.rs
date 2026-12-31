pub mod ai;
pub mod api;
pub mod build_planner;
pub mod client_log;
pub mod clipboard;
pub mod discovery;
pub mod ledger;
pub mod models;
pub mod oauth;
pub mod store;

#[cfg(test)]
mod tests {
    use crate::ai::{extract_json_object, AiConfig, AiConfigUpdate, AiProviderKind};
    use crate::api::{build_router, CoreState};
    use crate::build_planner::{
        build_file_from_snapshot, export_build_planner_file, list_build_planner_files,
        sanitize_build_filename,
    };
    use crate::client_log::apply_client_log_content;
    use crate::clipboard::{
        is_poe_clipboard_item, parse_poe2_clipboard_any, parse_poe2_clipboard_item,
        ParsedClipboardEntry,
    };
    use crate::discovery::parse_libraryfolders_vdf;
    use crate::ledger::{
        apply_ledger_patch, load_ledger_store, reconcile_ledger_with_snapshot,
        save_ledger_store_atomic, summarize_gear_stats, CharacterLedger, LedgerPatch, LedgerStore,
        PassiveRecommendation,
    };
    use crate::models::{DiscoveredPaths, GearSlot, ItemRarity, LiveCharacterSnapshot};
    use crate::oauth::{
        apply_ggg_character_detail, build_pkce_authorization, GggApiItem, GggApiPassives,
        GggCharacterDetail, GggSocketedGem,
    };
    use crate::store::{load_snapshot, save_snapshot_atomic};
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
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
    fn parses_universal_clipboard_gems_unusable_headers_and_stash_items() {
        // 1. PT-BR unusable warning header must NOT overwrite item name/base_type
        let pt_unusable = r#"Classe do Item: Talismãs
Raridade: Raro
Você não pode usar este item. Os efeitos serão ignorados.
--------
Rasgo do Arrebatamento
Talismã de Metamorfo
--------
Dano Físico: 18-33 (augmented)
--------
Requer: Nível 9
--------
Nível do Item: 15
--------
Dano físico aumentado em 81%
"#;
        match parse_poe2_clipboard_any(pt_unusable, None).unwrap() {
            ParsedClipboardEntry::Equipment(eq) => {
                assert_eq!(eq.slot, GearSlot::Weapon2);
                assert_eq!(eq.name, "Rasgo do Arrebatamento");
                assert_eq!(eq.base_type, "Talismã de Metamorfo");
                assert_eq!(eq.item_level, Some(15));
                assert_eq!(eq.explicits, vec!["Dano físico aumentado em 81%"]);
            }
            other => panic!("expected Equipment, got {other:?}"),
        }

        // 2. Skill Gem capture (PT-BR & EN)
        let pt_gem = r#"Classe do Item: Gemas de Habilidade
Raridade: Gema
Emaranhar
--------
Magia, Área, Duração, Físico, Planta
Nível: 8
Custo: 22 de Mana
Tempo de Conjuração: 0.70 s
--------
Requisitos:
Nível: 26
--------
Cria vinhas que desaceleram inimigos.
"#;
        match parse_poe2_clipboard_any(pt_gem, None).unwrap() {
            ParsedClipboardEntry::Gem(gem) => {
                assert_eq!(gem.name, "Emaranhar");
                assert_eq!(gem.kind, "active");
                assert_eq!(gem.level, Some(8));
                assert!(gem.tags.iter().any(|t| t == "Planta"));
                assert_eq!(gem.cost.as_deref(), Some("Custo: 22 de Mana"));
            }
            other => panic!("expected Gem, got {other:?}"),
        }

        // 3. Uncut Support Gem capture
        let uncut = "Item Class: Uncut Support Gems\nRarity: Currency\nUncut Support Gem (Level 2)\n--------\nCreates a Support Gem";
        match parse_poe2_clipboard_any(uncut, None).unwrap() {
            ParsedClipboardEntry::Gem(gem) => {
                assert_eq!(gem.kind, "uncut");
                assert_eq!(gem.level, Some(2));
            }
            other => panic!("expected Uncut Gem, got {other:?}"),
        }

        // 4. Waystone / Currency classified cleanly into Other for AI evaluation
        let waystone = "Item Class: Waystones\nRarity: Rare\nDeadly Waystone\nWaystone (Tier 12)\n--------\nItem Level: 79\n--------\nMonsters deal 25% extra Damage as Lightning";
        match parse_poe2_clipboard_any(waystone, None).unwrap() {
            ParsedClipboardEntry::Other(st) => {
                assert_eq!(st.category, "waystone");
                assert_eq!(st.name, "Deadly Waystone");
            }
            other => panic!("expected Other(waystone), got {other:?}"),
        }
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
    fn maps_ggg_flasks_jewels_and_skips_unknown_slots() {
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
    fn ledger_persists_reconciles_passives_summarizes_gear_and_parses_ai_json() {
        let dir = tempdir().unwrap();
        let ledger_path = dir.path().join("ledger.json");

        let mut snap = LiveCharacterSnapshot::default();
        snap.character.character_name = Some("JoaoPster".to_string());
        apply_client_log_content(
            "2026/12/29 15:16:06 26015577 f4ab5b1d [INFO Client 312] Successfully allocated passive skill id: physical67, name: Voltar à Natureza\n",
            &mut snap,
        );
        let boots = parse_poe2_clipboard_item(
            "Classe do Item: Botas\nRaridade: Raro\nDeboche\nSandálias\n--------\nNível do Item: 20\n--------\n+28(20-29) de vida máxima\n+15% à resistência a dano elétrico\n+10% à resistência a dano de frio (rune)",
            None,
        )
        .unwrap();
        snap.equipped_items.insert("Boots".to_string(), boots);

        let stats = summarize_gear_stats(&snap);
        assert_eq!(stats.flat_life_gear_total, 28);
        assert_eq!(stats.lightning_res_gear_total, 15);
        assert_eq!(stats.cold_res_gear_total, 10);

        let mut ledger = CharacterLedger::new("JoaoPster");
        apply_ledger_patch(
            &mut ledger,
            LedgerPatch {
                setup_completed: Some(true),
                archetype: Some("Plant Oracle Druid".to_string()),
                goal: Some("Uber Pinnacle Bosses".to_string()),
                strategy_summary: Some("Scale Physical Spell levels & Crit.".to_string()),
                passive_roadmap: Some(vec![
                    PassiveRecommendation {
                        id: "physical67".to_string(),
                        name_pt: "Voltar à Natureza".to_string(),
                        name_en: "Return to Nature".to_string(),
                        kind: "passive".to_string(),
                        reason: "Core plant node".to_string(),
                        priority: 1,
                        completed: false,
                    },
                    PassiveRecommendation {
                        id: "forced_outcome".to_string(),
                        name_pt: "Resultado Forçado".to_string(),
                        name_en: "Forced Outcome".to_string(),
                        kind: "ascendancy".to_string(),
                        reason: "Guaranteed critical hits".to_string(),
                        priority: 2,
                        completed: false,
                    },
                ]),
                slot_priorities: None,
                gem_plan: None,
                new_decision: Some("Locked Plant Oracle path".to_string()),
            },
            &snap,
        );
        // physical67 should have been auto-reconciled to completed = true!
        assert!(ledger.passive_roadmap[0].completed);
        assert!(!ledger.passive_roadmap[1].completed);
        assert_eq!(reconcile_ledger_with_snapshot(&mut ledger, &snap), 0);

        let mut store = LedgerStore::default();
        store.characters.insert("JoaoPster".to_string(), ledger);
        save_ledger_store_atomic(&ledger_path, &store).unwrap();
        let reloaded = load_ledger_store(&ledger_path);
        assert_eq!(
            reloaded.characters["JoaoPster"].archetype,
            "Plant Oracle Druid"
        );

        // AI JSON extractor handles fenced JSON and prose wrappers cleanly
        let fenced =
            "Here is the strategy:\n```json\n{\"verdict\": \"UPGRADE\", \"score\": 92}\n```";
        let extracted = extract_json_object(fenced).unwrap();
        assert_eq!(extracted["verdict"], "UPGRADE");
        assert_eq!(extracted["score"], 92);

        // AI config public projection NEVER leaks raw secrets
        let mut cfg = AiConfig::default();
        cfg.apply_update(AiConfigUpdate {
            provider: Some(AiProviderKind::GeminiApi),
            model: Some("gemini-2.5-flash".to_string()),
            gemini_api_key: Some("AIza-super-secret-value".to_string()),
            anthropic_api_key: None,
            openai_api_key: None,
            response_language: Some("pt-BR".to_string()),
        })
        .unwrap();
        let pub_json = serde_json::to_string(&cfg.public_status()).unwrap();
        assert!(!pub_json.contains("AIza-super-secret-value"));
        assert!(cfg.public_status().has_gemini_key);
        assert!(cfg.public_status().configured);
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

    #[tokio::test]
    async fn api_serves_ai_status_config_redaction_ledger_and_gem_capture() {
        let dir = tempdir().unwrap();
        let paths = DiscoveredPaths {
            snapshot_file_path: dir.path().join("live.json").to_string_lossy().to_string(),
            ledger_file_path: dir.path().join("ledger.json").to_string_lossy().to_string(),
            ai_config_path: dir
                .path()
                .join("ai-config.json")
                .to_string_lossy()
                .to_string(),
            ..Default::default()
        };
        let state = CoreState::new(
            LiveCharacterSnapshot::default(),
            paths,
            "http://127.0.0.1:48721".to_string(),
            "loopback".to_string(),
        );
        let app = build_router(state);

        let save_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/ai/config")
                    .header("host", "127.0.0.1:48721")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({
                            "provider": "openai_api",
                            "openai_api_key": "sk-test-never-expose"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(save_resp.status(), StatusCode::OK);
        let body_bytes = axum::body::to_bytes(save_resp.into_body(), 16 * 1024)
            .await
            .unwrap();
        let body_text = String::from_utf8(body_bytes.to_vec()).unwrap();
        assert!(!body_text.contains("sk-test-never-expose"));
        assert!(body_text.contains("\"has_openai_key\":true"));

        let gem_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/capture/clipboard")
                    .header("host", "127.0.0.1:48721")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({
                            "raw_text": "Item Class: Skill Gems\nRarity: Gem\nEntangle\n--------\nSpell, Area, Plant\nLevel: 8\nCost: 22 Mana"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(gem_resp.status(), StatusCode::OK);

        let ledger_resp = app
            .oneshot(
                Request::builder()
                    .uri("/api/ledger")
                    .header("host", "127.0.0.1:48721")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ledger_resp.status(), StatusCode::OK);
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

    #[tokio::test]
    async fn api_rejects_binary_path_overrides_invalid_models_and_enforces_route_body_limits() {
        use crate::ai::validate_model_name;

        // Model allowlist checks
        assert!(validate_model_name("").is_ok());
        assert!(validate_model_name("gemini-2.5-flash").is_ok());
        assert!(validate_model_name("claude-sonnet-4-6").is_ok());
        assert!(validate_model_name("openai/gpt-4.1:latest").is_ok());
        for bad in [
            "-flag",
            "../models/x",
            "a/../b",
            "gemini?key=1",
            "gemini#frag",
            "gemini 2.5",
            &"a".repeat(129),
        ] {
            assert!(
                validate_model_name(bad).is_err(),
                "expected invalid model '{bad}'"
            );
        }

        // Provider switch clears model override when omitted; public_status splits model & default_model
        let mut cfg = AiConfig::default();
        cfg.apply_update(AiConfigUpdate {
            provider: Some(AiProviderKind::GeminiApi),
            model: Some("gemini-2.5-pro".to_string()),
            gemini_api_key: Some("k1".to_string()),
            anthropic_api_key: None,
            openai_api_key: None,
            response_language: None,
        })
        .unwrap();
        let st1 = cfg.public_status();
        assert_eq!(st1.model, "gemini-2.5-pro");
        assert_eq!(st1.default_model, "gemini-2.5-flash");

        // Language-only update preserves model
        cfg.apply_update(AiConfigUpdate {
            provider: None,
            model: None,
            gemini_api_key: None,
            anthropic_api_key: None,
            openai_api_key: None,
            response_language: Some("en".to_string()),
        })
        .unwrap();
        assert_eq!(cfg.model, "gemini-2.5-pro");

        // Switching provider without explicit model clears stale model
        cfg.apply_update(AiConfigUpdate {
            provider: Some(AiProviderKind::OpenAiApi),
            model: None,
            gemini_api_key: None,
            anthropic_api_key: None,
            openai_api_key: None,
            response_language: None,
        })
        .unwrap();
        let st2 = cfg.public_status();
        assert_eq!(st2.model, "");
        assert_eq!(st2.default_model, "gpt-4.1-mini");
        assert_eq!(cfg.effective_model(), "gpt-4.1-mini");

        let dir = tempdir().unwrap();
        let paths = DiscoveredPaths {
            snapshot_file_path: dir.path().join("live.json").to_string_lossy().to_string(),
            ledger_file_path: dir.path().join("ledger.json").to_string_lossy().to_string(),
            ai_config_path: dir
                .path()
                .join("ai-config.json")
                .to_string_lossy()
                .to_string(),
            ..Default::default()
        };
        let state = CoreState::new(
            LiveCharacterSnapshot::default(),
            paths,
            "http://127.0.0.1:48721".to_string(),
            "loopback".to_string(),
        );
        let app = build_router(state);

        // Caller-supplied binary path field rejected with 422 (deny_unknown_fields)
        let bin_override = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/ai/config")
                    .header("host", "127.0.0.1:48721")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({
                            "provider": "antigravity_cli",
                            "agy_binary_path": "/bin/sh"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bin_override.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // Invalid model rejected with 400
        let bad_model = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/ai/config")
                    .header("host", "127.0.0.1:48721")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({
                            "provider": "gemini_api",
                            "model": "../evil?x=1"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_model.status(), StatusCode::BAD_REQUEST);

        // Oversized (>512 KiB) payload blocked with 413 on normal endpoints
        let big_payload = serde_json::json!({ "raw_text": "x".repeat(600 * 1024) }).to_string();
        let big_clip = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/capture/clipboard")
                    .header("host", "127.0.0.1:48721")
                    .header("content-type", "application/json")
                    .body(Body::from(big_payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(big_clip.status(), StatusCode::PAYLOAD_TOO_LARGE);

        // >512 KiB payload IS allowed to reach /api/ai/evaluate-image (scoped 12 MiB limit)
        let big_img_payload =
            serde_json::json!({ "image_base64": "A".repeat(600 * 1024) }).to_string();
        let big_img = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/ai/evaluate-image")
                    .header("host", "127.0.0.1:48721")
                    .header("content-type", "application/json")
                    .body(Body::from(big_img_payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(big_img.status(), StatusCode::PAYLOAD_TOO_LARGE);

        // Oversized chat message rejected with 400
        let huge_chat = serde_json::json!({ "message": "a".repeat(20 * 1024) }).to_string();
        let chat_resp = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/ledger/chat")
                    .header("host", "127.0.0.1:48721")
                    .header("content-type", "application/json")
                    .body(Body::from(huge_chat))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(chat_resp.status(), StatusCode::BAD_REQUEST);
    }

    #[test]
    fn clipboard_rejects_json_dumps_handles_unusable_gems_and_blocks_currency_slot_override() {
        // 1. Exported character JSON containing raw_text with "--------" and "Rarity:" must be rejected
        let copied_json = r#"{
  "snapshot": {
    "equipped_items": {
      "Boots": {
        "raw_text": "Item Class: Boots\nRarity: Rare\nWind Tread\n--------\nItem Level: 24"
      }
    }
  }
}"#;
        assert!(!is_poe_clipboard_item(copied_json));
        assert!(parse_poe2_clipboard_item(copied_json, None).is_err());
        assert!(parse_poe2_clipboard_any(copied_json, None).is_err());

        // Also reject text with standalone separator but no valid PoE header in section 0/1
        let fake_prose = "Hello world\n--------\nRarity: Rare\nSomething";
        assert!(!is_poe_clipboard_item(fake_prose));
        assert!(parse_poe2_clipboard_item(fake_prose, None).is_err());

        // 2. Gem with PoE 2 unusable-item warning header in section 0 (name in sec 1, tags in sec 2)
        let unusable_gem = r#"Classe do Item: Gemas de Habilidade
Raridade: Gema
Você não pode usar este item. Os efeitos serão ignorados.
--------
Emaranhar
--------
Magia, Área, Planta
Nível: 8
Custo: 22 de Mana
--------
Requisitos:
Nível: 26
--------
Cria vinhas que desaceleram inimigos.
"#;
        match parse_poe2_clipboard_any(unusable_gem, None).unwrap() {
            ParsedClipboardEntry::Gem(gem) => {
                assert_eq!(gem.name, "Emaranhar");
                assert_eq!(gem.level, Some(8));
                assert_eq!(gem.tags, vec!["Magia", "Área", "Planta"]);
                assert!(!gem.mods.iter().any(|m| m == "Emaranhar"));
                assert!(!gem.mods.iter().any(|m| m.contains("Magia, Área")));
                assert_eq!(gem.mods, vec!["Cria vinhas que desaceleram inimigos."]);
            }
            other => panic!("expected Gem, got {other:?}"),
        }

        // 3. Gem with unusable warning alone in section 0 and Item Class/Rarity in section 1
        let warning_first_gem = r#"You cannot use this item. Its stats will be ignored
--------
Item Class: Skill Gems
Rarity: Gem
Entangle
--------
Spell, Area, Plant
Level: 10
--------
Creates vines.
"#;
        assert!(is_poe_clipboard_item(warning_first_gem));
        match parse_poe2_clipboard_any(warning_first_gem, None).unwrap() {
            ParsedClipboardEntry::Gem(gem) => {
                assert_eq!(gem.name, "Entangle");
                assert_eq!(gem.level, Some(10));
                assert_eq!(gem.tags, vec!["Spell", "Area", "Plant"]);
                assert_eq!(gem.mods, vec!["Creates vines."]);
            }
            other => panic!("expected Gem, got {other:?}"),
        }

        // 4. Currency and Gems must NOT be equipped as gear even when slot_override is Some
        let currency = "Item Class: Stackable Currency\nRarity: Currency\nExalted Orb\n--------\nStack Size: 1/20";
        match parse_poe2_clipboard_any(currency, Some(GearSlot::Ring1)).unwrap() {
            ParsedClipboardEntry::Other(st) => {
                assert_eq!(st.category, "currency");
                assert_eq!(st.slot, GearSlot::Unknown);
            }
            other => panic!("expected Other(currency), got {other:?}"),
        }

        let gem =
            "Item Class: Skill Gems\nRarity: Gem\nEntangle\n--------\nSpell, Area, Plant\nLevel: 8";
        match parse_poe2_clipboard_any(gem, Some(GearSlot::Weapon1)).unwrap() {
            ParsedClipboardEntry::Gem(g) => assert_eq!(g.name, "Entangle"),
            other => panic!("expected Gem, got {other:?}"),
        }
    }

    #[test]
    fn ledger_patch_preserves_manual_completions_and_deduplicates_roadmap_ids() {
        let snap = LiveCharacterSnapshot::default();
        let mut ledger = CharacterLedger::new("JoaoPster");
        ledger.passive_roadmap = vec![PassiveRecommendation {
            id: "old-slug".to_string(),
            name_pt: "Foco Arcano".to_string(),
            name_en: "Arcane Focus".to_string(),
            kind: "passive".to_string(),
            reason: "Mana".to_string(),
            priority: 1,
            completed: true,
        }];

        apply_ledger_patch(
            &mut ledger,
            LedgerPatch {
                passive_roadmap: Some(vec![
                    PassiveRecommendation {
                        id: "new-slug".to_string(),
                        name_pt: "Foco Arcano".to_string(),
                        name_en: "Arcane Focus".to_string(),
                        kind: "passive".to_string(),
                        reason: "Mana".to_string(),
                        priority: 1,
                        completed: false,
                    },
                    PassiveRecommendation {
                        id: "dup-id".to_string(),
                        name_pt: "No 1".to_string(),
                        name_en: "Node 1".to_string(),
                        kind: "passive".to_string(),
                        reason: "r1".to_string(),
                        priority: 2,
                        completed: false,
                    },
                    PassiveRecommendation {
                        id: "dup-id".to_string(),
                        name_pt: "No 2".to_string(),
                        name_en: "Node 2".to_string(),
                        kind: "passive".to_string(),
                        reason: "r2".to_string(),
                        priority: 3,
                        completed: false,
                    },
                ]),
                ..Default::default()
            },
            &snap,
        );

        assert!(ledger.passive_roadmap[0].completed);
        assert_eq!(ledger.passive_roadmap[1].id, "dup-id");
        assert_eq!(ledger.passive_roadmap[2].id, "dup-id-2");
    }

    #[test]
    fn legacy_pob2_data_source_deserializes_without_wiping_snapshot() {
        use crate::models::DataSource;

        let legacy_json = r#"{
  "schema_version": 2,
  "updated_at": "2026-12-26T12:00:00Z",
  "character": {
    "character_name": "LegacyExile",
    "class_or_ascendancy": "Oracle",
    "level": 42,
    "current_area_code": null,
    "current_scene_name": null,
    "current_area_level": null,
    "estimated_act": 3,
    "deaths": 0,
    "quest_passive_rewards": 2,
    "respec_unallocations": 0,
    "last_log_timestamp": null
  },
  "allocated_passives": {},
  "equipped_items": {},
  "active_sources": ["ClientLog", "Pob2"]
}"#;
        let parsed: LiveCharacterSnapshot = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(
            parsed.character.character_name.as_deref(),
            Some("LegacyExile")
        );
        assert_eq!(
            parsed.active_sources,
            vec![DataSource::ClientLog, DataSource::Unknown]
        );
    }

    #[tokio::test]
    async fn sync_client_log_emits_ledger_updated_when_character_key_changes() {
        use crate::api::CoreEvent;

        let dir = tempdir().unwrap();
        let log_path = dir.path().join("Client.txt");
        std::fs::write(
            &log_path,
            "2026/12/29 12:00:00 100 1a2b [INFO Client 312] : NewExile (Druid) is now level 5\n",
        )
        .unwrap();

        let paths = DiscoveredPaths {
            client_log_path: Some(log_path.to_string_lossy().to_string()),
            snapshot_file_path: dir.path().join("live.json").to_string_lossy().to_string(),
            ledger_file_path: dir.path().join("ledger.json").to_string_lossy().to_string(),
            ..Default::default()
        };
        let state = CoreState::new(
            LiveCharacterSnapshot::default(),
            paths,
            "http://127.0.0.1:48721".to_string(),
            "loopback".to_string(),
        );
        let mut rx = state.subscribe_events();

        state.sync_client_log(true).await.unwrap();

        let mut saw_ledger_for_new_exile = false;
        while let Ok(ev) = rx.try_recv() {
            if let CoreEvent::LedgerUpdated(led) = ev {
                if led.character_key == "NewExile" {
                    saw_ledger_for_new_exile = true;
                }
            }
        }
        assert!(
            saw_ledger_for_new_exile,
            "expected CoreEvent::LedgerUpdated when character key transitioned from default to NewExile"
        );
    }

    #[tokio::test]
    async fn sync_client_log_migrates_default_ledger_on_first_character_discovery() {
        use crate::api::CoreEvent;
        use crate::ledger::{load_ledger_store, ChatTurn};
        use chrono::Utc;
        use std::io::Write;

        let dir = tempdir().unwrap();
        let log_path = dir.path().join("Client.txt");
        let ledger_path = dir.path().join("ledger.json");
        std::fs::write(
            &log_path,
            "2026/12/29 12:00:00 100 1a2b [INFO Client 312] Generating level 1 area \"G1_1\" with seed 1\n",
        )
        .unwrap();

        let paths = DiscoveredPaths {
            client_log_path: Some(log_path.to_string_lossy().to_string()),
            snapshot_file_path: dir.path().join("live.json").to_string_lossy().to_string(),
            ledger_file_path: ledger_path.to_string_lossy().to_string(),
            ..Default::default()
        };
        let state = CoreState::new(
            LiveCharacterSnapshot::default(),
            paths,
            "http://127.0.0.1:48721".to_string(),
            "loopback".to_string(),
        );

        // Initial full scan before any level-up (character_name remains None -> key "default")
        state.sync_client_log(true).await.unwrap();

        // Player completes AI Build Setup under "default" before first level-up
        {
            let mut store = state.ledger_store.write().await;
            let ledger = store.get_or_create_mut("default");
            ledger.setup_completed = true;
            ledger.archetype = "Poison Pathfinder".to_string();
            ledger.passive_roadmap.push(PassiveRecommendation {
                id: "arcane-focus".to_string(),
                name_pt: "Foco Arcano".to_string(),
                name_en: "Arcane Focus".to_string(),
                kind: "passive".to_string(),
                reason: "Mana regen".to_string(),
                priority: 1,
                completed: false,
            });
            ledger.chat_history.push(ChatTurn {
                id: "u-1".to_string(),
                role: "user".to_string(),
                content: "Lock poison pathfinder".to_string(),
                timestamp: Utc::now(),
                suggested_paths: Vec::new(),
            });
        }
        let _ = state.persist_and_emit_active_ledger().await;

        let mut rx = state.subscribe_events();

        // First live level-up discovers character name
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(&log_path)
            .unwrap();
        writeln!(
            f,
            "2026/12/29 12:05:00 200 1a2b [INFO Client 312] : DiscoveredExile (Pathfinder) is now level 2"
        )
        .unwrap();
        drop(f);

        state.sync_client_log(false).await.unwrap();

        // Verify in-memory migration
        {
            let store = state.ledger_store.read().await;
            assert!(
                !store.characters.contains_key("default"),
                "default ledger should be removed after migration"
            );
            let migrated = store
                .characters
                .get("DiscoveredExile")
                .expect("migrated ledger should exist under discovered character name");
            assert_eq!(migrated.character_key, "DiscoveredExile");
            assert!(migrated.setup_completed);
            assert_eq!(migrated.archetype, "Poison Pathfinder");
            assert_eq!(migrated.passive_roadmap.len(), 1);
            assert_eq!(migrated.chat_history.len(), 1);
        }

        // Verify persisted ledger.json on disk
        let persisted = load_ledger_store(&ledger_path);
        assert!(!persisted.characters.contains_key("default"));
        assert_eq!(
            persisted
                .characters
                .get("DiscoveredExile")
                .map(|l| l.archetype.as_str()),
            Some("Poison Pathfinder")
        );

        // Verify broadcast events include migrated LedgerUpdated and populated LevelUpAlert
        let mut saw_migrated_ledger = false;
        let mut saw_level_alert_with_next = false;
        while let Ok(ev) = rx.try_recv() {
            match ev {
                CoreEvent::LedgerUpdated(led)
                    if led.character_key == "DiscoveredExile"
                        && led.setup_completed
                        && led.archetype == "Poison Pathfinder" =>
                {
                    saw_migrated_ledger = true;
                }
                CoreEvent::LevelUpAlert(alert)
                    if alert.level == Some(2)
                        && alert.next_passive_pt.as_deref() == Some("Foco Arcano")
                        && alert.next_passive_en.as_deref() == Some("Arcane Focus") =>
                {
                    saw_level_alert_with_next = true;
                }
                _ => {}
            }
        }
        assert!(
            saw_migrated_ledger,
            "expected LedgerUpdated with migrated setup data"
        );
        assert!(
            saw_level_alert_with_next,
            "expected LevelUpAlert with next passive from migrated roadmap"
        );
    }

    #[test]
    fn private_temp_image_enforces_permissions_and_cleans_up_on_drop() {
        use crate::store::PrivateTempImage;

        let png_bytes = [0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
        let dir_path;
        let file_path;
        {
            let guard = PrivateTempImage::create_with_bytes("png", &png_bytes).unwrap();
            dir_path = guard.dir().to_path_buf();
            file_path = guard.path().to_path_buf();
            assert!(dir_path.is_dir());
            assert!(file_path.is_file());
            assert_eq!(std::fs::read(&file_path).unwrap(), png_bytes);

            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let dir_mode = std::fs::metadata(&dir_path).unwrap().permissions().mode() & 0o777;
                let file_mode = std::fs::metadata(&file_path).unwrap().permissions().mode() & 0o777;
                assert_eq!(dir_mode, 0o700);
                assert_eq!(file_mode, 0o600);
            }
        }
        assert!(!file_path.exists());
        assert!(!dir_path.exists());
    }

    #[cfg(unix)]
    #[test]
    fn executable_check_requires_unix_exec_bit() {
        use crate::ai::is_executable_file;
        use std::os::unix::fs::PermissionsExt;

        let dir = tempdir().unwrap();
        let non_exec = dir.path().join("plain-file");
        std::fs::write(&non_exec, b"hello").unwrap();
        std::fs::set_permissions(&non_exec, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(!is_executable_file(&non_exec));

        let exec = dir.path().join("run-me");
        std::fs::write(&exec, b"#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&exec, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(is_executable_file(&exec));
    }

    #[test]
    fn private_temp_dir_enforces_permissions_and_cleans_up_on_drop() {
        use crate::store::PrivateTempDir;

        let dir_path;
        {
            let guard = PrivateTempDir::create("cli").unwrap();
            dir_path = guard.path().to_path_buf();
            assert!(dir_path.is_dir());
            assert_eq!(std::fs::read_dir(&dir_path).unwrap().count(), 0);

            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let dir_mode = std::fs::metadata(&dir_path).unwrap().permissions().mode() & 0o777;
                assert_eq!(dir_mode, 0o700);
            }
        }
        assert!(!dir_path.exists());
    }

    #[test]
    fn windows_batch_arg_helpers_and_npm_cmd_shim_unwrapping() {
        use crate::ai::{collapse_cli_arg_single_line, is_batch_script, resolve_npm_cmd_shim};

        assert!(is_batch_script(std::path::Path::new("claude.cmd")));
        assert!(is_batch_script(std::path::Path::new("CODEX.BAT")));
        assert!(!is_batch_script(std::path::Path::new("agy.exe")));
        assert!(!is_batch_script(std::path::Path::new("claude")));

        let collapsed =
            collapse_cli_arg_single_line("Line 1\r\n  Line 2\rLine 3\n\n{\"ok\": true}\n");
        assert!(!collapsed.contains('\r'));
        assert!(!collapsed.contains('\n'));
        assert_eq!(collapsed, "Line 1 Line 2 Line 3 {\"ok\": true}");

        // Standard npm cmd-shim unwraps cleanly to sibling node + target cli.js
        let dir = tempdir().unwrap();
        let js_path = dir
            .path()
            .join("node_modules/@anthropic-ai/claude-code/cli.js");
        std::fs::create_dir_all(js_path.parent().unwrap()).unwrap();
        std::fs::write(&js_path, b"console.log('ok');\n").unwrap();

        let node_name = if cfg!(windows) { "node.exe" } else { "node" };
        let fake_node = dir.path().join(node_name);
        std::fs::write(&fake_node, b"#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&fake_node, std::fs::Permissions::from_mode(0o755)).unwrap();
        }

        let shim_path = dir.path().join("claude.cmd");
        std::fs::write(
            &shim_path,
            concat!(
                "@ECHO off\r\n",
                "GOTO start\r\n",
                ":find_dp0\r\n",
                "SET dp0=%~dp0\r\n",
                "EXIT /b\r\n",
                ":start\r\n",
                "SETLOCAL\r\n",
                "CALL :find_dp0\r\n",
                "IF EXIST \"%dp0%\\node.exe\" (\r\n",
                "  SET \"_prog=%dp0%\\node.exe\"\r\n",
                ") ELSE (\r\n",
                "  SET \"_prog=node\"\r\n",
                "  SET PATHEXT=%PATHEXT:;.JS;=;%\r\n",
                ")\r\n",
                "endLocal & goto #_undefined_# 2>NUL || title %COMSPEC% & \"%_prog%\"  \"%dp0%\\node_modules\\@anthropic-ai\\claude-code\\cli.js\" %*\r\n"
            ),
        )
        .unwrap();

        let (resolved_node, resolved_js) = resolve_npm_cmd_shim(&shim_path).unwrap();
        assert_eq!(resolved_node, fake_node);
        assert_eq!(resolved_js, js_path);

        // Custom batch wrapper setting non-shim env vars must NOT be unwrapped
        let custom_shim = dir.path().join("custom.cmd");
        std::fs::write(
            &custom_shim,
            concat!(
                "@ECHO off\r\n",
                "SET CUSTOM_FLAG=1\r\n",
                "node \"%~dp0\\node_modules\\@anthropic-ai\\claude-code\\cli.js\" %*\r\n"
            ),
        )
        .unwrap();
        assert!(resolve_npm_cmd_shim(&custom_shim).is_none());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn cli_runners_isolate_cwd_pipe_stdin_and_stage_vision_images() {
        use crate::ai::{
            run_antigravity_cli_with_exe, run_claude_cli_with_exe, run_codex_cli_with_exe,
        };
        use std::os::unix::fs::PermissionsExt;

        let dir = tempdir().unwrap();
        let exiletome_tmp = std::fs::canonicalize(crate::discovery::default_exiletome_dir())
            .unwrap_or_else(|_| crate::discovery::default_exiletome_dir())
            .join("tmp");

        // Prepare a screenshot outside ~/.exiletome/tmp/ alongside a sibling secret file
        let src_dir = dir.path().join("outside");
        std::fs::create_dir_all(&src_dir).unwrap();
        std::fs::write(src_dir.join("secret.txt"), b"DO_NOT_EXPOSE").unwrap();
        let src_img = src_dir.join("shot.png");
        let png_bytes = [0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
        std::fs::write(&src_img, png_bytes).unwrap();

        let make_mock = |name: &str, script: &str| {
            let p = dir.path().join(name);
            std::fs::write(&p, script).unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            p
        };

        let multi_sys = "System line 1\nSystem line 2\r\nReturn JSON.";
        let multi_user = "User line A\nUser line B";

        // 1. Mock claude: verify isolated CWD, single-line argv, and multi-line stdin
        let mock_claude = make_mock(
            "mock-claude",
            r#"#!/bin/sh
set -eu
cwd="$(pwd)"
entries="$(ls -A | tr '\n' ',')"
for arg in "$@"; do
  case "$arg" in
    *"
"*) echo "NEWLINE_IN_ARG" >&2; exit 2 ;;
  esac
done
stdin_flat="$(cat | tr '\n' '~')"
printf '{"is_error":false,"result":"CWD=%s|ENTRIES=%s|STDIN=%s"}\n' "$cwd" "$entries" "$stdin_flat"
"#,
        );

        let claude_text =
            run_claude_cli_with_exe(&mock_claude, "", multi_sys, multi_user, None, 10)
                .await
                .unwrap();
        assert!(claude_text.contains(&format!("CWD={}", exiletome_tmp.display())));
        assert!(claude_text.contains("|ENTRIES=|"));
        assert!(claude_text.contains("STDIN=User line A~User line B"));

        let claude_vision =
            run_claude_cli_with_exe(&mock_claude, "", multi_sys, multi_user, Some(&src_img), 10)
                .await
                .unwrap();
        assert!(claude_vision.contains(&format!("CWD={}", exiletome_tmp.display())));
        assert!(claude_vision.contains("|ENTRIES=capture.png,|"));
        assert!(!claude_vision.contains("secret.txt"));

        // 2. Mock codex: verify isolated CWD, staged -i inside CWD, '-' arg, and multi-line stdin
        let mock_codex = make_mock(
            "mock-codex",
            r#"#!/bin/sh
set -eu
cwd="$(pwd)"
entries="$(ls -A | tr '\n' ',')"
img_arg=""
last_arg=""
prev=""
for arg in "$@"; do
  case "$arg" in
    *"
"*) echo "NEWLINE_IN_ARG" >&2; exit 2 ;;
  esac
  if [ "$prev" = "-i" ]; then
    img_arg="$arg"
  fi
  prev="$arg"
  last_arg="$arg"
done
stdin_data="$(cat)"
printf 'CWD=%s|ENTRIES=%s|IMG=%s|LAST=%s|STDIN=%s' "$cwd" "$entries" "$img_arg" "$last_arg" "$stdin_data"
"#,
        );

        let codex_text = run_codex_cli_with_exe(&mock_codex, "", multi_sys, multi_user, None, 10)
            .await
            .unwrap();
        assert!(codex_text.contains(&format!("CWD={}", exiletome_tmp.display())));
        assert!(codex_text.contains("|ENTRIES=|"));
        assert!(codex_text.contains("|LAST=-|"));
        assert!(codex_text
            .contains("System line 1\nSystem line 2\r\nReturn JSON.\n\nUser line A\nUser line B"));

        let codex_vision =
            run_codex_cli_with_exe(&mock_codex, "", multi_sys, multi_user, Some(&src_img), 10)
                .await
                .unwrap();
        assert!(codex_vision.contains(&format!("CWD={}", exiletome_tmp.display())));
        assert!(codex_vision.contains("|ENTRIES=capture.png,|"));
        assert!(!codex_vision.contains("secret.txt"));
        assert!(codex_vision.contains(&format!("|IMG={}", exiletome_tmp.display())));
        assert!(codex_vision.contains("/capture.png|LAST=-|"));

        // 3. Mock agy.cmd (batch-named fallback): verify isolated CWD + zero CR/LF in argv
        let mock_agy_cmd = make_mock(
            "mock-agy.cmd",
            r#"#!/bin/sh
set -eu
cwd="$(pwd)"
entries="$(ls -A | tr '\n' ',')"
for arg in "$@"; do
  case "$arg" in
    *"
"*) echo "NEWLINE_IN_ARG" >&2; exit 2 ;;
  esac
  if printf '%s' "$arg" | grep -q "$(printf '\r')"; then
    echo "CR_IN_ARG" >&2; exit 3
  fi
done
printf '{"status":"DONE","response":"CWD=%s|ENTRIES=%s|END"}\n' "$cwd" "$entries"
"#,
        );

        let agy_text =
            run_antigravity_cli_with_exe(&mock_agy_cmd, "", multi_sys, multi_user, None, 10)
                .await
                .unwrap();
        assert!(agy_text.contains(&format!("CWD={}", exiletome_tmp.display())));
        assert!(agy_text.contains("|ENTRIES=|"));

        let agy_vision = run_antigravity_cli_with_exe(
            &mock_agy_cmd,
            "",
            multi_sys,
            multi_user,
            Some(&src_img),
            10,
        )
        .await
        .unwrap();
        assert!(agy_vision.contains(&format!("CWD={}", exiletome_tmp.display())));
        assert!(agy_vision.contains("|ENTRIES=capture.png,|"));
        assert!(!agy_vision.contains("secret.txt"));

        // Verify temporary isolated directories created for the mock CLI runs were cleaned up
        let extract_cwd = |s: &str| {
            let rest = s.split("CWD=").nth(1).unwrap();
            rest.split('|').next().unwrap().to_string()
        };
        for out in [
            &claude_text,
            &claude_vision,
            &codex_text,
            &codex_vision,
            &agy_text,
            &agy_vision,
        ] {
            let cwd_path = std::path::PathBuf::from(extract_cwd(out));
            assert!(
                !cwd_path.exists(),
                "expected temporary CLI workdir {} to be cleaned up on drop",
                cwd_path.display()
            );
        }
    }
}
