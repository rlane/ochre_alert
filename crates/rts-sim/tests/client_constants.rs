//! Generates the constants that the web client and playtests share with the simulation.
//!
//! After changing a value here or in the simulation, run
//! `UPDATE_GOLDEN=1 cargo test -p rts-sim --test client_constants` and commit the result. Without
//! `UPDATE_GOLDEN` the test fails if the committed files are out of date.
//!
//! Flags and record layouts are read from the source text, so a new `UNIT_FLAG_*` or `HUD_*`
//! constant reaches the client without editing this file. Other values are listed below.

use std::fmt::{Debug, Display, Write};
use std::path::Path;

use rts_sim::abi::{self, CommandType};
use rts_sim::combat::{HELI_ROCKET_RANGE, INF_RIFLE_RANGE, TANK_CANNON_RANGE, TANK_SHELL_GRAVITY};
use rts_sim::terrain::{BUILDING_FOREST_CLEARANCE_TILES, SAME_TEAM_BUILDING_KEEPOUT_TILES};
use rts_sim::types::*;
use rts_testkit::{assert_all_golden, check_golden};

const ABI_RS: &str = include_str!("../src/abi.rs");
const TYPES_RS: &str = include_str!("../src/types.rs");

const HEADER: &str = "\
// Generated from the Rust simulation by crates/rts-sim/tests/client_constants.rs. Do not edit.
// To update: UPDATE_GOLDEN=1 cargo test -p rts-sim --test client_constants
";

/// An enum member: name, value as written in Rust, and trailing comment.
type Member = (String, String, String);

fn pascal_case(screaming: &str) -> String {
    screaming
        .split('_')
        .map(|word| word[..1].to_string() + &word[1..].to_lowercase())
        .collect()
}

/// Reads every `pub const PREFIX_NAME: type = integer; // comment` in `source`.
fn constants(source: &str, prefix: &str) -> Vec<Member> {
    let mut members = Vec::new();
    for line in source.lines() {
        let Some(rest) = line.strip_prefix("pub const ") else {
            continue;
        };
        let Some((name, rest)) = rest.split_once(':') else {
            continue;
        };
        let Some(name) = name.strip_prefix(prefix) else {
            continue;
        };
        // Record sizes share a prefix with the record's words.
        if name.ends_with("STRIDE_WORDS") {
            continue;
        }
        let (value, comment) = rest
            .split_once(" = ")
            .and_then(|(_, v)| v.split_once(';'))
            .unwrap_or_else(|| panic!("cannot read `{line}`"));
        let value = value.replace('_', "");
        parse_int(&value).unwrap_or_else(|| panic!("not an integer literal: `{line}`"));
        members.push((pascal_case(name), value, comment.trim().to_string()));
    }
    assert!(!members.is_empty(), "no constants start with {prefix}");
    members
}

fn parse_int(value: &str) -> Option<usize> {
    match value.strip_prefix("0x") {
        Some(hex) => usize::from_str_radix(hex, 16).ok(),
        None => value.parse().ok(),
    }
}

fn flags(source: &str, prefix: &str) -> Vec<Member> {
    let mut members = vec![("None".into(), "0".into(), String::new())];
    members.extend(constants(source, prefix));
    members
}

/// The word offsets of a record, which must be exactly `0..size`.
fn words(prefix: &str, size: usize) -> Vec<Member> {
    let members = constants(ABI_RS, prefix);
    let offsets: Vec<_> = members
        .iter()
        .map(|(_, v, _)| parse_int(v).unwrap())
        .collect();
    assert_eq!(
        offsets,
        (0..size).collect::<Vec<_>>(),
        "{prefix}* must number every word once"
    );
    members
}

/// Members of a Rust enum, named by its `Debug` output.
fn variants<T: Debug>(values: impl IntoIterator<Item = T>, number: fn(&T) -> u32) -> Vec<Member> {
    values
        .into_iter()
        .map(|v| (format!("{v:?}"), number(&v).to_string(), String::new()))
        .collect()
}

fn unit_kinds() -> impl Iterator<Item = UnitKind> {
    (0..=u8::MAX).filter_map(UnitKind::from_u8)
}

fn building_kinds() -> impl Iterator<Item = BuildingKind> {
    (0..=u8::MAX).filter_map(BuildingKind::from_u8)
}

