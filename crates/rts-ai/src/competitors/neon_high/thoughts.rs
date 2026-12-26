//! What `neon_high` says out loud. See `crate::narrator` for the pacing.
//!
//! Persona: a hype-man sports commentator calling its own match live. Loud, delighted, and equally
//! thrilled by triumph and disaster. It knows only this match: no titles, ranks or past results.

use rts_sim::PlayerCommand;

use crate::narrator::{Draft, FieldEvent, FieldWatch, Script, ThoughtStream, WaveWatch};
use crate::observe::BotObservation;
use crate::thoughts::Thought;

use super::state::TacticalMemory;

#[derive(Debug, Clone)]
pub struct Mind {
    stream: ThoughtStream,
    field: FieldWatch,
    wave: WaveWatch,
    opened: bool,
    rushed: bool,
    saving_helipad: bool,
    ally_pushing: bool,
    raiding_derrick: bool,
}

/// Stores `now` and reports whether it differs from before.
fn edge(state: &mut bool, now: bool) -> bool {
    std::mem::replace(state, now) != now
}

impl Mind {
    pub fn new(player_id: u8) -> Self {
        Self {
            stream: ThoughtStream::new(LINES, player_id),
            field: FieldWatch::default(),
            wave: WaveWatch::default(),
            opened: false,
            rushed: false,
            saving_helipad: false,
            ally_pushing: false,
            raiding_derrick: false,
        }
    }

    /// Reviews the decision just made. Only reads bot state, so it cannot affect play.
    pub fn reflect(
        &mut self,
        obs: &BotObservation<'_>,
        mem: &TacticalMemory,
        focus: super::build_site::TechFocus,
        issued: &[PlayerCommand],
    ) {
        let (report, events) = self.field.update(obs, issued);
        let mut shifts = Vec::new();
        if !self.opened {
            self.opened = true;
            let why = format!(
                "tech focus {focus:?}, map {}x{}",
                obs.map_width, obs.map_height
            );
            shifts.push(Draft::new("opening", why));
        }

        let intel = &mem.intel;
        if edge(&mut self.rushed, intel.enemy_inf_rush) {
            let why = format!(
                "enemy infantry peak {}, near base {}",
                intel.enemy_inf_peak, intel.enemy_inf_near_base
            );
            shifts.push(Draft::new(
                if self.rushed {
                    "rush_alert"
                } else {
                    "rush_over"
                },
                why,
            ));
        }
        if edge(&mut self.saving_helipad, mem.saving_helipad_latch) && self.saving_helipad {
            shifts.push(Draft::new("helipad_plan", report.summary()));
        }
        let ally_pushing = mem.is_2v2() && mem.ally_attack_ping.is_some();
        if edge(&mut self.ally_pushing, ally_pushing) && self.ally_pushing {
            shifts.push(Draft::new(
                "ally_push",
                format!("attack ping, own {}", report.mine),
            ));
        }
        let raiding = mem.raid_derrick_id.is_some() && !mem.raid_tank_ids.is_empty();
        if edge(&mut self.raiding_derrick, raiding) && self.raiding_derrick {
            shifts.push(Draft::new(
                "derrick_raid",
                format!("detaching {} tanks for oil raid", mem.raid_tank_ids.len()),
            ));
        }
        if let Some(change) = self.wave.update(
            obs,
            |id| mem.committed_attackers.contains(&id),
            obs.tick < mem.regroup_until_tick,
        ) {
            shifts.push(change.draft(mem.wave_call, &report));
        }
        shifts.extend(events.into_iter().map(|e: FieldEvent| e.draft(&report)));

        let attacking = self.wave.is_active();
        self.stream
            .update(&report, shifts, || report.moods(attacking));
    }

    pub fn take(&mut self) -> Option<Thought> {
        self.stream.take()
    }
}

