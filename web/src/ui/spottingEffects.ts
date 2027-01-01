import { UnitKind } from '../bridge/abi';
import type { SelectedSpottingInfo, SpottedShooterInfo, SpotterInfo } from '../bridge/spottingInfo';
import type { EffectTone, SelectionEffectLine } from './selectionEffects';

function fmt1(v: number): string {
  return Number(v.toFixed(1)).toString();
}

function isSaturated(s: SpotterInfo): boolean {
  return (
    s.target_cap > 0 &&
    s.used_targets >= s.target_cap &&
    (s.bracket_cap === 0 || s.used_brackets >= s.bracket_cap)
  );
}

function describeShooters(shooters: readonly SpottedShooterInfo[]): SelectionEffectLine[] {
  if (shooters.length === 0) return [];
  const out: SelectionEffectLine[] = [];
  const acquiring = shooters.filter((s) => s.pending_call_in);
  const bracketed = shooters.filter(
    (s) =>
      !s.pending_call_in &&
      s.bracket_spotter_id !== 0 &&
      s.bracket_max_steps > 0 &&
      s.bracket_steps >= s.bracket_max_steps
  );
  const bracketing = shooters.filter(
    (s) =>
      !s.pending_call_in &&
      s.bracket_spotter_id !== 0 &&
      !(s.bracket_max_steps > 0 && s.bracket_steps >= s.bracket_max_steps)
  );
  const unbracketed = shooters.filter((s) => !s.pending_call_in && s.bracket_spotter_id === 0);

  const pushGroup = (
    group: readonly SpottedShooterInfo[],
    state: 'bracketed' | 'bracketing' | 'unbracketed',
    tone: EffectTone
  ): void => {
    if (group.length === 0) return;
    const avgErr = group.reduce((a, s) => a + s.error_radius, 0) / group.length;
    out.push({
      count: group.length,
      name: 'Indirect Fire',
      detail: `${state}, ±${fmt1(avgErr)}t error`,
      tone,
    });
  };

  pushGroup(bracketed, 'bracketed', 'buff');
  pushGroup(bracketing, 'bracketing', 'neutral');
  pushGroup(unbracketed, 'unbracketed', 'debuff');

  if (acquiring.length > 0) {
    out.push({
      count: acquiring.length,
      name: 'Indirect Fire',
      detail: 'acquiring',
      tone: 'neutral',
    });
  }
  return out;
}

function describeSpotters(spotters: readonly SpotterInfo[]): SelectionEffectLine[] {
  if (spotters.length === 0) return [];
  const out: SelectionEffectLine[] = [];
  const active = spotters.filter((s) => s.used_targets > 0 || s.used_brackets > 0);
  const idle = spotters.filter((s) => s.used_targets === 0 && s.used_brackets === 0);

  if (active.length === 1) {
    const s = active[0];
    out.push({
      count: 1,
      name: 'Spotter',
      detail: `${s.used_targets}/${s.target_cap} targets, ${s.used_brackets}/${s.bracket_cap} brackets`,
      tone: s.suppressed >= 0.45 || isSaturated(s) ? 'debuff' : 'buff',
    });
  } else if (active.length > 1) {
    const sumUsedT = active.reduce((a, s) => a + s.used_targets, 0);
    const sumCapT = active.reduce((a, s) => a + s.target_cap, 0);
    const sumUsedB = active.reduce((a, s) => a + s.used_brackets, 0);
    const sumCapB = active.reduce((a, s) => a + s.bracket_cap, 0);
    const anySuppressed = active.some((s) => s.suppressed >= 0.45);
    const allFull = active.every(isSaturated);
    out.push({
      count: active.length,
      name: 'Spotter',
      detail: `${sumUsedT}/${sumCapT} targets, ${sumUsedB}/${sumCapB} brackets`,
      tone: anySuppressed || allFull ? 'debuff' : 'buff',
    });
  } else if (
    idle.length === 1 &&
    !idle[0].is_building &&
    (idle[0].kind === UnitKind.Infantry || idle[0].kind === UnitKind.Helicopter)
  ) {
    const s = idle[0];
    out.push({
      count: 1,
      name: 'Spotter',
      detail: `0/${s.target_cap} targets, 0/${s.bracket_cap} brackets`,
      tone: s.suppressed >= 0.45 ? 'debuff' : 'neutral',
    });
  }

  return out;
}

/**
 * Builds lower-left selection card lines describing indirect-fire state and spotter bandwidth
 * for the currently selected units/buildings.
 */
export function collectSpottingEffects(info: SelectedSpottingInfo): SelectionEffectLine[] {
  return [...describeShooters(info.shooters), ...describeSpotters(info.spotters)];
}
