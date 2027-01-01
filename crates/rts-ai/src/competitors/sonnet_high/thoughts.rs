//! What `sonnet_high` says out loud. See `crate::narrator` for the pacing.
//!
//! Persona: a poetic field commander. Spare, vivid, a little melancholy; sees weather, dust and
//! engines where others see units.

use rts_sim::PlayerCommand;

use crate::narrator::{Draft, FieldEvent, FieldWatch, Script, ThoughtStream, WaveWatch};
use crate::observe::BotObservation;
use crate::thoughts::Thought;

use super::army::{Army, BASE_RECALL};
use super::intel::Intel;
use super::plans::Playbook;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Mind {
    stream: ThoughtStream,
    field: FieldWatch,
    wave: WaveWatch,
    plan: Playbook,
    opened: bool,
    rushed: bool,
    rush_hot: bool,
    held: bool,
    swung: bool,
    raided: bool,
}

/// Stores `now` and reports whether it differs from before.
fn edge(state: &mut bool, now: bool) -> bool {
    std::mem::replace(state, now) != now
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
            plan: Playbook::default(),
            opened: false,
            rushed: false,
            rush_hot: false,
            held: false,
            swung: false,
            raided: false,
        }
    }

    /// Which plan this match follows, so that the first words can give it away.
    pub fn follow(&mut self, plan: Playbook) {
        self.plan = plan;
    }

    /// Reviews the decision just made. Only reads bot state, so it cannot affect play.
    pub fn reflect(
        &mut self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        army: &Army,
        issued: &[PlayerCommand],
    ) {
        let (report, events) = self.field.update(obs, issued);
        let mut shifts = Vec::new();
        if !self.opened {
            self.opened = true;
            let why = format!("map {}x{}", obs.map_width, obs.map_height);
            let tag = match self.plan {
                Playbook::Line => "plan_line",
                Playbook::Storm => "plan_storm",
                Playbook::Thicket => "plan_thicket",
            };
            shifts.push(Draft::new(tag, why));
        }

        let why = || {
            format!(
                "enemy infantry {} in 30s, armor seen {}, factory seen {}",
                intel.rush_size,
                intel.has_seen_armor(),
                intel.factory_seen
            )
        };
        if edge(&mut self.rushed, intel.rush) {
            shifts.push(Draft::new(
                if self.rushed {
                    "rush_alert"
                } else {
                    "rush_over"
                },
                why(),
            ));
        }
        if edge(&mut self.rush_hot, intel.hot) && self.rush_hot {
            shifts.push(Draft::new("rush_hot", why()));
        }
        if edge(&mut self.swung, army.side != 0.0) && self.swung {
            let why = format!("line moves up on flank {}, own {}", army.side, report.mine);
            shifts.push(Draft::new("flank_swing", why));
        }
        if edge(&mut self.held, army.entrenched) && self.held {
            let why = format!("own {}", report.mine);
            shifts.push(Draft::new("trench_line", why));
        }
        if edge(&mut self.raided, !army.raiders.is_empty()) && self.raided {
            let why = format!("own {}", report.mine);
            shifts.push(Draft::new("ambush_set", why));
        }
        if let Some(change) =
            self.wave
                .update(obs, |id| army.is_striker(id), army.is_regrouping(obs.tick))
        {
            let mut draft = change.draft(army.wave_call, &report);
            if draft.tag == "retreat" && army.wave_call.reason == BASE_RECALL {
                draft.tag = "recall";
            }
            // The attacking plans march rifles first: no talk of engines.
            if draft.tag == "attack" && self.plan != Playbook::Line {
                draft.tag = "rifles_go";
            }
            shifts.push(draft);
        }
        shifts.extend(events.into_iter().map(|e: FieldEvent| e.draft(&report)));

        let attacking = self.wave.is_active();
        let line = self.plan == Playbook::Line;
        self.stream.update(&report, shifts, || {
            let mut topics = report.moods(attacking);
            topics.retain(|t| line || t.tag != "massing");
            if army.tanks_in_repair() > 0 {
                let why = format!(
                    "{} tanks in repair, own {}",
                    army.tanks_in_repair(),
                    report.mine
                );
                topics.insert(0, Draft::new("mending", why));
            }
            topics
        });
    }

    pub fn take(&mut self) -> Option<Thought> {
        self.stream.take()
    }
}

