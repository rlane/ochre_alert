/** `<option>` list for the spectator vision picker. */
export function spectatorViewOptions(teamIds: Iterable<number>): string {
  const teams = [...teamIds]
    .sort((a, b) => a - b)
    .map((t) => `<option value="${t}">Team ${t + 1} FoW</option>`);
  return ['<option value="omniscient">Spec: All</option>', ...teams].join('');
}