fn write_enum(out: &mut String, name: &str, members: &[Member]) {
    writeln!(out, "\nexport const enum {name} {{").unwrap();
    for (member, value, comment) in members {
        let comment = if comment.is_empty() {
            String::new()
        } else {
            format!(" {comment}")
        };
        writeln!(out, "  {member} = {value},{comment}").unwrap();
    }
    out.push_str("}\n");
}

/// Writes a `Record` with one entry per kind.
fn write_table<K: Debug, V: Display>(
    out: &mut String,
    name: &str,
    enum_name: &str,
    value_type: &str,
    kinds: impl Iterator<Item = K>,
    value: impl Fn(&K) -> V,
) {
    writeln!(
        out,
        "\nexport const {name}: Record<{enum_name}, {value_type}> = {{"
    )
    .unwrap();
    for kind in kinds {
        writeln!(out, "  [{enum_name}.{kind:?}]: {},", value(&kind)).unwrap();
    }
    out.push_str("};\n");
}

macro_rules! write_constants {
    ($out:expr, $module:ident: $($name:ident),* $(,)?) => {
        $( writeln!($out, "export const {} = {};", stringify!($name), $module::$name).unwrap(); )*
    };
    ($out:expr, $($ts_name:ident = $value:expr),* $(,)?) => {
        $( writeln!($out, "export const {} = {};", stringify!($ts_name), $value).unwrap(); )*
    };
}

fn abi_ts() -> String {
    let mut out = format!("{HEADER}\n");
    write_constants!(out, abi:
        ABI_VERSION,
        SNAPSHOT_HEADER_WORDS,
        PLAYER_HUD_WORDS,
        UNIT_STRIDE_WORDS,
        BUILDING_STRIDE_WORDS,
        SCRAP_STRIDE_WORDS,
        PROJECTILE_STRIDE_WORDS,
        FX_EVENT_STRIDE_WORDS,
        SMOKE_CLOUD_STRIDE_WORDS,
        COMMAND_RING_HEADER_WORDS,
        COMMAND_STRIDE_WORDS,
        MAX_SMOKE_CLOUDS,
    );
    write_constants!(
        out,
        MAX_UNITS = abi::DEFAULT_MAX_UNITS,
        MAX_BUILDINGS = abi::DEFAULT_MAX_BUILDINGS,
        MAX_SCRAP = abi::DEFAULT_MAX_SCRAP,
        MAX_PROJECTILES = abi::DEFAULT_MAX_PROJECTILES,
        MAX_FX_EVENTS = abi::DEFAULT_MAX_FX_EVENTS,
        COMMAND_RING_CAPACITY = abi::DEFAULT_COMMAND_RING_CAPACITY,
    );

    out.push_str("\n// --- Entity kinds, states and flags ---\n");
    for (name, members) in entity_enums() {
        write_enum(&mut out, name, &members);
    }
    let terrain = (0..=u8::MAX)
        .map(TerrainCell::from_u8)
        .enumerate()
        .filter(|&(i, cell)| cell as usize == i)
        .map(|(_, cell)| cell);
    write_enum(&mut out, "TerrainKind", &variants(terrain, |&v| v as u32));
    let projectiles = (0..=u8::MAX)
        .map(ProjectileKind::from_u8)
        .enumerate()
        .filter(|&(i, kind)| kind as usize == i)
        .map(|(_, kind)| kind);
    write_enum(
        &mut out,
        "ProjectileKind",
        &variants(projectiles, |&v| v as u32),
    );
    write_enum(&mut out, "ProjectileFlags", &flags(TYPES_RS, "PROJ_FLAG_"));
    write_enum(&mut out, "ScrapFlags", &flags(TYPES_RS, "SCRAP_FLAG_"));
    write_enum(&mut out, "SimFlags", &flags(TYPES_RS, "SIM_FLAG_"));
    let fow = [FowState::Unexplored, FowState::Shroud, FowState::Visible];
    write_enum(&mut out, "FowState", &variants(fow, |&v| v as u32));
    write_enum(&mut out, "MatchStatus", &constants(ABI_RS, "MATCH_STATUS_"));
    write_enum(&mut out, "FxEventKind", &constants(ABI_RS, "FX_KIND_"));

    out.push_str("\n// --- Commands ---\n");
    let commands = (0..=u32::from(u16::MAX))
        .map(|v| (v, CommandType::from_u32(v)))
        .filter(|&(v, cmd)| cmd as u32 == v)
        .map(|(_, cmd)| cmd);
    write_enum(&mut out, "CommandType", &variants(commands, |&v| v as u32));
    write_enum(&mut out, "CommandFlags", &flags(ABI_RS, "CMD_FLAG_"));

    out.push_str("\n// --- Word offsets inside each record ---\n");
    for (name, prefix, size) in [
        ("HeaderWord", "HDR_", abi::SNAPSHOT_HEADER_WORDS),
        ("HudWord", "HUD_", abi::PLAYER_HUD_WORDS),
        ("UnitWord", "UNIT_", abi::UNIT_STRIDE_WORDS),
        ("BuildingWord", "BLDG_", abi::BUILDING_STRIDE_WORDS),
        ("ScrapWord", "SCRAP_", abi::SCRAP_STRIDE_WORDS),
        ("ProjectileWord", "PROJ_", abi::PROJECTILE_STRIDE_WORDS),
        ("SmokeCloudWord", "SMOKE_", abi::SMOKE_CLOUD_STRIDE_WORDS),
        (
            "CommandRingHeaderWord",
            "RING_",
            abi::COMMAND_RING_HEADER_WORDS,
        ),
    ] {
        write_enum(&mut out, name, &words(prefix, size));
    }
    let mut fx = constants(ABI_RS, "FX_");
    fx.retain(|(name, ..)| !name.starts_with("Kind"));
    assert_eq!(fx.len(), abi::FX_EVENT_STRIDE_WORDS);
    write_enum(&mut out, "FxEventWord", &fx);
    out
}

