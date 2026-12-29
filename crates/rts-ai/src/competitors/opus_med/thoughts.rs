//! What `opus_med` says out loud. See `crate::narrator` for the pacing.
//!
//! Persona: an overthinking philosopher-general. Earnest, footnoted, always weighing one more
//! alternative, and now and then startled by its own decisiveness.

use rts_sim::types::UnitKind;
use rts_sim::PlayerCommand;

use crate::narrator::{Draft, FieldEvent, FieldWatch, Script, ThoughtStream, WaveWatch};
use crate::observe::BotObservation;
use crate::thoughts::Thought;

use super::geom::has_team;
use super::memory::TacticalMemory;
use super::plans::Playbook;

/// Combat power (Infantry = 1) destroyed beyond our own losses that counts as clearly ahead.
const CLEAR_LEAD: f32 = 12.0;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Mind {
    stream: ThoughtStream,
    field: FieldWatch,
    wave: WaveWatch,
    opened: bool,
    /// `Some(true)` while clearly ahead on value destroyed, `Some(false)` while clearly behind.
    ahead: Option<bool>,
    /// Tick of the last charge at unseen guns.
    charged: u32,
    /// The army has moved up to the midfield for the end of the match.
    centered: bool,
    /// Tick of the last march around the side.
    flanked: u32,
    /// A lone player's waiting army has moved up.
    creeping: bool,
    /// Tick of the last look at a parked enemy army.
    spied: u32,
    /// Soldiers are on their way to a Derrick on the enemy half.
    raiding: bool,
    /// Marches of the siege plan announced so far, its first trenches, and the last tick of a storm.
    marches: u32,
    dug_in: bool,
    stormed: u32,
    /// The airstrike plan has its first Helicopter.
    airborne: bool,
    /// The marches have ended.
    repelled: bool,
    flooding: bool,
    /// The alarm about a rush, and its end, have been announced.
    alarmed: bool,
    relieved: bool,
}

impl Mind {
    pub fn attach_script(&mut self) {
        self.stream.attach_script(LINES);
    }

    pub fn new(player_id: u8) -> Self {
        Self {
            stream: ThoughtStream::new(LINES, player_id),
            field: FieldWatch::default(),
            wave: WaveWatch::default(),
            opened: false,
            ahead: None,
            charged: 0,
            centered: false,
            flanked: 0,
            creeping: false,
            spied: 0,
            raiding: false,
            marches: 0,
            dug_in: false,
            stormed: 0,
            airborne: false,
            repelled: false,
            flooding: false,
            alarmed: false,
            relieved: false,
        }
    }

