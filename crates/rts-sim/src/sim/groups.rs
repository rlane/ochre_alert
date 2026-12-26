//! Spreads a group's order over its units.

use crate::sim::World;
use crate::types::{UnitKind, UnitOrder};

impl World {
    // -----------------------------------------------------------------------
    // Authoritative PlayerCommand Ingestion
    // -----------------------------------------------------------------------

    /// Computes the exact multi-row, radius-aware, terrain-snapped formation slots `[x0, z0, ...]`
    /// for `player_id`'s currently selected units along drag line `(x0, z0) -> (x1, z1)` with
    /// optional explicit row `depth` (`0` = default approximately square).
    pub fn preview_formation_slots(
        &self,
        player_id: u8,
        x0: f32,
        z0: f32,
        x1: f32,
        z1: f32,
        depth: u32,
    ) -> Vec<f32> {
        let selected_ids = self.selected_unit_ids(player_id);
        let inputs: Vec<crate::formation::FormationUnitInput> = selected_ids
            .into_iter()
            .filter_map(|uid| self.owned_unit_index(player_id, uid))
            .map(|ui| crate::formation::FormationUnitInput {
                unit_idx: ui,
                kind: UnitKind::from_u8(self.units.kind[ui]).unwrap_or(UnitKind::Infantry),
                pos_x: self.units.pos_x[ui],
                pos_z: self.units.pos_z[ui],
            })
            .collect();
        if inputs.is_empty() {
            return Vec::new();
        }
        let (cx, cz, facing_rad, spacing) =
            crate::formation::drag_line_to_formation_params_with_depth(
                x0,
                z0,
                x1,
                z1,
                depth as usize,
                false,
            );
        let assignments = crate::formation::compute_formation_assignments(
            &inputs,
            cx,
            cz,
            facing_rad,
            spacing,
            &self.terrain,
            &self.buildings,
            &self.spatial,
        );
        let mut out = Vec::with_capacity(assignments.len() * 2);
        for a in assignments {
            out.push(a.slot_x);
            out.push(a.slot_z);
        }
        out
    }

    /// Distributes Move group goals in a radius-aware centered grid so units arrive in crisp,
    /// non-overlapping formations while automatically firing on the move with moving-accuracy spread.
    pub(super) fn assign_dispersed_group_order(
        &mut self,
        player_id: u8,
        unit_ids: Vec<u32>,
        dest_x: f32,
        dest_z: f32,
        shift_queue: bool,
    ) {
        let owned: Vec<usize> = unit_ids
            .into_iter()
            .filter_map(|uid| self.owned_unit_index(player_id, uid))
            .collect();
        if owned.is_empty() {
            return;
        }
        let cx = dest_x.clamp(2.5, self.terrain.width as f32 - 2.5);
        let cz = dest_z.clamp(2.5, self.terrain.height as f32 - 2.5);
        let count = owned.len();
        if count == 1 {
            let ui = owned[0];
            let kind = UnitKind::from_u8(self.units.kind[ui]).unwrap_or(UnitKind::Infantry);
            let (tx, tz) = if kind.is_air() {
                (cx, cz)
            } else {
                self.find_footprint_clear_pos(kind, cx, cz, kind.footprint_clearance_margin(), 8)
            };
            self.push_unit_order(ui, UnitOrder::Move { x: tx, z: tz }, shift_queue);
            return;
        }

        let max_r = owned
            .iter()
            .map(|&ui| UnitKind::from_u8(self.units.kind[ui]).map_or(0.55, UnitKind::radius))
            .fold(0.55_f32, f32::max);
        let step = (max_r * 3.15).max(1.95);
        let cols = ((count as f32).sqrt().ceil() as usize).max(1);
        let rows = count.div_ceil(cols);
        let max_x = self.terrain.width as f32 - 2.5;
        let max_z = self.terrain.height as f32 - 2.5;

        // Orient formation grid perpendicular to the group's approach direction
        let mut avg_x = 0.0_f32;
        let mut avg_z = 0.0_f32;
        for &ui in &owned {
            avg_x += self.units.pos_x[ui];
            avg_z += self.units.pos_z[ui];
        }
        avg_x /= count as f32;
        avg_z /= count as f32;
        let approach = (cz - avg_z).atan2(cx - avg_x);
        let right_x = -approach.sin();
        let right_z = approach.cos();
        let back_x = -approach.cos();
        let back_z = -approach.sin();

        for (slot, ui) in owned.into_iter().enumerate() {
            let kind = UnitKind::from_u8(self.units.kind[ui]).unwrap_or(UnitKind::Infantry);
            let row = slot / cols;
            let col = slot % cols;
            let lateral = (col as f32 - (cols.saturating_sub(1) as f32) * 0.5) * step;
            let depth = (row as f32 - (rows.saturating_sub(1) as f32) * 0.5) * step;
            let raw_x = (cx + lateral * right_x + depth * back_x).clamp(2.5, max_x);
            let raw_z = (cz + lateral * right_z + depth * back_z).clamp(2.5, max_z);
            let (tx, tz) = if kind.is_air() {
                (raw_x, raw_z)
            } else {
                self.find_footprint_clear_pos(
                    kind,
                    raw_x,
                    raw_z,
                    kind.footprint_clearance_margin(),
                    8,
                )
            };
            self.push_unit_order(ui, UnitOrder::Move { x: tx, z: tz }, shift_queue);
        }
    }
}
