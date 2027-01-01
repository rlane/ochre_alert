//! In-persona thought narration for Gemini Helium High (`helium_high`).
//!
//! Persona: calm aerospace/recon tactical commander — lighter than air, reading the
//! battlefield like a flight deck telemetry board. Dry, crisp, never mentions code,
//! coordinates, scores, titles, rankings, or past matches.

use rts_sim::types::PlayerCommand;

use crate::narrator::{Draft, FieldWatch, Script, ThoughtStream};
use crate::observe::BotObservation;
use crate::thoughts::Thought;

use super::memory::{StrategicMode, TacticalMemory};
use super::plans::Playbook;

/// Spoken lines per tag (at least 2 lines each, <= 79 chars after placeholder fill).
const SCRIPT: Script = &[
    // Game plan announcements (emitted on the first tick of a match).
    (
        "plan_iron_line",
        &[
            "Flight plan Iron Line: fast factory, spotters forward, steel in formation.",
            "Running Iron Line today—heavy armor backed by eyes in the treeline.",
        ],
    ),
    (
        "plan_vanguard",
        &[
            "Flight plan Vanguard: rifles first, rotors wide, steel behind to close.",
            "Launching Vanguard—foot screen secures oil, gunships hit flanks next.",
        ],
    ),
    (
        "plan_spearhead",
        &[
            "Flight plan Spearhead: dual barracks blitz their flank on foot first.",
            "Launching Spearhead—no waiting on steel, sweeping hard for their yard.",
        ],
    ),
    // Plan-specific key moments.
    (
        "vanguard_hold",
        &[
            "Helipad coming online. Keeping rifles tight while rotors spool up.",
            "Staging lean at home while the air wing prepares to raid.",
        ],
    ),
    (
        "vanguard_surge",
        &[
            "Gunships swinging wide. Tanks and spotters pushing up the center.",
            "Full Vanguard strike—rockets on the flank, cannons closing forward.",
        ],
    ),
    (
        "rush_alert",
        &[
            "Early foot rush on radar. Diverting every credit to infantry now.",
            "Incoming mass infantry—holding tech until the perimeter clears.",
        ],
    ),
    (
        "spearhead_rush",
        &[
            "First wave rolling wide. Going straight for enemy production pads.",
            "Flanking march underway—rifles and bazookas knocking on their back door.",
        ],
    ),
    (
        "spearhead_all_in",
        &[
            "Full spearhead committed. Flooding the yard until the last pad drops.",
            "Pressing every column onto production—steel closing right behind.",
        ],
    ),
    // Strategic mode shifts.
    (
        "mode_expand",
        &[
            "Expanding the footprint. Unclaimed oil wells fund air superiority.",
            "Switching to expansion telemetry—need steady income for heavy iron.",
        ],
    ),
    (
        "mode_stage",
        &[
            "Holding high ground and linking spotters to long-range cannons.",
            "Staging forward. Eyes in cover, engines idling, waiting for our angle.",
        ],
    ),
    (
        "mode_push",
        &[
            "Green light to advance with {tanks} and {infantry}. Splitting wings.",
            "Pushing now—{army} rolling out on two axes to catch side plates.",
        ],
    ),
    (
        "mode_all_in",
        &[
            "Full flight-deck launch. {army} pressing to close this out.",
            "Overwhelming lift. Committing everything forward on the main line.",
        ],
    ),
    (
        "mode_defend",
        &[
            "Contact near home—{foes} inside the perimeter. Pulling hulls tight.",
            "Perimeter alert. Reversing damaged armor and clearing the yard.",
        ],
    ),
    // Shared FieldEvents.
    (
        "factory_up",
        &[
            "Armor line online. Time to pair steel hulls with forward spotters.",
            "Heavy bay pressurized. First tanks rolling into formation soon.",
        ],
    ),
    (
        "helipad_up",
        &[
            "Helipad clear for launch. Airspace and forest sweeps are ours now.",
            "Rotor deck ready. Fast scouts and rocket runs coming online.",
        ],
    ),
    (
        "derrick_gained",
        &[
            "Another oil well locked in—now holding {derricks}.",
            "Rig captured. Fuel gauge ticking greener at {derricks}.",
        ],
    ),
    (
        "derrick_lost",
        &[
            "Lost a rig off the board. Down to {derricks}; need to answer back.",
            "Enemy seized a well. Recalculating our flank priorities.",
        ],
    ),
    (
        "building_lost",
        &[
            "Structure lost on radar. Tightening the line around surviving pads.",
            "A production pad went dark. Time to stabilize and rebuild.",
        ],
    ),
    (
        "base_raided",
        &[
            "Hostiles in the backyard—{foes} spotted near production.",
            "Air-raid siren on home base. Intercepting immediately.",
        ],
    ),
    (
        "base_secured",
        &[
            "Home sector clear again. Back to mapping the next push.",
            "Perimeter quiet. Sending engineers back to work.",
        ],
    ),
    (
        "armor_sighted",
        &[
            "Enemy armor on scopes. Staging bazookas ahead of our hull line.",
            "Heavy tracks sighted. Keep front armor squared and check the flanks.",
        ],
    ),
    (
        "air_sighted",
        &[
            "Rotors detected in our airspace. Ready bazookas to greet them.",
            "Hostile air contact. Mind the rear armor and keep cover close.",
        ],
    ),
    (
        "artillery",
        &[
            "Cluster confirmed on telemetry. Calling heavy shells downrange.",
            "Good density on target—firing off-map battery now.",
        ],
    ),
    (
        "smoke",
        &[
            "Dropping smoke to break sight lines while we reverse out clean.",
            "Screen out. Blinding their shooters so damaged hulls live.",
        ],
    ),
    // Idle musings.
    (
        "early",
        &[
            "Recon fans launched. Finding oil rigs beats guessing in the dark.",
            "Quiet skies so far. Every second counts toward the first factory.",
        ],
    ),
    (
        "teching",
        &[
            "Banking credits for armor. Scout smart, spend clean.",
            "Saving lift capacity for heavy bays—patience pays at midpoint.",
        ],
    ),
    (
        "saving",
        &[
            "Bank sitting at {credits} credits. Almost ready to pour concrete.",
            "Cash climbing nicely. Next construction crew is nearly funded.",
        ],
    ),
    (
        "massing",
        &[
            "Holding {army} together. Good angles beat raw rushing.",
            "Building a balanced wing—spotters, cannons, and rotor eyes.",
        ],
    ),
    (
        "marching",
        &[
            "Advancing with {army}. Watching the flanks as the line closes.",
            "Columns in motion. Keeping shells flying over friendly heads.",
        ],
    ),
    (
        "skirmish",
        &[
            "Trading pings across the front. Reversing anyone who takes heat.",
            "Light contact at the edge of vision. Probing for weak armor.",
        ],
    ),
    (
        "besieged",
        &[
            "Still clearing {foes} at home. Hold discipline until they crack.",
            "Defense first. Repair after the smoke settles.",
        ],
    ),
    (
        "supply_capped",
        &[
            "Fleet near ceiling. Time to trade steel efficiently.",
            "Hangars full. Looking for a clean opening on an exposed flank.",
        ],
    ),
    (
        "rich",
        &[
            "{credits} credits in the vault. Adding more pads to burn it fast.",
            "Surplus cash on hand—keeping every production bay spinning.",
        ],
    ),
    (
        "broke",
        &[
            "Running lean on reserves. Scrap crews, earn your keep.",
            "Wallet is light—waiting on rigs and salvagers to refill.",
        ],
    ),
    (
        "oil_rich",
        &[
            "Holding {derricks} gives us steady altitude over the midgame.",
            "Strong rig count at {derricks}. Let the income compound.",
        ],
    ),
    (
        "oil_poor",
        &[
            "No rigs secured yet. Need to contest one before falling behind.",
            "Flying on base fuel alone—time to hunt an undefended well.",
        ],
    ),
    (
        "unseen_enemy",
        &[
            "Radar is empty so far. Sweeping the outer lanes carefully.",
            "No sign of their column yet. Keeping spotters in cover.",
        ],
    ),
    (
        "bloodied",
        &[
            "Lost {lost} so far, but salvage keeps the line rolling.",
            "Rough exchanges—tightening reverse pulls to save steel.",
        ],
    ),
    (
        "long_game",
        &[
            "Long sortie. Territory, oil, and clean trades decide the finish.",
            "Late flight phase. One clean flank sweep can tip the whole map.",
        ],
    ),
];