    /// Reviews the decision just made. Only reads bot state, so it cannot affect play.
    pub fn reflect(
        &mut self,
        obs: &BotObservation<'_>,
        mem: &TacticalMemory,
        issued: &[PlayerCommand],
    ) {
        let (report, events) = self.field.update(obs, issued);
        let mut shifts = Vec::new();
        if !self.opened {
            self.opened = true;
            let why = format!("map {}x{}", obs.map_width, obs.map_height);
            let tag = match mem.playbook {
                Playbook::Gunline => "plan_gunline",
                Playbook::Siege => "plan_siege",
                Playbook::Airstrike => "plan_airstrike",
            };
            shifts.push(Draft::new(tag, why));
        }

        if let Some((tick, ours, guns)) = mem.charge {
            // One charge is many orders: only the first after a pause is news.
            if tick > self.charged + 600 {
                let why = format!("{guns} guns seen or heard vs {ours:.1} healthy tanks");
                shifts.push(Draft::new("charge_guns", why));
            }
            self.charged = self.charged.max(tick);
        }
        if let Some(tick) = mem.flanked {
            if tick > self.flanked + 1200 {
                let tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count();
                let other = if has_team(obs) { "ally joins" } else { "a wing comes" };
                shifts.push(Draft::new("two_fronts", format!("own {tanks} tanks, {other} from another side")));
            }
            self.flanked = self.flanked.max(tick);
        }
        if let Some(tick) = mem.siege_seen {
            if self.spied == 0 || tick > self.spied + 1200 {
                let theirs = obs.enemy_units.iter().filter(|u| u.kind == UnitKind::Tank).count();
                shifts.push(Draft::new("spy_in_place", format!("{theirs} parked tanks in view, saving for artillery")));
            }
            self.spied = self.spied.max(tick);
        }
        if mem.creeping && !self.creeping {
            self.creeping = true;
            let tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count();
            shifts.push(Draft::new("creep_forward", format!("own {tanks} tanks, still waiting, holding ground")));
        }
        let raiding = !mem.escorts.is_empty();
        if raiding && !self.raiding {
            let ours = obs.oil_derricks.iter().filter(|d| d.team == obs.team_id).count();
            shifts.push(Draft::new("oil_raid", format!("{} escorts out, own {ours} derricks", mem.escorts.len())));
        }
        self.raiding = raiding;
        if mem.siege.marches > self.marches {
            self.marches = mem.siege.marches;
            shifts.push(Draft::new("siege_march", format!("march {}, {} soldiers", self.marches, mem.siege.marched)));
        }
        if mem.siege.trench.is_some() && !self.dug_in {
            self.dug_in = true;
            shifts.push(Draft::new("trenches", format!("{} soldiers at the front", mem.siege.crew.len())));
        }
        if mem.siege.storm && obs.tick > self.stormed + 1800 {
            shifts.push(Draft::new("storm", format!("{} soldiers, few defenders", mem.siege.crew.len())));
        }
        if mem.siege.storm {
            self.stormed = obs.tick;
        }
        if mem.siege.flood && !self.flooding {
            self.flooding = true;
            // The march starts over, now with everybody.
            self.marches = mem.siege.marches;
            let theirs = mem.enemy_count_est(obs.tick, UnitKind::Helicopter);
            shifts.push(Draft::new("bazooka_march", format!("{theirs} enemy helicopters seen, no more of ours")));
        }
        if mem.siege.repelled && !self.repelled {
            self.repelled = true;
            shifts.push(Draft::new("repelled", format!("{} soldiers left, turning to tanks", mem.siege.crew.len())));
        }
        if mem.rush.active(obs.tick) && !self.alarmed {
            self.alarmed = true;
            shifts.push(Draft::new("rush_seen", format!("{} soldiers seen, {} guards wanted", mem.rush.peak, mem.guards_wanted(obs))));
        }
        if mem.rush.broken && !self.relieved {
            self.relieved = true;
            shifts.push(Draft::new("rush_broken", format!("killed {:.0} vs lost {:.0} power", mem.enemy_killed_value, mem.my_lost_value)));
        }
        if mem.playbook == Playbook::Airstrike && !self.airborne && !mem.helis_built.is_empty() {
            self.airborne = true;
            shifts.push(Draft::new("first_flight", format!("first helicopter at {}s", obs.tick / 20)));
        }
        if mem.forward && !self.centered {
            self.centered = true;
            let why = format!("time runs out at {}s, base is quiet", obs.tick / 20);
            shifts.push(Draft::new("hold_center", why));
        }
        let balance = mem.enemy_killed_value - mem.my_lost_value;
        let ahead = match balance {
            b if b >= CLEAR_LEAD => Some(true),
            b if b <= -CLEAR_LEAD => Some(false),
            _ => self.ahead,
        };
        if ahead != self.ahead {
            self.ahead = ahead;
            let tag = if ahead == Some(true) {
                "winning_trades"
            } else {
                "losing_trades"
            };
            let why = format!(
                "killed {:.0} vs lost {:.0} power",
                mem.enemy_killed_value, mem.my_lost_value
            );
            shifts.push(Draft::new(tag, why));
        }
        if let Some(change) = self.wave.update(
            obs,
            |id| mem.committed_attackers.contains(&id),
            obs.tick < mem.retreat_until,
        ) {
            shifts.push(change.draft(mem.wave_call, &report));
        }
        shifts.extend(events.into_iter().map(|e: FieldEvent| e.draft(&report)));

        let attacking = self.wave.is_active();
        self.stream.update(&report, shifts, || {
            let mut topics = report.moods(attacking);
            // The other plans do not count Tanks, and do not wait for certainty either.
            let has_tanks = obs.my_units.iter().any(|u| u.kind == UnitKind::Tank);
            topics.retain(|t| t.tag != "massing" || has_tanks || mem.playbook == Playbook::Gunline);
            let why = format!(
                "enemy power est {:.1}, prior {:.1}, retreats {}",
                mem.enemy_power_est(obs.tick),
                mem.enemy_army_prior(obs),
                mem.retreats
            );
            topics.push(Draft::new("pondering_enemy", why));
            topics
        });
    }

