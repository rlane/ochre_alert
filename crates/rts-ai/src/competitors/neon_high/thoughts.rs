//! Live match commentary for `neon_high`. Reads state only (never influences play).
//! Persona: a hype-man sports commentator calling its own match live.

use rts_sim::PlayerCommand;

use crate::narrator::{Draft, FieldEvent, FieldWatch, Script, ThoughtStream};
use crate::observe::BotObservation;
use crate::thoughts::Thought;

use super::plans::Playbook;
use super::state::{Memory, StrategyMode};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Mind {
    stream: ThoughtStream,
    field: FieldWatch,
    opened: bool,
    last_mode: StrategyMode,
    raiding: bool,
    air_announced: bool,
    rush_waves: u32,
    ally_pushing: bool,
    rush_defending: bool,
}

fn edge(state: &mut bool, now: bool) -> bool {
    std::mem::replace(state, now) != now
}

impl Mind {
    pub fn new(player_id: u8) -> Self {
        Self {
            stream: ThoughtStream::new(LINES, player_id),
            field: FieldWatch::default(),
            opened: false,
            last_mode: StrategyMode::Opening,
            raiding: false,
            air_announced: false,
            rush_waves: 0,
            ally_pushing: false,
            rush_defending: false,
        }
    }

    pub fn attach_script(&mut self) {
        self.stream.attach_script(LINES);
    }

    pub fn reflect(&mut self, obs: &BotObservation<'_>, mem: &Memory, issued: &[PlayerCommand]) {
        let (report, events) = self.field.update(obs, issued);
        let mut shifts = Vec::new();

        if !self.opened {
            self.opened = true;
            let tag = match mem.playbook {
                Playbook::Ambush => "plan_ambush",
                Playbook::Rush => "plan_rush",
                Playbook::Air => "plan_air",
            };
            shifts.push(Draft::new(
                tag,
                format!("map {}x{}, team_mode={}", obs.map_width, obs.map_height, mem.is_team_mode),
            ));
        }

        if mem.mode != self.last_mode {
            let prev = self.last_mode;
            self.last_mode = mem.mode;
            match mem.mode {
                StrategyMode::CreepAmbush if prev == StrategyMode::Opening => {
                    shifts.push(Draft::new(
                        "creep_advance",
                        format!("hold_frac={:.2}, {}", mem.hold_frac, report.mine),
                    ));
                }
                StrategyMode::PincerAssault => {
                    shifts.push(Draft::new(
                        "attack",
                        format!(
                            "pincer launch: wing={}, est_enemy={:.1}, {}",
                            mem.pincer_wing_ids.len(),
                            mem.est_enemy_tanks,
                            report.mine
                        ),
                    ));
                }
                StrategyMode::Regroup => {
                    shifts.push(Draft::new(
                        "retreat",
                        format!(
                            "break-off: lost {:.1} vs killed {:.1}, hold={:.2} ({})",
                            mem.my_tanks_lost_recent,
                            mem.enemy_tanks_killed_recent,
                            mem.hold_frac,
                            report.mine
                        ),
                    ));
                }
                _ => {}
            }
        }

        if mem.rush.waves > self.rush_waves {
            let tag = if self.rush_waves == 0 { "infantry_rush" } else { "next_wave" };
            self.rush_waves = mem.rush.waves;
            let storming = mem.rush.storming.len();
            shifts.push(Draft::new(tag, format!("wave {}: {storming} Infantry", mem.rush.waves)));
        }

        let air_live = mem.playbook == Playbook::Air
            && obs.my_units.iter().filter(|u| u.kind == rts_sim::types::UnitKind::Helicopter && !u.is_docked()).count() >= 2;
        if air_live && !self.air_announced {
            self.air_announced = true;
            shifts.push(Draft::new(
                "air_raid",
                format!("gunship wing airborne on flank, {}", report.mine),
            ));
        }

        let rush_def = mem.rush_defense_active(obs);
        if edge(&mut self.rush_defending, rush_def) && rush_def {
            shifts.push(Draft::new(
                "rush_defense",
                format!("rush detected (peak {} inf), fortifying defense, {}", mem.enemy_rush_inf_peak, report.mine),
            ));
        }

        let is_raiding = mem.raid.is_some() && !mem.raid_tank_ids.is_empty();
        if edge(&mut self.raiding, is_raiding) && is_raiding {
            shifts.push(Draft::new(
                "derrick_raid",
                format!("detaching {} tanks for oil steal", mem.raid_tank_ids.len()),
            ));
        }

        let ally_push = mem.is_team_mode
            && mem
                .ally_attack_ping
                .is_some_and(|(_, t)| obs.tick.saturating_sub(t) <= 180);
        if edge(&mut self.ally_pushing, ally_push) && ally_push {
            shifts.push(Draft::new(
                "ally_push",
                format!("teammate attack ping, {}", report.mine),
            ));
        }

        shifts.extend(events.into_iter().map(|e: FieldEvent| e.draft(&report)));

        let attacking = mem.mode == StrategyMode::PincerAssault || !mem.rush.storming.is_empty();
        self.stream
            .update(&report, shifts, || report.moods(attacking));
    }

