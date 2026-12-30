//! Unified binary save-game format (`OASV` v1) shared by general Save/Load and
//! offline skirmish 30-second Rewind snapshots.

use rts_ai::{BotDifficulty, BotManager, BotManagerState};
use rts_sim::{compress_envelope_fast, decompress_envelope, World, WorldCheckpoint};
use serde::{Deserialize, Serialize};

use crate::Inputs;

pub const SAVE_MAGIC: &[u8; 4] = b"OASV";
pub const SAVE_VERSION: u16 = 1;
pub const SAVE_SCHEMA_VERSION: u16 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveMeta {
    pub mode: String,
    pub tick: u32,
    pub human_player_id: u8,
    pub difficulty: BotDifficulty,
    #[serde(default)]
    pub schema_version: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_id: Option<String>,
    #[serde(default)]
    pub was_rewound: bool,
    #[serde(default)]
    pub was_restored: bool,
    #[serde(default)]
    pub cheats_allowed: bool,
    #[serde(default)]
    pub map_seed: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_state_bytes: Option<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_setup_json: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveGame {
    pub version: u16,
    pub meta: SaveMeta,
    pub world: WorldCheckpoint,
    pub bots: BotManagerState,
    #[serde(default)]
    pub inputs: Inputs,
    #[serde(default)]
    pub ui_state_json: String,
}

impl SaveGame {
    pub fn capture(
        world: &World,
        bots: &BotManager,
        inputs: Inputs,
        mut meta: SaveMeta,
        ui_state_json: String,
    ) -> Result<Self, String> {
        if meta.schema_version == 0 {
            meta.schema_version = SAVE_SCHEMA_VERSION;
        }
        Ok(Self {
            version: SAVE_VERSION,
            meta,
            world: world.to_checkpoint_struct(),
            bots: bots.to_state()?,
            inputs,
            ui_state_json,
        })
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        let json = serde_json::to_vec(self)
            .map_err(|e| format!("failed to encode save game JSON: {e}"))?;
        compress_envelope_fast(SAVE_MAGIC, SAVE_VERSION, &json)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let raw = decompress_envelope(bytes, SAVE_MAGIC, SAVE_VERSION)?;
        let save: Self = serde_json::from_slice(&raw)
            .map_err(|e| format!("failed to decode save game JSON: {e}"))?;
        if save.version != SAVE_VERSION {
            return Err(format!(
                "unsupported save game version {} (expected {SAVE_VERSION})",
                save.version
            ));
        }
        if save.meta.schema_version != 0 && save.meta.schema_version != SAVE_SCHEMA_VERSION {
            return Err(format!(
                "incompatible save schema version {} (expected {SAVE_SCHEMA_VERSION})",
                save.meta.schema_version
            ));
        }
        Ok(save)
    }

    pub fn into_runtime(self) -> Result<(World, BotManager, Inputs, SaveMeta, String), String> {
        let world = World::try_from_checkpoint_struct(self.world)?;
        let bots = BotManager::from_state(self.bots)?;
        Ok((world, bots, self.inputs, self.meta, self.ui_state_json))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{make_bots, skirmish_config};
    use rts_sim::types::{BuildingKind, MapPingKind, UnitKind, BLDG_FLAG_ALIVE};
    use rts_sim::PlayerCommand;

    fn gameplay_digest(w: &World) -> Vec<(&'static str, u64)> {
        w.state_digest()
            .into_iter()
            .filter(|(k, _)| *k != "telemetry")
            .collect()
    }

    #[test]
    fn save_game_roundtrip_1v1_and_2v2_determinism() {
        for (players, teams, seed) in [(2u8, 2u8, 42u64), (4u8, 2u8, 77u64)] {
            let mut cfg = skirmish_config(seed, players, teams, 256, 256, 2);
            cfg.passive_income_per_sec = 30.0;
            let mut w1 = World::new_match(cfg.clone());
            let mut b1 = make_bots(&cfg, &[], 2);
            w1.cheats_allowed = true;
            w1.run_console_command("credits 5000").unwrap();
            w1.run_console_command("fow visible").unwrap();

            // Place a Barracks, queue a unit, and assign a custom rally point for player 0.
            let eng = (0..w1.units.len())
                .find(|&i| w1.units.owner[i] == 0 && w1.units.kind[i] == UnitKind::Engineer as u8)
                .unwrap();
            let (ex, ez) = (w1.units.pos_x[eng], w1.units.pos_z[eng]);
            let bldg_id = w1.spawn_match_building(BuildingKind::Barracks, 0, 0, ex + 5.0, ez, 1.0);
            w1.apply_player_command(PlayerCommand::QueueUnit {
                player_id: 0,
                building_id: bldg_id,
                kind: UnitKind::Infantry,
            });
            w1.apply_player_command(PlayerCommand::SetRally {
                player_id: 0,
                building_id: bldg_id,
                x: ex + 18.0,
                z: ez + 9.0,
            });
            assert!(w1.call_artillery(0, ex + 25.0, ez + 12.0));
            assert!(w1.call_smoke(0, ex + 15.0, ez + 6.0));
            w1.push_map_ping(0, MapPingKind::Attack, ex + 20.0, ez + 10.0);

            for _ in 0..140 {
                b1.step_world(&mut w1);
                w1.step();
            }

            let ui_json =
                r#"{"version":1,"camera":{"targetX":12.5,"targetZ":34.25,"frustumHalfH":22}}"#;
            let meta = SaveMeta {
                mode: "skirmish".to_string(),
                tick: w1.tick,
                human_player_id: 0,
                difficulty: BotDifficulty::Hard,
                schema_version: SAVE_SCHEMA_VERSION,
                build_id: None,
                was_rewound: false,
                was_restored: false,
                cheats_allowed: true,
                map_seed: 0,
                initial_state_bytes: None,
                initial_setup_json: Some(r#"{"kind":"skirmish"}"#.to_string()),
            };
            let save = SaveGame::capture(
                &w1,
                &b1,
                Inputs::default(),
                meta.clone(),
                ui_json.to_string(),
            )
            .expect("capture");
            let bytes = save.to_bytes().expect("to_bytes");
            let restored = SaveGame::from_bytes(&bytes).expect("from_bytes");
            let (mut w2, mut b2, _inputs, rmeta, rui) =
                restored.into_runtime().expect("into_runtime");

            assert_eq!(rmeta, meta);
            assert_eq!(rui, ui_json);
            let bi = w2
                .buildings
                .ids
                .iter()
                .position(|&id| id == bldg_id)
                .unwrap();
            assert_ne!(w2.buildings.flags[bi] & BLDG_FLAG_ALIVE, 0);
            assert!(w2.buildings.queue[bi].has_custom_rally);
            assert_eq!(gameplay_digest(&w1), gameplay_digest(&w2));

            for _ in 0..150 {
                b1.step_world(&mut w1);
                b2.step_world(&mut w2);
                w1.step();
                w2.step();
                assert_eq!(
                    w1.fx_digest(),
                    w2.fx_digest(),
                    "players={players} tick={}",
                    w1.tick
                );
                assert_eq!(
                    b1.take_thoughts(),
                    b2.take_thoughts(),
                    "players={players} thoughts tick={}",
                    w1.tick
                );
            }
            assert_eq!(
                gameplay_digest(&w1),
                gameplay_digest(&w2),
                "players={players} digest"
            );
        }
    }

    #[test]
    fn save_game_mid_action_subsystems_and_throttles_exact_restore() {
        let mut cfg = skirmish_config(88, 2, 2, 256, 256, 2);
        cfg.passive_income_per_sec = 20.0;
        let mut w1 = World::new_match(cfg.clone());
        let mut b1 = make_bots(&cfg, &[], 2);
        w1.cheats_allowed = true;
        w1.run_console_command("set economy.passive_income 35")
            .unwrap();
        w1.run_console_command("credits 9000").unwrap();
        w1.run_console_command("fow visible").unwrap();

        let eng_i = (0..w1.units.len())
            .find(|&i| w1.units.owner[i] == 0 && w1.units.kind[i] == UnitKind::Engineer as u8)
            .unwrap();
        let (ex, ez) = (w1.units.pos_x[eng_i], w1.units.pos_z[eng_i]);

        // 1. Call smoke first so it reaches mid-barrage & spawns clouds while artillery counts down.
        assert!(w1.call_smoke(0, ex + 14.0, ez + 5.0));
        for _ in 0..126 {
            b1.step_world(&mut w1);
            w1.step();
        }
        assert!(w1.call_artillery(0, ex + 25.0, ez + 12.0));

        // 2. Complete Barracks with 10 queued units (>8 HUD packing) & custom rally right before save.
        let barracks_id = w1.spawn_match_building(BuildingKind::Barracks, 0, 0, ex + 5.0, ez, 1.0);
        for _ in 0..10 {
            w1.apply_player_command(PlayerCommand::QueueUnit {
                player_id: 0,
                building_id: barracks_id,
                kind: UnitKind::Infantry,
            });
        }
        w1.apply_player_command(PlayerCommand::SetRally {
            player_id: 0,
            building_id: barracks_id,
            x: ex + 22.0,
            z: ez + 11.0,
        });

        // 3. Under-construction Barracks with assisting Engineer.
        let build_id =
            w1.spawn_match_building(BuildingKind::Barracks, 0, 0, ex - 6.0, ez + 4.0, 0.3);
        let eng2 = w1.spawn_match_unit(UnitKind::Engineer, 0, 0, ex - 4.0, ez + 4.0, 0.0);
        w1.apply_player_command(PlayerCommand::RepairOrAssist {
            player_id: 0,
            engineer_ids: vec![eng2],
            building_id: build_id,
            shift_queue: false,
        });

        // 4. Factory + damaged Tank docking for repair; Helipad + Helicopter reloading; airlift transport.
        let factory_id =
            w1.spawn_match_building(BuildingKind::Factory, 0, 0, ex + 12.0, ez - 4.0, 1.0);
        let tank = w1.spawn_match_unit(UnitKind::Tank, 0, 0, ex + 10.0, ez - 2.0, 0.0);
        let ti = w1.units.index_of(tank).unwrap();
        w1.units.hp[ti] *= 0.5;
        w1.apply_player_command(PlayerCommand::RepairAtBuilding {
            player_id: 0,
            unit_ids: vec![tank],
            building_id: factory_id,
            shift_queue: false,
        });

        let pad_id = w1.spawn_match_building(BuildingKind::Helipad, 0, 0, ex + 5.0, ez - 10.0, 1.0);
        let heli_reload = w1.spawn_match_unit(UnitKind::Helicopter, 0, 0, ex + 5.0, ez - 8.0, 0.0);
        let hi = w1.units.index_of(heli_reload).unwrap();
        w1.units.rocket_count[hi] = 0;
        w1.apply_player_command(PlayerCommand::HelipadReload {
            player_id: 0,
            heli_ids: vec![heli_reload],
            helipad_id: pad_id,
            shift_queue: false,
        });

        let heli_trans = w1.spawn_match_unit(UnitKind::Helicopter, 0, 0, ex - 2.0, ez - 8.0, 0.0);
        let inf_pass = w1.spawn_match_unit(UnitKind::Infantry, 0, 0, ex - 2.0, ez - 7.0, 0.0);
        w1.apply_player_command(PlayerCommand::LoadTransport {
            player_id: 0,
            unit_ids: vec![heli_trans, inf_pass],
            target_id: heli_trans,
            shift_queue: false,
        });

        // 5. Garrisoned civilian building + shift-queued multi-waypoint chain.
        if let Some(civ_bi) = (0..w1.buildings.len())
            .find(|&i| BuildingKind::from_u8(w1.buildings.kind[i]).is_some_and(|k| k.is_civilian()))
        {
            let civ_id = w1.buildings.ids[civ_bi];
            let (cx, cz) = (w1.buildings.pos_x[civ_bi], w1.buildings.pos_z[civ_bi]);
            let inf_g = w1.spawn_match_unit(UnitKind::Infantry, 0, 0, cx + 1.5, cz, 0.0);
            w1.apply_player_command(PlayerCommand::Garrison {
                player_id: 0,
                unit_ids: vec![inf_g],
                building_id: civ_id,
                shift_queue: false,
            });
        }
        let scout = w1.spawn_match_unit(UnitKind::Infantry, 0, 0, ex + 2.0, ez + 2.0, 0.0);
        w1.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![scout],
            x: ex + 12.0,
            z: ez + 8.0,
            shift_queue: false,
        });
        w1.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![scout],
            x: ex + 22.0,
            z: ez + 16.0,
            shift_queue: true,
        });
        for _ in 0..8 {
            b1.step_world(&mut w1);
            w1.step();
        }
        // Arm map ping throttle right before save.
        assert!(w1.push_map_ping(0, MapPingKind::Defend, ex + 18.0, ez + 9.0));

        let bi_orig = w1.buildings.index_of(barracks_id).unwrap();
        assert_eq!(w1.buildings.queue[bi_orig].items.len(), 10);
        assert!(w1.buildings.queue[bi_orig].progress_sec > 0.0);
        assert!(w1.buildings.queue[bi_orig].has_custom_rally);

        let meta = SaveMeta {
            mode: "skirmish".to_string(),
            tick: w1.tick,
            human_player_id: 0,
            difficulty: BotDifficulty::Hard,
            schema_version: SAVE_SCHEMA_VERSION,
            build_id: None,
            was_rewound: false,
            was_restored: false,
            cheats_allowed: true,
            map_seed: 0,
            initial_state_bytes: None,
            initial_setup_json: None,
        };
        let bytes = SaveGame::capture(&w1, &b1, Inputs::default(), meta, "{}".to_string())
            .expect("capture")
            .to_bytes()
            .expect("to_bytes");
        let (mut w2, mut b2, _, _, _) = SaveGame::from_bytes(&bytes)
            .expect("from_bytes")
            .into_runtime()
            .expect("into_runtime");

        assert!((w2.vars.economy.passive_income - 35.0).abs() < 1e-4);
        let bi_rest = w2.buildings.index_of(barracks_id).unwrap();
        assert_eq!(
            w2.buildings.queue[bi_rest].items.len(),
            w1.buildings.queue[bi_orig].items.len()
        );
        assert!(w2.buildings.queue[bi_rest].has_custom_rally);

        // Ping rate-limit throttle must match identically immediately after load.
        let p1 = w1.push_map_ping(0, MapPingKind::Attack, ex + 19.0, ez + 9.0);
        let p2 = w2.push_map_ping(0, MapPingKind::Attack, ex + 19.0, ez + 9.0);
        assert_eq!(p1, p2, "map ping throttle must survive save/load");
        assert!(!p2, "ping should still be throttled right after load");

        for _ in 0..180 {
            b1.step_world(&mut w1);
            b2.step_world(&mut w2);
            w1.step();
            w2.step();
            assert_eq!(w1.fx_digest(), w2.fx_digest(), "fx tick={}", w1.tick);
            assert_eq!(
                b1.take_thoughts(),
                b2.take_thoughts(),
                "thoughts tick={}",
                w1.tick
            );
        }
        assert_eq!(w1.state_hash(), w2.state_hash());
        assert_eq!(gameplay_digest(&w1), gameplay_digest(&w2));
    }

    #[test]
    fn malformed_save_bytes_return_err() {
        assert!(SaveGame::from_bytes(&[]).is_err());
        assert!(SaveGame::from_bytes(b"OAST").is_err());
        assert!(SaveGame::from_bytes(b"OASV\x01\x00\x00\x00").is_err());
        let mut garbage = b"OASV".to_vec();
        garbage.extend_from_slice(&[99u8; 64]);
        assert!(SaveGame::from_bytes(&garbage).is_err());

        // Truncated compressed payload fails decompression cleanly.
        let cfg = skirmish_config(42, 2, 2, 128, 128, 1);
        let w = World::new_match(cfg.clone());
        let b = make_bots(&cfg, &[], 1);
        let meta = SaveMeta {
            mode: "skirmish".to_string(),
            tick: w.tick,
            human_player_id: 0,
            difficulty: BotDifficulty::Normal,
            schema_version: SAVE_SCHEMA_VERSION,
            build_id: None,
            was_rewound: false,
            was_restored: false,
            cheats_allowed: false,
            map_seed: 42,
            initial_state_bytes: None,
            initial_setup_json: None,
        };
        let save = SaveGame::capture(&w, &b, Inputs::default(), meta, "{}".to_string()).unwrap();
        let valid_bytes = save.to_bytes().unwrap();
        assert!(SaveGame::from_bytes(&valid_bytes[..valid_bytes.len() / 2]).is_err());

        // Corrupted raw JSON body fails JSON decode.
        let bad_json = b"{not valid json";
        let mut env_bad_json = Vec::new();
        env_bad_json.extend_from_slice(SAVE_MAGIC);
        env_bad_json.extend_from_slice(&SAVE_VERSION.to_le_bytes());
        env_bad_json.extend_from_slice(&0u16.to_le_bytes()); // CODEC_RAW
        env_bad_json.extend_from_slice(&(bad_json.len() as u32).to_le_bytes());
        env_bad_json.extend_from_slice(bad_json);
        assert!(SaveGame::from_bytes(&env_bad_json).is_err());

        // Mismatched SoA column length in buildings fails validation instead of panicking.
        let mut bad_col = save.clone();
        bad_col.world.buildings.hp.pop();
        let bad_col_bytes = bad_col.to_bytes().unwrap();
        let parsed = SaveGame::from_bytes(&bad_col_bytes).unwrap();
        assert!(parsed.into_runtime().is_err());

        // Bogus terrain dimensions fail validation instead of panicking or OOMing.
        let mut bad_dim = save.clone();
        bad_dim.world.terrain.width = 999_999;
        let bad_dim_bytes = bad_dim.to_bytes().unwrap();
        let parsed_dim = SaveGame::from_bytes(&bad_dim_bytes).unwrap();
        assert!(parsed_dim.into_runtime().is_err());

        // Mismatched terrain.heights length fails validation.
        let mut bad_heights = save;
        bad_heights.world.terrain.heights.pop();
        let bad_heights_bytes = bad_heights.to_bytes().unwrap();
        let parsed_h = SaveGame::from_bytes(&bad_heights_bytes).unwrap();
        assert!(parsed_h.into_runtime().is_err());
    }

    #[test]
    fn incompatible_schema_versions_return_clear_errors() {
        let cfg = skirmish_config(7, 2, 2, 128, 128, 1);
        let w = World::new_match(cfg.clone());
        let b = make_bots(&cfg, &[], 1);
        let meta = SaveMeta {
            mode: "skirmish".to_string(),
            tick: w.tick,
            human_player_id: 0,
            difficulty: BotDifficulty::Normal,
            schema_version: SAVE_SCHEMA_VERSION,
            build_id: None,
            was_rewound: false,
            was_restored: false,
            cheats_allowed: false,
            map_seed: 7,
            initial_state_bytes: None,
            initial_setup_json: None,
        };
        let save = SaveGame::capture(&w, &b, Inputs::default(), meta, "{}".to_string()).unwrap();

        let mut bad_meta = save.clone();
        bad_meta.meta.schema_version = SAVE_SCHEMA_VERSION + 1;
        let err = SaveGame::from_bytes(&bad_meta.to_bytes().unwrap()).unwrap_err();
        assert!(err.contains("incompatible save schema version"), "{err}");

        let mut bad_bot_schema = save;
        bad_bot_schema.bots.schema_version = rts_ai::BOT_STATE_SCHEMA_VERSION + 1;
        let parsed = SaveGame::from_bytes(&bad_bot_schema.to_bytes().unwrap()).unwrap();
        let bot_err = parsed.into_runtime().unwrap_err();
        assert!(
            bot_err.contains("incompatible bot state schema version"),
            "{bot_err}"
        );
    }

    #[test]
    fn mid_battle_2v2_fork_soak_matches_uninterrupted_run() {
        let cfg = skirmish_config(2026, 4, 2, 256, 256, 2);
        let profiles: Vec<String> = ["carbon_med", "opus_med", "neon_high", "helium_high"]
            .into_iter()
            .map(str::to_string)
            .collect();
        let mut w1 = World::new_match(cfg.clone());
        let mut b1 = make_bots(&cfg, &profiles, 2);
        let mut saw_damage_or_loss = false;
        let initial_bldgs = w1.buildings.len();
        for tick in 0..1200 {
            b1.step_world(&mut w1);
            w1.step();
            if !saw_damage_or_loss
                && (w1.buildings.len() != initial_bldgs
                    || (0..w1.buildings.len()).any(|i| w1.buildings.hp[i] < w1.buildings.max_hp[i]))
            {
                saw_damage_or_loss = true;
            } else if saw_damage_or_loss && tick >= 200 {
                break;
            }
        }
        let meta = SaveMeta {
            mode: "skirmish".to_string(),
            tick: w1.tick,
            human_player_id: 0,
            difficulty: BotDifficulty::Hard,
            schema_version: SAVE_SCHEMA_VERSION,
            build_id: None,
            was_rewound: false,
            was_restored: false,
            cheats_allowed: false,
            map_seed: 2026,
            initial_state_bytes: None,
            initial_setup_json: None,
        };
        let bytes = SaveGame::capture(&w1, &b1, Inputs::default(), meta, "{}".to_string())
            .expect("capture fork")
            .to_bytes()
            .expect("encode fork");
        let (mut w2, mut b2, _, _, _) = SaveGame::from_bytes(&bytes)
            .expect("decode fork")
            .into_runtime()
            .expect("restore fork");

        for _ in 0..600 {
            b1.step_world(&mut w1);
            b2.step_world(&mut w2);
            w1.step();
            w2.step();
            assert_eq!(w1.fx_digest(), w2.fx_digest(), "fx tick={}", w1.tick);
            assert_eq!(
                b1.take_thoughts(),
                b2.take_thoughts(),
                "thoughts tick={}",
                w1.tick
            );
            assert_eq!(w1.state_hash(), w2.state_hash(), "hash tick={}", w1.tick);
            assert_eq!(
                gameplay_digest(&w1),
                gameplay_digest(&w2),
                "digest tick={}",
                w1.tick
            );
        }
    }

    #[test]
    fn layered_save_blob_mutations_always_return_err() {
        let cfg = skirmish_config(55, 2, 2, 128, 128, 1);
        let mut w = World::new_match(cfg.clone());
        let b = make_bots(&cfg, &[], 1);
        w.cheats_allowed = true;
        w.run_console_command("credits 5000").unwrap();
        let eng_i = (0..w.units.len())
            .find(|&i| w.units.owner[i] == 0 && w.units.kind[i] == UnitKind::Engineer as u8)
            .unwrap();
        let (ex, ez) = (w.units.pos_x[eng_i], w.units.pos_z[eng_i]);
        // Ensure units, buildings, scrap, and projectiles are all non-empty.
        w.spawn_match_building(BuildingKind::Barracks, 0, 0, ex + 4.0, ez, 1.0);
        w.scrap
            .spawn(10_000, ex + 2.0, 0.0, ez + 2.0, 0.0, UnitKind::Tank, 120);
        w.projectiles.spawn_ordnance(rts_sim::ProjectileSpawn {
            x: ex,
            y: 1.0,
            z: ez,
            vx: 20.0,
            vy: 0.0,
            vz: 0.0,
            kind: rts_sim::types::ProjectileKind::TankShell,
            team: 0,
            owner: 0,
            source_id: 0,
            damage: 20.0,
            splash_radius: 2.0,
            siege_mult: 1.0,
            hits_air: false,
            max_age_sec: 2.0,
        });
        let meta = SaveMeta {
            mode: "skirmish".to_string(),
            tick: w.tick,
            human_player_id: 0,
            difficulty: BotDifficulty::Normal,
            schema_version: SAVE_SCHEMA_VERSION,
            build_id: None,
            was_rewound: false,
            was_restored: false,
            cheats_allowed: true,
            map_seed: 55,
            initial_state_bytes: None,
            initial_setup_json: Some(r#"{"kind":"skirmish"}"#.to_string()),
        };
        let save = SaveGame::capture(&w, &b, Inputs::default(), meta, "{}".to_string()).unwrap();
        assert!(!save.world.units.is_empty());
        assert!(!save.world.buildings.is_empty());
        assert!(!save.world.scrap.ids.is_empty());
        assert!(!save.world.projectiles.kind.is_empty());

        let valid_bytes = save.to_bytes().unwrap();
        // 1. Envelope header mutations: bad magic, bad version, unknown codec, oversized length.
        for mutate in [
            |v: &mut Vec<u8>| v[0] ^= 0xFF,
            |v: &mut Vec<u8>| v[4] = 99,
            |v: &mut Vec<u8>| v[6] = 77,
            |v: &mut Vec<u8>| v[8..12].copy_from_slice(&u32::MAX.to_le_bytes()),
        ] {
            let mut m = valid_bytes.clone();
            mutate(&mut m);
            assert!(SaveGame::from_bytes(&m).is_err());
        }

        // 2. Truncated compressed payload (both native zstd and deflate).
        assert!(SaveGame::from_bytes(&valid_bytes[..16]).is_err());
        let mut deflate_env = Vec::new();
        deflate_env.extend_from_slice(SAVE_MAGIC);
        deflate_env.extend_from_slice(&SAVE_VERSION.to_le_bytes());
        deflate_env.extend_from_slice(&2u16.to_le_bytes()); // CODEC_DEFLATE
        deflate_env.extend_from_slice(&1024u32.to_le_bytes());
        deflate_env.extend_from_slice(&[0x78, 0x9c, 0xab, 0x01]);
        assert!(SaveGame::from_bytes(&deflate_env).is_err());

        // 3. Invalid JSON body.
        let mut raw_env = Vec::new();
        raw_env.extend_from_slice(SAVE_MAGIC);
        raw_env.extend_from_slice(&SAVE_VERSION.to_le_bytes());
        raw_env.extend_from_slice(&0u16.to_le_bytes());
        raw_env.extend_from_slice(&10u32.to_le_bytes());
        raw_env.extend_from_slice(b"{bad json!");
        assert!(SaveGame::from_bytes(&raw_env).is_err());

        // 4. Terrain dimensions, team_count, players length mutations.
        type SaveMut = Box<dyn FnOnce(&mut SaveGame)>;
        let cases: Vec<SaveMut> = vec![
            Box::new(|s| s.world.terrain.width = 0),
            Box::new(|s| s.world.terrain.height = 0),
            Box::new(|s| s.world.terrain.width = u32::MAX),
            Box::new(|s| {
                s.world.terrain.heights.pop();
            }),
            Box::new(|s| {
                s.world.terrain.cells.pop();
            }),
            Box::new(|s| s.world.team_count = 250),
            Box::new(|s| {
                while s.world.players.len() <= rts_sim::types::MAX_PLAYERS {
                    let p = s.world.players[0].clone();
                    s.world.players.push(p);
                }
            }),
            // 5. SoA column mismatch across every entity store.
            Box::new(|s| {
                s.world.units.hp.pop();
            }),
            Box::new(|s| {
                s.world.buildings.hp.pop();
            }),
            Box::new(|s| {
                s.world.scrap.credit_value.pop();
            }),
            Box::new(|s| {
                s.world.projectiles.pos_x.pop();
            }),
        ];
        for (idx, mutate) in cases.into_iter().enumerate() {
            let mut m = save.clone();
            mutate(&mut m);
            let encoded = m.to_bytes().unwrap();
            let decoded = SaveGame::from_bytes(&encoded).unwrap();
            assert!(
                decoded.into_runtime().is_err(),
                "mutation case {idx} should have been rejected"
            );
        }
    }
}