    pub fn take(&mut self) -> Option<Thought> {
        self.stream.take()
    }
}

const LINES: Script = &[
    // The first line of a match gives the plan away.
    ("plan_gunline", &[
            "My plan: tanks, patience, and one large argument at the end.",
            "I shall wait behind a line of tanks until waiting becomes absurd.",
            "Let them come to my guns. If they decline, I will come to theirs.",
    ]),
    ("plan_siege", &[
            "My plan: a siege. We shall bring shovels, and many people to hold them.",
            "Tanks are late today. My infantry will dig in at your doorstep instead.",
            "I have reread the chapter on trenches. Expect them near your base, soon.",
    ]),
    ("plan_airstrike", &[
            "My plan: a Helipad long before a Factory. The ground can wait.",
            "Today I trust the sky. Hide your engineers, on principle.",
            "Helicopters, not tanks. I weighed both, and tanks were heavier.",
    ]),
    ("siege_march", &[
            "The infantry is leaving. They took the shovels, so they mean it.",
            "We march on their base. On foot, which leaves time for doubts.",
            "Everyone out! I had one more footnote, but they are already walking.",
    ]),
    ("trenches", &[
            "We are digging in beside their base. A home, of sorts.",
            "The trenches are in place. Shells pass over; so, I hope, will this.",
            "Dug in at their door. We shall knock with bazookas.",
    ]),
    ("storm", &[
            "Few defenders remain. Out of the trenches. I cannot believe I said that.",
            "Enough digging. Forward! Before I think of a reason not to.",
            "The siege has concluded. The storm is its final paragraph.",
    ]),
    ("bazooka_march", &[
        "They own the sky. Then I shall send everyone with a bazooka to their airfield.",
        "I concede the air on principle, and walk to their base out of spite.",
        "More helicopters would be a rebuttal. Infantry with rockets is a conclusion.",
    ]),
    ("repelled", &[
            "They held. Very well: the same argument again, but with tanks.",
            "The infantry's case was rejected. We appeal, with armor.",
            "That did not work. I will be honest about it, and then buy a Factory.",
    ]),
    ("rush_seen", &[
            "A crowd is coming on foot. Everyone to the line, shovels included.",
            "So many boots, so early. I had hoped to finish my tea. Dig in!",
            "They are rushing us. I planned for this, between two other worries.",
    ]),
    ("rush_broken", &[
            "Their rush is spent. Now it is our turn to be impulsive.",
            "The line held! I should like to doubt it, but the field is empty.",
            "They gave everything at once. The reply will be more considered.",
    ]),
    ("first_flight", &[
            "The first helicopter is up. Their engineers should look up, too.",
            "Airborne! From here, all their plans look very small.",
            "We fly. I have considered falling, and decided against it.",
    ]),
    ("factory_up", &[
            "The Factory exists. Therefore, tanks.",
            "Factory complete. I had prepared remarks, but tanks are more concise.",
            "A Factory at last. The hypothesis now has treads.",
    ]),
    ("helipad_up", &[
            "A Helipad. I have decided to think in three dimensions.",
            "The Helipad is ready. Tanks cannot look up, which I find persuasive.",
            "Up, then. Most of my objections were about mud anyway.",
    ]),
    ("charge_guns", &[
            "Shells from nowhere. Nowhere has an address, and we are driving there.",
            "I cannot see their guns, but I can hear them. Forward, reluctantly!",
            "Standing still under fire is a position I can no longer defend.",
    ]),
    ("two_fronts", &[
            "Every argument has two sides. So will this attack.",
            "We arrive from two directions. Let them decide which one to regret.",
            "One road for them, another for us. We shall all agree at the end.",
    ]),
    ("hold_center", &[
            "Time is short. To the middle, where all moderate positions are held.",
            "We move to the center. I have always wanted to be balanced.",
    ]),
    ("derrick_gained", &[
            "We hold {derricks} now. Do we own the oil, or does it own us?",
            "A derrick is ours. I feel responsible for it.",
            "Derrick captured. Small, steady advantages: my favorite kind.",
    ]),
    ("derrick_lost", &[
            "We lost a derrick. I blame an assumption in paragraph two.",
            "The derrick is theirs now. Impermanence, and also a real income problem.",
            "One derrick fewer. I should have worried about that one more.",
    ]),
    ("building_lost", &[
            "A building is gone. I had grown attached, which was my first mistake.",
            "We lost a structure. Revising several beliefs at once.",
            "It stood for something. Now it does not stand.",
    ]),
    ("base_raided", &[
            "{foes} at the base. This was risk number three on my list.",
            "They are here. I would like to finish my thought, but apparently not.",
            "An attack on the base! Contemplation is suspended.",
    ]),
    ("base_secured", &[
            "The base is quiet. I will now worry about why.",
            "They are gone. On reflection, that went acceptably.",
            "Safe again. Resuming contemplation where I left off.",
    ]),
    ("armor_sighted", &[
            "They have tanks. This confirms a fear I had been carefully hedging.",
            "Enemy armor sighted. Updating my beliefs, and my posture.",
            "A tank. So it is to be that kind of conversation.",
    ]),
    ("air_sighted", &[
            "Helicopters. I had assigned that a modest probability.",
            "They have taken to the air. Everyone, please consider looking up.",
            "Enemy aircraft. My plan was distressingly two-dimensional.",
    ]),
    ("artillery", &[
            "I weighed the ethics of artillery. Then I weighed the target. Firing.",
            "Calling artillery. The argument from a great height.",
            "A thousand credits to make one point. I do hope it lands.",
    ]),
    ("creep_forward", &[
            "We shall wait, but closer. Patience need not mean staying home.",
            "A few steps forward. The ground was empty, and I do dislike waste.",
    ]),
    ("oil_raid", &[
            "Two soldiers go to look at their oil. Looking is how it always begins.",
            "Is it theft if the ground never agreed to be owned? We shall find out.",
    ]),
    ("spy_in_place", &[
            "One of us hides where they sleep. I envy his certainty.",
            "Our lookout can see them all. They have not thought to look at the trees.",
    ]),
    ("smoke", &[
            "Smoke out. Let us all share my uncertainty for a moment.",
            "Obscuring the field. Now nobody knows, not just me.",
            "Smoke deployed. Ambiguity has its uses.",
    ]),
    ("attack", &[
            "I have considered nine plans. Eight were retreating. We attack.",
            "The numbers favor us, with error bars. Go, before I reconsider.",
            "{tanks}, {infantry}, and one conviction. Forward.",
            "I am as sure as I ever get. Which is to say: advance.",
    ]),
    ("retreat", &[
            "We withdraw. I was persuaded by their argument, which was larger.",
            "Falling back. Changing one's mind is a strength, I keep saying.",
            "I reconsidered. The tanks were relieved that I did.",
    ]),
    ("wave_spent", &[
            "The attack is over because the attackers are. I will write this up.",
            "Nobody left out there. I would like to revisit several decisions.",
            "That did not go as modeled. The model apologizes.",
    ]),
    ("winning_trades", &[
            "We are winning the exchanges. I distrust it, but I will take it.",
            "Their losses outweigh ours. Cautious optimism, emphasis on both words.",
            "The evidence suggests we are ahead. I have checked twice.",
    ]),
    ("losing_trades", &[
            "We are losing the exchanges. Something in my reasoning is expensive.",
            "They destroy more than we do. An unflattering trend.",
            "The trades run against us. Time for plan six.",
    ]),
    ("early", &[
            "One building so far. I checked the alternatives. Twice.",
            "The opening is going to plan, which makes me suspicious.",
            "So few units, so many possible regrets.",
    ]),
    ("saving", &[
            "{credits} credits saved. Deferred gratification, with a deadline.",
            "I could spend this now. I will not. I did think about it, though.",
            "{credits} set aside. The Factory is a promise I am keeping.",
    ]),
    ("unseen_enemy", &[
            "No enemy yet. Absence of evidence, and so forth.",
            "I have not met them. In my head we have already argued at length.",
            "They are out there. Or I have badly misread the premise.",
    ]),
    ("skirmish", &[
            "A small exchange. I am trying not to generalize from it.",
            "Contact, but nothing conclusive. My usual condition.",
            "They are testing us. I do respect a good experiment.",
    ]),
    ("besieged", &[
            "{foes} in our base, all of them missing the nuance.",
            "Defending. It is hard to think with all this shelling.",
            "We hold. I have several reasons, but mainly we must.",
    ]),
    ("marching", &[
            "We advance. I am reviewing the decision as we go.",
            "{army} strong, and mid-argument. Pressing the point.",
            "The attack continues. No regrets yet; I have scheduled some.",
            "Onward. The counterarguments are shooting, but onward.",
            "If this is a mistake, it is at least a well-organized one.",
            "So far the attack agrees with the theory.",
    ]),
    ("supply_capped", &[
            "The army is nearly full. More would be excess; this is merely a lot.",
            "At capacity. I can no longer solve this by building one more tank.",
            "We have enough units. I never thought I would say it.",
    ]),
    ("rich", &[
            "{credits} credits unspent. Indecision, but well funded.",
            "We are wealthy. I have a list of options. That is the problem.",
            "{credits} credits. Money is potential, and I am overflowing with it.",
    ]),
    ("broke", &[
            "{credits} credits. Poverty does simplify the decision tree.",
            "We have spent everything. At least I cannot second-guess the savings.",
            "No money. The unexamined budget was not worth having.",
    ]),
    ("oil_rich", &[
            "{derricks} in hand. Patience compounds, and so does oil.",
            "We out-earn them. Time is an argument, and it agrees with me.",
            "The derricks are ours. A sturdy premise to build on.",
            "The oil favors us. I shall try not to be smug about it. There.",
            "A lead in income. Now to avoid being clever with it.",
    ]),
    ("oil_poor", &[
            "We have no derricks. I notice this constantly.",
            "Without oil, all my plans carry an asterisk.",
            "No derricks. I would call it a choice, but honesty forbids.",
    ]),
    ("teching", &[
            "Saving for a Factory. Until then, {infantry} and a great deal of thought.",
            "Early days. The board is mostly possibility.",
            "I am building toward something. I will know it when it has treads.",
            "The plan is sound. I say this mostly to myself.",
            "We wait. Patience is only planning with worse posture.",
    ]),
    ("massing", &[
            "{tanks} so far. Is that enough? Define enough.",
            "Gathering strength. Attacking at parity is how philosophers die.",
            "Not yet. My threshold for certainty is, admittedly, high.",
            "{tanks}, {infantry}. I would feel better with one more of each.",
            "Preparing. I have drafted the attack; now I am editing it.",
    ]),
    ("bloodied", &[
            "{lost} lost. I remember each of them, chiefly as data.",
            "The cost so far is {lost}. I hope the thesis is worth it.",
            "A costly game. I would like to have been wiser sooner.",
    ]),
    ("long_game", &[
            "A long game. I have used the time to doubt everything twice.",
            "We are deep into it now. Finally, enough evidence to decide.",
            "At this hour the only fresh idea is to win.",
    ]),
    ("pondering_enemy", &[
            "I keep an estimate of their army. It keeps me up at night.",
            "What are they building? I have a guess, and a guess about the guess.",
            "Their strength is uncertain. Mine is too. We have that in common.",
    ]),
];
