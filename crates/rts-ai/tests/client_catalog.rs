//! Generates the list of bots that the web client shows, and checks that it is up to date with the
//! tournaments. After changing a bot's description, run
//! `UPDATE_GOLDEN=1 cargo test -p rts-ai --test client_catalog` and commit the result.

use std::fmt::Write;
use std::path::Path;

use rts_ai::{BotProfile, TOURNAMENT_ROUND};
use rts_testkit::{assert_all_golden, check_golden};

const REPO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

const HEADER: &str = "\
// Generated from the bots in rts-ai by crates/rts-ai/tests/client_catalog.rs. Do not edit.
// To update: UPDATE_GOLDEN=1 cargo test -p rts-ai --test client_catalog

import type { AiProfileInfo } from '../aiCatalog';

export const AI_CATALOG: readonly AiProfileInfo[] = [
";

#[test]
fn golden_client_catalog() {
    let mut out = HEADER.to_string();
    for profile in BotProfile::ALL {
        writeln!(
            out,
            "  {{\n    id: '{}',\n    display_name: '{}',\n    tagline: '{}',\n    elo: {},\n  }},",
            profile.id(),
            profile.display_name(),
            profile.tagline(),
            profile.elo()
        )
        .unwrap();
    }
    out.push_str("];\n");
    let path = Path::new(REPO).join("web/src/bridge/generated/aiCatalog.ts");
    assert_all_golden([check_golden(path, &out)]);
}

#[test]
fn descriptions_are_from_the_newest_tournament() {
    let newest = std::fs::read_dir(Path::new(REPO).join("ai_arena/tournaments"))
        .unwrap()
        .filter_map(|entry| {
            let name = entry.unwrap().file_name().into_string().unwrap();
            let digits = name.strip_prefix("round_")?.split(['_', '.']).next()?;
            digits.parse::<u32>().ok()
        })
        .max()
        .unwrap();
    assert_eq!(
        TOURNAMENT_ROUND, newest,
        "\nThe descriptions of the bots that players can choose are from round {TOURNAMENT_ROUND}, \
         but round {newest} has been played.\nRead ai_arena/tournaments/round_{newest}.md and \
         update TOURNAMENT_ROUND, BotProfile::ALL, elo() and style() in crates/rts-ai/src/lib.rs, \
         and the table in DESIGN.md.\nSee section 4 of docs/WORKER_PLAYBOOK.md."
    );
    assert!(BotProfile::ALL.windows(2).all(|w| w[0].elo() >= w[1].elo()));
}
