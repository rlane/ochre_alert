//! Narrated commander thoughts for `carbon_med` v2, built on `crate::narrator`.

use rts_sim::PlayerCommand;

use crate::competitors::carbon_med::plans::Playbook;
use crate::narrator::{Draft, FieldWatch, Script, ThoughtStream};
use crate::observe::BotObservation;
use crate::thoughts::Thought;

const SCRIPT: Script = &[
    // Plans (first thought at t=0)
    ("plan_ironclad", &[
        "Ironclad doctrine: spotters ahead, armor locked in single rank.",
        "Ironclad doctrine: fast factories, clean firing lines, flank raids.",
    ]),
    ("plan_stormfront", &[
        "Stormfront doctrine: seize the towns early, smoke the guns, dig in.",
        "Stormfront doctrine: dual barracks pressure into armored support.",
    ]),
    ("plan_skyfall", &[
        "Skyfall doctrine: eyes high, gunships sweeping both flanks.",
        "Skyfall doctrine: fast helipads, surgical raids, airlift drops.",
    ]),
    // Field events
    ("factory_up", &[
        "Factory online. Armor line rolling out now.",
        "Heavy bay complete. Time to build {tanks}.",
    ]),
    ("helipad_up", &[
        "Helipad hot. Launching strike wings.",
        "Airfield ready. Gunships entering the pattern.",
    ]),
    ("derrick_gained", &[
        "Secured an oil derrick. Economy climbing to {derricks}.",
        "Another rig flowing. Now holding {derricks}.",
    ]),
    ("derrick_lost", &[
        "Lost a derrick. Rebalancing revenue at {derricks}.",
        "Rig down. Adjusting credit reservations.",
    ]),
    ("building_lost", &[
        "Structure destroyed. Rebuilding production immediately.",
        "We lost a building. Shifting lieutenants to defense.",
    ]),
    ("base_raided", &[
        "Hostiles inside the wire: {foes} threatening production.",
        "Base under fire from {foes}. Recalling lieutenants.",
    ]),
    ("base_secured", &[
        "Perimeter clear. Returning squads to their axes.",
        "Base secure. Resuming offensive doctrine.",
    ]),
    ("armor_sighted", &[
        "Enemy armor spotted. Adjusting concave and bazooka cover.",
        "Tanks in sight. Calling spotters forward.",
    ]),
    ("air_sighted", &[
        "Enemy gunships inbound. Anchoring infantry AA screens.",
        "Hostile rotorcraft detected. Tightening air defense.",
    ]),
    ("artillery", &[
        "Artillery strike authorized on entrenched targets.",
        "Shells outbound. Clearing the cluster.",
    ]),
    ("smoke", &[
        "Smoke screen down. Blinding enemy guns for the push.",
        "Popping smoke to cover the advance.",
    ]),
    // General shifts
    ("ironclad_push", &[
        "Armor mass achieved. Advancing {tanks} behind stealth scouts.",
        "Main line rolling forward with {tanks} in single rank.",
    ]),
    ("stormfront_siege", &[
        "Infantry wave committed: {infantry} closing to siege range.",
        "Pressing the town line with {infantry}.",
    ]),
    ("skyfall_raid", &[
        "Strike wing cleared for flank sortie with {helis}.",
        "Gunships hunting exposed engineers and lone rigs.",
    ]),
    ("finishing_blow", &[
        "Enemy army broken. Converging all squads on their last plant.",
        "Closing the books: every gun on their remaining production.",
    ]),
    ("home_defense", &[
        "Recalling combat detachments to shield home production.",
        "Defense priority raised until the perimeter holds.",
    ]),
    ("support_declined", &[
        "Declined fire support request; credits earmarked for macro.",
        "Holding {credits} credits in reserve for core production.",
    ]),
    // Musings
    ("besieged", &[
        "Steady lines. Holding against {foes} at base.",
        "Defensive drill active while {foes} press the yard.",
    ]),
    ("early", &[
        "Opening sequence locked: barracks, engineers, flank recon.",
        "Reading the ground and sweeping fog for neutral derricks.",
    ]),
    ("marching", &[
        "Lieutenants advancing with {army} in loose spacing.",
        "Keeping flanks disciplined as {army} closes distance.",
    ]),
    ("supply_capped", &[
        "Near supply cap with {army}. Trading aggressively now.",
        "Force ceiling tight. Converting advantage into structures.",
    ]),
    ("rich", &[
        "Treasury at {credits} credits. Funding expansion and fire support.",
        "Surplus at {credits}. Keeping queues and ordnance active.",
    ]),
    ("broke", &[
        "Running lean at {credits} credits. Prioritizing essential queues.",
        "Every credit accounted for while holding {derricks}.",
    ]),
    ("oil_rich", &[
        "Oil edge secured with {derricks}. Turning flow into tempo.",
        "Out-earning on {derricks}; sustain beats reckless trades.",
    ]),
    ("oil_poor", &[
        "Oil scarce right now. Hunting safe derricks with pioneers.",
        "Need map control soon to claim more rigs.",
    ]),
    ("skirmish", &[
        "Contact on the flank. Watching armor angles closely.",
        "Small exchanges underway; preserving HP for the main push.",
    ]),
    ("saving", &[
        "Banking toward next tier at {credits} credits.",
        "Support requests paused while saving {credits} credits.",
    ]),
    ("unseen_enemy", &[
        "No main army seen yet. Widening scout arcs.",
        "Still blind to the enemy core. Pushing spotters outward.",
    ]),
    ("teching", &[
        "Building toward heavier tech behind {infantry}.",
        "Transition phase underway with {derricks} online.",
    ]),
    ("massing", &[
        "Staging {army} in single-rank cover before commit.",
        "Grouping {tanks} and {infantry} so nothing trickles.",
    ]),
    ("bloodied", &[
        "Losses stand at {lost}. Tightening retreats and repairs.",
        "Attrition climbing at {lost}; demanding cleaner trades.",
    ]),
    ("long_game", &[
        "Late game grind. Controlling derricks and forward ground.",
        "Every flank angle decides a match this deep.",
    ]),
];

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Mind {
    stream: ThoughtStream,
    watch: FieldWatch,
    announced_plan: bool,
}

impl Mind {
    pub fn new(player_id: u8) -> Self {
        Self {
            stream: ThoughtStream::new(SCRIPT, player_id),
            watch: FieldWatch::default(),
            announced_plan: false,
        }
    }

    pub fn attach_script(&mut self) {
        self.stream.attach_script(SCRIPT);
    }

    pub fn update(
        &mut self,
        playbook: Playbook,
        obs: &BotObservation<'_>,
        issued: &[PlayerCommand],
        phase_note: Option<(&'static str, String)>,
        declined_reason: Option<&'static str>,
        attacking: bool,
    ) {
        let (report, events) = self.watch.update(obs, issued);
        let mut shifts = Vec::new();
        if !self.announced_plan {
            self.announced_plan = true;
            shifts.push(Draft::new(playbook.thought_tag(), format!("selected {}", playbook.thought_tag())));
        }
        for ev in events {
            shifts.push(ev.draft(&report));
        }
        if let Some((tag, why)) = phase_note {
            shifts.push(Draft::new(tag, why));
        }
        if let Some(reason) = declined_reason {
            shifts.push(Draft::new("support_declined", format!("reserved for {reason}")));
        }
        self.stream.update(&report, shifts, || report.moods(attacking));
    }

    pub fn take(&mut self) -> Option<Thought> {
        self.stream.take()
    }
}
