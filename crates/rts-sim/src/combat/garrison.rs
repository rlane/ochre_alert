//! Walls stop most, but not all, of what is fired at the units inside a building.

use super::damage::{apply_ordnance_unit_damage, apply_unit_damage};
use super::random::{det_chance, det_index};
use super::Battlefield;
use crate::types::{KillCause, ProjectileKind};

/// Keep these rolls apart from the one for the spread of the same shot.
const HIT_SALT: u32 = 0x5BD1_E995;
const VICTIM_SALT: u32 = 0x1B87_3593;

impl Battlefield<'_> {
    /// Indices of the living units inside building `bi`.
    fn garrison_of(&self, bi: usize) -> Vec<usize> {
        self.buildings.garrison_units[bi]
            .iter()
            .filter_map(|&uid| self.units.index_of(uid))
            .filter(|&ui| self.units.hp[ui] > 0.0)
            .collect()
    }

    /// A bullet that hits building `bi` may come through a window and hit one unit.
    pub(super) fn shoot_garrison(
        &mut self,
        bi: usize,
        damage: f32,
        kind: ProjectileKind,
        team: u8,
        shooter_id: u32,
    ) {
        let chance = self.vars.cover.bullet_garrison_chance;
        if self.buildings.garrison_units[bi].is_empty()
            || !det_chance(chance, shooter_id, self.tick ^ HIT_SALT)
        {
            return;
        }
        let garrison = self.garrison_of(bi);
        if garrison.is_empty() {
            return;
        }
        let ui = garrison[det_index(garrison.len(), shooter_id, self.tick ^ VICTIM_SALT)];
        self.report_unit_hit(ui, team, shooter_id, KillCause::from_projectile(kind));
        apply_unit_damage(self.vars, self.units, ui, damage);
    }

    /// An explosion that damages building `bi` may hit any number of the units inside.
    /// `source_id` is who fired it.
    pub(super) fn blast_garrison(
        &mut self,
        bi: usize,
        damage: f32,
        kind: ProjectileKind,
        team: u8,
        source_id: u32,
    ) {
        if self.buildings.garrison_units[bi].is_empty() {
            return;
        }
        let chance = self.vars.cover.blast_garrison_chance;
        let seed = self.tick ^ HIT_SALT ^ source_id.rotate_left(16);
        for ui in self.garrison_of(bi) {
            if det_chance(chance, self.units.ids[ui], seed) {
                self.report_unit_hit(ui, team, source_id, KillCause::from_projectile(kind));
                // Only the armor of tanks depends on the direction.
                apply_ordnance_unit_damage(self.vars, self.units, ui, damage, kind, 0.0, 0.0);
            }
        }
    }
}