const LINES: Script = &[
    ("plan_line", &[
            "We will draw a line of iron across the field, then walk it to your door.",
            "Spades first, then tanks behind them. Every few breaths, one bound nearer.",
            "Let them hurry. Our trench arrives a little at a time.",
    ]),
    ("plan_storm", &[
            "No waiting today. Boots first, engines behind: a storm at your door.",
            "Lace your boots. We come early, in fog, and we keep coming.",
            "The weather turns. A storm is walking toward your house.",
    ]),
    ("plan_thicket", &[
            "Today every bush has a rifle in it. Mind where you send your workers.",
            "No iron for now. Only boots, many boots, and the patience of trees.",
            "We grow like a hedge: slowly, then across your whole garden.",
    ]),
    ("factory_up", &[
            "The Factory breathes. Soon the ground will learn our name.",
            "Steel doors open. Out rolls the thunder.",
            "A Factory stands where grass was. The grass will be avenged by tanks.",
    ]),
    ("helipad_up", &[
            "The Helipad is ready. We have borrowed a piece of the sky.",
            "Rotors turn. The dust stands up to look.",
            "Now we have wings, loud and brief.",
    ]),
    ("derrick_gained", &[
            "A derrick nods for us now. {derricks} in all, bowing to the dusk.",
            "Oil rises, dark and patient. It is ours.",
            "We raised our colors on the derrick. The wind approves.",
    ]),
    ("trench_line", &[
            "Spades down, rifles up. Here the ground is on our side.",
            "A long dark furrow, and iron waiting behind it.",
            "We are planted now. Come and pull us out.",
            "The trench is cold and the tanks hum at our backs.",
    ]),
    ("flank_swing", &[
            "The line stirs. We go the long way, and arrive from the side.",
            "Straight roads are for the hurried. Our trench bends toward your flank.",
            "Lift the spades. We swing wide, and come in where you are not looking.",
    ]),
    ("ambush_set", &[
            "A few of us lie down by your oil. Do come and collect it.",
            "Five rifles in the leaves, very still, very interested.",
    ]),
    ("derrick_lost", &[
            "The derrick bows to another flag tonight.",
            "They have taken the well. The field sounds emptier.",
            "One derrick dark. I can hear the silence from here.",
    ]),
    ("building_lost", &[
            "A roof is gone. The stars come in uninvited.",
            "It fell slowly, then all at once, like most things here.",
            "Smoke where a wall was. We will build again, or we will not.",
    ]),
    ("base_raided", &[
            "{foes} at the gate, and the kettle still warm.",
            "They have come to our door. Wake everyone.",
            "Tracer light on the home walls. Stand fast.",
    ]),
    ("base_secured", &[
            "The yard is quiet. Even the smoke is sitting down.",
            "They are gone. We count the windows, then ourselves.",
            "Home holds. The night exhales.",
    ]),
    ("armor_sighted", &[
            "Iron on the horizon. The birds left first.",
            "Tanks. The ground knew before we did.",
            "I hear their engines. Low, and not alone.",
    ]),
    ("air_sighted", &[
            "A shadow crossed us with no cloud to cast it. Helicopters.",
            "The sky has taken a side, and it is not ours.",
            "Rotors in the haze. Rifles up, eyes up.",
    ]),
    ("artillery", &[
            "I have asked the sky to fall, there, on that one hill.",
            "Listen. That whistle is ours.",
            "The far guns speak once. The hill will not reply.",
    ]),
    ("smoke", &[
            "Let there be fog. Let them shoot at ghosts.",
            "Grey curtains drawn. We move behind them.",
            "We borrow the weather for a while.",
    ]),
    ("attack", &[
            "{tanks} at dusk, engines low. The hill will not hold them. Go.",
            "We leave the lamps behind. Forward, all of you.",
            "The road runs one way tonight. We take it.",
            "{army}, one road, no more waiting.",
    ]),
    ("rifles_go", &[
            "Up, all of you. {infantry} go calling, and they do not knock.",
            "Boots on the road. Their evening is about to get loud.",
            "Now. Before their iron is warm, we are at the window.",
    ]),
    ("retreat", &[
            "Fall back. The field will still be here tomorrow.",
            "Too much fire on that ridge. Come home, all who can.",
            "We turn the engines round. There is no shame in the road back.",
    ]),
    ("recall", &[
            "Smoke behind us, over home. Turn the column around.",
            "The door is open and the wolves know it. Back, all of you.",
            "What use is their hill, if ours is burning? Return.",
    ]),
    ("wave_spent", &[
            "No one answers from the front. Leave a lamp on.",
            "They went out like a tide and did not come in.",
            "The radio is only static now. We begin again.",
    ]),
    ("rush_alert", &[
            "Many boots, moving fast. They mean to end this early.",
            "Infantry, thick as rain. Close ranks by the Barracks.",
            "They come on foot, and in number. Dig.",
    ]),
    ("rush_hot", &[
            "They have crossed the middle ground. Here is the storm.",
            "The rain has reached the door. Hold.",
            "I can count their faces now. Steady.",
    ]),
    ("rush_over", &[
            "The rain has passed. Look: we are still standing.",
            "Their charge broke like surf. Now, the long work.",
            "It is over, the running part. Unclench your hands.",
    ]),
    ("mending", &[
            "Wounded tanks in the Factory bay. Sparks like slow stars.",
            "We mend what we can. Steel forgives more than people do.",
            "A tank limps home. The welders are already humming.",
    ]),
    ("early", &[
            "Tents, crates, a flag with creases still in it.",
            "The first nail goes in. Everything after is echo.",
            "So small a camp. The wind walks through it unchallenged.",
    ]),
    ("saving", &[
            "{credits} credits under the floorboards, dreaming of steel.",
            "We save. Winter teaches this better than war does.",
            "{credits} put by. The furnace is hungry but can wait.",
    ]),
    ("unseen_enemy", &[
            "No one yet. Only grass, moving the way grass does.",
            "Somewhere past the dark they are saying the same of us.",
            "The silence out there has a shape. I am learning it.",
    ]),
    ("skirmish", &[
            "A few shots at the edge of things. Then the crickets again.",
            "Shapes in the scrub. We trade glances and lead.",
            "Flashes on the far slope. A question, not yet an answer.",
    ]),
    ("besieged", &[
            "{foes} among our walls. Every doorway is a front line.",
            "They are in the yard. We answer from the windows.",
            "Home is loud tonight.",
    ]),
    ("marching", &[
            "{army} on the road, and dust enough for twice that.",
            "We go on. The horizon keeps its distance, for now.",
            "Their lights are close. Ours are off.",
            "Treads on stone, on earth, on what was a garden.",
            "No songs on this road. The engines do the singing.",
            "Forward still. The smoke ahead is not our own.",
    ]),
    ("supply_capped", &[
            "The camp is full. Every fire has too many around it.",
            "No more beds. It must be nearly time.",
            "An army this large casts its own weather.",
    ]),
    ("rich", &[
            "{credits} credits, sleeping in a drawer. Coins never held a hill.",
            "The coffers are heavy. The trenches would like a word.",
            "So much gold, so little of it moving.",
    ]),
    ("broke", &[
            "{credits} credits. We patch with string and stubbornness.",
            "Empty pockets. The wind goes right through.",
            "Nothing left to spend but nerve.",
    ]),
    ("oil_rich", &[
            "{derricks} nodding in the dark, each one a slow drum for us.",
            "The oil runs our way. Time does too.",
            "Our wells work through the night. Theirs are fewer.",
            "Black rivers under us, all running home.",
            "The derricks keep time. It is our time they keep.",
    ]),
    ("oil_poor", &[
            "No oil. The lamps burn low.",
            "Every derrick on this map bows to someone else, or no one.",
            "We march thirsty.",
    ]),
    ("teching", &[
            "{infantry} on watch, and a Factory still only a word.",
            "We are small yet. Seeds usually are.",
            "Saving, waiting, watching the tree line.",
            "Hammers by day. By night, the sound of planning.",
            "The foundations are poured. We stand around them like a fire.",
    ]),
    ("massing", &[
            "{tanks} idling behind the ridge. Not yet. Not quite yet.",
            "We gather. A river takes time to become one.",
            "The tanks are warm. I am still listening.",
            "{infantry}, {tanks}. Breath held, engines warm.",
            "The storm is mostly waiting. Ask any cloud.",
    ]),
    ("bloodied", &[
            "{lost} gone. I will learn the names when it is quiet.",
            "The road is lined with our own wrecks. Mind them.",
            "We have paid for this ground, and then paid again.",
    ]),
    ("long_game", &[
            "The battle has grown old, and so have we.",
            "Late now. Even the shells sound tired.",
            "So long at this. I forget what the birds were like.",
    ]),
];
