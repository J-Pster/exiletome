pub mod ai;
pub mod api;
pub mod build_planner;
pub mod client_log;
pub mod clipboard;
pub mod discovery;
pub mod eval_cache;
pub mod gnome_bridge;
pub mod ledger;
pub mod models;
pub mod oauth;
pub mod skilltree;
pub mod stash;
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
            "mode": "equip",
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
                        hop_cost: None,
                        path_steps: Vec::new(),
                        stats: Vec::new(),
                    },
                    PassiveRecommendation {
                        id: "forced_outcome".to_string(),
                        name_pt: "Resultado Forçado".to_string(),
                        name_en: "Forced Outcome".to_string(),
                        kind: "ascendancy".to_string(),
                        reason: "Guaranteed critical hits".to_string(),
                        priority: 2,
                        completed: false,
                        hop_cost: None,
                        path_steps: Vec::new(),
                        stats: Vec::new(),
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
            triage_model: None,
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
                            "mode": "equip",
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
            triage_model: None,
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
            triage_model: None,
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
            triage_model: None,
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
            hop_cost: None,
            path_steps: Vec::new(),
            stats: Vec::new(),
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
                        hop_cost: None,
                        path_steps: Vec::new(),
                        stats: Vec::new(),
                    },
                    PassiveRecommendation {
                        id: "dup-id".to_string(),
                        name_pt: "No 1".to_string(),
                        name_en: "Node 1".to_string(),
                        kind: "passive".to_string(),
                        reason: "r1".to_string(),
                        priority: 2,
                        completed: false,
                        hop_cost: None,
                        path_steps: Vec::new(),
                        stats: Vec::new(),
                    },
                    PassiveRecommendation {
                        id: "dup-id".to_string(),
                        name_pt: "No 2".to_string(),
                        name_en: "Node 2".to_string(),
                        kind: "passive".to_string(),
                        reason: "r2".to_string(),
                        priority: 3,
                        completed: false,
                        hop_cost: None,
                        path_steps: Vec::new(),
                        stats: Vec::new(),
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
                hop_cost: None,
                path_steps: Vec::new(),
                stats: Vec::new(),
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

    #[test]
    fn skilltree_graph_computes_real_frontier_enforces_unseen_path_and_rejects_hallucinations() {
        use crate::models::PassiveNodeEntry;
        use crate::skilltree::SkillTreeGraph;

        let tree = SkillTreeGraph::load_bundled();
        let st = tree.status();
        assert!(st.total_nodes > 4000, "expected full official PoE 2 tree");

        let mut snap = LiveCharacterSnapshot::default();
        snap.character.class_or_ascendancy = Some("Oráculo".to_string());
        for (id, name, asc) in [
            (
                "AscendancyDruid1Small7",
                "Bônus de Dano Crítico em Você",
                true,
            ),
            ("AscendancyDruid1Notable7", "Dos Males, o Menor", true),
            ("physical62", "Crescimento Sem Limites", false),
            ("physical67", "Voltar à Natureza", false),
            ("jewel_slot2013", "Encaixe de [Jewel|Joia]", false),
        ] {
            snap.allocated_passives.insert(
                id.to_string(),
                PassiveNodeEntry {
                    id: id.to_string(),
                    name: name.to_string(),
                    is_ascendancy: asc,
                    allocated_at: None,
                },
            );
        }

        let frontier = tree.compute_frontier(&snap, &[], 6, 6);
        assert_eq!(frontier.matched_in_graph, 5);
        assert_eq!(frontier.ascendancy_name.as_deref(), Some("Oracle"));
        assert!(!frontier.unseen_path_unlocked);
        assert_eq!(frontier.jewel_sockets.len(), 1);
        assert_eq!(frontier.jewel_sockets[0].node_id, "jewel_slot2013");

        // Forced Outcome is 2 pts from The Lesser Harm
        let forced = frontier
            .reachable_ascendancy
            .iter()
            .find(|r| r.node_id == "AscendancyDruid1Notable8")
            .expect("Forced Outcome must be reachable from The Lesser Harm");
        assert_eq!(forced.hop_cost, 2);

        // Hidden Oracle Unseen Path nodes must NOT appear before The Unseen Path is allocated!
        assert!(
            !frontier
                .reachable_main
                .iter()
                .any(|r| r.node_id.starts_with("oracle_")),
            "hidden Oracle nodes must remain locked until The Unseen Path is allocated"
        );

        // Validator must reject hallucinated "Bastião da Floresta" AND already-allocated "physical67"
        let validated = tree.validate_recommendations(
            vec![
                PassiveRecommendation {
                    id: "bastiao-da-floresta".to_string(),
                    name_pt: "Bastião da Floresta".to_string(),
                    name_en: "Bastion of the Forest".to_string(),
                    kind: "notable".to_string(),
                    reason: "Hallucinated node".to_string(),
                    priority: 1,
                    completed: false,
                    hop_cost: None,
                    path_steps: Vec::new(),
                    stats: Vec::new(),
                },
                PassiveRecommendation {
                    id: "physical67".to_string(),
                    name_pt: "Voltar à Natureza".to_string(),
                    name_en: "Return to Nature".to_string(),
                    kind: "notable".to_string(),
                    reason: "Already allocated".to_string(),
                    priority: 2,
                    completed: false,
                    hop_cost: None,
                    path_steps: Vec::new(),
                    stats: Vec::new(),
                },
                PassiveRecommendation {
                    id: "AscendancyDruid1Notable8".to_string(),
                    name_pt: "Resultado Imposto".to_string(),
                    name_en: "Forced Outcome".to_string(),
                    kind: "ascendancy".to_string(),
                    reason: "Inevitable crits".to_string(),
                    priority: 3,
                    completed: false,
                    hop_cost: None,
                    path_steps: Vec::new(),
                    stats: Vec::new(),
                },
            ],
            &snap,
            &[],
            3,
        );
        assert!(validated.len() >= 3);
        assert!(!validated.iter().any(|r| r.id == "bastiao-da-floresta"));
        assert!(!validated.iter().any(|r| r.id == "physical67"));
        assert_eq!(validated[0].id, "AscendancyDruid1Notable8");
        assert_eq!(validated[0].hop_cost, Some(2));
        assert!(!validated[0].stats.is_empty());

        // Choosing The Unseen Path via extra_chosen_ids unlocks oracle_* nodes and excludes itself
        let chosen = vec!["AscendancyDruid1Notable2".to_string()];
        let after_choice = tree.validate_recommendations(
            vec![
                PassiveRecommendation {
                    id: "AscendancyDruid1Notable2".to_string(),
                    name_pt: "O Caminho Oculto".to_string(),
                    name_en: "The Unseen Path".to_string(),
                    kind: "ascendancy".to_string(),
                    reason: "Just chosen".to_string(),
                    priority: 1,
                    completed: false,
                    hop_cost: None,
                    path_steps: Vec::new(),
                    stats: Vec::new(),
                },
                PassiveRecommendation {
                    id: "oracle_rust_king8".to_string(),
                    name_pt: "Unquenchable Iron".to_string(),
                    name_en: "Unquenchable Iron".to_string(),
                    kind: "notable".to_string(),
                    reason: "Unlocked by The Unseen Path".to_string(),
                    priority: 2,
                    completed: false,
                    hop_cost: None,
                    path_steps: Vec::new(),
                    stats: Vec::new(),
                },
            ],
            &snap,
            &chosen,
            4,
        );
        assert!(
            !after_choice
                .iter()
                .any(|r| r.id == "AscendancyDruid1Notable2"),
            "just-chosen node must never be re-recommended"
        );
        assert!(
            after_choice.iter().any(|r| r.id == "oracle_rust_king8"),
            "hidden Oracle node must pass unlockConstraint when The Unseen Path is in extra_chosen_ids"
        );

        // Manually completed entries are preserved AND a valid far node with hop_cost: None does not trigger cleanup
        let far_node = tree.get_by_id("crossbow29").expect("crossbow29 exists");
        let far_rec = PassiveRecommendation {
            id: far_node.id.clone(),
            name_pt: far_node.n.clone(),
            name_en: far_node.n.clone(),
            kind: far_node.k.clone(),
            reason: "Long-term distant target".to_string(),
            priority: 1,
            completed: false,
            hop_cost: None,
            path_steps: Vec::new(),
            stats: far_node.s.clone(),
        };
        let manual_done = PassiveRecommendation {
            id: "AscendancyDruid1Notable8".to_string(),
            name_pt: "Resultado Imposto".to_string(),
            name_en: "Forced Outcome".to_string(),
            kind: "ascendancy".to_string(),
            reason: "Manually checked off".to_string(),
            priority: 2,
            completed: true,
            hop_cost: Some(2),
            path_steps: Vec::new(),
            stats: tree
                .get_by_id("AscendancyDruid1Notable8")
                .unwrap()
                .s
                .clone(),
        };
        assert!(
            !tree.roadmap_needs_cleanup(&[far_rec.clone(), manual_done.clone()], &snap, &[]),
            "valid far node with hop_cost: None must not spuriously re-trigger cleanup"
        );
        let preserved = tree.validate_recommendations(vec![manual_done, far_rec], &snap, &[], 2);
        let done_entry = preserved
            .iter()
            .find(|r| r.id == "AscendancyDruid1Notable8")
            .expect("manually completed entry must be preserved");
        assert!(
            done_entry.completed,
            "manually completed entry must remain completed: true"
        );
    }

    #[test]
    fn eval_lru_cache_caps_at_500_invalidates_on_gear_change_and_detects_equipped_duplicates() {
        use crate::eval_cache::{
            compute_eval_fingerprint, find_matching_equipped_slot, load_eval_cache,
            save_eval_cache_atomic, EvalLruCache, MAX_EVAL_CACHE_ENTRIES,
        };
        use crate::ledger::{DropVerdict, EvaluatedDrop};
        use crate::models::{CapturedStashItem, DataSource, EquippedItem};
        use chrono::Utc;

        let dir = tempdir().unwrap();
        let cache_path = dir.path().join("eval-cache.json");

        let make_item = |name: &str, mods: Vec<&str>| CapturedStashItem {
            id: format!("id-{name}"),
            category: "equipment".to_string(),
            slot: GearSlot::Belt,
            item_class: "Belts".to_string(),
            rarity: ItemRarity::Rare,
            name: name.to_string(),
            base_type: "Heavy Belt".to_string(),
            item_level: Some(30),
            quality: None,
            sockets: None,
            requirements: Vec::new(),
            implicits: Vec::new(),
            explicits: mods.into_iter().map(String::from).collect(),
            runes_and_enchants: Vec::new(),
            raw_text: None,
            source: DataSource::Clipboard,
            captured_at: Utc::now(),
        };

        let mut cache = EvalLruCache::default();
        for i in 0..(MAX_EVAL_CACHE_ENTRIES + 15) {
            let item = make_item(&format!("Belt {i}"), vec!["+50 to maximum Life"]);
            let eval = EvaluatedDrop {
                id: format!("e-{i}"),
                item,
                verdict: DropVerdict::Upgrade,
                score: 80,
                headline: "Good".to_string(),
                comparison: vec!["+50 Life".to_string()],
                reasoning: "Upgrade".to_string(),
                equipped_item_name: None,
                evaluated_by: "Test".to_string(),
                evaluated_at: Utc::now(),
                from_cache: false,
                stash_tag: None,
                required_level: None,
                audit_action: None,
                audit_note: None,
            };
            cache.put(format!("fp-{i}"), &eval);
        }
        assert_eq!(cache.entries.len(), MAX_EVAL_CACHE_ENTRIES);
        // Oldest 15 entries must have been evicted
        let probe = make_item("Belt 0", vec!["+50 to maximum Life"]);
        assert!(cache.get("fp-0", &probe).is_none());
        let hit = cache.get("fp-514", &probe).expect("newest must hit");
        assert!(hit.from_cache);
        assert_eq!(cache.stats().total_hits, 1);

        save_eval_cache_atomic(&cache_path, &cache).unwrap();
        let reloaded = load_eval_cache(&cache_path);
        assert_eq!(reloaded.entries.len(), MAX_EVAL_CACHE_ENTRIES);

        // Fingerprint changes when equipped belt changes; equipped duplicate is caught locally
        let mut snap = LiveCharacterSnapshot::default();
        let ledger = CharacterLedger::new("JoaoPster");
        let cand = make_item(
            "Storm Coil",
            vec!["+90 to maximum Life", "+25% to Fire Resistance"],
        );
        let fp1 = compute_eval_fingerprint(&cand, &snap, &ledger, "pt-BR");
        snap.equipped_items.insert(
            "Belt".to_string(),
            EquippedItem {
                slot: GearSlot::Belt,
                item_class: "Belts".to_string(),
                rarity: ItemRarity::Rare,
                name: "Storm Coil".to_string(),
                base_type: "Heavy Belt".to_string(),
                item_level: Some(30),
                quality: None,
                sockets: None,
                requirements: Vec::new(),
                implicits: Vec::new(),
                explicits: vec![
                    "+25% to Fire Resistance".to_string(),
                    "+90 to maximum Life".to_string(),
                ],
                runes_and_enchants: Vec::new(),
                raw_text: None,
                source: DataSource::Clipboard,
                captured_at: Utc::now(),
            },
        );
        let fp2 = compute_eval_fingerprint(&cand, &snap, &ledger, "pt-BR");
        assert_ne!(fp1, fp2);
        assert_eq!(
            find_matching_equipped_slot(&cand, &snap).as_deref(),
            Some("Belt")
        );

        // Changing resistances in another slot, belt charm capacity, or captured gems invalidates cache,
        // while volatile death counts do NOT invalidate cache.
        let mut snap_deaths = snap.clone();
        snap_deaths.character.deaths += 5;
        assert_eq!(
            fp2,
            compute_eval_fingerprint(&cand, &snap_deaths, &ledger, "pt-BR"),
            "volatile deaths count must not invalidate eval cache"
        );

        let mut snap_other_res = snap.clone();
        snap_other_res.equipped_items.insert(
            "Boots".to_string(),
            EquippedItem {
                slot: GearSlot::Boots,
                item_class: "Boots".to_string(),
                rarity: ItemRarity::Rare,
                name: "Storm Stride".to_string(),
                base_type: "Iron Greaves".to_string(),
                item_level: Some(30),
                quality: None,
                sockets: None,
                requirements: Vec::new(),
                implicits: Vec::new(),
                explicits: vec!["+35% to Cold Resistance".to_string()],
                runes_and_enchants: Vec::new(),
                raw_text: None,
                source: DataSource::Clipboard,
                captured_at: Utc::now(),
            },
        );
        assert_ne!(
            fp2,
            compute_eval_fingerprint(&cand, &snap_other_res, &ledger, "pt-BR"),
            "equipping resistance gear in another slot must invalidate eval cache"
        );

        let mut snap_charm_cap = snap.clone();
        snap_charm_cap
            .equipped_items
            .get_mut("Belt")
            .unwrap()
            .explicits
            .push("+1 Charm Slot".to_string());
        let ring_cand = CapturedStashItem {
            slot: GearSlot::Ring1,
            item_class: "Rings".to_string(),
            ..cand.clone()
        };
        assert_ne!(
            compute_eval_fingerprint(&ring_cand, &snap, &ledger, "pt-BR"),
            compute_eval_fingerprint(&ring_cand, &snap_charm_cap, &ledger, "pt-BR"),
            "upgrading belt charm_slot_capacity must invalidate eval cache"
        );

        let mut snap_gems = snap.clone();
        snap_gems.captured_gems.push(crate::models::CapturedGem {
            id: "gem-1".to_string(),
            name: "Entangle".to_string(),
            kind: "active".to_string(),
            item_class: "Skill Gems".to_string(),
            level: Some(12),
            quality: None,
            tags: Vec::new(),
            cost: None,
            cast_time: None,
            requirements: Vec::new(),
            mods: Vec::new(),
            raw_text: None,
            source: DataSource::Clipboard,
            captured_at: Utc::now(),
        });
        assert_ne!(
            fp2,
            compute_eval_fingerprint(&cand, &snap_gems, &ledger, "pt-BR"),
            "changing captured_gems must invalidate eval cache"
        );
    }

    #[test]
    fn multi_charm_jewel_sockets_holding_and_5min_triage_expiry_work_end_to_end() {
        use crate::ledger::{
            hold_triage_drop, prune_expired_triage_items, push_triage_drop, DropVerdict,
            EvaluatedDrop, TRIAGE_AUTO_HIDE_SECS,
        };
        use crate::models::{CapturedStashItem, DataSource, EquippedItem, PassiveNodeEntry};
        use chrono::{Duration, Utc};

        let mut snap = LiveCharacterSnapshot::default();
        snap.allocated_passives.insert(
            "jewel_slot2013".to_string(),
            PassiveNodeEntry {
                id: "jewel_slot2013".to_string(),
                name: "Encaixe de [Jewel|Joia]".to_string(),
                is_ascendancy: false,
                allocated_at: None,
            },
        );
        snap.equipped_items.insert(
            "Belt".to_string(),
            EquippedItem {
                slot: GearSlot::Belt,
                item_class: "Cintos".to_string(),
                rarity: ItemRarity::Rare,
                name: "Cinto de Couro".to_string(),
                base_type: "Cinto".to_string(),
                item_level: Some(35),
                quality: None,
                sockets: None,
                requirements: Vec::new(),
                implicits: vec!["Tem 3 espaços de patuá".to_string()],
                explicits: Vec::new(),
                runes_and_enchants: Vec::new(),
                raw_text: None,
                source: DataSource::Clipboard,
                captured_at: Utc::now(),
            },
        );
        assert_eq!(snap.charm_slot_capacity(), 3);

        // Copying 3 distinct charms fills Charm, Charm2, Charm3 automatically!
        for (idx, name) in ["Patuá de Safira", "Patuá de Rubi", "Patuá de Topázio"]
            .iter()
            .enumerate()
        {
            let charm = EquippedItem {
                slot: GearSlot::Charm,
                item_class: "Patuás".to_string(),
                rarity: ItemRarity::Magic,
                name: (*name).to_string(),
                base_type: (*name).to_string(),
                item_level: Some(20),
                quality: None,
                sockets: None,
                requirements: Vec::new(),
                implicits: Vec::new(),
                explicits: Vec::new(),
                runes_and_enchants: Vec::new(),
                raw_text: None,
                source: DataSource::Clipboard,
                captured_at: Utc::now(),
            };
            let placed = CoreState::place_equipped_item(&mut snap, charm, None);
            let expected = match idx {
                0 => "Charm",
                1 => "Charm2",
                _ => "Charm3",
            };
            assert_eq!(placed, expected);
        }
        assert_eq!(snap.equipped_items.len(), 4); // Belt + 3 Charms

        // Copying a Jewel places it cleanly into allocated jewel_slot2013
        let jewel = EquippedItem {
            slot: GearSlot::Jewel,
            item_class: "Jewels".to_string(),
            rarity: ItemRarity::Rare,
            name: "Emerald Heart".to_string(),
            base_type: "Sapphire".to_string(),
            item_level: Some(32),
            quality: None,
            sockets: None,
            requirements: Vec::new(),
            implicits: Vec::new(),
            explicits: vec!["+12% to Lightning Resistance".to_string()],
            runes_and_enchants: Vec::new(),
            raw_text: None,
            source: DataSource::Clipboard,
            captured_at: Utc::now(),
        };
        let jkey = CoreState::place_equipped_item(&mut snap, jewel, None);
        assert_eq!(jkey, "Jewel:jewel_slot2013");
        assert_eq!(summarize_gear_stats(&snap).lightning_res_gear_total, 12);

        // Hold (`Segurar`) preserves item indefinitely while untouched triage auto-hides after 5 min
        let mut ledger = CharacterLedger::new("JoaoPster");
        let now = Utc::now();
        let make_drop = |id: &str, age_secs: i64| EvaluatedDrop {
            id: id.to_string(),
            item: CapturedStashItem {
                id: format!("it-{id}"),
                category: "equipment".to_string(),
                slot: GearSlot::Ring1,
                item_class: "Rings".to_string(),
                rarity: ItemRarity::Rare,
                name: format!("Ring {id}"),
                base_type: "Gold Ring".to_string(),
                item_level: Some(30),
                quality: None,
                sockets: None,
                requirements: Vec::new(),
                implicits: Vec::new(),
                explicits: vec![format!("+{age_secs} Life")],
                runes_and_enchants: Vec::new(),
                raw_text: None,
                source: DataSource::Clipboard,
                captured_at: now - Duration::seconds(age_secs),
            },
            verdict: DropVerdict::Keep,
            score: 75,
            headline: "Solid".to_string(),
            comparison: Vec::new(),
            reasoning: "Test".to_string(),
            equipped_item_name: None,
            evaluated_by: "Test".to_string(),
            evaluated_at: now - Duration::seconds(age_secs),
            from_cache: false,
            stash_tag: None,
            required_level: None,
            audit_action: None,
            audit_note: None,
        };
        push_triage_drop(&mut ledger, make_drop("hold-me", 10));
        push_triage_drop(
            &mut ledger,
            make_drop("old-drop", TRIAGE_AUTO_HIDE_SECS + 30),
        );
        push_triage_drop(&mut ledger, make_drop("fresh-drop", 20));
        assert!(hold_triage_drop(&mut ledger, "hold-me").is_some());
        assert_eq!(ledger.held_items.len(), 1);
        assert_eq!(ledger.triage_items.len(), 1);
        assert_eq!(ledger.triage_items[0].id, "fresh-drop");

        // Advance time by 10 minutes: fresh-drop auto-hides, held_items remains intact!
        let removed = prune_expired_triage_items(&mut ledger, now + Duration::seconds(600));
        assert_eq!(removed, 1);
        assert!(ledger.triage_items.is_empty());
        assert_eq!(ledger.held_items.len(), 1);
        assert_eq!(ledger.held_items[0].id, "hold-me");
    }

    #[test]
    fn belt_additive_charm_slots_and_capacity_bounded_placement() {
        use crate::models::{DataSource, EquippedItem};
        use chrono::Utc;

        let make_belt = |implicits: Vec<&str>, explicits: Vec<&str>| EquippedItem {
            slot: GearSlot::Belt,
            item_class: "Belts".to_string(),
            rarity: ItemRarity::Rare,
            name: "Test Belt".to_string(),
            base_type: "Fine Belt".to_string(),
            item_level: Some(50),
            quality: None,
            sockets: None,
            requirements: Vec::new(),
            implicits: implicits.into_iter().map(String::from).collect(),
            explicits: explicits.into_iter().map(String::from).collect(),
            runes_and_enchants: Vec::new(),
            raw_text: None,
            source: DataSource::Clipboard,
            captured_at: Utc::now(),
        };
        let make_charm = |name: &str| EquippedItem {
            slot: GearSlot::Charm,
            item_class: "Charms".to_string(),
            rarity: ItemRarity::Magic,
            name: name.to_string(),
            base_type: name.to_string(),
            item_level: Some(20),
            quality: None,
            sockets: None,
            requirements: Vec::new(),
            implicits: Vec::new(),
            explicits: Vec::new(),
            runes_and_enchants: Vec::new(),
            raw_text: None,
            source: DataSource::Clipboard,
            captured_at: Utc::now(),
        };

        // 1-slot belt: replacing a charm must overwrite `Charm` instead of spawning phantom `Charm2`
        let mut snap1 = LiveCharacterSnapshot::default();
        snap1.equipped_items.insert(
            "Belt".to_string(),
            make_belt(vec!["Has 1 Charm Slot"], vec![]),
        );
        assert_eq!(snap1.charm_slot_capacity(), 1);
        assert_eq!(
            CoreState::place_equipped_item(&mut snap1, make_charm("Thawing Charm"), None),
            "Charm"
        );
        assert_eq!(
            CoreState::place_equipped_item(&mut snap1, make_charm("Ruby Charm"), None),
            "Charm"
        );
        assert!(!snap1.equipped_items.contains_key("Charm2"));
        assert_eq!(snap1.equipped_items["Charm"].name, "Ruby Charm");

        // Rare belt with base 1 + explicit `+1 Charm Slot` = capacity 2
        let mut snap2 = LiveCharacterSnapshot::default();
        snap2.equipped_items.insert(
            "Belt".to_string(),
            make_belt(vec!["Has 1 Charm Slot"], vec!["+1 Charm Slot"]),
        );
        assert_eq!(snap2.charm_slot_capacity(), 2);
        assert_eq!(
            CoreState::place_equipped_item(&mut snap2, make_charm("Ruby Charm"), None),
            "Charm"
        );
        assert_eq!(
            CoreState::place_equipped_item(&mut snap2, make_charm("Sapphire Charm"), None),
            "Charm2"
        );
        // 3rd distinct charm wraps back to Charm and must NOT create phantom Charm3
        assert_eq!(
            CoreState::place_equipped_item(&mut snap2, make_charm("Topaz Charm"), None),
            "Charm"
        );
        assert!(!snap2.equipped_items.contains_key("Charm3"));

        // PT-BR belt with base 1 + explicit `+2(1-2) Espaços de Patuá` = capacity 3
        let mut snap3 = LiveCharacterSnapshot::default();
        snap3.equipped_items.insert(
            "Belt".to_string(),
            make_belt(
                vec!["Tem 1 Espaço de Patuá"],
                vec!["+2(1-2) Espaços de Patuá"],
            ),
        );
        assert_eq!(snap3.charm_slot_capacity(), 3);
    }

    #[test]
    fn agy_shared_server_status_parser_rejects_negated_states() {
        use crate::ai::parse_agy_server_status_running;

        assert!(!parse_agy_server_status_running("Server is not running\n"));
        assert!(!parse_agy_server_status_running("Status: NOT RUNNING"));
        assert!(!parse_agy_server_status_running("agy server: stopped"));
        assert!(!parse_agy_server_status_running("Status: inactive (dead)"));
        assert!(!parse_agy_server_status_running(""));
        assert!(parse_agy_server_status_running(
            "Antigravity server is running on port 44123"
        ));
        assert!(parse_agy_server_status_running("Status: active"));
    }

    #[tokio::test]
    async fn evaluate_stash_item_cleans_up_pending_triage_on_cancellation_and_closed_pool() {
        use crate::models::{CapturedStashItem, DataSource, DiscoveredPaths};
        use chrono::Utc;
        use std::sync::Arc;

        let dir = tempdir().unwrap();
        let paths = DiscoveredPaths {
            snapshot_file_path: dir.path().join("snapshot.json").to_string_lossy().into(),
            ledger_file_path: dir.path().join("ledger.json").to_string_lossy().into(),
            ai_config_path: dir.path().join("ai-config.json").to_string_lossy().into(),
            eval_cache_path: dir.path().join("eval-cache.json").to_string_lossy().into(),
            skilltree_cache_path: dir.path().join("tree.json").to_string_lossy().into(),
            ..Default::default()
        };
        let core = CoreState::new(
            LiveCharacterSnapshot::default(),
            paths,
            "http://127.0.0.1:48721".to_string(),
            "loopback".to_string(),
        );

        let make_cand = |id: &str| CapturedStashItem {
            id: id.to_string(),
            category: "equipment".to_string(),
            slot: GearSlot::Ring1,
            item_class: "Rings".to_string(),
            rarity: ItemRarity::Rare,
            name: "Transient Band".to_string(),
            base_type: "Iron Ring".to_string(),
            item_level: Some(25),
            quality: None,
            sockets: None,
            requirements: Vec::new(),
            implicits: Vec::new(),
            explicits: vec!["+40 to maximum Life".to_string()],
            runes_and_enchants: Vec::new(),
            raw_text: None,
            source: DataSource::Clipboard,
            captured_at: Utc::now(),
        };

        // Hold all semaphore permits so evaluate_stash_item parks right after inserting pending_triage
        let held_permits = core
            .triage_semaphore()
            .acquire_many(3)
            .await
            .expect("semaphore open");

        let core_task = Arc::clone(&core);
        let item = make_cand("cancel-me");
        let handle = tokio::spawn(async move { core_task.evaluate_stash_item(item).await });

        let mut appeared = false;
        for _ in 0..40 {
            if !core.pending_triage.read().await.is_empty() {
                appeared = true;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert!(appeared, "pending_triage entry should appear while parked");

        // Cancel the task mid-flight: RAII drop guard must remove the pending entry
        handle.abort();
        let _ = handle.await;
        assert!(
            core.pending_triage.read().await.is_empty(),
            "cancelling evaluate_stash_item mid-flight must not leak pending_triage entries"
        );

        // Closing the semaphore returns an error AND leaves pending_triage clean
        drop(held_permits);
        core.triage_semaphore().close();
        let err = core
            .evaluate_stash_item(make_cand("closed-pool"))
            .await
            .expect_err("closed triage semaphore should fail");
        assert!(err.to_string().contains("closed"));
        assert!(
            core.pending_triage.read().await.is_empty(),
            "semaphore acquire error must not leak pending_triage entries"
        );
    }

    #[test]
    fn vision_scan_prompt_includes_equipped_gear_jewels_and_multi_slot_labels() {
        use crate::ai::{build_vision_scan_user_prompt, equipped_context_and_label};
        use crate::models::{DataSource, EquippedItem};
        use chrono::Utc;

        let make_eq = |slot: GearSlot, name: &str, mods: Vec<&str>| EquippedItem {
            slot,
            item_class: "Item".to_string(),
            rarity: ItemRarity::Rare,
            name: name.to_string(),
            base_type: "Base".to_string(),
            item_level: Some(40),
            quality: None,
            sockets: None,
            requirements: Vec::new(),
            implicits: Vec::new(),
            explicits: mods.into_iter().map(String::from).collect(),
            runes_and_enchants: Vec::new(),
            raw_text: None,
            source: DataSource::Clipboard,
            captured_at: Utc::now(),
        };

        let mut snap = LiveCharacterSnapshot::default();
        snap.equipped_items.insert(
            "Ring1".to_string(),
            make_eq(GearSlot::Ring1, "Bramble Band", vec!["+60 to maximum Life"]),
        );
        snap.equipped_items.insert(
            "Ring2".to_string(),
            make_eq(
                GearSlot::Ring2,
                "Storm Loop",
                vec!["+30% to Lightning Resistance"],
            ),
        );
        snap.equipped_items.insert(
            "Charm".to_string(),
            make_eq(GearSlot::Charm, "Thawing Charm", vec!["Freeze Immunity"]),
        );
        snap.equipped_items.insert(
            "Charm2".to_string(),
            make_eq(GearSlot::Charm2, "Stone Charm", vec!["Stun Immunity"]),
        );
        snap.socketed_jewels.insert(
            "jewel_slot2013".to_string(),
            make_eq(GearSlot::Jewel, "Viper Heart", vec!["+12% Spell Damage"]),
        );
        let ledger = CharacterLedger::new("JoaoPster");

        let prompt_str = build_vision_scan_user_prompt(&snap, &ledger);
        let parsed: serde_json::Value = serde_json::from_str(&prompt_str).unwrap();
        assert!(parsed.get("rubric").is_some());
        assert_eq!(parsed["equipped_items"]["Ring1"]["name"], "Bramble Band");
        assert_eq!(parsed["equipped_items"]["Ring2"]["name"], "Storm Loop");
        assert_eq!(parsed["equipped_items"]["Charm2"]["name"], "Stone Charm");
        assert_eq!(
            parsed["socketed_jewels"]["jewel_slot2013"]["name"],
            "Viper Heart"
        );

        let (_, ring_lbl) = equipped_context_and_label(&snap, &GearSlot::Ring1);
        assert_eq!(ring_lbl.as_deref(), Some("Bramble Band / Storm Loop"));
        let (_, charm_lbl) = equipped_context_and_label(&snap, &GearSlot::Charm2);
        assert_eq!(charm_lbl.as_deref(), Some("Thawing Charm / Stone Charm"));
        let (_, jewel_lbl) = equipped_context_and_label(&snap, &GearSlot::Jewel);
        assert_eq!(jewel_lbl.as_deref(), Some("Viper Heart"));
    }

    #[test]
    fn skilltree_rejects_ascendancy_when_pre_ascendancy_and_checks_unlock_constraints_in_cleanup() {
        use crate::models::PassiveNodeEntry;
        use crate::skilltree::SkillTreeGraph;

        let tree = SkillTreeGraph::load_bundled();

        // Pre-ascendancy Druid (preferred_asc == None)
        let mut pre_asc_snap = LiveCharacterSnapshot::default();
        pre_asc_snap.character.class_or_ascendancy = Some("Druid".to_string());
        pre_asc_snap.allocated_passives.insert(
            "physical62".to_string(),
            PassiveNodeEntry {
                id: "physical62".to_string(),
                name: "Crescimento Sem Limites".to_string(),
                is_ascendancy: false,
                allocated_at: None,
            },
        );

        let asc_node = tree
            .get_by_id("AscendancyDruid1Notable8")
            .expect("Forced Outcome exists");
        let asc_rec = PassiveRecommendation {
            id: asc_node.id.clone(),
            name_pt: asc_node.n.clone(),
            name_en: asc_node.n.clone(),
            kind: "ascendancy".to_string(),
            reason: "Should be rejected pre-ascendancy".to_string(),
            priority: 1,
            completed: false,
            hop_cost: None,
            path_steps: Vec::new(),
            stats: asc_node.s.clone(),
        };

        assert!(
            tree.roadmap_needs_cleanup(std::slice::from_ref(&asc_rec), &pre_asc_snap, &[]),
            "pre-ascendancy character must flag ascendancy roadmap entries for cleanup"
        );
        let validated_pre = tree.validate_recommendations(vec![asc_rec], &pre_asc_snap, &[], 0);
        assert!(
            validated_pre.is_empty(),
            "validate_recommendations must reject ascendancy nodes when preferred_asc is None"
        );

        // Oracle after respec (The Unseen Path NOT allocated)
        let mut oracle_snap = LiveCharacterSnapshot::default();
        oracle_snap.character.class_or_ascendancy = Some("Oracle".to_string());
        oracle_snap.allocated_passives.insert(
            "AscendancyDruid1Notable7".to_string(),
            PassiveNodeEntry {
                id: "AscendancyDruid1Notable7".to_string(),
                name: "The Lesser Harm".to_string(),
                is_ascendancy: true,
                allocated_at: None,
            },
        );
        let hidden_node = tree
            .get_by_id("oracle_rust_king8")
            .expect("oracle_rust_king8 exists");
        let hidden_rec = PassiveRecommendation {
            id: hidden_node.id.clone(),
            name_pt: hidden_node.n.clone(),
            name_en: hidden_node.n.clone(),
            kind: "notable".to_string(),
            reason: "Hidden Oracle node".to_string(),
            priority: 1,
            completed: false,
            hop_cost: None,
            path_steps: Vec::new(),
            stats: hidden_node.s.clone(),
        };

        assert!(
            tree.roadmap_needs_cleanup(std::slice::from_ref(&hidden_rec), &oracle_snap, &[]),
            "locked unlockConstraint node must trigger cleanup when prerequisite is not allocated or planned"
        );
        let planned = vec!["AscendancyDruid1Notable2".to_string()];
        assert!(
            !tree.roadmap_needs_cleanup(&[hidden_rec], &oracle_snap, &planned),
            "hidden node unlocked by a persisted planned passive must not trigger spurious cleanup"
        );
    }

    #[tokio::test]
    async fn choose_passive_persists_planned_ids_respects_reanalyze_false_and_caps_decisions() {
        use crate::ledger::MAX_DECISIONS;
        use crate::models::PassiveNodeEntry;
        use crate::skilltree::SkillTreeGraph;
        use std::sync::Arc;

        let dir = tempdir().unwrap();
        let paths = DiscoveredPaths {
            snapshot_file_path: dir.path().join("snapshot.json").to_string_lossy().into(),
            ledger_file_path: dir.path().join("ledger.json").to_string_lossy().into(),
            ai_config_path: dir.path().join("ai-config.json").to_string_lossy().into(),
            eval_cache_path: dir.path().join("eval-cache.json").to_string_lossy().into(),
            skilltree_cache_path: dir.path().join("tree.json").to_string_lossy().into(),
            ..Default::default()
        };

        let mut snap = LiveCharacterSnapshot::default();
        snap.character.character_name = Some("JoaoPster".to_string());
        snap.character.class_or_ascendancy = Some("Oracle".to_string());
        for (id, name, asc) in [
            ("AscendancyDruid1Notable7", "The Lesser Harm", true),
            ("physical62", "Unbound Growth", false),
            ("physical67", "Return to Nature", false),
        ] {
            snap.allocated_passives.insert(
                id.to_string(),
                PassiveNodeEntry {
                    id: id.to_string(),
                    name: name.to_string(),
                    is_ascendancy: asc,
                    allocated_at: None,
                },
            );
        }

        let core = CoreState::new(
            snap.clone(),
            paths,
            "http://127.0.0.1:48721".to_string(),
            "loopback".to_string(),
        );
        // Ensure AI is unconfigured so choose with reanalyze=true uses deterministic offline frontier
        {
            let mut cfg = core.ai_config.write().await;
            cfg.provider = AiProviderKind::GeminiApi;
            cfg.gemini_api_key.clear();
        }

        let tree = SkillTreeGraph::load_bundled();
        let forced = tree.get_by_id("AscendancyDruid1Notable8").unwrap();
        let unseen = tree.get_by_id("AscendancyDruid1Notable2").unwrap();
        {
            let mut store = core.ledger_store.write().await;
            let ledger = store.get_or_create_mut("JoaoPster");
            ledger.passive_roadmap = vec![
                PassiveRecommendation {
                    id: forced.id.clone(),
                    name_pt: forced.n.clone(),
                    name_en: forced.n.clone(),
                    kind: "ascendancy".to_string(),
                    reason: "First target".to_string(),
                    priority: 1,
                    completed: false,
                    hop_cost: Some(2),
                    path_steps: Vec::new(),
                    stats: forced.s.clone(),
                },
                PassiveRecommendation {
                    id: unseen.id.clone(),
                    name_pt: unseen.n.clone(),
                    name_en: unseen.n.clone(),
                    kind: "ascendancy".to_string(),
                    reason: "Second target".to_string(),
                    priority: 2,
                    completed: false,
                    hop_cost: Some(2),
                    path_steps: Vec::new(),
                    stats: unseen.s.clone(),
                },
            ];
        }

        let app = build_router(Arc::clone(&core));

        // 1. reanalyze: false must preserve roadmap without overwriting with offline frontier
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/ledger/passive/AscendancyDruid1Notable8/choose")
                    .header("host", "127.0.0.1:48721")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"reanalyze":false}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let roadmap = json["ledger"]["passive_roadmap"].as_array().unwrap();
        assert_eq!(
            roadmap.len(),
            2,
            "reanalyze: false must preserve existing roadmap entries"
        );
        assert_eq!(roadmap[0]["id"], "AscendancyDruid1Notable8");
        assert_eq!(roadmap[0]["completed"], true);
        assert_eq!(roadmap[1]["id"], "AscendancyDruid1Notable2");
        assert_eq!(roadmap[1]["completed"], false);
        assert_eq!(
            json["ledger"]["planned_passive_ids"],
            serde_json::json!(["AscendancyDruid1Notable8"])
        );

        // 2. Choosing a second passive with reanalyze: true keeps BOTH in planned_passive_ids
        //    and never re-recommends the first chosen passive
        let resp2 = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/ledger/passive/AscendancyDruid1Notable2/choose")
                    .header("host", "127.0.0.1:48721")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"reanalyze":true}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp2.status(), StatusCode::OK);
        let body2 = axum::body::to_bytes(resp2.into_body(), 1024 * 1024)
            .await
            .unwrap();
        let json2: serde_json::Value = serde_json::from_slice(&body2).unwrap();
        assert_eq!(
            json2["ledger"]["planned_passive_ids"],
            serde_json::json!(["AscendancyDruid1Notable8", "AscendancyDruid1Notable2"])
        );
        let new_roadmap = json2["ledger"]["passive_roadmap"].as_array().unwrap();
        assert!(
            !new_roadmap
                .iter()
                .any(|r| r["id"] == "AscendancyDruid1Notable8"
                    || r["id"] == "AscendancyDruid1Notable2"),
            "previously chosen unallocated passives must not reappear in refreshed roadmap"
        );

        // 3. Reconciling once the first passive is allocated in Client.txt prunes only that ID
        {
            let mut s = core.snapshot.write().await;
            s.allocated_passives.insert(
                "AscendancyDruid1Notable8".to_string(),
                PassiveNodeEntry {
                    id: "AscendancyDruid1Notable8".to_string(),
                    name: "Forced Outcome".to_string(),
                    is_ascendancy: true,
                    allocated_at: None,
                },
            );
        }
        let reconciled = core.active_ledger().await;
        assert_eq!(
            reconciled.planned_passive_ids,
            vec!["AscendancyDruid1Notable2".to_string()]
        );

        // 4. Repeated choices cap ledger.decisions to MAX_DECISIONS
        for i in 0..(MAX_DECISIONS + 5) {
            let r = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri(format!("/api/ledger/passive/custom_node_{i}/choose"))
                        .header("host", "127.0.0.1:48721")
                        .header("content-type", "application/json")
                        .body(Body::from(r#"{"reanalyze":false}"#))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(r.status(), StatusCode::OK);
        }
        let capped = core.active_ledger().await;
        assert_eq!(capped.decisions.len(), MAX_DECISIONS);
    }

    #[test]
    fn drop_eval_patch_strips_unvalidated_passive_roadmap() {
        use crate::api::apply_drop_eval_patch;

        let snap = LiveCharacterSnapshot::default();
        let mut ledger = CharacterLedger::new("JoaoPster");
        let existing = PassiveRecommendation {
            id: "AscendancyDruid1Notable8".to_string(),
            name_pt: "Resultado Imposto".to_string(),
            name_en: "Forced Outcome".to_string(),
            kind: "ascendancy".to_string(),
            reason: "Existing validated target".to_string(),
            priority: 1,
            completed: false,
            hop_cost: Some(2),
            path_steps: Vec::new(),
            stats: Vec::new(),
        };
        ledger.passive_roadmap = vec![existing.clone()];

        let patch = LedgerPatch {
            passive_roadmap: Some(vec![PassiveRecommendation {
                id: "hallucinated_node_999".to_string(),
                name_pt: "Fake Node".to_string(),
                name_en: "Fake Node".to_string(),
                kind: "notable".to_string(),
                reason: "Hallucinated by drop triage".to_string(),
                priority: 1,
                completed: false,
                hop_cost: None,
                path_steps: Vec::new(),
                stats: Vec::new(),
            }]),
            new_decision: Some("Ring upgrade prioritized".to_string()),
            ..Default::default()
        };

        apply_drop_eval_patch(&mut ledger, patch, &snap);
        assert_eq!(
            ledger.passive_roadmap,
            vec![existing],
            "drop evaluation patch must never overwrite the graph-validated passive_roadmap"
        );
        assert_eq!(ledger.decisions.len(), 1);
    }

    #[test]
    fn strategist_context_and_validation_respect_planned_passive_ids_and_archetype_switch() {
        use crate::ai::validate_strategist_roadmap_patch;
        use crate::ledger::build_ai_context_json_with_tree;
        use crate::models::PassiveNodeEntry;
        use crate::skilltree::SkillTreeGraph;

        let tree = SkillTreeGraph::load_bundled();
        let mut snap = LiveCharacterSnapshot::default();
        snap.character.character_name = Some("JoaoPster".to_string());
        snap.character.class_or_ascendancy = Some("Oráculo".to_string());
        for (id, name, asc) in [
            (
                "AscendancyDruid1Small7",
                "Bônus de Dano Crítico em Você",
                true,
            ),
            ("AscendancyDruid1Notable7", "Dos Males, o Menor", true),
            ("physical62", "Crescimento Sem Limites", false),
            ("physical67", "Voltar à Natureza", false),
            ("jewel_slot2013", "Encaixe de [Jewel|Joia]", false),
        ] {
            snap.allocated_passives.insert(
                id.to_string(),
                PassiveNodeEntry {
                    id: id.to_string(),
                    name: name.to_string(),
                    is_ascendancy: asc,
                    allocated_at: None,
                },
            );
        }

        // Initial archetype lock (from empty archetype) must preserve pre-existing planned passives
        let mut ledger = CharacterLedger::new("JoaoPster");
        ledger.planned_passive_ids = vec!["AscendancyDruid1Notable2".to_string()];
        apply_ledger_patch(
            &mut ledger,
            LedgerPatch {
                archetype: Some("Plant Oracle Druid".to_string()),
                ..Default::default()
            },
            &snap,
        );
        assert_eq!(
            ledger.planned_passive_ids,
            vec!["AscendancyDruid1Notable2".to_string()],
            "locking initial archetype must not clear planned_passive_ids"
        );

        // Same archetype (case/whitespace variation) must also preserve planned_passive_ids
        apply_ledger_patch(
            &mut ledger,
            LedgerPatch {
                archetype: Some("  plant oracle druid  ".to_string()),
                ..Default::default()
            },
            &snap,
        );
        assert_eq!(
            ledger.planned_passive_ids,
            vec!["AscendancyDruid1Notable2".to_string()]
        );

        // Strategist AI context must expose planned_passive_ids, treat them as chosen in the frontier,
        // exclude them from reachable candidates, and surface unlockConstraint nodes they unlock.
        let ctx = build_ai_context_json_with_tree(&snap, &ledger, &tree);
        assert_eq!(
            ctx["passive_graph"]["planned_passive_ids"],
            serde_json::json!(["AscendancyDruid1Notable2"])
        );
        assert_eq!(
            ctx["passive_graph"]["unseen_path_unlocked"],
            serde_json::json!(true)
        );
        let reachable_asc = ctx["passive_graph"]["reachable_unallocated_ascendancy"]
            .as_array()
            .unwrap();
        assert!(
            !reachable_asc
                .iter()
                .any(|n| n["node_id"] == "AscendancyDruid1Notable2"),
            "already-planned passive must be excluded from Strategist reachable candidates"
        );
        let reachable_main = ctx["passive_graph"]["reachable_unallocated_main"]
            .as_array()
            .unwrap();
        assert!(
            reachable_main.iter().any(|n| {
                n["node_id"]
                    .as_str()
                    .is_some_and(|id| id.starts_with("oracle_"))
            }),
            "unlockConstraint nodes unlocked by planned_passive_ids must appear in Strategist frontier"
        );

        // Strategist roadmap validation without archetype switch must reject planned passives,
        // accept unlockConstraint nodes they unlock, and stay clean under active_ledger's cleanup check.
        let mut chat_patch = LedgerPatch {
            passive_roadmap: Some(vec![
                PassiveRecommendation {
                    id: "AscendancyDruid1Notable2".to_string(),
                    name_pt: "O Caminho Oculto".to_string(),
                    name_en: "The Unseen Path".to_string(),
                    kind: "ascendancy".to_string(),
                    reason: "Already chosen".to_string(),
                    priority: 1,
                    completed: false,
                    hop_cost: None,
                    path_steps: Vec::new(),
                    stats: Vec::new(),
                },
                PassiveRecommendation {
                    id: "oracle_rust_king8".to_string(),
                    name_pt: "Unquenchable Iron".to_string(),
                    name_en: "Unquenchable Iron".to_string(),
                    kind: "notable".to_string(),
                    reason: "Unlocked by planned The Unseen Path".to_string(),
                    priority: 2,
                    completed: false,
                    hop_cost: None,
                    path_steps: Vec::new(),
                    stats: Vec::new(),
                },
                PassiveRecommendation {
                    id: "AscendancyDruid1Notable8".to_string(),
                    name_pt: "Resultado Imposto".to_string(),
                    name_en: "Forced Outcome".to_string(),
                    kind: "ascendancy".to_string(),
                    reason: "Guaranteed crits".to_string(),
                    priority: 3,
                    completed: false,
                    hop_cost: None,
                    path_steps: Vec::new(),
                    stats: Vec::new(),
                },
            ]),
            ..Default::default()
        };
        validate_strategist_roadmap_patch(&mut chat_patch, &snap, &ledger, &tree);
        apply_ledger_patch(&mut ledger, chat_patch, &snap);

        assert!(
            !ledger
                .passive_roadmap
                .iter()
                .any(|r| r.id == "AscendancyDruid1Notable2"),
            "Strategist validation must reject already-planned passive"
        );
        assert!(
            ledger
                .passive_roadmap
                .iter()
                .any(|r| r.id == "oracle_rust_king8"),
            "Strategist validation must accept unlockConstraint node unlocked by planned_passive_ids"
        );
        assert!(
            !tree.roadmap_needs_cleanup(
                &ledger.passive_roadmap,
                &snap,
                &ledger.planned_passive_ids
            ),
            "validated Strategist roadmap must not be stripped later by active_ledger()"
        );

        // Switching to a different archetype must clear old planned_passive_ids and allow
        // previously planned (still unallocated) nodes back into the new build's roadmap.
        let mut switch_patch = LedgerPatch {
            archetype: Some("Shapeshift Bear Druid".to_string()),
            passive_roadmap: Some(vec![
                PassiveRecommendation {
                    id: "AscendancyDruid1Notable2".to_string(),
                    name_pt: "O Caminho Oculto".to_string(),
                    name_en: "The Unseen Path".to_string(),
                    kind: "ascendancy".to_string(),
                    reason: "Re-evaluated for new build".to_string(),
                    priority: 1,
                    completed: false,
                    hop_cost: None,
                    path_steps: Vec::new(),
                    stats: Vec::new(),
                },
                PassiveRecommendation {
                    id: "oracle_rust_king8".to_string(),
                    name_pt: "Unquenchable Iron".to_string(),
                    name_en: "Unquenchable Iron".to_string(),
                    kind: "notable".to_string(),
                    reason: "Should be dropped once old planned unlock is cleared".to_string(),
                    priority: 2,
                    completed: false,
                    hop_cost: None,
                    path_steps: Vec::new(),
                    stats: Vec::new(),
                },
            ]),
            ..Default::default()
        };
        validate_strategist_roadmap_patch(&mut switch_patch, &snap, &ledger, &tree);
        apply_ledger_patch(&mut ledger, switch_patch, &snap);

        assert_eq!(ledger.archetype, "Shapeshift Bear Druid");
        assert!(
            ledger.planned_passive_ids.is_empty(),
            "switching build archetype must clear planned_passive_ids from the old build"
        );
        assert!(
            ledger
                .passive_roadmap
                .iter()
                .any(|r| r.id == "AscendancyDruid1Notable2" && !r.completed),
            "old planned passive must no longer be blacklisted after archetype switch"
        );
        assert!(
            !ledger
                .passive_roadmap
                .iter()
                .any(|r| r.id == "oracle_rust_king8"),
            "hidden unlockConstraint node must be rejected when old planned unlock is cleared"
        );
        assert!(
            !tree.roadmap_needs_cleanup(
                &ledger.passive_roadmap,
                &snap,
                &ledger.planned_passive_ids
            ),
            "post-switch roadmap must be consistent with cleared planned_passive_ids"
        );
    }

    #[tokio::test]
    async fn hybrid_smart_stash_classification_alerts_vision_merge_and_http_api() {
        use crate::models::{CaptureMode, CapturedGem, DataSource};
        use crate::stash::{
            count_empty_sockets, merge_vision_stash_scan, parse_required_level, parse_stack_size,
            reconcile_stash_with_snapshot, StashAlertKind, StashDrawer, StashStackItem,
        };
        use chrono::Utc;

        // 1. Parse required level (EN + PT-BR) without confusing Item Level
        assert_eq!(
            parse_required_level(&["Level 34, 42 Int".to_string()], None),
            Some(34)
        );
        assert_eq!(
            parse_required_level(
                &[],
                Some("Item Level: 40\n--------\nRequer: Nível 34, 52 Int\n--------")
            ),
            Some(34)
        );
        assert_eq!(
            parse_stack_size(Some("Tamanho da Pilha: 14/20\n--------")),
            (14, true)
        );
        assert_eq!(
            parse_stack_size(Some("Stack Size: 1,250/5,000")),
            (1250, true)
        );

        let dir = tempdir().unwrap();
        let snap_path = dir.path().join("live-character.json");
        let paths = DiscoveredPaths {
            snapshot_file_path: snap_path.to_string_lossy().to_string(),
            os: "linux".to_string(),
            ..Default::default()
        };

        // Equip a Helmet with 2 sockets (1 filled, 1 empty) and low Lightning Resistance
        let mut init_snap = LiveCharacterSnapshot::default();
        init_snap.character.character_name = Some("JoaoPster".to_string());
        init_snap.character.level = Some(33);
        let helmet_raw = "Item Class: Helmets\nRarity: Rare\nCoroa de Cultista\nCultist Crown\n--------\nSockets: S S\n--------\nItem Level: 24\n--------\n+18% to Fire Resistance (rune)\n--------\n+42 to maximum Life\n+19% to Lightning Resistance\n";
        let helmet = parse_poe2_clipboard_item(helmet_raw, None).unwrap();
        assert_eq!(count_empty_sockets(&helmet), 1);
        init_snap
            .equipped_items
            .insert("Helmet".to_string(), helmet);
        init_snap.captured_gems.push(CapturedGem {
            id: "gem-entangle".to_string(),
            name: "Entangle".to_string(),
            kind: "active".to_string(),
            item_class: "Skill Gems".to_string(),
            level: Some(8),
            quality: None,
            tags: vec!["Spell".to_string(), "Plant".to_string()],
            cost: None,
            cast_time: None,
            requirements: Vec::new(),
            mods: Vec::new(),
            raw_text: None,
            source: DataSource::Clipboard,
            captured_at: Utc::now(),
        });

        let state = CoreState::new(
            init_snap,
            paths,
            "http://127.0.0.1:48721".to_string(),
            "loopback".to_string(),
        );
        let app = build_router(state.clone());

        // 2. Capture PT-BR Storm Rune, Exalted Orb (Stack 3/20), Uncut Skill Gem Lv 9, and Lv 34 Amulet via Stash Mode HTTP API
        let post_stash = |raw_text: &str, tag: Option<&str>| {
            let body = serde_json::json!({
                "raw_text": raw_text,
                "mode": "stash",
                "stash_tag": tag,
            });
            Request::builder()
                .method("POST")
                .uri("/api/capture/clipboard")
                .header("host", "127.0.0.1:48721")
                .header("origin", "http://127.0.0.1:1420")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap()
        };

        let storm_rune = "Classe do Item: Encaixáveis\nRaridade: Moeda\nRuna da Tempestade\n--------\nTamanho da Pilha: 3/10\n--------\nArmadura: +12% à resistência a dano elétrico";
        let resp = tower::ServiceExt::oneshot(app.clone(), post_stash(storm_rune, None))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        let exalted_pt = "Classe do Item: Moeda Empilhável\nRaridade: Moeda\nOrbe Exaltado\n--------\nTamanho da Pilha: 3/20\n--------\nMelhora um item raro com um novo modificador";
        let resp = tower::ServiceExt::oneshot(app.clone(), post_stash(exalted_pt, None))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        // Re-copying the same stack of 3/20 must stay 3 (Set mode), not double to 6!
        let resp = tower::ServiceExt::oneshot(app.clone(), post_stash(exalted_pt, None))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        let uncut_lv9 = "Item Class: Uncut Skill Gems\nRarity: Currency\nUncut Skill Gem (Level 9)\n--------\nLevel: 9\n--------\nUse to engrave a Skill Gem";
        let resp = tower::ServiceExt::oneshot(app.clone(), post_stash(uncut_lv9, None))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        let amulet_lv34 = "Item Class: Amulets\nRarity: Rare\nTalismã da Aurora\nJade Amulet\n--------\nRequirements:\nLevel: 34\n--------\nItem Level: 36\n--------\n+2 to Level of all Spell Skills\n+54 to maximum Life";
        let resp = tower::ServiceExt::oneshot(app.clone(), post_stash(amulet_lv34, Some("Aba 3")))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        // Inspect resulting ledger: must have canonicalized stacks + EmptySocketRune + UncutGemReady alerts,
        // and Lv 34 Amulet must NOT be unlocked yet at Level 33!
        let ledger = state.active_ledger().await;
        assert_eq!(ledger.held_items.len(), 1);
        let held_id = ledger.held_items[0].id.clone();
        assert_eq!(ledger.held_items[0].required_level, Some(34));
        assert_eq!(ledger.held_items[0].stash_tag.as_deref(), Some("Aba 3"));

        let exalted = ledger
            .smart_stash
            .items
            .iter()
            .find(|i| i.canonical_en == "Exalted Orb")
            .expect("Exalted Orb canonicalized");
        assert_eq!(exalted.drawer, StashDrawer::Currency);
        assert_eq!(exalted.quantity, 3);

        let storm = ledger
            .smart_stash
            .items
            .iter()
            .find(|i| i.canonical_en == "Storm Rune")
            .expect("Storm Rune canonicalized");
        assert_eq!(storm.drawer, StashDrawer::Socketables);
        assert_eq!(storm.quantity, 3);
        let storm_id = storm.id.clone();

        assert!(
            ledger
                .smart_stash
                .alerts
                .iter()
                .any(|a| a.kind == StashAlertKind::EmptySocketRune
                    && a.target_slot.as_deref() == Some("Helmet")),
            "empty socket in Helmet + Storm Rune in stash must raise EmptySocketRune alert"
        );
        assert!(
            ledger
                .smart_stash
                .alerts
                .iter()
                .any(|a| a.kind == StashAlertKind::UncutGemReady),
            "Uncut Skill Gem Lv 9 vs active Lv 8 must raise UncutGemReady alert"
        );
        assert!(
            !ledger
                .smart_stash
                .alerts
                .iter()
                .any(|a| a.kind == StashAlertKind::LevelUnlocked),
            "Lv 34 Amulet must not alert as unlocked at Lv 33"
        );

        // 3. Simulate leveling up to 34 => Amulet unlocks deterministically!
        {
            let mut snap = state.snapshot.write().await;
            snap.character.level = Some(34);
        }
        let snap34 = state.snapshot.read().await.clone();
        let mut ledger34 = state.active_ledger().await;
        let unlocked = reconcile_stash_with_snapshot(&mut ledger34, &snap34, "pt-BR", None);
        assert!(
            unlocked.iter().any(|s| s.contains("Talismã da Aurora")),
            "leveling to 34 must return unlocked stash item title"
        );
        assert!(
            ledger34
                .smart_stash
                .alerts
                .iter()
                .any(|a| a.kind == StashAlertKind::LevelUnlocked),
            "Lv 34 Amulet must emit LevelUnlocked alert"
        );

        // 4. Decrement Storm Rune via HTTP quantity endpoint + update held item tag
        let dec_req = Request::builder()
            .method("POST")
            .uri(format!("/api/stash/item/{storm_id}/quantity"))
            .header("host", "127.0.0.1:48721")
            .header("origin", "http://127.0.0.1:1420")
            .header("content-type", "application/json")
            .body(Body::from(r#"{"delta":-1}"#))
            .unwrap();
        let dec_resp = tower::ServiceExt::oneshot(app.clone(), dec_req)
            .await
            .unwrap();
        assert_eq!(dec_resp.status(), StatusCode::OK);

        let tag_req = Request::builder()
            .method("POST")
            .uri(format!("/api/ledger/held/{held_id}/tag"))
            .header("host", "127.0.0.1:48721")
            .header("origin", "http://127.0.0.1:1420")
            .header("content-type", "application/json")
            .body(Body::from(r#"{"stash_tag":"Boss"}"#))
            .unwrap();
        let tag_resp = tower::ServiceExt::oneshot(app.clone(), tag_req)
            .await
            .unwrap();
        assert_eq!(tag_resp.status(), StatusCode::OK);

        let after = state.active_ledger().await;
        assert_eq!(
            after
                .smart_stash
                .items
                .iter()
                .find(|i| i.id == storm_id)
                .map(|i| i.quantity),
            Some(2)
        );
        assert_eq!(after.held_items[0].stash_tag.as_deref(), Some("Boss"));

        // 5. Vision Scan merge prunes vanished ScreenVision items in target drawer while preserving Ctrl+C items
        let mut stash_copy = after.smart_stash.clone();
        stash_copy.items.push(StashStackItem {
            id: "curr:regal-orb".to_string(),
            drawer: StashDrawer::Currency,
            name: "Regal Orb".to_string(),
            canonical_en: "Regal Orb".to_string(),
            kind: "currency".to_string(),
            quantity: 4,
            level: None,
            effect: "Magic -> Rare".to_string(),
            mods: Vec::new(),
            stash_tag: None,
            source: DataSource::ScreenVision,
            updated_at: Utc::now(),
        });
        merge_vision_stash_scan(
            &mut stash_copy,
            vec![StashStackItem {
                id: "curr:chaos-orb".to_string(),
                drawer: StashDrawer::Currency,
                name: "Chaos Orb".to_string(),
                canonical_en: "Chaos Orb".to_string(),
                kind: "currency".to_string(),
                quantity: 2,
                level: None,
                effect: "Reroll Rare mod".to_string(),
                mods: Vec::new(),
                stash_tag: None,
                source: DataSource::ScreenVision,
                updated_at: Utc::now(),
            }],
            Some(StashDrawer::Currency),
        );
        assert!(
            stash_copy
                .items
                .iter()
                .any(|i| i.id == "curr:chaos-orb" && i.quantity == 2),
            "new scanned orb must be inserted"
        );
        assert!(
            !stash_copy.items.iter().any(|i| i.id == "curr:regal-orb"),
            "vanished ScreenVision orb in replaced drawer must be pruned"
        );
        assert!(
            stash_copy
                .items
                .iter()
                .any(|i| i.canonical_en == "Exalted Orb"),
            "manual Clipboard currency entry must be preserved across vision scans"
        );

        // Verify CaptureMode::Stash round-trips cleanly via /api/capture/mode
        let mode_req = Request::builder()
            .method("POST")
            .uri("/api/capture/mode")
            .header("host", "127.0.0.1:48721")
            .header("origin", "http://127.0.0.1:1420")
            .header("content-type", "application/json")
            .body(Body::from(r#"{"mode":"stash"}"#))
            .unwrap();
        let mode_resp = tower::ServiceExt::oneshot(app, mode_req).await.unwrap();
        assert_eq!(mode_resp.status(), StatusCode::OK);
        assert_eq!(*state.capture_mode.read().await, CaptureMode::Stash);
    }

    #[tokio::test]
    async fn smart_stash_coalescing_canonicalization_socket_matching_and_level_jump() {
        use crate::ai::{anthropic_max_tokens, AiCallTier};
        use crate::ledger::{CharacterLedger, DropVerdict, EvaluatedDrop};
        use crate::models::{CapturedGem, CapturedStashItem, DataSource, GearSlot, ItemRarity};
        use crate::stash::{
            canonicalize_stash_stack_fields, lookup_canonical_rune, merge_vision_stash_scan,
            reconcile_stash_with_snapshot, SmartStash, StashAlertKind, StashDrawer, StashStackItem,
        };
        use chrono::Utc;

        // 1. Vision merge coalesces duplicate IDs (summing quantities, preserving metadata, deduplicated count)
        let mut stash = SmartStash::default();
        let merged_count = merge_vision_stash_scan(
            &mut stash,
            vec![
                StashStackItem {
                    id: "curr:exalted-orb".to_string(),
                    drawer: StashDrawer::Currency,
                    name: "Exalted Orb".to_string(),
                    canonical_en: "Exalted Orb".to_string(),
                    kind: "currency".to_string(),
                    quantity: 20,
                    level: None,
                    effect: String::new(),
                    mods: Vec::new(),
                    stash_tag: None,
                    source: DataSource::ScreenVision,
                    updated_at: Utc::now(),
                },
                StashStackItem {
                    id: "curr:exalted-orb".to_string(),
                    drawer: StashDrawer::Currency,
                    name: "Exalted Orb".to_string(),
                    canonical_en: "Exalted Orb".to_string(),
                    kind: "currency".to_string(),
                    quantity: 7,
                    level: None,
                    effect: "Adds 1 modifier to a Rare item".to_string(),
                    mods: Vec::new(),
                    stash_tag: None,
                    source: DataSource::ScreenVision,
                    updated_at: Utc::now(),
                },
                StashStackItem {
                    id: "gem:uncut-skill-gem:lv9".to_string(),
                    drawer: StashDrawer::Gems,
                    name: "Uncut Skill Gem".to_string(),
                    canonical_en: "Uncut Skill Gem".to_string(),
                    kind: "uncut_skill".to_string(),
                    quantity: 1,
                    level: Some(9),
                    effect: String::new(),
                    mods: Vec::new(),
                    stash_tag: None,
                    source: DataSource::ScreenVision,
                    updated_at: Utc::now(),
                },
                StashStackItem {
                    id: "gem:uncut-skill-gem:lv9".to_string(),
                    drawer: StashDrawer::Gems,
                    name: "Uncut Skill Gem".to_string(),
                    canonical_en: "Uncut Skill Gem".to_string(),
                    kind: "uncut_skill".to_string(),
                    quantity: 1,
                    level: Some(9),
                    effect: "Engrave or upgrade a matching gem".to_string(),
                    mods: Vec::new(),
                    stash_tag: None,
                    source: DataSource::ScreenVision,
                    updated_at: Utc::now(),
                },
            ],
            None,
        );
        assert_eq!(merged_count, 2, "must return deduplicated item count");
        let exalted = stash
            .items
            .iter()
            .find(|i| i.id == "curr:exalted-orb")
            .unwrap();
        assert_eq!(exalted.quantity, 27);
        assert_eq!(exalted.effect, "Adds 1 modifier to a Rare item");
        let uncut = stash
            .items
            .iter()
            .find(|i| i.id == "gem:uncut-skill-gem:lv9")
            .unwrap();
        assert_eq!(uncut.quantity, 2);
        assert_eq!(uncut.effect, "Engrave or upgrade a matching gem");

        // 2. Shared canonicalization helper matches Ctrl+C IDs for uncut gems (EN + PT-BR) and protects cut gems like Essence Drain
        let vision_uncut = canonicalize_stash_stack_fields(
            StashDrawer::Currency,
            "Uncut Skill Gem (Level 9)",
            Some("Uncut Skill Gem (Level 9)"),
            Some("currency"),
            Some(9),
            None,
            "en",
        );
        assert_eq!(vision_uncut.drawer, StashDrawer::Gems);
        assert_eq!(vision_uncut.canonical_en, "Uncut Skill Gem");
        assert_eq!(vision_uncut.kind, "uncut_skill");
        assert_eq!(vision_uncut.id, "gem:uncut-skill-gem:lv9");

        let pt_support = canonicalize_stash_stack_fields(
            StashDrawer::Currency,
            "Gema de Suporte Bruta (Nível 2)",
            None,
            None,
            None,
            None,
            "pt-BR",
        );
        assert_eq!(pt_support.drawer, StashDrawer::Gems);
        assert_eq!(pt_support.canonical_en, "Uncut Support Gem");
        assert_eq!(pt_support.kind, "uncut_support");
        assert_eq!(pt_support.level, Some(2));
        assert_eq!(pt_support.id, "gem:uncut-support-gem:lv2");

        let essence_drain = canonicalize_stash_stack_fields(
            StashDrawer::Gems,
            "Essence Drain",
            None,
            None,
            Some(12),
            None,
            "en",
        );
        assert_eq!(essence_drain.drawer, StashDrawer::Gems);
        assert_eq!(essence_drain.kind, "cut_gem");
        assert_eq!(essence_drain.id, "gem:essence-drain:lv12");

        // 3. Manual POST /api/stash/item canonicalizes PT-BR runes/orbs, classifies gem kinds, rejects qty 0, and clamps gem level 1..=20
        let dir = tempdir().unwrap();
        let snap_path = dir.path().join("live-character.json");
        let paths = DiscoveredPaths {
            snapshot_file_path: snap_path.to_string_lossy().to_string(),
            os: "linux".to_string(),
            ..Default::default()
        };
        let mut init_snap = LiveCharacterSnapshot::default();
        init_snap.character.character_name = Some("Tester".to_string());
        init_snap.character.level = Some(30);
        init_snap.captured_gems.push(CapturedGem {
            id: "gem-main".to_string(),
            name: "Spark".to_string(),
            kind: "active".to_string(),
            item_class: "Skill Gems".to_string(),
            level: Some(5),
            quality: None,
            tags: Vec::new(),
            cost: None,
            cast_time: None,
            requirements: Vec::new(),
            mods: Vec::new(),
            raw_text: None,
            source: DataSource::Clipboard,
            captured_at: Utc::now(),
        });

        let state = CoreState::new(
            init_snap,
            paths,
            "http://127.0.0.1:48721".to_string(),
            "loopback".to_string(),
        );
        let app = build_router(state.clone());

        let post_manual = |body: serde_json::Value| {
            Request::builder()
                .method("POST")
                .uri("/api/stash/item")
                .header("host", "127.0.0.1:48721")
                .header("origin", "http://127.0.0.1:1420")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap()
        };

        // quantity == 0 must return 400
        let zero_resp = tower::ServiceExt::oneshot(
            app.clone(),
            post_manual(serde_json::json!({
                "drawer": "currency",
                "name": "Exalted Orb",
                "quantity": 0
            })),
        )
        .await
        .unwrap();
        assert_eq!(zero_resp.status(), StatusCode::BAD_REQUEST);

        // PT-BR Rune + Orb + Uncut Support + Uncut Spirit + Cut Gem (with out-of-range level)
        for payload in [
            serde_json::json!({ "drawer": "socketables", "name": "Runa da Tempestade", "quantity": 4 }),
            serde_json::json!({ "drawer": "currency", "name": "Orbe Exaltado", "quantity": 5 }),
            serde_json::json!({ "drawer": "gems", "name": "Uncut Support Gem", "quantity": 2, "level": 99 }),
            serde_json::json!({ "drawer": "gems", "name": "Uncut Spirit Gem", "quantity": 1, "level": 0 }),
            serde_json::json!({ "drawer": "gems", "name": "Arc", "quantity": 1, "level": 10 }),
        ] {
            let resp = tower::ServiceExt::oneshot(app.clone(), post_manual(payload))
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
        }

        let led = state.active_ledger().await;
        let storm = led
            .smart_stash
            .items
            .iter()
            .find(|i| i.id == "sock:storm-rune")
            .expect("PT-BR Storm Rune canonicalized");
        assert!(!storm.effect.is_empty());

        let ex = led
            .smart_stash
            .items
            .iter()
            .find(|i| i.id == "curr:exalted-orb")
            .expect("PT-BR Exalted Orb canonicalized");
        assert!(!ex.effect.is_empty());

        let sup = led
            .smart_stash
            .items
            .iter()
            .find(|i| i.id == "gem:uncut-support-gem:lv20")
            .expect("Uncut Support Gem canonicalized and level clamped to 20");
        assert_eq!(sup.kind, "uncut_support");

        let spi = led
            .smart_stash
            .items
            .iter()
            .find(|i| i.id == "gem:uncut-spirit-gem:lv1")
            .expect("Uncut Spirit Gem canonicalized and level clamped to 1");
        assert_eq!(spi.kind, "uncut_spirit");

        let arc = led
            .smart_stash
            .items
            .iter()
            .find(|i| i.id == "gem:arc:lv10")
            .expect("Cut gem Arc stored with cut_gem kind");
        assert_eq!(arc.kind, "cut_gem");

        assert!(
            !led.smart_stash
                .alerts
                .iter()
                .any(|a| a.kind == StashAlertKind::UncutGemReady),
            "Uncut Support/Spirit and spare cut gems must NOT trigger false UncutGemReady alerts"
        );

        // 4. Soul Core of Puhuarte must have res_bonus 0 and never shadow Desert Rune; single empty socket must not be double-booked
        assert_eq!(
            lookup_canonical_rune("Soul Core of Puhuarte")
                .unwrap()
                .res_bonus,
            0
        );
        let mut snap = LiveCharacterSnapshot::default();
        snap.character.level = Some(34);
        let one_socket_helm = parse_poe2_clipboard_item(
            "Item Class: Helmets\nRarity: Rare\nIron Crown\nCultist Crown\n--------\nSockets: S\n--------\nItem Level: 30\n--------\n+20% to Fire Resistance\n+20% to Lightning Resistance\n",
            None,
        )
        .unwrap();
        snap.equipped_items
            .insert("Helmet".to_string(), one_socket_helm);

        let mut sock_ledger = CharacterLedger::new("test");
        sock_ledger.smart_stash.items = vec![
            StashStackItem {
                id: "sock:soul-core-of-puhuarte".to_string(),
                drawer: StashDrawer::Socketables,
                name: "Soul Core of Puhuarte".to_string(),
                canonical_en: "Soul Core of Puhuarte".to_string(),
                kind: "soul_core".to_string(),
                quantity: 10,
                level: None,
                effect: "+1% Max Fire Res".to_string(),
                mods: Vec::new(),
                stash_tag: None,
                source: DataSource::Clipboard,
                updated_at: Utc::now(),
            },
            StashStackItem {
                id: "sock:desert-rune".to_string(),
                drawer: StashDrawer::Socketables,
                name: "Desert Rune".to_string(),
                canonical_en: "Desert Rune".to_string(),
                kind: "rune".to_string(),
                quantity: 1,
                level: None,
                effect: "+12% Fire Res".to_string(),
                mods: Vec::new(),
                stash_tag: None,
                source: DataSource::Clipboard,
                updated_at: Utc::now(),
            },
            StashStackItem {
                id: "sock:storm-rune".to_string(),
                drawer: StashDrawer::Socketables,
                name: "Storm Rune".to_string(),
                canonical_en: "Storm Rune".to_string(),
                kind: "rune".to_string(),
                quantity: 1,
                level: None,
                effect: "+12% Lightning Res".to_string(),
                mods: Vec::new(),
                stash_tag: None,
                source: DataSource::Clipboard,
                updated_at: Utc::now(),
            },
        ];
        reconcile_stash_with_snapshot(&mut sock_ledger, &snap, "en", None);
        let socket_alerts: Vec<_> = sock_ledger
            .smart_stash
            .alerts
            .iter()
            .filter(|a| a.kind == StashAlertKind::EmptySocketRune)
            .collect();
        assert_eq!(
            socket_alerts.len(),
            1,
            "single 1-socket armour piece must not be double-booked by 2 rune alerts"
        );
        assert_ne!(
            socket_alerts[0].item_id.as_deref(),
            Some("sock:soul-core-of-puhuarte"),
            "Soul Core of Puhuarte must never be recommended as flat Fire Res"
        );

        // If only Puhuarte is owned (no Desert Rune) and only Fire Res is uncapped, no EmptySocketRune alert should be emitted
        sock_ledger
            .smart_stash
            .items
            .retain(|i| i.id == "sock:soul-core-of-puhuarte");
        reconcile_stash_with_snapshot(&mut sock_ledger, &snap, "en", None);
        assert!(
            !sock_ledger
                .smart_stash
                .alerts
                .iter()
                .any(|a| a.kind == StashAlertKind::EmptySocketRune),
            "Puhuarte alone must not emit flat Fire Res socket alert"
        );

        // 5. Multi-level jump (32 -> 34) unlocks Lv 33 held items, and non-equippable held items use action_kind = "open_gear"
        let mut jump_ledger = CharacterLedger::new("jump");
        jump_ledger.held_items = vec![
            EvaluatedDrop {
                id: "held-ring-33".to_string(),
                item: CapturedStashItem {
                    id: "held-ring-33".to_string(),
                    category: "equipment".to_string(),
                    slot: GearSlot::Ring1,
                    item_class: "Rings".to_string(),
                    rarity: ItemRarity::Rare,
                    name: "Storm Band".to_string(),
                    base_type: "Topaz Ring".to_string(),
                    item_level: Some(35),
                    quality: None,
                    sockets: None,
                    requirements: vec!["Level 33".to_string()],
                    implicits: Vec::new(),
                    explicits: Vec::new(),
                    runes_and_enchants: Vec::new(),
                    raw_text: None,
                    source: DataSource::Clipboard,
                    captured_at: Utc::now(),
                },
                verdict: DropVerdict::Upgrade,
                score: 85,
                headline: "Great ring".to_string(),
                comparison: Vec::new(),
                reasoning: String::new(),
                equipped_item_name: None,
                evaluated_by: "test".to_string(),
                evaluated_at: Utc::now(),
                from_cache: false,
                stash_tag: None,
                required_level: Some(33),
                audit_action: None,
                audit_note: None,
            },
            EvaluatedDrop {
                id: "held-waystone-33".to_string(),
                item: CapturedStashItem {
                    id: "held-waystone-33".to_string(),
                    category: "waystone".to_string(),
                    slot: GearSlot::Unknown,
                    item_class: "Waystones".to_string(),
                    rarity: ItemRarity::Rare,
                    name: "Waystone (Tier 5)".to_string(),
                    base_type: "Waystone".to_string(),
                    item_level: Some(70),
                    quality: None,
                    sockets: None,
                    requirements: Vec::new(),
                    implicits: Vec::new(),
                    explicits: Vec::new(),
                    runes_and_enchants: Vec::new(),
                    raw_text: None,
                    source: DataSource::Clipboard,
                    captured_at: Utc::now(),
                },
                verdict: DropVerdict::Upgrade,
                score: 70,
                headline: "Juiced map".to_string(),
                comparison: Vec::new(),
                reasoning: String::new(),
                equipped_item_name: None,
                evaluated_by: "test".to_string(),
                evaluated_at: Utc::now(),
                from_cache: false,
                stash_tag: None,
                required_level: Some(33),
                audit_action: None,
                audit_note: None,
            },
        ];
        let unlocked = reconcile_stash_with_snapshot(&mut jump_ledger, &snap, "en", Some(32));
        assert!(
            unlocked.iter().any(|t| t.contains("Storm Band")),
            "multi-level jump 32->34 must unlock Lv 33 held gear"
        );
        let ring_alert = jump_ledger
            .smart_stash
            .alerts
            .iter()
            .find(|a| a.item_id.as_deref() == Some("held-ring-33"))
            .expect("Lv 33 ring LevelUnlocked alert");
        assert_eq!(ring_alert.kind, StashAlertKind::LevelUnlocked);
        assert_eq!(ring_alert.action_kind, "equip_held");

        let waystone_alert = jump_ledger
            .smart_stash
            .alerts
            .iter()
            .find(|a| a.item_id.as_deref() == Some("held-waystone-33"))
            .expect("Lv 33 waystone alert");
        assert_eq!(
            waystone_alert.action_kind, "open_gear",
            "non-equippable held item must use open_gear instead of equip_held"
        );

        // 6. Anthropic max_tokens gives generous budget for VisionBatch and vision calls
        assert!(anthropic_max_tokens(AiCallTier::VisionBatch, true) >= 2048);
        assert!(anthropic_max_tokens(AiCallTier::FastTriage, true) >= 2048);
        assert_eq!(anthropic_max_tokens(AiCallTier::FastTriage, false), 900);
    }

    #[tokio::test]
    async fn smart_stash_round2_vision_subtab_tiers_brutality_jump_and_offhand() {
        use crate::clipboard::parse_poe2_clipboard_any;
        use crate::ledger::{CharacterLedger, DropVerdict, EvaluatedDrop};
        use crate::models::{CapturedStashItem, DataSource, GearSlot, ItemRarity};
        use crate::stash::{
            canonicalize_stash_stack_fields, classify_clipboard_entry_to_stash,
            lookup_canonical_currency, lookup_canonical_rune, merge_vision_stash_scan,
            reconcile_stash_with_snapshot, SmartStash, StashAlertKind, StashCaptureOutcome,
            StashDrawer, StashStackItem,
        };
        use chrono::Utc;

        // 1. Vision merge scopes ScreenVision pruning to scanned sub-tab families
        let now = Utc::now();
        let make_vision_item =
            |id: &str, drawer: StashDrawer, name: &str, kind: &str, qty: u32| StashStackItem {
                id: id.to_string(),
                drawer,
                name: name.to_string(),
                canonical_en: name.to_string(),
                kind: kind.to_string(),
                quantity: qty,
                level: None,
                effect: String::new(),
                mods: Vec::new(),
                stash_tag: None,
                source: DataSource::ScreenVision,
                updated_at: now,
            };

        let mut stash = SmartStash {
            items: vec![
                make_vision_item(
                    "curr:exalted-orb",
                    StashDrawer::Currency,
                    "Exalted Orb",
                    "currency",
                    10,
                ),
                make_vision_item(
                    "curr:regal-orb",
                    StashDrawer::Currency,
                    "Regal Orb",
                    "currency",
                    4,
                ),
                make_vision_item(
                    "curr:essence-of-electricity",
                    StashDrawer::Currency,
                    "Essence of Electricity",
                    "essence",
                    3,
                ),
                make_vision_item(
                    "curr:essence-of-flames",
                    StashDrawer::Currency,
                    "Essence of Flames",
                    "essence",
                    2,
                ),
                make_vision_item(
                    "curr:omen-of-whittling",
                    StashDrawer::Currency,
                    "Omen of Whittling",
                    "omen",
                    1,
                ),
                make_vision_item(
                    "sock:storm-rune",
                    StashDrawer::Socketables,
                    "Storm Rune",
                    "rune",
                    5,
                ),
                make_vision_item(
                    "sock:desert-rune",
                    StashDrawer::Socketables,
                    "Desert Rune",
                    "rune",
                    2,
                ),
                make_vision_item(
                    "sock:flesh-catalyst",
                    StashDrawer::Socketables,
                    "Flesh Catalyst",
                    "catalyst",
                    6,
                ),
            ],
            ..Default::default()
        };

        // Scanning Essence tab (replace_drawer=Currency) prunes vanished Essences only; Currency Orbs & Omens survive
        merge_vision_stash_scan(
            &mut stash,
            vec![make_vision_item(
                "curr:essence-of-electricity",
                StashDrawer::Currency,
                "Essence of Electricity",
                "essence",
                5,
            )],
            Some(StashDrawer::Currency),
        );
        assert!(stash
            .items
            .iter()
            .any(|i| i.id == "curr:exalted-orb" && i.quantity == 10));
        assert!(stash
            .items
            .iter()
            .any(|i| i.id == "curr:regal-orb" && i.quantity == 4));
        assert!(stash
            .items
            .iter()
            .any(|i| i.id == "curr:omen-of-whittling" && i.quantity == 1));
        assert!(stash
            .items
            .iter()
            .any(|i| i.id == "curr:essence-of-electricity" && i.quantity == 5));
        assert!(!stash.items.iter().any(|i| i.id == "curr:essence-of-flames"));

        // Scanning Currency tab prunes vanished Currency Orbs only; Essences & Omens survive
        merge_vision_stash_scan(
            &mut stash,
            vec![make_vision_item(
                "curr:exalted-orb",
                StashDrawer::Currency,
                "Exalted Orb",
                "currency",
                12,
            )],
            Some(StashDrawer::Currency),
        );
        assert!(stash
            .items
            .iter()
            .any(|i| i.id == "curr:exalted-orb" && i.quantity == 12));
        assert!(!stash.items.iter().any(|i| i.id == "curr:regal-orb"));
        assert!(stash
            .items
            .iter()
            .any(|i| i.id == "curr:essence-of-electricity"));
        assert!(stash.items.iter().any(|i| i.id == "curr:omen-of-whittling"));

        // Scanning Socketables Runes prunes vanished Runes only; Catalysts survive
        merge_vision_stash_scan(
            &mut stash,
            vec![make_vision_item(
                "sock:storm-rune",
                StashDrawer::Socketables,
                "Storm Rune",
                "rune",
                8,
            )],
            Some(StashDrawer::Socketables),
        );
        assert!(stash
            .items
            .iter()
            .any(|i| i.id == "sock:storm-rune" && i.quantity == 8));
        assert!(!stash.items.iter().any(|i| i.id == "sock:desert-rune"));
        assert!(stash
            .items
            .iter()
            .any(|i| i.id == "sock:flesh-catalyst" && i.quantity == 6));

        // 2. Brutality (EN) and Brutalidade (PT-BR) Support Gems never misclassify as Uncut Skill Gem
        let brutality_en = "Item Class: Support Gems\nRarity: Gem\nBrutality\n--------\nLevel: 1\n--------\nSupports any skill that hits enemies.";
        let parsed_en = parse_poe2_clipboard_any(brutality_en, None).unwrap();
        match &parsed_en {
            crate::clipboard::ParsedClipboardEntry::Gem(g) => assert_eq!(g.kind, "support"),
            other => panic!("expected Gem, got {other:?}"),
        }
        match classify_clipboard_entry_to_stash(parsed_en, None, "en") {
            StashCaptureOutcome::Stack(item, _) => {
                assert_eq!(item.kind, "cut_gem");
                assert_eq!(item.canonical_en, "Brutality");
                assert_eq!(item.id, "gem:brutality:lv1");
            }
            other => panic!("expected Stack, got {other:?}"),
        }

        let brutalidade_pt = "Classe do Item: Gemas de Reforço\nRaridade: Gema\nBrutalidade\n--------\nNível: 1\n--------\nReforça qualquer habilidade que acerta inimigos.";
        let parsed_pt = parse_poe2_clipboard_any(brutalidade_pt, None).unwrap();
        match &parsed_pt {
            crate::clipboard::ParsedClipboardEntry::Gem(g) => assert_eq!(g.kind, "support"),
            other => panic!("expected Gem, got {other:?}"),
        }
        match classify_clipboard_entry_to_stash(parsed_pt, None, "pt-BR") {
            StashCaptureOutcome::Stack(item, _) => {
                assert_eq!(item.kind, "cut_gem");
                assert_eq!(item.canonical_en, "Brutalidade");
                assert_eq!(item.id, "gem:brutalidade:lv1");
            }
            other => panic!("expected Stack, got {other:?}"),
        }

        // Uncut Support Gem where only item_class carries "Support" still resolves to uncut_support
        let uncut_cls_support = "Item Class: Uncut Support Gems\nRarity: Currency\nUncut Gem\n--------\nLevel: 2\n--------\nCreates a Support Gem";
        let parsed_uncut = parse_poe2_clipboard_any(uncut_cls_support, None).unwrap();
        match classify_clipboard_entry_to_stash(parsed_uncut, None, "en") {
            StashCaptureOutcome::Stack(item, _) => {
                assert_eq!(item.kind, "uncut_support");
                assert_eq!(item.canonical_en, "Uncut Support Gem");
                assert_eq!(item.id, "gem:uncut-support-gem:lv2");
            }
            other => panic!("expected Stack, got {other:?}"),
        }

        // 3. Tiered Runes and Tiered Currencies (EN + PT-BR) keep distinct canonical names, IDs, and rune res_bonus
        let lesser_storm = lookup_canonical_rune("Lesser Storm Rune").unwrap();
        let base_storm = lookup_canonical_rune("Storm Rune").unwrap();
        let greater_storm = lookup_canonical_rune("Greater Storm Rune").unwrap();
        let perfect_storm = lookup_canonical_rune("Perfect Storm Rune").unwrap();
        assert_eq!(lesser_storm.canonical_en, "Lesser Storm Rune");
        assert_eq!(lesser_storm.res_bonus, 10);
        assert_eq!(base_storm.canonical_en, "Storm Rune");
        assert_eq!(base_storm.res_bonus, 12);
        assert_eq!(greater_storm.canonical_en, "Greater Storm Rune");
        assert_eq!(greater_storm.res_bonus, 18);
        assert_eq!(perfect_storm.canonical_en, "Perfect Storm Rune");
        assert_eq!(perfect_storm.res_bonus, 22);

        assert_eq!(
            lookup_canonical_rune("Runa da Tempestade Menor")
                .unwrap()
                .canonical_en,
            "Lesser Storm Rune"
        );
        assert_eq!(
            lookup_canonical_rune("Runa Menor da Tempestade")
                .unwrap()
                .res_bonus,
            10
        );
        assert_eq!(
            lookup_canonical_rune("Runa da Tempestade Superior")
                .unwrap()
                .canonical_en,
            "Greater Storm Rune"
        );
        assert_eq!(
            lookup_canonical_rune("Runa da Tempestade Maior")
                .unwrap()
                .res_bonus,
            18
        );

        let lesser_stack = canonicalize_stash_stack_fields(
            StashDrawer::Socketables,
            "Lesser Storm Rune",
            None,
            None,
            None,
            None,
            "en",
        );
        let greater_stack = canonicalize_stash_stack_fields(
            StashDrawer::Socketables,
            "Runa da Tempestade Maior",
            None,
            None,
            None,
            None,
            "pt-BR",
        );
        assert_eq!(lesser_stack.id, "sock:lesser-storm-rune");
        assert_eq!(greater_stack.id, "sock:greater-storm-rune");
        assert_ne!(lesser_stack.id, greater_stack.id);

        let (g_ex_canon, _, _) = lookup_canonical_currency("Greater Exalted Orb").unwrap();
        let (p_ex_canon, _, _) = lookup_canonical_currency("Orbe Exaltado Perfeito").unwrap();
        let (g_chaos_canon, _, _) = lookup_canonical_currency("Orbe do Caos Maior").unwrap();
        assert_eq!(g_ex_canon, "Greater Exalted Orb");
        assert_eq!(p_ex_canon, "Perfect Exalted Orb");
        assert_eq!(g_chaos_canon, "Greater Chaos Orb");
        assert!(
            lookup_canonical_currency("Exalted Shard").is_none(),
            "unrelated names must not collapse onto Exalted Orb via substring match"
        );

        // 4. Multi-level jump (32 -> 34) persists across subsequent reconcile(..., None) calls until level changes
        let mut jump_snap = LiveCharacterSnapshot::default();
        jump_snap.character.level = Some(34);
        let mut jump_ledger = CharacterLedger::new("jump-persist");
        jump_ledger.held_items.push(EvaluatedDrop {
            id: "held-lv33".to_string(),
            item: CapturedStashItem {
                id: "held-lv33".to_string(),
                category: "equipment".to_string(),
                slot: GearSlot::Ring1,
                item_class: "Rings".to_string(),
                rarity: ItemRarity::Rare,
                name: "Dawn Signet".to_string(),
                base_type: "Ruby Ring".to_string(),
                item_level: Some(36),
                quality: None,
                sockets: None,
                requirements: vec!["Level 33".to_string()],
                implicits: Vec::new(),
                explicits: Vec::new(),
                runes_and_enchants: Vec::new(),
                raw_text: None,
                source: DataSource::Clipboard,
                captured_at: now,
            },
            verdict: DropVerdict::Keep,
            score: 60,
            headline: "Stored ring".to_string(),
            comparison: Vec::new(),
            reasoning: String::new(),
            equipped_item_name: None,
            evaluated_by: "test".to_string(),
            evaluated_at: now,
            from_cache: false,
            stash_tag: None,
            required_level: Some(33),
            audit_action: None,
            audit_note: None,
        });

        let unlocked1 = reconcile_stash_with_snapshot(&mut jump_ledger, &jump_snap, "en", Some(32));
        assert_eq!(jump_ledger.smart_stash.last_level_jump, Some((32, 34)));
        assert!(unlocked1.iter().any(|t| t.contains("Dawn Signet")));
        assert!(jump_ledger
            .smart_stash
            .alerts
            .iter()
            .any(|a| a.kind == StashAlertKind::LevelUnlocked
                && a.item_id.as_deref() == Some("held-lv33")));

        // Subsequent poll/sweeper call with prev_level = None at Lv 34 must preserve the alert!
        let _ = reconcile_stash_with_snapshot(&mut jump_ledger, &jump_snap, "en", None);
        assert_eq!(jump_ledger.smart_stash.last_level_jump, Some((32, 34)));
        assert!(
            jump_ledger
                .smart_stash
                .alerts
                .iter()
                .any(|a| a.kind == StashAlertKind::LevelUnlocked && a.item_id.as_deref() == Some("held-lv33")),
            "subsequent reconcile with prev_level=None must preserve multi-level jump LevelUnlocked alert at same level"
        );

        // Advancing to Lv 35 clears the stale jump and expires the Lv 33 LevelUnlocked alert
        jump_snap.character.level = Some(35);
        let _ = reconcile_stash_with_snapshot(&mut jump_ledger, &jump_snap, "en", None);
        assert_eq!(jump_ledger.smart_stash.last_level_jump, None);
        assert!(
            !jump_ledger
                .smart_stash
                .alerts
                .iter()
                .any(|a| a.kind == StashAlertKind::LevelUnlocked),
            "changing character level must clear stale last_level_jump"
        );

        // 5. Offhand1 EmptySocketRune alerts fire for Shields/Bucklers/Foci only, NOT dual-wield weapons or Quivers
        let mut offhand_ledger = CharacterLedger::new("offhand");
        offhand_ledger.smart_stash.items = vec![
            StashStackItem {
                id: "sock:lesser-storm-rune".to_string(),
                drawer: StashDrawer::Socketables,
                name: "Lesser Storm Rune".to_string(),
                canonical_en: "Lesser Storm Rune".to_string(),
                kind: "rune".to_string(),
                quantity: 2,
                level: None,
                effect: "+10% Lightning Res".to_string(),
                mods: Vec::new(),
                stash_tag: None,
                source: DataSource::Clipboard,
                updated_at: now,
            },
            StashStackItem {
                id: "sock:greater-storm-rune".to_string(),
                drawer: StashDrawer::Socketables,
                name: "Greater Storm Rune".to_string(),
                canonical_en: "Greater Storm Rune".to_string(),
                kind: "rune".to_string(),
                quantity: 1,
                level: None,
                effect: "+18% Lightning Res".to_string(),
                mods: Vec::new(),
                stash_tag: None,
                source: DataSource::Clipboard,
                updated_at: now,
            },
        ];

        // Dual-wielded 1H weapon in Offhand1 must NOT trigger armour resistance rune alert
        let mut dw_snap = LiveCharacterSnapshot::default();
        let offhand_mace = parse_poe2_clipboard_item(
            "Item Class: One Hand Maces\nRarity: Rare\nSkull Crusher\nBrigand Mace\n--------\nSockets: S\n--------\nItem Level: 30\n--------\n+20% increased Physical Damage\n",
            Some(GearSlot::Offhand1),
        )
        .unwrap();
        dw_snap
            .equipped_items
            .insert("Offhand1".to_string(), offhand_mace);
        reconcile_stash_with_snapshot(&mut offhand_ledger, &dw_snap, "en", None);
        assert!(
            !offhand_ledger
                .smart_stash
                .alerts
                .iter()
                .any(|a| a.kind == StashAlertKind::EmptySocketRune),
            "dual-wield weapon in Offhand1 must not trigger armour EmptySocketRune alert"
        );

        // Quiver in Offhand1 must NOT trigger armour resistance rune alert
        let mut quiver_snap = LiveCharacterSnapshot::default();
        let offhand_quiver = parse_poe2_clipboard_item(
            "Item Class: Quivers\nRarity: Rare\nWind Quiver\nBroadhead Quiver\n--------\nSockets: S\n--------\nItem Level: 30\n--------\n+15% to Attack Speed\n",
            Some(GearSlot::Offhand1),
        )
        .unwrap();
        quiver_snap
            .equipped_items
            .insert("Offhand1".to_string(), offhand_quiver);
        reconcile_stash_with_snapshot(&mut offhand_ledger, &quiver_snap, "en", None);
        assert!(
            !offhand_ledger
                .smart_stash
                .alerts
                .iter()
                .any(|a| a.kind == StashAlertKind::EmptySocketRune),
            "quiver in Offhand1 must not trigger armour EmptySocketRune alert"
        );

        // Shield / Focus in Offhand1 DOES trigger EmptySocketRune and picks Greater Storm Rune (+18%) over Lesser (+10%)
        let mut focus_snap = LiveCharacterSnapshot::default();
        let offhand_focus = parse_poe2_clipboard_item(
            "Classe do Item: Focos\nRaridade: Raro\nFoco do Trovão\nCrystal Focus\n--------\nSockets: S\n--------\nItem Level: 30\n--------\n+40 to maximum Energy Shield\n",
            Some(GearSlot::Offhand1),
        )
        .unwrap();
        focus_snap
            .equipped_items
            .insert("Offhand1".to_string(), offhand_focus);
        reconcile_stash_with_snapshot(&mut offhand_ledger, &focus_snap, "en", None);
        let focus_alert = offhand_ledger
            .smart_stash
            .alerts
            .iter()
            .find(|a| a.kind == StashAlertKind::EmptySocketRune)
            .expect("Focus in Offhand1 must trigger EmptySocketRune alert");
        assert_eq!(focus_alert.target_slot.as_deref(), Some("Offhand1"));
        assert_eq!(
            focus_alert.item_id.as_deref(),
            Some("sock:greater-storm-rune")
        );
        assert!(
            focus_alert.detail.contains("+18%"),
            "must report Greater Storm Rune's +18% bonus, got: {}",
            focus_alert.detail
        );
    }

    #[tokio::test]
    async fn smart_stash_round3_stack_size_spirit_gem_alert_priority_and_socketables() {
        use crate::clipboard::{parse_poe2_clipboard_any, ParsedClipboardEntry};
        use crate::ledger::{CharacterLedger, DropVerdict, EvaluatedDrop};
        use crate::models::{CapturedGem, CapturedStashItem, DataSource, GearSlot, ItemRarity};
        use crate::stash::{
            canonicalize_stash_stack_fields, classify_clipboard_entry_to_stash,
            lookup_canonical_uncut_gem, merge_vision_stash_scan, reconcile_stash_with_snapshot,
            upsert_stash_stack, SmartStash, StashAlertKind, StashCaptureOutcome, StashDrawer,
            StashStackItem, UpsertQuantityMode,
        };
        use chrono::Utc;

        let now = Utc::now();

        // 1. Ctrl+C stackable Currency and Tiered/Unlisted Runes & Soul Cores never leak Stack Size into effect
        //    and preserve Armour:/Armadura:/Martial Weapons: socket effects while equipment still skips base stats.
        let exalted_en = "Item Class: Stackable Currency\nRarity: Currency\nExalted Orb\n--------\nStack Size: 4/20\n--------\nAugments a Rare item with a new random modifier";
        match classify_clipboard_entry_to_stash(
            parse_poe2_clipboard_any(exalted_en, None).unwrap(),
            None,
            "en",
        ) {
            StashCaptureOutcome::Stack(item, mode) => {
                assert_eq!(mode, UpsertQuantityMode::Set);
                assert_eq!(item.quantity, 4);
                assert_eq!(
                    item.effect,
                    "Augments a Rare item with a new random modifier"
                );
                assert!(
                    !item.mods.iter().any(|m| m.contains("Stack Size")),
                    "Stack Size must not enter currency mods: {:?}",
                    item.mods
                );
            }
            other => panic!("expected Stack, got {other:?}"),
        }

        let exalted_stack_only =
            "Item Class: Stackable Currency\nRarity: Currency\nExalted Orb\n--------\nStack Size: 2/20";
        match classify_clipboard_entry_to_stash(
            parse_poe2_clipboard_any(exalted_stack_only, None).unwrap(),
            None,
            "en",
        ) {
            StashCaptureOutcome::Stack(item, _) => {
                assert_eq!(item.quantity, 2);
                assert_eq!(item.effect, "Adds 1 modifier to a Rare item");
                assert!(item.mods.is_empty());
            }
            other => panic!("expected Stack, got {other:?}"),
        }

        let exalted_pt = "Classe do Item: Moeda Empilhável\nRaridade: Moeda\nOrbe Exaltado\n--------\nTamanho da Pilha: 3/20\n--------\nMelhora um item raro com um novo modificador";
        match classify_clipboard_entry_to_stash(
            parse_poe2_clipboard_any(exalted_pt, None).unwrap(),
            None,
            "pt-BR",
        ) {
            StashCaptureOutcome::Stack(item, _) => {
                assert_eq!(item.quantity, 3);
                assert_eq!(item.effect, "Melhora um item raro com um novo modificador");
                assert!(!item.effect.contains("Tamanho da Pilha"));
            }
            other => panic!("expected Stack, got {other:?}"),
        }

        // Tiered non-res Rune (Greater Body Rune) keeps Martial Weapons:/Armour: socket effects, not Stack Size
        let greater_body_rune = "Item Class: Socketable\nRarity: Currency\nGreater Body Rune\n--------\nStack Size: 2/10\n--------\nMartial Weapons: Leeches 4% of Physical Damage as Life\nArmour: +40 to maximum Life\n--------\nPlace into an empty Rune Socket in a Martial Weapon or Armour.";
        match classify_clipboard_entry_to_stash(
            parse_poe2_clipboard_any(greater_body_rune, None).unwrap(),
            None,
            "en",
        ) {
            StashCaptureOutcome::Stack(item, mode) => {
                assert_eq!(mode, UpsertQuantityMode::Set);
                assert_eq!(item.drawer, StashDrawer::Socketables);
                assert_eq!(item.canonical_en, "Greater Body Rune");
                assert_eq!(item.quantity, 2);
                assert_eq!(
                    item.effect,
                    "Martial Weapons: Leeches 4% of Physical Damage as Life"
                );
                assert!(item.mods.iter().any(|m| m == "Armour: +40 to maximum Life"));
                assert!(!item.mods.iter().any(|m| m.contains("Stack Size")));
            }
            other => panic!("expected Stack, got {other:?}"),
        }

        // Unlisted Soul Core (EN + PT-BR Pilha/Armadura) preserves Armour:/Armadura: socket effect
        let unlisted_soul_core = "Item Class: Socketable\nRarity: Currency\nSoul Core of Citaqualotl\n--------\nStack Size: 3/10\n--------\nArmour: +5% to all Elemental Resistances\nMartial Weapons: 30% increased Elemental Damage with Attacks";
        match classify_clipboard_entry_to_stash(
            parse_poe2_clipboard_any(unlisted_soul_core, None).unwrap(),
            None,
            "en",
        ) {
            StashCaptureOutcome::Stack(item, _) => {
                assert_eq!(item.drawer, StashDrawer::Socketables);
                assert_eq!(item.kind, "soul_core");
                assert_eq!(item.quantity, 3);
                assert_eq!(item.effect, "Armour: +5% to all Elemental Resistances");
                assert!(item
                    .mods
                    .iter()
                    .any(|m| m == "Martial Weapons: 30% increased Elemental Damage with Attacks"));
            }
            other => panic!("expected Stack, got {other:?}"),
        }

        let unlisted_rune_pt = "Classe do Item: Encaixáveis\nRaridade: Moeda\nRuna de Liderança Maior\n--------\nPilha: 5/10\n--------\nArmadura: +15% de aumento de Espírito";
        match classify_clipboard_entry_to_stash(
            parse_poe2_clipboard_any(unlisted_rune_pt, None).unwrap(),
            None,
            "pt-BR",
        ) {
            StashCaptureOutcome::Stack(item, _) => {
                assert_eq!(item.drawer, StashDrawer::Socketables);
                assert_eq!(item.quantity, 5);
                assert_eq!(item.effect, "Armadura: +15% de aumento de Espírito");
                assert!(!item.mods.iter().any(|m| m.contains("Pilha")));
            }
            other => panic!("expected Stack, got {other:?}"),
        }

        // Equipment base Armour: stat section must still be skipped (no regression on gear parsing)
        let rare_helm = parse_poe2_clipboard_item(
            "Item Class: Helmets\nRarity: Rare\nIron Crown\nCultist Crown\n--------\nArmour: 125\n--------\n+42 to maximum Life",
            None,
        )
        .unwrap();
        assert_eq!(rare_helm.explicits, vec!["+42 to maximum Life"]);

        // 2. PT-BR Uncut Spirit Gems ('Gema Espiritual Bruta' / 'Gemas Espirituais Brutas') and cut PT-BR Spirit Gems
        assert_eq!(
            lookup_canonical_uncut_gem("Gema Espiritual Bruta (Nível 9)"),
            Some(("Uncut Spirit Gem", "uncut_spirit"))
        );
        assert_eq!(
            lookup_canonical_uncut_gem("Gemas Espirituais Brutas"),
            Some(("Uncut Spirit Gem", "uncut_spirit"))
        );

        let uncut_spirit_pt = "Classe do Item: Gemas Espirituais Brutas\nRaridade: Moeda\nGema Espiritual Bruta (Nível 9)\n--------\nNível: 9\n--------\nClique com o botão direito para gravar uma Gema Espiritual";
        let parsed_uncut_spirit = parse_poe2_clipboard_any(uncut_spirit_pt, None).unwrap();
        match &parsed_uncut_spirit {
            ParsedClipboardEntry::Gem(g) => {
                assert_eq!(g.kind, "uncut");
                assert_eq!(g.level, Some(9));
            }
            other => panic!("expected Gem, got {other:?}"),
        }
        let spirit_stack =
            match classify_clipboard_entry_to_stash(parsed_uncut_spirit, None, "pt-BR") {
                StashCaptureOutcome::Stack(item, _) => {
                    assert_eq!(item.drawer, StashDrawer::Gems);
                    assert_eq!(item.kind, "uncut_spirit");
                    assert_eq!(item.canonical_en, "Uncut Spirit Gem");
                    assert_eq!(item.id, "gem:uncut-spirit-gem:lv9");
                    item
                }
                other => panic!("expected Stack, got {other:?}"),
            };

        // Generic name 'Gema Bruta' with Item Class 'Gemas Espirituais Brutas' also resolves to uncut_spirit
        let generic_uncut_spirit_pt = "Classe do Item: Gemas Espirituais Brutas\nRaridade: Moeda\nGema Bruta\n--------\nNível: 7\n--------\nCria uma Gema Espiritual";
        match classify_clipboard_entry_to_stash(
            parse_poe2_clipboard_any(generic_uncut_spirit_pt, None).unwrap(),
            None,
            "pt-BR",
        ) {
            StashCaptureOutcome::Stack(item, _) => {
                assert_eq!(item.kind, "uncut_spirit");
                assert_eq!(item.canonical_en, "Uncut Spirit Gem");
                assert_eq!(item.id, "gem:uncut-spirit-gem:lv7");
            }
            other => panic!("expected Stack, got {other:?}"),
        }

        // Cut PT-BR Spirit Gem must infer kind == "spirit", not "active"
        let cut_spirit_pt = "Classe do Item: Gemas Espirituais\nRaridade: Gema\nArauto do Trovão\n--------\nRaio, Arauto, Persistente\nNível: 8\nReserva: 30 de Espírito\n--------\nConcede um efeito persistente";
        let parsed_cut_spirit = parse_poe2_clipboard_any(cut_spirit_pt, None).unwrap();
        match &parsed_cut_spirit {
            ParsedClipboardEntry::Gem(g) => {
                assert_eq!(g.kind, "spirit");
                assert_eq!(g.level, Some(8));
            }
            other => panic!("expected Gem, got {other:?}"),
        }
        match classify_clipboard_entry_to_stash(parsed_cut_spirit, None, "pt-BR") {
            StashCaptureOutcome::Stack(item, _) => {
                assert_eq!(item.kind, "cut_gem");
                assert_eq!(item.id, "gem:arauto-do-trovao:lv8");
            }
            other => panic!("expected Stack, got {other:?}"),
        }

        // Uncut Spirit Gem Lv 9 must NOT collide with Uncut Skill Gem Lv 9 or trigger false UncutGemReady alert
        let mut spirit_ledger = CharacterLedger::new("pt-spirit");
        upsert_stash_stack(
            &mut spirit_ledger.smart_stash,
            spirit_stack,
            UpsertQuantityMode::Add,
        );
        let mut spirit_snap = LiveCharacterSnapshot::default();
        spirit_snap.character.level = Some(40);
        spirit_snap.captured_gems.push(CapturedGem {
            id: "gem-spark".to_string(),
            name: "Spark".to_string(),
            kind: "active".to_string(),
            item_class: "Skill Gems".to_string(),
            level: Some(8),
            quality: None,
            tags: Vec::new(),
            cost: None,
            cast_time: None,
            requirements: Vec::new(),
            mods: Vec::new(),
            raw_text: None,
            source: DataSource::Clipboard,
            captured_at: now,
        });
        reconcile_stash_with_snapshot(&mut spirit_ledger, &spirit_snap, "pt-BR", None);
        assert!(
            !spirit_ledger
                .smart_stash
                .alerts
                .iter()
                .any(|a| a.kind == StashAlertKind::UncutGemReady),
            "Gema Espiritual Bruta must not fire false UncutGemReady alerts for active skills"
        );

        // 3. Alert priority sorting: with 6+ held ReadyUpgrade items before LevelUnlocked,
        //    LevelUnlocked (0), EmptySocketRune (1), and UncutGemReady (2) stay at the head of smart_stash.alerts
        let mut prio_ledger = CharacterLedger::new("alert-priority");
        for idx in 0..7 {
            prio_ledger.held_items.push(EvaluatedDrop {
                id: format!("held-upg-{idx}"),
                item: CapturedStashItem {
                    id: format!("held-upg-{idx}"),
                    category: "equipment".to_string(),
                    slot: GearSlot::Ring1,
                    item_class: "Rings".to_string(),
                    rarity: ItemRarity::Rare,
                    name: format!("Upgrade Ring {idx}"),
                    base_type: "Topaz Ring".to_string(),
                    item_level: Some(30),
                    quality: None,
                    sockets: None,
                    requirements: vec!["Level 25".to_string()],
                    implicits: Vec::new(),
                    explicits: Vec::new(),
                    runes_and_enchants: Vec::new(),
                    raw_text: None,
                    source: DataSource::Clipboard,
                    captured_at: now,
                },
                verdict: DropVerdict::Upgrade,
                score: 80 + idx as u8,
                headline: format!("Upgrade #{idx}"),
                comparison: Vec::new(),
                reasoning: String::new(),
                equipped_item_name: None,
                evaluated_by: "test".to_string(),
                evaluated_at: now,
                from_cache: false,
                stash_tag: None,
                required_level: Some(25),
                audit_action: None,
                audit_note: None,
            });
        }
        // Append LevelUnlocked item AFTER the 7 ReadyUpgrade items
        prio_ledger.held_items.push(EvaluatedDrop {
            id: "held-unlock-34".to_string(),
            item: CapturedStashItem {
                id: "held-unlock-34".to_string(),
                category: "equipment".to_string(),
                slot: GearSlot::Amulet,
                item_class: "Amulets".to_string(),
                rarity: ItemRarity::Rare,
                name: "Aurora Amulet".to_string(),
                base_type: "Jade Amulet".to_string(),
                item_level: Some(36),
                quality: None,
                sockets: None,
                requirements: vec!["Level 34".to_string()],
                implicits: Vec::new(),
                explicits: Vec::new(),
                runes_and_enchants: Vec::new(),
                raw_text: None,
                source: DataSource::Clipboard,
                captured_at: now,
            },
            verdict: DropVerdict::Keep,
            score: 75,
            headline: "Stored amulet".to_string(),
            comparison: Vec::new(),
            reasoning: String::new(),
            equipped_item_name: None,
            evaluated_by: "test".to_string(),
            evaluated_at: now,
            from_cache: false,
            stash_tag: None,
            required_level: Some(34),
            audit_action: None,
            audit_note: None,
        });

        prio_ledger.smart_stash.items = vec![
            StashStackItem {
                id: "sock:storm-rune".to_string(),
                drawer: StashDrawer::Socketables,
                name: "Storm Rune".to_string(),
                canonical_en: "Storm Rune".to_string(),
                kind: "rune".to_string(),
                quantity: 2,
                level: None,
                effect: "+12% Lightning Res".to_string(),
                mods: Vec::new(),
                stash_tag: None,
                source: DataSource::Clipboard,
                updated_at: now,
            },
            StashStackItem {
                id: "gem:uncut-skill-gem:lv10".to_string(),
                drawer: StashDrawer::Gems,
                name: "Uncut Skill Gem".to_string(),
                canonical_en: "Uncut Skill Gem".to_string(),
                kind: "uncut_skill".to_string(),
                quantity: 1,
                level: Some(10),
                effect: "Engrave or upgrade a matching gem".to_string(),
                mods: Vec::new(),
                stash_tag: None,
                source: DataSource::Clipboard,
                updated_at: now,
            },
        ];

        let mut prio_snap = LiveCharacterSnapshot::default();
        prio_snap.character.level = Some(34);
        let empty_sock_helm = parse_poe2_clipboard_item(
            "Item Class: Helmets\nRarity: Rare\nStorm Helm\nCultist Crown\n--------\nSockets: S\n--------\nItem Level: 30\n--------\n+20% to Fire Resistance\n",
            None,
        )
        .unwrap();
        prio_snap
            .equipped_items
            .insert("Helmet".to_string(), empty_sock_helm);
        prio_snap.captured_gems.push(CapturedGem {
            id: "gem-entangle".to_string(),
            name: "Entangle".to_string(),
            kind: "active".to_string(),
            item_class: "Skill Gems".to_string(),
            level: Some(8),
            quality: None,
            tags: Vec::new(),
            cost: None,
            cast_time: None,
            requirements: Vec::new(),
            mods: Vec::new(),
            raw_text: None,
            source: DataSource::Clipboard,
            captured_at: now,
        });

        reconcile_stash_with_snapshot(&mut prio_ledger, &prio_snap, "en", Some(33));
        assert_eq!(prio_ledger.smart_stash.alerts.len(), 6);
        assert_eq!(
            prio_ledger.smart_stash.alerts[0].kind,
            StashAlertKind::LevelUnlocked
        );
        assert_eq!(
            prio_ledger.smart_stash.alerts[1].kind,
            StashAlertKind::EmptySocketRune
        );
        assert_eq!(
            prio_ledger.smart_stash.alerts[2].kind,
            StashAlertKind::UncutGemReady
        );
        assert_eq!(
            prio_ledger.smart_stash.alerts[3].kind,
            StashAlertKind::ReadyUpgrade
        );
        assert_eq!(
            prio_ledger.smart_stash.alerts[3].item_id.as_deref(),
            Some("held-upg-0"),
            "stable sort must preserve original relative order among ReadyUpgrade alerts"
        );
        assert_eq!(
            prio_ledger.smart_stash.alerts[4].item_id.as_deref(),
            Some("held-upg-1")
        );
        assert_eq!(
            prio_ledger.smart_stash.alerts[5].item_id.as_deref(),
            Some("held-upg-2")
        );

        // 4. Catalysts, unlisted Soul Cores, and explicit socketable kinds always canonicalize into Socketables ('sock:...')
        let vision_catalyst = canonicalize_stash_stack_fields(
            StashDrawer::Currency,
            "Flesh Catalyst",
            Some("Flesh Catalyst"),
            Some("catalyst"),
            None,
            None,
            "en",
        );
        assert_eq!(vision_catalyst.drawer, StashDrawer::Socketables);
        assert_eq!(vision_catalyst.kind, "catalyst");
        assert_eq!(vision_catalyst.id, "sock:flesh-catalyst");

        let pt_catalyst = canonicalize_stash_stack_fields(
            StashDrawer::Currency,
            "Catalisador de Carne",
            None,
            None,
            None,
            None,
            "pt-BR",
        );
        assert_eq!(pt_catalyst.drawer, StashDrawer::Socketables);
        assert_eq!(pt_catalyst.kind, "catalyst");
        assert_eq!(pt_catalyst.id, "sock:catalisador-de-carne");

        let unlisted_sc = canonicalize_stash_stack_fields(
            StashDrawer::Currency,
            "Soul Core of Citaqualotl",
            None,
            Some("currency"),
            None,
            None,
            "en",
        );
        assert_eq!(unlisted_sc.drawer, StashDrawer::Socketables);
        assert_eq!(unlisted_sc.kind, "soul_core");
        assert_eq!(unlisted_sc.id, "sock:soul-core-of-citaqualotl");

        let unlisted_sc_pt = canonicalize_stash_stack_fields(
            StashDrawer::Currency,
            "Núcleo de Alma de Citaqualotl",
            None,
            None,
            None,
            None,
            "pt-BR",
        );
        assert_eq!(unlisted_sc_pt.drawer, StashDrawer::Socketables);
        assert_eq!(unlisted_sc_pt.kind, "soul_core");
        assert_eq!(unlisted_sc_pt.id, "sock:nucleo-de-alma-de-citaqualotl");

        let explicit_rune = canonicalize_stash_stack_fields(
            StashDrawer::Currency,
            "Greater Rune of Leadership",
            None,
            Some("rune"),
            None,
            None,
            "en",
        );
        assert_eq!(explicit_rune.drawer, StashDrawer::Socketables);
        assert_eq!(explicit_rune.kind, "rune");
        assert_eq!(explicit_rune.id, "sock:greater-rune-of-leadership");

        // Defense-in-depth: even a raw Currency-drawer catalyst item in Vision Scan must not prune Currency Orbs
        let mut defense_stash = SmartStash::default();
        defense_stash.items.push(StashStackItem {
            id: "curr:exalted-orb".to_string(),
            drawer: StashDrawer::Currency,
            name: "Exalted Orb".to_string(),
            canonical_en: "Exalted Orb".to_string(),
            kind: "currency".to_string(),
            quantity: 10,
            level: None,
            effect: String::new(),
            mods: Vec::new(),
            stash_tag: None,
            source: DataSource::ScreenVision,
            updated_at: now,
        });
        merge_vision_stash_scan(
            &mut defense_stash,
            vec![StashStackItem {
                id: "curr:flesh-catalyst".to_string(),
                drawer: StashDrawer::Currency,
                name: "Flesh Catalyst".to_string(),
                canonical_en: "Flesh Catalyst".to_string(),
                kind: "catalyst".to_string(),
                quantity: 4,
                level: None,
                effect: String::new(),
                mods: Vec::new(),
                stash_tag: None,
                source: DataSource::ScreenVision,
                updated_at: now,
            }],
            Some(StashDrawer::Currency),
        );
        assert!(
            defense_stash
                .items
                .iter()
                .any(|i| i.id == "curr:exalted-orb" && i.quantity == 10),
            "Currency-drawer catalyst scan must not prune Vision-scanned Currency Orbs"
        );
    }

    #[tokio::test]
    async fn triage_stash_button_routes_equipment_to_held_and_consumables_to_smart_stash() {
        use crate::ledger::{push_triage_drop, DropVerdict, EvaluatedDrop};
        use crate::models::{CapturedStashItem, DataSource};
        use crate::stash::StashDrawer;
        use chrono::Utc;

        let dir = tempdir().unwrap();
        let paths = DiscoveredPaths {
            snapshot_file_path: dir
                .path()
                .join("live-character.json")
                .to_string_lossy()
                .to_string(),
            os: "linux".to_string(),
            ..Default::default()
        };
        let mut snap = LiveCharacterSnapshot::default();
        snap.character.character_name = Some("JoaoPster".to_string());
        let state = CoreState::new(
            snap,
            paths,
            "http://127.0.0.1:48721".to_string(),
            "loopback".to_string(),
        );
        let app = build_router(state.clone());

        let now = Utc::now();
        {
            let mut store = state.ledger_store.write().await;
            let ledger = store.get_or_create_mut("JoaoPster");
            push_triage_drop(
                ledger,
                EvaluatedDrop {
                    id: "ev-orb".to_string(),
                    item: CapturedStashItem {
                        id: "it-orb".to_string(),
                        category: "currency".to_string(),
                        slot: GearSlot::Unknown,
                        item_class: "Stackable Currency".to_string(),
                        rarity: ItemRarity::Currency,
                        name: "Orbe Exaltado".to_string(),
                        base_type: "Orbe Exaltado".to_string(),
                        item_level: None,
                        quality: None,
                        sockets: None,
                        requirements: Vec::new(),
                        implicits: Vec::new(),
                        explicits: vec!["Melhora um item raro".to_string()],
                        runes_and_enchants: Vec::new(),
                        raw_text: Some(
                            "Classe do Item: Moeda Empilhável\nRaridade: Moeda\nOrbe Exaltado\n--------\nTamanho da Pilha: 2/20\n--------\nMelhora um item raro".to_string(),
                        ),
                        source: DataSource::Clipboard,
                        captured_at: now,
                    },
                    verdict: DropVerdict::Keep,
                    score: 90,
                    headline: "Guarde para craft".to_string(),
                    comparison: Vec::new(),
                    reasoning: "Moeda valiosa".to_string(),
                    equipped_item_name: None,
                    evaluated_by: "Test".to_string(),
                    evaluated_at: now,
                    from_cache: false,
                    stash_tag: None,
                    required_level: None,
                    audit_action: None,
                    audit_note: None,
                },
            );
            push_triage_drop(
                ledger,
                EvaluatedDrop {
                    id: "ev-ring".to_string(),
                    item: CapturedStashItem {
                        id: "it-ring".to_string(),
                        category: "equipment".to_string(),
                        slot: GearSlot::Ring1,
                        item_class: "Rings".to_string(),
                        rarity: ItemRarity::Rare,
                        name: "Anel de Rubi".to_string(),
                        base_type: "Ruby Ring".to_string(),
                        item_level: Some(34),
                        quality: None,
                        sockets: None,
                        requirements: vec!["Level 34".to_string()],
                        implicits: Vec::new(),
                        explicits: vec!["+40 to maximum Life".to_string()],
                        runes_and_enchants: Vec::new(),
                        raw_text: None,
                        source: DataSource::Clipboard,
                        captured_at: now,
                    },
                    verdict: DropVerdict::Upgrade,
                    score: 88,
                    headline: "Upgrade de Anel".to_string(),
                    comparison: vec!["+40 Life".to_string()],
                    reasoning: "Mais vida".to_string(),
                    equipped_item_name: None,
                    evaluated_by: "Test".to_string(),
                    evaluated_at: now,
                    from_cache: false,
                    stash_tag: None,
                    required_level: Some(34),
                    audit_action: None,
                    audit_note: None,
                },
            );
        }

        // Clicking `Baú` on the Exalted Orb routes it to Smart Stash Currency drawer (NOT held_items)
        let req_orb = Request::builder()
            .method("POST")
            .uri("/api/ledger/triage/ev-orb/hold")
            .header("host", "127.0.0.1:48721")
            .header("origin", "http://127.0.0.1:1420")
            .header("content-type", "application/json")
            .body(Body::from("{}"))
            .unwrap();
        let resp = tower::ServiceExt::oneshot(app.clone(), req_orb)
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        // Clicking `Baú` on the Ring routes it to held_items (`Baú → Equipamentos`)
        let req_ring = Request::builder()
            .method("POST")
            .uri("/api/ledger/triage/ev-ring/hold")
            .header("host", "127.0.0.1:48721")
            .header("origin", "http://127.0.0.1:1420")
            .header("content-type", "application/json")
            .body(Body::from("{}"))
            .unwrap();
        let resp = tower::ServiceExt::oneshot(app, req_ring).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        let after = state.active_ledger().await;
        assert!(after.triage_items.is_empty());
        assert_eq!(after.held_items.len(), 1);
        assert_eq!(after.held_items[0].item.name, "Anel de Rubi");
        let orb = after
            .smart_stash
            .items
            .iter()
            .find(|i| i.canonical_en == "Exalted Orb")
            .expect("Exalted Orb must land in Smart Stash Currency drawer");
        assert_eq!(orb.drawer, StashDrawer::Currency);
        assert_eq!(orb.quantity, 2);
    }
}
