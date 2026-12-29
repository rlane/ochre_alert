//! What bots say they are thinking, for players and match traces.
//!
//! A bot writes a line whenever it likes, through [`CompetitorBot::take_thought`]. Whoever runs the
//! bot passes the lines through a [`ThoughtFilter`], which keeps them short and rare. So the limits
//! hold for every bot, and are the same in the arena, on a server and in the browser.
//!
//! [`CompetitorBot::take_thought`]: crate::CompetitorBot::take_thought

use rts_sim::types::SIM_TICK_HZ;
use serde::{Deserialize, Serialize};

/// Longer thoughts are cut. Counts characters, not bytes.
pub const MAX_THOUGHT_CHARS: usize = 79;
/// Ticks from one thought of a bot to its next. Thoughts that come sooner are dropped.
pub const THOUGHT_INTERVAL_TICKS: u32 = SIM_TICK_HZ + 1;

/// What a bot thinks and why. Players only see `text`; the rest is for match logs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Thought {
    /// The bot's plan or situation just changed, as opposed to an idle musing.
    pub is_shift: bool,
    /// Stable `snake_case` label for counting across matches, such as `attack`.
    pub tag: String,
    /// The real reason, with its key numbers.
    pub why: String,
    /// The line shown to players, in the bot's own voice.
    pub text: String,
}

/// A thought that passed the filter. The JSON form is for the web client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BotThought {
    pub player_id: u8,
    pub team_id: u8,
    /// The bot's name in the match.
    pub name: String,
    pub tick: u32,
    #[serde(flatten, serialize_with = "serialize_spoken")]
    pub thought: Thought,
}

/// Leaves out what is only for logs.
fn serialize_spoken<S: serde::Serializer>(thought: &Thought, s: S) -> Result<S::Ok, S::Error> {
    use serde::ser::SerializeMap;
    let mut map = s.serialize_map(None)?;
    map.serialize_entry("isShift", &thought.is_shift)?;
    map.serialize_entry("text", &thought.text)?;
    map.end()
}

/// Enforces the limits on the thoughts of one bot.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ThoughtFilter {
    last: Option<(u32, String)>,
}

impl ThoughtFilter {
    /// What to show of a bot's thought at `tick`. `None` if it is empty, too soon after the last
    /// one, or says the same.
    pub fn admit(&mut self, tick: u32, raw: Thought) -> Option<Thought> {
        let text = tidy(&raw.text);
        let is_repeat = |(last_tick, last_text): &(u32, String)| {
            // A lower tick than the last means that the match was restarted.
            let too_soon = (*last_tick..*last_tick + THOUGHT_INTERVAL_TICKS).contains(&tick);
            too_soon || *last_text == text
        };
        if text.is_empty() || self.last.as_ref().is_some_and(is_repeat) {
            return None;
        }
        self.last = Some((tick, text.clone()));
        Some(Thought { text, ..raw })
    }
}

/// One line without control characters, of at most [`MAX_THOUGHT_CHARS`].
fn tidy(raw: &str) -> String {
    let visible = raw.replace(char::is_control, " ");
    let text = visible.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= MAX_THOUGHT_CHARS {
        return text;
    }
    let cut: String = text.chars().take(MAX_THOUGHT_CHARS - 1).collect();
    format!("{}…", cut.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn admit(filter: &mut ThoughtFilter, tick: u32, text: &str) -> Option<String> {
        let text = text.to_string();
        let thought = Thought { text, ..Thought::default() };
        filter.admit(tick, thought).map(|t| t.text)
    }

    #[test]
    fn thoughts_are_short_single_lines() {
        let mut filter = ThoughtFilter::default();
        assert_eq!(
            admit(&mut filter, 0, "  Enemy tanks\n\tincoming \u{7}! "),
            Some("Enemy tanks incoming !".to_string())
        );
        let long = admit(&mut filter, 100, &"ü".repeat(200)).unwrap();
        assert_eq!(long.chars().count(), MAX_THOUGHT_CHARS);
        assert!(long.ends_with('…'));
        assert_eq!(admit(&mut filter, 200, " \n "), None);
    }

    #[test]
    fn thoughts_come_less_than_once_per_second() {
        let mut filter = ThoughtFilter::default();
        let admitted: Vec<u32> = (0..200)
            .filter(|&t| admit(&mut filter, t, &format!("Thought {t}")).is_some())
            .collect();
        assert_eq!(admitted, (0..200).step_by(21).collect::<Vec<_>>());
    }

    #[test]
    fn a_repeated_thought_is_said_once() {
        let mut filter = ThoughtFilter::default();
        assert!(admit(&mut filter, 0, "Massing tanks").is_some());
        assert!(admit(&mut filter, 500, "Massing  tanks").is_none());
        assert!(admit(&mut filter, 501, "Attacking").is_some());
        assert!(admit(&mut filter, 3, "New match").is_some(), "after a restart");
    }
}