/// Enums used by both the client and the playtest scripts.
fn entity_enums() -> [(&'static str, Vec<Member>); 4] {
    [
        ("UnitKind", variants(unit_kinds(), |&v| v as u32)),
        ("UnitFlags", flags(TYPES_RS, "UNIT_FLAG_")),
        ("BuildingKind", variants(building_kinds(), |&v| v as u32)),
        ("BuildingFlags", flags(TYPES_RS, "BLDG_FLAG_")),
    ]
}

fn balance_ts() -> String {
    let mut out = format!("{HEADER}\nimport {{ BuildingKind, UnitKind }} from './abi';\n\n");
    write_constants!(
        out,
        SIM_TICK_HZ = SIM_TICK_HZ,
        SIM_TICK_DT = SIM_TICK_DT,
        DEFAULT_MAP_WIDTH = DEFAULT_MAP_WIDTH,
        DEFAULT_MAP_HEIGHT = DEFAULT_MAP_HEIGHT,
        STARTING_CREDITS = STARTING_CREDITS,
        PASSIVE_INCOME_PER_SEC = PASSIVE_INCOME_PER_SEC,
        DEFAULT_UNIT_CAP = DEFAULT_UNIT_CAP,
        ENGINEER_AUTO_REPAIR_RADIUS = ENGINEER_AUTO_REPAIR_RADIUS,
        HELI_MAX_ROCKETS = HELI_MAX_ROCKETS,
        TANK_SHELL_GRAVITY = TANK_SHELL_GRAVITY,
        BUILDING_FOREST_CLEARANCE_TILES = BUILDING_FOREST_CLEARANCE_TILES,
        SAME_TEAM_BUILDING_KEEPOUT_TILES = SAME_TEAM_BUILDING_KEEPOUT_TILES,
    );
    out.push('\n');
    // Smoke shells scatter over the same area as artillery shells.
    write_constants!(
        out,
        ARTILLERY_COST = ARTILLERY_COST,
        ARTILLERY_COOLDOWN_SEC = ARTILLERY_COOLDOWN_SEC,
        ARTILLERY_IMPACT_DELAY_SEC = ARTILLERY_WARNING_SEC,
        ARTILLERY_VISIBLE_RADIUS = ARTILLERY_VISIBLE_SCATTER_RADIUS,
        ARTILLERY_SHROUD_RADIUS = ARTILLERY_SHROUD_SCATTER_RADIUS,
        SMOKE_COST = SMOKE_COST,
        SMOKE_COOLDOWN_SEC = SMOKE_COOLDOWN_SEC,
        SMOKE_IMPACT_DELAY_SEC = SMOKE_IMPACT_DELAY_SEC,
        SMOKE_VISIBLE_RADIUS = ARTILLERY_VISIBLE_SCATTER_RADIUS,
        SMOKE_SHROUD_RADIUS = ARTILLERY_SHROUD_SCATTER_RADIUS,
        SMOKE_CLOUD_RADIUS = SMOKE_CLOUD_RADIUS,
        SMOKE_CLOUD_DURATION_SEC = SMOKE_CLOUD_DURATION_SEC,
    );

    let by_difficulty: Vec<_> = (0..4).map(ai_income_multiplier_for_difficulty).collect();
    let by_team_size: Vec<_> = (0..=MAX_PLAYERS)
        .map(oil_derrick_income_per_player)
        .collect();
    out.push_str("\n/** Indexed by AI difficulty. */\n");
    write_constants!(out, AI_INCOME_MULTIPLIERS = format!("{by_difficulty:?}"));
    out.push_str("\n/** Extra credits per second per player per Oil Derrick, by team size. */\n");
    write_constants!(out, DERRICK_INCOME_PER_PLAYER = format!("{by_team_size:?}"));

    let number = "number";
    write_table(
        &mut out,
        "UNIT_COSTS",
        "UnitKind",
        number,
        unit_kinds(),
        |k| k.credit_cost(),
    );
    write_table(
        &mut out,
        "UNIT_SUPPLY",
        "UnitKind",
        number,
        unit_kinds(),
        |k| k.supply_cost(),
    );
    write_table(
        &mut out,
        "UNIT_MAX_HP",
        "UnitKind",
        number,
        unit_kinds(),
        |k| k.max_hp(),
    );
    out.push_str("\n/** Range of the main weapon (rifle, cannon, rockets); 0 if unarmed. */");
    write_table(
        &mut out,
        "UNIT_WEAPON_RANGE",
        "UnitKind",
        number,
        unit_kinds(),
        |k| match k {
            UnitKind::Engineer => 0.0,
            UnitKind::Infantry => INF_RIFLE_RANGE,
            UnitKind::Tank => TANK_CANNON_RANGE,
            UnitKind::Helicopter => HELI_ROCKET_RANGE,
        },
    );

    let kind = "BuildingKind";
    out.push_str("\n/** 0 for buildings that players cannot build. */");
    write_table(
        &mut out,
        "BUILDING_COSTS",
        kind,
        number,
        building_kinds(),
        |k| k.credit_cost(),
    );
    write_table(
        &mut out,
        "BUILDING_MAX_HP",
        kind,
        number,
        building_kinds(),
        |k| k.max_hp(),
    );
    out.push_str("\n/** Size in tiles along X and Z. */");
    let pair = "readonly [number, number]";
    write_table(
        &mut out,
        "BUILDING_FOOTPRINTS",
        kind,
        pair,
        building_kinds(),
        |k| {
            let (x, z) = k.footprint();
            format!("[{x}, {z}]")
        },
    );
    write_table(
        &mut out,
        "BUILDING_GARRISON_CAPACITY",
        kind,
        number,
        building_kinds(),
        |k| k.garrison_capacity(),
    );
    let units = "readonly UnitKind[]";
    write_table(
        &mut out,
        "BUILDING_PRODUCES",
        kind,
        units,
        building_kinds(),
        |k| {
            let produced: Vec<_> = unit_kinds()
                .filter(|&unit| k.can_produce(unit))
                .map(|unit| format!("UnitKind.{unit:?}"))
                .collect();
            format!("[{}]", produced.join(", "))
        },
    );
    out
}

/// Node runs the playtest scripts directly, so they need plain JavaScript.
fn playtest_enums_mjs() -> String {
    let mut out = HEADER.to_string();
    for (name, members) in entity_enums() {
        writeln!(out, "\nexport const {name} = {{").unwrap();
        for (member, value, _) in members {
            writeln!(out, "  {member}: {value},").unwrap();
        }
        out.push_str("};\n");
    }
    out
}

#[test]
fn golden_client_constants() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let generated = root.join("web/src/bridge/generated");
    assert_all_golden([
        check_golden(generated.join("abi.ts"), &abi_ts()),
        check_golden(generated.join("balance.ts"), &balance_ts()),
        check_golden(
            root.join("tools/playtest/lib/generated/enums.mjs"),
            &playtest_enums_mjs(),
        ),
    ]);
}
