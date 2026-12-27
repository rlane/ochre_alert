//! Game plans: the different ways in which one bot can play a match.
//!
//! A bot lists its plans in [`CompetitorBot::plans`](crate::CompetitorBot::plans). It does not
//! choose among them, because a bot tuned for winning would always choose the same one. Whoever
//! runs the match draws one: `rts-arena` from the match seed, and a real match at random.

/// One way to play a match, for example "early air" or "infantry rush".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    /// Short and stable, for specs such as `bot:neon_high#air`: lowercase letters, digits and `_`.
    pub name: &'static str,
    /// What an opponent would notice, in one line.
    pub summary: &'static str,
}

/// Index of the plan that the random number `draw` stands for. Zero if there are no plans.
pub fn draw_plan(plans: &[Plan], draw: u64) -> usize {
    // SplitMix64, so that seeds in a row do not simply take turns.
    let mut z = draw.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((z ^ (z >> 31)) % plans.len().max(1) as u64) as usize
}

/// Index of the plan with this name.
pub fn find_plan(plans: &[Plan], name: &str) -> Option<usize> {
    plans.iter().position(|p| p.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_use_every_plan_about_equally() {
        const PLANS: [Plan; 3] = [Plan { name: "p", summary: "" }; 3];
        let mut counts = [0; 3];
        for draw in 0..3000 {
            counts[draw_plan(&PLANS, draw)] += 1;
        }
        assert!(counts.iter().all(|&n| (900..1100).contains(&n)), "{counts:?}");
        assert_eq!(draw_plan(&[], 7), 0);
    }
}
