/**
 * Extra credits per second each player gets per Oil Derrick their team owns.
 * Must match `oil_derrick_income_per_player` in `crates/rts-sim`.
 */
export function derrickIncomePerPlayer(teamSize: number): number {
  if (teamSize <= 1) return 3;
  return teamSize <= 4 ? 2 : 1;
}

/** `<option>` list for the spectator vision picker. */
export function spectatorViewOptions(teamIds: Iterable<number>): string {
  const teams = [...teamIds]
    .sort((a, b) => a - b)
    .map((t) => `<option value="${t}">Team ${t + 1} FoW</option>`);
  return ['<option value="omniscient">Spec: All</option>', ...teams].join('');
}