    pub fn take(&mut self) -> Option<Thought> {
        self.stream.take()
    }
}

const LINES: Script = &[
    // The first line of a match gives the plan away.
    ("plan_ambush", &[
        "Tonight's game plan, folks: fast Factory, TANKS, and a pincer to finish!",
        "Welcome to the show! We're setting a tank ambush, and you're all invited!",
        "The playbook says TANKS! Creep up, dig in, then hit them from two sides!",
    ]),
    ("plan_rush", &[
        "Tonight's game plan, folks: INFANTRY RUSH! We are not waiting for tanks!",
        "Welcome to the show! A dozen rifles are about to visit the other base!",
        "The playbook says RUSH! Infantry first, questions later!",
    ]),
    ("plan_air", &[
        "Tonight's plan: AIR CAVALRY! Fast Helipad behind armor, gunships on the flanks!",
        "Welcome to the AIR SHOW! Tanks holding the line while choppers hunt their rear!",
        "Playbook says SKYRAID! Fast Helipad, flank wolfpacks, and armor pushing together!",
    ]),
    ("air_raid", &[
        "Gunship wolfpack airborne on the flank! Tanks can't shoot up, folks!",
        "Choppers sweeping the wings and hunting spotters! Pure aerial dominance!",
    ]),
    ("rush_defense", &[
        "Incoming rush spotted! Digging trenches at home and pumping rifles!",
        "Hold the phone, folks! Early infantry storm ahead — fortifying the goal line!",
        "Defensive audible! Keeping the infantry coming until the wave breaks!",
    ]),
    ("creep_advance", &[
        "Spotters in the trees, tanks rolling to midfield! Textbook territory control!",
        "Look at that forward line creeping up, folks! Pure tactical cinema!",
        "We own the high ground now, ladies and gentlemen! Let them walk into the trap!",
    ]),
    ("infantry_rush", &[
        "The whole squad is over the line! It's an INFANTRY RUSH, folks!",
        "No tanks, no problem! The infantry goes straight for the front door!",
        "They are not waiting for the Factory! Boots on the ground, GO GO GO!",
    ]),
    ("next_wave", &[
        "Fresh legs coming off the bench! Another infantry wave heads out!",
        "And here comes the next line! They just keep coming, folks!",
        "Substitution! New squad on the field, same bad intentions!",
    ]),
    ("factory_up", &[
        "The Factory is OPEN, folks! Cue the engine noises!",
        "There it is! Factory's up, and the tank section is on its feet!",
        "Factory on the field! Things just got a whole lot heavier!",
    ]),
    ("helipad_up", &[
        "Helipad complete! Ladies and gentlemen, we now have AERIAL COVERAGE!",
        "Helipad's up! Hold onto your hats, front row!",
    ]),
    ("derrick_gained", &[
        "OIL! That's {derricks} on the board, and the crowd loves it!",
        "Derrick captured! Look at that engineer hustle!",
        "And that derrick is OURS! {derricks} and counting, folks!",
    ]),
    ("derrick_lost", &[
        "Ohhh, the derrick's gone! Somebody check the replay!",
        "Turnover! That's a derrick going the other way, folks!",
    ]),
    ("building_lost", &[
        "Down goes a building! That's going to leave a mark on the skyline!",
        "Oof! There's debris on the field, folks! That was one of ours!",
    ]),
    ("base_raided", &[
        "{foes} on the home field! Security! SECURITY!",
        "We have uninvited guests, folks, and they did NOT buy tickets!",
    ]),
    ("base_secured", &[
        "The field is clear! What a defensive stand!",
        "And the visitors are OUT of here! Take a breath, folks!",
    ]),
    ("armor_sighted", &[
        "Tanks! The other side brought TANKS! Now it's a show!",
        "Enemy armor on the field, folks! Wait till they see our flank wing!",
    ]),
    ("air_sighted", &[
        "Eyes up, everybody! Enemy aircraft over the stadium!",
        "Choppers! Bazookas, that's your cue!",
    ]),
    ("artillery", &[
        "Artillery's away! Going long... going REALLY long...",
        "Incoming! From us! Cover your popcorn, folks!",
    ]),
    ("smoke", &[
        "Smoke on the field! I can't see a thing, and that's the point!",
        "And here comes the fog machine! Pure theater!",
    ]),
    ("attack", &[
        "PINCER TIME, FOLKS! Anvil up front, hammer on the flank! {army} rolling in!",
        "Two angles at once! They can't turn their armor both ways! GO GO GO!",
        "It's a synchronized double envelopment! {army} crashing the party!",
    ]),
    ("retreat", &[
        "Tactical pullback! Lure 'em right into our spotter kill zone, folks!",
        "Timeout! TIMEOUT! We're resetting the ambush line!",
    ]),
    ("derrick_raid", &[
        "Sneak play on the flank! Going hunting for undefended enemy oil!",
        "Oil heist in progress! Somebody guard the pumps, we're coming in hot!",
    ]),
    ("ally_push", &[
        "Our teammate is calling the play! Double-team, folks, double-team!",
        "Tag! We're in! Both squads going forward together!",
    ]),
    ("early", &[
        "Barracks first and scouts fanning wide! Look at that map coverage!",
        "Early minutes here. The engineers look sharp, the grass looks great!",
    ]),
    ("saving", &[
        "{credits} credits in the jar, and nobody's touching it! Such discipline!",
        "We are SAVING, folks! {credits} credits! Something heavy is coming!",
    ]),
    ("unseen_enemy", &[
        "No sign of the other team yet, folks! Our hidden spotters are watching!",
        "Quiet out there. Too quiet. Great time to grab another derrick!",
    ]),
    ("skirmish", &[
        "Trading long-range shells at midfield! Spotters earning their paycheck!",
        "They're trading shots! Front armor forward, folks, textbook!",
    ]),
    ("besieged", &[
        "{foes} in our base! I'm calling this from under the desk!",
        "It's chaos at home, folks! Hold that line!",
    ]),
    ("marching", &[
        "We are rolling, folks! {army} on the move!",
        "Deep in enemy territory now, and the noise is INCREDIBLE!",
        "Keep it moving, keep it moving! This is great television!",
    ]),
    ("supply_capped", &[
        "The roster is FULL! Time to spend this army!",
        "Standing room only! Let's send the whole bench forward!",
    ]),
    ("rich", &[
        "{credits} credits in the bank! Somebody go shopping!",
        "Folks, we are LOADED! {credits} credits ready for artillery and steel!",
    ]),
    ("broke", &[
        "{credits} credits left, folks! Every single credit spent on the front!",
        "The wallet is EMPTY! That's called zero float, folks!",
    ]),
    ("oil_rich", &[
        "{derricks} pumping, folks! Listen to that beautiful glugging!",
        "We're winning the oil game! That's how you pay for the fireworks!",
    ]),
    ("oil_poor", &[
        "Zero derricks! Somebody point an engineer at some oil!",
        "Still looking for that first derrick! Get out there, crew!",
    ]),
    ("teching", &[
        "Saving for heavy metal, folks! Factory coming online fast!",
        "Hammers swinging, blueprints out! Big iron on the way!",
    ]),
    ("massing", &[
        "The squad's lining up on the high ground, and they look HUNGRY!",
        "{army} on the roster so far! Waiting for the clean flank angle!",
    ]),
    ("bloodied", &[
        "{lost} lost so far! This is a bruiser, folks!",
        "We're down {lost} tonight! Scoop up that scrap and keep swinging!",
    ]),
    ("long_game", &[
        "We're going long, folks! Cancel your evening plans!",
        "What a marathon! Both sides still swinging!",
    ]),
];
