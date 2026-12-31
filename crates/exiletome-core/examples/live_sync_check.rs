use exiletome_core::client_log::sync_from_client_log_file;
use exiletome_core::discovery::discover_poe2_paths;
use exiletome_core::models::LiveCharacterSnapshot;
use exiletome_core::store::save_snapshot_atomic;
use std::path::Path;

fn main() {
    let paths = discover_poe2_paths();
    println!("=== Discovered PoE 2 Paths ===");
    println!("OS:                {}", paths.os);
    println!("Client.txt:        {:?}", paths.client_log_path);
    println!("BuildPlanner dir:  {:?}", paths.build_planner_dir);
    println!("Ledger JSON:       {}", paths.ledger_file_path);
    println!("AI Config JSON:    {}", paths.ai_config_path);
    println!("Snapshot JSON:     {}", paths.snapshot_file_path);

    let Some(log_path) = paths.client_log_path.as_deref() else {
        eprintln!("No Client.txt found on this machine.");
        std::process::exit(1);
    };

    let mut snap = LiveCharacterSnapshot::default();
    let matched = sync_from_client_log_file(Path::new(log_path), &mut snap)
        .expect("Failed parsing Client.txt");
    save_snapshot_atomic(Path::new(&paths.snapshot_file_path), &snap)
        .expect("Failed writing snapshot JSON");

    println!("\n=== Reconstructed Live Character (Read-Only Client.txt) ===");
    println!("Matched log events:    {matched}");
    println!("Character:             {:?}", snap.character.character_name);
    println!(
        "Class / Ascendancy:    {:?}",
        snap.character.class_or_ascendancy
    );
    println!("Level:                 {:?}", snap.character.level);
    println!("Estimated Act:         {:?}", snap.character.estimated_act);
    println!(
        "Current Scene:         {:?}",
        snap.character.current_scene_name
    );
    println!(
        "Current Area Code:     {:?}",
        snap.character.current_area_code
    );
    println!(
        "Quest Passive Rewards: +{}",
        snap.character.quest_passive_rewards
    );
    println!(
        "Respec Unallocations:  {}",
        snap.character.respec_unallocations
    );
    println!("Deaths:                {}", snap.character.deaths);
    println!("Total Passives Active: {}", snap.allocated_passives.len());

    println!("\n--- Ascendancy Nodes ---");
    for node in snap.allocated_passives.values().filter(|n| n.is_ascendancy) {
        println!("  [ASC] {} ({})", node.name, node.id);
    }
    println!("\n--- Sample Regular Passives (first 10) ---");
    for node in snap
        .allocated_passives
        .values()
        .filter(|n| !n.is_ascendancy)
        .take(10)
    {
        println!("  [NODE] {} ({})", node.name, node.id);
    }
}
