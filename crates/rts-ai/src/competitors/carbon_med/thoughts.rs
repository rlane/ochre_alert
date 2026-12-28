//! What `carbon_med` says out loud. See `crate::narrator` for the pacing.
//!
//! Persona: an oil baron who sees the war as a ledger. Polite, ruthless, forever thinking of the
//! shareholders. Everything is an asset, a liability or a margin.

use rts_sim::PlayerCommand;

use crate::narrator::{Draft, FieldEvent, FieldWatch, Script, ThoughtStream, WaveWatch};
use crate::observe::BotObservation;
use crate::thoughts::Thought;

use super::memory::TacticalMemory;
use super::plans::Playbook;
use super::skybaron::AirliftPhase;

#[derive(Debug, Clone)]
pub struct Mind {
    stream: ThoughtStream,
    field: FieldWatch,
    wave: WaveWatch,
    opened: bool,
    rushed: bool,
    saving_factory: bool,
    recalling: bool,
    raiding_derrick: bool,
    pulling_back: bool,
    bailiffs_out: bool,
    airlifting: bool,
    gunships_ready: bool,
    closing_books: bool,
    last_flank: i8,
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
            saving_factory: false,
            recalling: false,
            raiding_derrick: false,
            pulling_back: false,
            bailiffs_out: false,
            airlifting: false,
            gunships_ready: false,
            closing_books: false,
            last_flank: 0,
        }
    }

    /// Reviews the decision just made. Only reads bot state, so it cannot affect play.
    pub fn reflect(
        &mut self,
        obs: &BotObservation<'_>,
        mem: &TacticalMemory,
        focus: super::placement::TechFocus,
        issued: &[PlayerCommand],
    ) {
        let (report, events) = self.field.update(obs, issued);
        let mut shifts = Vec::new();
        if !self.opened {
            self.opened = true;
            let why = format!(
                "plan {:?}, tech focus {focus:?}, map {}x{}",
                mem.playbook, obs.map_width, obs.map_height
            );
            shifts.push(Draft::new(mem.playbook.thought_tag(), why));
        }

        if edge(&mut self.rushed, mem.enemy_rush_detected) {
            let why = format!(
                "enemy infantry recent {}, peak {}, advancing {}",
                mem.recent_enemy_inf, mem.peak_pre_t2_enemy_inf, mem.enemy_rush_advancing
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
        if edge(&mut self.saving_factory, mem.saving_second_factory) && self.saving_factory {
            let why = format!(
                "{}, enemy tanks {}",
                report.summary(),
                mem.recent_enemy_tanks
            );
            shifts.push(Draft::new("second_factory", why));
        }
        if edge(&mut self.recalling, !mem.recalling_tank_ids.is_empty()) && self.recalling {
            shifts.push(Draft::new(
                "base_recall",
                format!("recalling {} tanks, threat {:.1}", mem.recalling_tank_ids.len(), mem.base_intruder_pwr),
            ));
        }
        let stealing_derrick = mem.raid_derrick_id.is_some_and(|did| obs.oil_derricks.iter().any(|d| d.id == did && d.team != obs.team_id)) && !mem.raid_tank_ids.is_empty();
        if edge(&mut self.raiding_derrick, stealing_derrick) && self.raiding_derrick {
            shifts.push(Draft::new(
                "derrick_raid",
                format!("escorting derrick steal with {} raid tanks", mem.raid_tank_ids.len()),
            ));
        }
        let in_staging_pullback = mem.committed_attackers.is_empty() && obs.tick < mem.staging_pullback_until;
        if edge(&mut self.pulling_back, in_staging_pullback) && self.pulling_back {
            shifts.push(Draft::new(
                "staging_pullback",
                format!("staging tanks {} vs enemy est {}, pulling hold back", mem.staging_prev_tanks, mem.recent_enemy_tanks),
            ));
        }
        let pre_t2_bailiffs = mem.playbook == Playbook::Foreclose
            && !super::recon::has_complete_t2(obs)
            && mem.committed_attackers.len() >= 4;
        if edge(&mut self.bailiffs_out, pre_t2_bailiffs) && self.bailiffs_out {
            shifts.push(Draft::new(
                "bailiff_march",
                format!("{} flank bailiffs marching on flank {:+}", mem.committed_attackers.len(), mem.foreclose_flank),
            ));
        }
        if mem.playbook == Playbook::Foreclose && mem.foreclose_flank != 0 {
            if self.last_flank != 0 && self.last_flank != mem.foreclose_flank {
                shifts.push(Draft::new(
                    "flank_pivot",
                    format!("pivoting wolfpack flank {:+} -> {:+}", self.last_flank, mem.foreclose_flank),
                ));
            }
            self.last_flank = mem.foreclose_flank;
        }
        let boarding_airlift = mem.playbook == Playbook::Skybaron && mem.airlift.phase == AirliftPhase::Boarding;
        if edge(&mut self.airlifting, boarding_airlift) && self.airlifting {
            shifts.push(Draft::new(
                "airlift_drop",
                format!("boarding {} crew onto helicopter {:?} for derrick {:?}", mem.airlift.crew_ids.len(), mem.airlift.heli_id, mem.airlift.derrick_id),
            ));
        }
        let wing_ready = mem.playbook == Playbook::Skybaron
            && !mem.skybaron_helis_minted.is_empty()
            && (mem.skybaron_helis_minted.len() >= 2 || obs.my_buildings.iter().any(|b| b.kind == rts_sim::types::BuildingKind::Factory));
        if edge(&mut self.gunships_ready, wing_ready) && self.gunships_ready {
            shifts.push(Draft::new(
                "gunship_wing",
                format!("{} gunships minted, locking factory reserve", mem.skybaron_helis_minted.len()),
            ));
        }
        if edge(&mut self.closing_books, mem.closeout_push && !mem.committed_attackers.is_empty()) && self.closing_books {
            shifts.push(Draft::new(
                "closeout_push",
                format!("final liquidation push ({}): {}", mem.wave_call.reason, report.summary()),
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
    ("plan_ledger", &[
            "Balanced books today: hold our ground, build armor, and crush them on margin.",
            "Standard corporate ledger: hold midfield and march when the tanks add up.",
            "We open with a disciplined balance sheet. Heavy armor will close the deal.",
    ]),
    ("plan_foreclose", &[
            "Foreclosure protocol: raiders and early tanks seize their flank wells now.",
            "Immediate repossession! Flank bailiffs and early tanks go straight for oil.",
            "No waiting on the market. Our first tanks leave at once for their wells.",
    ]),
    ("plan_skybaron", &[
            "Airborne acquisition: fast armor into an early air wing. Gunships will rule the sky.",
            "Executive air power is on the budget today. Expect helicopters over your wells.",
            "Combined aviation charter: early gunships and airlifted crews backing our tanks.",
    ]),
    ("bailiff_march", &[
            "Dispatching the bailiffs down the outer flank. Unsecured wells are forfeit.",
            "Field auditors moving down the side lane to repossess their derricks.",
            "Early flank notice served. Please vacate any outer oil wells.",
    ]),
    ("flank_pivot", &[
            "That lane is overcrowded. Pivoting our repo team to the opposite flank.",
            "Rotating capital to the other side of the map. Arbitrage never stands still.",
            "Switching flanks. Defend one well and we foreclose on the other.",
    ]),
    ("airlift_drop", &[
            "Boarding an airborne survey crew. That distant derrick needs management.",
            "Executive airlift departing with engineers. Roads are for the competition.",
            "Flying a takeover crew straight to an unguarded well.",
    ]),
    ("gunship_wing", &[
            "Gunship wing airborne. Locking funds for heavy ground armor next.",
            "Air wing financed. Now we budget for the Factory behind it.",
            "The gunships hold the sky; accounting is ordering tanks to close.",
    ]),
    ("closeout_push", &[
            "Their line is insolvent. Liquidating their factories directly.",
            "Final audit in progress. Go straight for their plants and close the books.",
            "The margin is decisive. March on their buildings and settle the account.",
    ]),
    ("factory_up", &[
            "Factory operational. We are now a heavy industry.",
            "Capital expenditure complete. Tanks begin shipping shortly.",
            "The Factory is up. Expect our product at your door.",
    ]),
    ("helipad_up", &[
            "Helipad open. The board insists on executive travel.",
            "Aviation division online. Strictly a growth investment.",
            "We have diversified into helicopters.",
    ]),
    ("derrick_gained", &[
            "Derrick acquired. We now hold {derricks}. Shareholders will be thrilled.",
            "Black gold. {derricks} on the books.",
            "Another well comes online. The dividend writes itself.",
    ]),
    ("derrick_lost", &[
            "A derrick has left the portfolio. This will be litigated.",
            "Someone is pumping MY oil. Unacceptable.",
            "Oil revenue down. Heads will roll in accounting.",
    ]),
    ("building_lost", &[
            "Writing off one building. The insurers will not enjoy this.",
            "That was a depreciating asset. It has finished depreciating.",
            "Property loss recorded. I shall be forwarding an invoice.",
    ]),
    ("base_raided", &[
            "{foes} on company property. Security!",
            "This is a private facility. You lack an appointment.",
            "A hostile bid at headquarters. Rejecting it with prejudice.",
    ]),
    ("base_secured", &[
            "Premises cleared. Resume normal business hours.",
            "Hostile bid defeated. The stock recovers.",
            "Headquarters secure. Do bill them for the carpets.",
    ]),
    ("armor_sighted", &[
            "The competition has entered the tank market.",
            "Enemy armor. Our analysts predicted this. Late, but they did.",
            "They bought tanks. I do hope they kept the receipts.",
    ]),
    ("air_sighted", &[
            "Enemy aircraft. Increase the rifle budget.",
            "They have invested in aviation. I intend to crash that market.",
            "Helicopters overhead. An unhedged risk, until now.",
    ]),
    ("artillery", &[
            "Authorizing off-map artillery. Itemize the craters.",
            "Artillery approved. The return on this should be immediate.",
            "A sizeable deposit is being made at your location.",
    ]),
    ("smoke", &[
            "Smoke deployed. We value our privacy.",
            "Off-the-books smoke screen, please.",
            "Obscuring the books. I mean, the battlefield.",
    ]),
    ("attack", &[
            "Launching the takeover: {tanks}, {infantry}. Sign here.",
            "The merger proceeds. It is not a merger of equals.",
            "Deploying capital. All of it, in your direction.",
            "The board has voted. We are expanding into your base.",
    ]),
    ("retreat", &[
            "Cutting our losses. Sound fiscal policy.",
            "The front is overpriced. We withdraw until it corrects.",
            "Pulling the investment. The numbers did not support it.",
    ]),
    ("wave_spent", &[
            "The entire expedition is a write-off. I need a moment.",
            "Total loss of deployed capital. Restructuring now.",
            "No survivors to put on payroll. Noted in the footnotes.",
    ]),
    ("rush_alert", &[
            "A rush on the bank! Infantry to the doors.",
            "They sent the cheap labor all at once. Fortify.",
            "Mass infantry. An aggressive pricing strategy, I must say.",
    ]),
    ("rush_over", &[
            "The bank run is over. Our reserves held.",
            "Their rush went bankrupt. Back to growth.",
            "Crisis averted. Resuming long-term planning.",
    ]),
    ("second_factory", &[
            "We are winning enough to franchise. Saving for a second Factory.",
            "Demand exceeds supply. Budgeting for another Factory.",
            "Profits are up. Time to double the production line.",
    ]),
    ("base_recall", &[
            "Headquarters is under fire. Recalling the armored division at once.",
            "Protect the plant! Assets mean nothing if the office burns.",
            "Emergency board meeting at home base. All tanks report back.",
    ]),
    ("derrick_raid", &[
            "Foreclosing on an exposed oil well. Sending two tanks and an auditor.",
            "That derrick lacks proper security. Dispatching an armored repo team.",
            "Acquiring a neglected well on the flank. Pure arbitrage.",
    ]),
    ("staging_pullback", &[
            "Unfavorable midfield spread. Consolidating our tanks closer to the plant.",
            "We decline to fight at a discount. Pulling the line back to wait for deliveries.",
            "Shortening the supply line until the next batch of armor clears the factory.",
    ]),
    ("early", &[
            "Groundbreaking ceremony underway. Please admire the Barracks.",
            "Day one of operations. The ledger is still beautifully clean.",
            "Hiring has begun. Benefits are minimal.",
    ]),
    ("saving", &[
            "{credits} credits accruing. Compound interest is a weapon.",
            "The Factory fund stands at {credits}. Donations welcome.",
            "Holding {credits} in reserve. Impulse purchases lose wars.",
    ]),
    ("unseen_enemy", &[
            "No sign of the competition. A monopoly, perhaps?",
            "Market research finds no rivals nearby. I doubt the research.",
            "The opposition is not returning our calls.",
    ]),
    ("skirmish", &[
            "Minor dispute in the field. Legal is handling it. With rifles.",
            "Competitors sampling our territory. No free samples.",
            "Some light haggling at the border.",
    ]),
    ("besieged", &[
            "{foes} loitering at headquarters. Terrible for morale and margins.",
            "Working through the siege. Overtime is not authorized.",
            "They are damaging the lobby. Do you know what marble costs?",
    ]),
    ("marching", &[
            "{army} in the field, all of them fully amortized.",
            "The expansion continues. Please hold your complaints.",
            "We are at their door, and we did not come to sell.",
            "On site and renegotiating the terms, loudly.",
            "This is what we call market penetration.",
            "Progress report: forward. Next report: also forward.",
    ]),
    ("supply_capped", &[
            "Fully staffed. Hiring freeze in effect.",
            "Payroll is at its limit. Time those employees earned their keep.",
            "No vacancies. The army is at capacity.",
    ]),
    ("rich", &[
            "{credits} credits in reserve. Idle money makes me itch.",
            "Cash on hand: {credits}. Someone find me something to buy.",
            "The vault is full. An excellent, if lazy, problem.",
    ]),
    ("broke", &[
            "{credits} credits. We are, technically, illiquid.",
            "Cash flow is tight. Nobody tell the shareholders.",
            "Reinvested every last credit. Boldly. Terrifyingly.",
    ]),
    ("oil_rich", &[
            "{derricks} pumping. You will find war expensive. I do not.",
            "Oil income leads the market. Time is on my payroll.",
            "We control the supply. That usually settles things.",
            "The wells never sleep. Nor do the invoices.",
            "Every minute this lasts, I get richer. Do take your time.",
    ]),
    ("oil_poor", &[
            "An oil company with no oil. The irony is not lost on me.",
            "No derricks in the portfolio. The quarterly report will be fiction.",
            "I would trade {infantry} for one working derrick.",
    ]),
    ("teching", &[
            "Saving for the Factory. {credits} credits set aside so far.",
            "Early quarter. Low overhead, modest army, grand ambitions.",
            "Sound businesses start with a budget. And {infantry}.",
            "The blueprints are drawn. The concrete is on order.",
            "Our growth plan is conservative. Its conclusion is not.",
    ]),
    ("massing", &[
            "{tanks} in inventory. Shipping when the order is large enough.",
            "Building inventory. One never invades at retail.",
            "The next offering is being prepared. Demand will be involuntary.",
            "Stockpiling. Scarcity is for the other side.",
            "{tanks}, {infantry}. The quarterly offensive is nearly funded.",
    ]),
    ("bloodied", &[
            "{lost} written off to date. The ledger is mostly red ink.",
            "Casualties at {lost}. We are reviewing the pension plan.",
            "This war is running over budget.",
    ]),
    ("long_game", &[
            "A long war favors deep pockets. Mine are tailored for it.",
            "We enter the fourth quarter. The auditors are asleep.",
            "This has gone on for ages. I bill by the hour, mind you.",
    ]),
];