const LINES: Script = &[
    ("opening", &[
            "Gooood evening, battle fans! Engineers are on the field and we are UNDERWAY!",
            "Welcome to the show, folks! Two bases, one map, zero chill!",
            "And there's the opening whistle! Grab a snack, this one's going to be loud!",
    ]),
    ("factory_up", &[
            "The Factory is OPEN, folks! Cue the engine noises!",
            "There it is! Factory's up, and the tank section is on its feet!",
            "Factory on the field! Things just got a whole lot heavier!",
    ]),
    ("helipad_up", &[
            "Helipad complete! Ladies and gentlemen, we now have AERIAL COVERAGE!",
            "Helipad's up! Hold onto your hats, front row!",
            "And the sky is officially in play! What a build!",
    ]),
    ("derrick_gained", &[
            "OIL! That's {derricks} on the board, and the crowd loves it!",
            "Derrick captured! Look at that engineer hustle!",
            "And that derrick is OURS! {derricks} and counting, folks!",
    ]),
    ("derrick_lost", &[
            "Ohhh, the derrick's gone! Somebody check the replay!",
            "Turnover! That's a derrick going the other way, folks!",
            "We've lost a derrick! You hate to see it. I REALLY hate to see it!",
    ]),
    ("building_lost", &[
            "Down goes a building! That's going to leave a mark on the skyline!",
            "Oof! There's debris on the field, folks! That was one of ours!",
            "And that building is now a parking lot! Tough break for the home side!",
    ]),
    ("base_raided", &[
            "{foes} on the home field! Security! SECURITY!",
            "We have uninvited guests, folks, and they did NOT buy tickets!",
            "Trouble at home base! All hands, this is not a drill, it's a thriller!",
    ]),
    ("base_secured", &[
            "The field is clear! What a defensive stand!",
            "And the visitors are OUT of here! Take a breath, folks!",
            "Home base holds! Somebody hug a rifleman!",
    ]),
    ("armor_sighted", &[
            "Tanks! The other side brought TANKS! Now it's a show!",
            "Enemy armor on the field, folks! That's a big boy!",
            "Ooh, I hear treads, and they're not ours! Here we go!",
    ]),
    ("air_sighted", &[
            "Eyes up, everybody! Enemy aircraft over the stadium!",
            "Choppers! They've got choppers! Rifles, that's your cue!",
            "We've got traffic overhead, folks, and it is NOT friendly!",
    ]),
    ("artillery", &[
            "Artillery's away! Going long... going REALLY long...",
            "Incoming! From us! That's the good kind!",
            "Big guns calling in! Cover your popcorn, folks!",
    ]),
    ("smoke", &[
            "Smoke on the field! I can't see a thing, and that's the point!",
            "And here comes the fog machine! Pure theater!",
            "Smoke's out! You'll have to use your imagination, folks!",
    ]),
    ("attack", &[
            "Here they come! {army}, and they are NOT stopping for snacks!",
            "It's a full send, folks! {army} heading for the far end!",
            "GO GO GO! The whole bench is on the field!",
            "They're over the line! This is what you tuned in for!",
    ]),
    ("retreat", &[
            "Ooh, that one's going on the blooper reel. Everybody back!",
            "Timeout! TIMEOUT! We're regrouping, folks!",
            "They're turning around! Smart call, no shame, very fast jogging!",
    ]),
    ("wave_spent", &[
            "And that's the end of that attack! What a swing, what a miss!",
            "Nobody left up front, folks! Give them a hand, they gave it everything!",
            "That wave is done! Quick word from our sponsors while we rebuild!",
    ]),
    ("rush_alert", &[
            "It's a RUSH! Infantry everywhere! I can't count that fast!",
            "They're bringing the whole marching band, folks! Man the doors!",
            "All-out infantry rush! Nobody go to the restroom!",
    ]),
    ("rush_over", &[
            "The rush is over! I need to sit down, and I'm already sitting!",
            "Rush stopped! And the crowd can breathe again!",
            "That's the end of the stampede, folks! Back to our regular program!",
    ]),
    ("helipad_plan", &[
            "Word from the sideline: we are saving up for a Helipad!",
            "Big purchase coming, folks! I'm told it goes up AND down!",
            "We're counting coins for a Helipad! The suspense! The budgeting!",
    ]),
    ("ally_push", &[
            "Our teammate is calling the play! Double-team, folks, double-team!",
            "Tag! We're in! Both squads going forward together!",
            "There's the signal from our partner! Teamwork, you love to see it!",
    ]),
    ("derrick_raid", &[
            "Sneak play on the flank! Two tanks going hunting for enemy oil!",
            "Look at that side detachment! We're going after their derricks, folks!",
            "Oil heist in progress! Somebody guard the pumps, we're coming in hot!",
    ]),
    ("early", &[
            "Barracks first! A classic opener, and the hammers are swinging!",
            "Early minutes here. The engineers look sharp, the grass looks great!",
            "Teams are still warming up, folks. Lovely stretching out there!",
    ]),
    ("saving", &[
            "{credits} credits in the jar, and nobody's touching it! Such discipline!",
            "We are SAVING, folks! {credits} credits! Feel the tension!",
            "The coach is holding the wallet shut! Something big is coming!",
    ]),
    ("unseen_enemy", &[
            "No sign of the other team yet, folks! Did somebody send them the address?",
            "Quiet out there. Too quiet. Great time to buy a derrick!",
            "Still no visitors! I'm commentating on grass here, and it's good grass!",
    ]),
    ("skirmish", &[
            "Little scuffle at midfield! Just a taste, folks!",
            "They're trading shots! Nobody's committed, everybody's shouting!",
            "Some pushing and shoving out there! The referee is hiding!",
    ]),
    ("besieged", &[
            "{foes} in our base! I'm calling this from under the desk!",
            "It's chaos at home, folks! Absolute chaos! Don't change the channel!",
            "They're in the building! They're near MY building! Hold that line!",
    ]),
    ("marching", &[
            "We are rolling, folks! {army} on the move!",
            "Look at them go! Straight down the middle! No, slightly left!",
            "Deep in enemy territory now, and the noise is INCREDIBLE!",
            "Keep it moving, keep it moving! This is great television!",
            "Pressure on! The other bench is on its feet!",
            "I have lost my voice, folks, and I am NOT slowing down!",
    ]),
    ("supply_capped", &[
            "The roster is FULL! We are out of jerseys, folks!",
            "Not one more seat on the bus! Time to drive it somewhere!",
            "Look at the size of that squad! Standing room only!",
    ]),
    ("rich", &[
            "{credits} credits in the bank! Somebody go shopping!",
            "Folks, we are LOADED! {credits} credits just sitting there!",
            "The vault is full and the coach is reading a catalog!",
    ]),
    ("broke", &[
            "{credits} credits left, folks! We're down to the couch cushions!",
            "The wallet is EMPTY! I'm being paid in popcorn!",
            "Out of cash! We now go live to a very sad piggy bank!",
    ]),
    ("oil_rich", &[
            "{derricks} pumping, folks! Listen to that beautiful glugging!",
            "We're winning the oil game! It's sticky, it's smelly, it's GORGEOUS!",
            "The derricks are putting on a clinic out there!",
            "Oil, oil, oil! That's how you pay for the fireworks!",
            "Another great shift from the pump crew! Unsung heroes, folks!",
    ]),
    ("oil_poor", &[
            "Zero derricks! ZERO! Somebody point an engineer at some oil!",
            "No oil on the board yet, folks. We need a play here!",
            "Still looking for that first derrick! The tension! The empty tank!",
    ]),
    ("teching", &[
            "Saving for heavy metal, folks! The infantry's holding the door till then!",
            "We're in the building phase! Hammers! Blueprints! DRAMA!",
            "Construction update: it's construction! And it's going great!",
            "A patient game right now, folks. I am not good at patient!",
            "Workers on the clock, plans on the table! Big things coming!",
    ]),
    ("massing", &[
            "The squad's warming up on the sideline, and they look HUNGRY!",
            "The squad is gathering, folks! You can feel it in your seat!",
            "Not yet... not yet... ohhh, I can't take the suspense!",
            "They're lining up! Engines running! Somebody say go!",
            "{army} on the roster so far! What a lineup, folks!",
    ]),
    ("bloodied", &[
            "{lost} lost so far! This is a bruiser, folks!",
            "What a scrap! Nobody told these two it was a friendly!",
            "We're down {lost} tonight! Heart? Still plenty of that!",
    ]),
    ("long_game", &[
            "We're going long, folks! Cancel your evening plans!",
            "Still going! I've run out of water and I do not care!",
            "What a marathon! Both sides still swinging! Nobody leave!",
    ]),
];
