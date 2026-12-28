//! How a skirmish starts.

use rts_ai::{BotDifficulty, BotManager, BotProfile};
use rts_sim::{MatchConfig, UnitKind, World};

/// Settings of a match of one human against bots, on the default map.
pub fn skirmish_config(
    seed: u64,
    player_count: u8,
    team_count: u8,
    map_width: u16,
    map_height: u16,
    ai_difficulty: u8,
) -> MatchConfig {
    let mut config = MatchConfig::symmetric_sized(
        seed,
        player_count,
        team_count,
        map_width as u32,
        map_height as u32,
    );
    config.ai_income_multiplier = rts_sim::ai_income_multiplier_for_difficulty(ai_difficulty);
    config
}

/// One bot for each AI player. `specs` names them in order, starting over when it ends. Without a
/// known name it is the default bot. All follow their first plan.
pub fn make_bots(config: &MatchConfig, specs: &[String], ai_difficulty: u8) -> BotManager {
    let mut names = specs.iter().cycle();
    let slots: Vec<(u8, u8, bool, BotProfile)> = config
        .players
        .iter()
        .map(|p| {
            let name = if p.is_ai { names.next() } else { None };
            let profile = name.and_then(|name| BotProfile::from_id(name.trim()));
            (p.player_id, p.team_id, p.is_ai, profile.unwrap_or_default())
        })
        .collect();
    let difficulty = BotDifficulty::from_u8(ai_difficulty);
    BotManager::for_world_players_with_profiles(&slots, difficulty, false)
}

/// Repeats the plans of a recorded match. Bots of old records followed their first plan.
pub fn follow_plans(bots: &mut BotManager, specs: &[String]) {
    for (bot, spec) in bots.bots.iter_mut().zip(specs.iter().cycle()) {
        bot.follow_spec(spec);
    }
}

/// Selects the local player's starting Engineer.
pub fn select_starting_engineer(world: &mut World) {
    let local_pid = world.local_player_id;
    let engineer = (0..world.units.len()).find(|&i| {
        world.units.owner[i] == local_pid && world.units.kind[i] == UnitKind::Engineer as u8
    });
    if let Some(i) = engineer {
        world.select_entity_ids(local_pid, &[world.units.ids[i]]);
    }
}