/// Tracks narrative state without affecting gameplay or APM.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Mind {
    watch: FieldWatch,
    stream: ThoughtStream,
    last_mode: StrategicMode,
    started: bool,
}

impl Mind {
    /// Initializes a new narrator mind for `player_id`.
    pub fn new(player_id: u8) -> Self {
        Self {
            watch: FieldWatch::default(),
            stream: ThoughtStream::new(SCRIPT, player_id),
            last_mode: StrategicMode::Opening,
            started: false,
        }
    }

    pub fn attach_script(&mut self) {
        self.stream.attach_script(SCRIPT);
    }

    /// Observes the latest tick state and emits shifts or periodic musings.
    pub fn reflect(
        &mut self,
        obs: &BotObservation<'_>,
        mem: &TacticalMemory,
        playbook: Playbook,
        issued: &[PlayerCommand],
    ) {
        let (report, events) = self.watch.update(obs, issued);
        let mut shifts = Vec::new();

        if !self.started {
            shifts.push(Draft::new(
                playbook.thought_tag(),
                format!("opening with {:?}, {}", playbook, report.summary()),
            ));
        }

        for ev in events {
            shifts.push(ev.draft(&report));
        }
        if self.started && obs.tick < 260 * 20 && mem.rush_alert_until > obs.tick && obs.tick.saturating_sub(mem.rush_alert_until.saturating_sub(800)) < 12 {
            shifts.push(Draft::new(
                "rush_alert",
                format!("rush alert triggered, peak inf {}, {}", mem.enemy_inf_peak, report.summary()),
            ));
        }
        if self.started && mem.mode != self.last_mode {
            let tag = match (playbook, mem.mode) {
                (_, StrategicMode::Opening) => None,
                (Playbook::Vanguard, StrategicMode::Stage) => Some("vanguard_hold"),
                (Playbook::Vanguard, StrategicMode::Push | StrategicMode::AllIn) => {
                    Some("vanguard_surge")
                }
                (Playbook::Spearhead, StrategicMode::Push) => Some("spearhead_rush"),
                (Playbook::Spearhead, StrategicMode::AllIn) => Some("spearhead_all_in"),
                (_, StrategicMode::Expand) => Some("mode_expand"),
                (_, StrategicMode::Stage) => Some("mode_stage"),
                (_, StrategicMode::Push) => Some("mode_push"),
                (_, StrategicMode::AllIn) => Some("mode_all_in"),
                (_, StrategicMode::Defend) => Some("mode_defend"),
            };
            if let Some(t) = tag {
                shifts.push(Draft::new(
                    t,
                    format!("{:?} -> {:?}, {}", self.last_mode, mem.mode, report.summary()),
                ));
            }
        }
        self.last_mode = mem.mode;
        self.started = true;

        let attacking = matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn);
        self.stream
            .update(&report, shifts, || report.moods(attacking));
    }

    /// Returns the pending thought, if one is ready.
    pub fn take(&mut self) -> Option<Thought> {
        self.stream.take()
    }
}
