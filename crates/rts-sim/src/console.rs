//! Console commands that cheat, for matches that allow it.
//!
//! The client's console (`web/src/ui/console.ts`) sends its input here, and describes the commands
//! under `help`.

use crate::sim::World;
use crate::types::{BuildingKind, UnitKind};
use crate::vars::{defaults, GameVars};

const MAX_CREDITS: f32 = 1_000_000.0;

/// What a console command did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleReply {
    pub text: String,
    /// Whether it may have changed the world, so that a replay must repeat it.
    pub is_cheat: bool,
}

impl World {
    /// Runs a command for the local player. An `Err` says what is wrong with it, and then nothing
    /// has changed.
    ///
    /// `import` is followed by the whole text of a TOML file.
    pub fn run_console_command(&mut self, input: &str) -> Result<ConsoleReply, String> {
        if !self.cheats_allowed {
            return Err(
                "Cheats are off. Turn on \"Allow cheats\" when you start a skirmish.".into(),
            );
        }
        let input = input.trim();
        let (command, rest) = input.split_once(char::is_whitespace).unwrap_or((input, ""));
        let args: Vec<&str> = rest.split_whitespace().collect();
        let answer = |text: String| {
            Ok(ConsoleReply {
                text,
                is_cheat: false,
            })
        };
        let cheated = |text: String| {
            Ok(ConsoleReply {
                text,
                is_cheat: true,
            })
        };
        match (command.to_ascii_lowercase().as_str(), args.as_slice()) {
            ("credits", [amount]) => cheated(self.cheat_credits(amount)?),
            ("credits", _) => Err("Usage: credits <amount>".into()),
            ("fow", [mode]) => cheated(self.cheat_fow(mode)?),
            ("fow", _) => Err(FOW_USAGE.into()),
            ("get", [path]) => {
                let value = self.vars.value_of(path)?;
                answer(describe(path, &value, defaults().get(path).as_deref()))
            }
            ("get", _) => Err("Usage: get <variable>".into()),
            // Also accepts `set units.tank.speed = 8`, as in the file.
            ("set", [path, value] | [path, "=", value]) => {
                let old = self.vars.value_of(path)?;
                let mut vars = self.vars.clone();
                vars.set(path, value)?;
                let new = vars.value_of(path)?;
                self.set_vars(vars);
                cheated(format!("{path} = {new}  (was {old})"))
            }
            ("set", _) => Err("Usage: set <variable> <value>".into()),
            ("list", [] | [_]) => {
                let filter = args.first().copied().unwrap_or("");
                let lines: Vec<String> = self
                    .vars
                    .list()
                    .iter()
                    .zip(defaults().list())
                    .filter(|((path, _), _)| path.contains(filter))
                    .map(|((path, value), (_, default))| describe(path, value, Some(&default)))
                    .collect();
                if lines.is_empty() {
                    return Err(format!("No variable has \"{filter}\" in its name."));
                }
                answer(lines.join("\n"))
            }
            ("list", _) => Err("Usage: list [part of a name]".into()),
            ("export", []) => answer(self.vars.to_toml()),
            ("import", _) => {
                let mut vars = self.vars.clone();
                let count = vars.import_toml(rest)?;
                self.set_vars(vars);
                cheated(match count {
                    0 => "The file has the same values as this match.".into(),
                    1 => "Changed 1 variable.".into(),
                    _ => format!("Changed {count} variables."),
                })
            }
            _ => Err(format!(
                "Unknown command \"{command}\". Type help for a list."
            )),
        }
    }

    fn cheat_credits(&mut self, amount: &str) -> Result<String, String> {
        let credits = amount
            .parse::<f32>()
            .ok()
            .filter(|v| (0.0..=MAX_CREDITS).contains(v))
            .ok_or_else(|| format!("The amount must be from 0 to {MAX_CREDITS}."))?;
        let player = self
            .players
            .get_mut(self.local_player_id as usize)
            .ok_or("You are not a player in this match.")?;
        player.credits = credits;
        Ok(format!("You have {credits} credits."))
    }

    fn cheat_fow(&mut self, mode: &str) -> Result<String, String> {
        let team = self.local_team_id;
        let text = match mode {
            "explored" => {
                self.fow.explore_all(team);
                "The whole map is explored."
            }
            "visible" => {
                self.fow.reveal_to(Some(team));
                "Your team sees the whole map, except hidden infantry."
            }
            "normal" => {
                self.fow.reveal_to(None);
                "Your team sees only what is near its units and buildings."
            }
            _ => return Err(FOW_USAGE.into()),
        };
        self.refresh_spatial_and_fow();
        Ok(text.into())
    }

    /// Changes game variables in the middle of a match, for everything that exists already too.
    /// Units and buildings keep the share of health that they had.
    pub fn set_vars(&mut self, vars: GameVars) {
        let old = std::mem::replace(&mut self.vars, vars);
        let vars = &self.vars;

        fn rescale(hp: &mut f32, max_hp: &mut f32, old: f32, new: f32) {
            if old != new {
                *hp = if *hp < *max_hp {
                    *hp * (new / old)
                } else {
                    new
                };
                *max_hp = new;
            }
        }
        let units = &mut self.units;
        for i in 0..units.len() {
            if let Some(kind) = UnitKind::from_u8(units.kind[i]) {
                let (old, new) = (old.unit(kind).max_hp, vars.unit(kind).max_hp);
                rescale(&mut units.hp[i], &mut units.max_hp[i], old, new);
            }
            units.ready_rack[i] = units.ready_rack[i].min(vars.tank.ready_rack);
            units.rocket_count[i] = units.rocket_count[i].min(vars.helicopter.max_rockets);
        }
        let buildings = &mut self.buildings;
        for i in 0..buildings.len() {
            if let Some(kind) = BuildingKind::from_u8(buildings.kind[i]) {
                let (old, new) = (old.building(kind).max_hp, vars.building(kind).max_hp);
                rescale(&mut buildings.hp[i], &mut buildings.max_hp[i], old, new);
            }
        }
        // Players of large teams start with a lower cap than the variable says.
        if old.economy.unit_cap != vars.economy.unit_cap {
            for player in &mut self.players {
                player.unit_cap = vars.economy.unit_cap;
            }
        }
        self.refresh_team_derrick_incomes();
    }
}

const FOW_USAGE: &str = "Usage: fow explored|visible|normal";

fn describe(path: &str, value: &str, default: Option<&str>) -> String {
    match default {
        Some(default) if default != value => format!("{path} = {value}  (default {default})"),
        _ => format!("{path} = {value}"),
    }
}
