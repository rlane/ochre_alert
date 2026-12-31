import {
  SMOKE_CLOUD_STRIDE_WORDS,
  SmokeCloudWord,
  UNIT_STRIDE_WORDS,
  UnitFlags,
  UnitKind,
  UnitWord,
} from '../bridge/abi';
import { directVisionRange, highGroundRangeMult, unitWeaponRange, vars } from '../bridge/gameVars';
import type { SimBridge } from '../bridge/simBridge';
import type { SelectedSpottingInfo, SpottedShooterInfo, SpotterInfo } from '../bridge/spottingInfo';
import type { SelectionEffectLine } from './selectionEffects';

function isInSmoke(
  smokeClouds: Float32Array,
  smokeCount: number,
  x: number,
  z: number
): boolean {
  for (let i = 0; i < smokeCount; i++) {
    const b = i * SMOKE_CLOUD_STRIDE_WORDS;
    if (smokeClouds[b + SmokeCloudWord.RemainingSec] <= 0) continue;
    const dx = x - smokeClouds[b + SmokeCloudWord.PosX];
    const dz = z - smokeClouds[b + SmokeCloudWord.PosZ];
    const r = smokeClouds[b + SmokeCloudWord.Radius];
    if (dx * dx + dz * dz <= r * r) return true;
  }
  return false;
}

function fmt1(v: number): string {
  return Number(v.toFixed(1)).toString();
}

function formatRoleTag(s: SpotterInfo): string {
  if (s.is_building) return ' (Building)';
  if (s.fortified_or_garrisoned) return ' (Fortified)';
  switch (s.kind as UnitKind) {
    case UnitKind.Infantry:
      return ' (Infantry)';
    case UnitKind.Helicopter:
      return ' (Heli)';
    case UnitKind.Tank:
      return ' (Tank)';
    case UnitKind.Engineer:
      return ' (Engineer)';
    default:
      return '';
  }
}

function formatSpotterModifiers(s: SpotterInfo): string {
  const mods: string[] = [];
  if (s.suppressed >= 0.45) {
    const pct = Math.round(vars.spotting.suppressed_error_inc * s.suppressed * 100);
    mods.push(`suppressed +${pct}% err`);
  }
  if (s.moving) {
    const pct = Math.round((vars.spotting.moving_error_mult - 1) * 100);
    mods.push(`moving +${pct}% err`);
  }
  return mods.length > 0 ? `, ${mods.join(', ')}` : '';
}

function describeShooters(shooters: readonly SpottedShooterInfo[]): SelectionEffectLine[] {
  if (shooters.length === 0) return [];
  const out: SelectionEffectLine[] = [];
  const acquiring = shooters.filter((s) => s.pending_call_in);
  const bracketed = shooters.filter((s) => !s.pending_call_in && s.bracket_spotter_id !== 0);
  const unbracketed = shooters.filter((s) => !s.pending_call_in && s.bracket_spotter_id === 0);

  if (bracketed.length === 1) {
    const s = bracketed[0];
    const spotWord = s.spotter_count === 1 ? '1 spotter' : `${s.spotter_count} spotters (triangulated)`;
    const smokeNote = s.in_smoke ? ', from smoke' : '';
    out.push({
      count: 1,
      name: `Spotted Fire (Bracketed ${s.bracket_steps}/${s.bracket_max_steps})`,
      detail: `±${fmt1(s.error_radius)}t error, ${fmt1(s.report_age_sec)}s lag, ${spotWord}${smokeNote}`,
      tone: s.bracket_steps >= 2 ? 'buff' : 'neutral',
    });
  } else if (bracketed.length > 1) {
    const avgErr = bracketed.reduce((a, s) => a + s.error_radius, 0) / bracketed.length;
    const minSteps = Math.min(...bracketed.map((s) => s.bracket_steps));
    const maxSteps = Math.max(...bracketed.map((s) => s.bracket_steps));
    const maxMax = bracketed[0].bracket_max_steps;
    const stepStr = minSteps === maxSteps ? `${minSteps}/${maxMax}` : `${minSteps}–${maxSteps}/${maxMax}`;
    out.push({
      count: bracketed.length,
      name: 'Spotted Fire (Bracketed)',
      detail: `avg ±${fmt1(avgErr)}t error, steps ${stepStr}`,
      tone: 'buff',
    });
  }

  if (unbracketed.length === 1) {
    const s = unbracketed[0];
    const smokeNote = s.in_smoke ? ', from smoke' : '';
    out.push({
      count: 1,
      name: 'Spotted Fire (Unbracketed)',
      detail: `±${fmt1(s.error_radius)}t error, ${fmt1(s.report_age_sec)}s lag${smokeNote} — no spotter bracket slot`,
      tone: 'debuff',
    });
  } else if (unbracketed.length > 1) {
    const avgErr = unbracketed.reduce((a, s) => a + s.error_radius, 0) / unbracketed.length;
    out.push({
      count: unbracketed.length,
      name: 'Spotted Fire (Unbracketed)',
      detail: `avg ±${fmt1(avgErr)}t error — no spotter bracket slots`,
      tone: 'debuff',
    });
  }

  if (acquiring.length > 0) {
    out.push({
      count: acquiring.length,
      name: 'Spotted Fire (Acquiring)',
      detail: 'awaiting spotter report',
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
    const tFull = s.target_cap > 0 && s.used_targets >= s.target_cap ? ' (FULL)' : '';
    const bPart =
      s.bracket_cap > 0
        ? `${s.used_brackets}/${s.bracket_cap} brackets${s.used_brackets >= s.bracket_cap ? ' (FULL)' : ''}`
        : 'no bracket slots';
    const shooterWord = s.supported_shooters === 1 ? 'shooter' : 'shooters';
    const mods = formatSpotterModifiers(s);
    const isSaturated =
      (s.target_cap > 0 && s.used_targets >= s.target_cap) &&
      (s.bracket_cap === 0 || s.used_brackets >= s.bracket_cap);
    out.push({
      count: 1,
      name: `Spotter${formatRoleTag(s)}`,
      detail: `${s.used_targets}/${s.target_cap} targets${tFull}, ${bPart}, supporting ${s.supported_shooters} ${shooterWord}${mods}`,
      tone: s.suppressed >= 0.45 || isSaturated ? 'debuff' : 'buff',
    });
  } else if (active.length > 1) {
    const sumUsedT = active.reduce((a, s) => a + s.used_targets, 0);
    const sumCapT = active.reduce((a, s) => a + s.target_cap, 0);
    const sumUsedB = active.reduce((a, s) => a + s.used_brackets, 0);
    const sumCapB = active.reduce((a, s) => a + s.bracket_cap, 0);
    const totalSup = active.reduce((a, s) => a + s.supported_shooters, 0);
    const fullCount = active.filter(
      (s) =>
        s.target_cap > 0 &&
        s.used_targets >= s.target_cap &&
        (s.bracket_cap === 0 || s.used_brackets >= s.bracket_cap)
    ).length;
    const suppCount = active.filter((s) => s.suppressed >= 0.45).length;
    const notes: string[] = [];
    if (fullCount > 0) notes.push(`${fullCount} FULL`);
    if (suppCount > 0) notes.push(`${suppCount} suppressed`);
    const noteStr = notes.length > 0 ? ` (${notes.join(', ')})` : '';
    const shooterWord = totalSup === 1 ? 'shooter' : 'shooters';
    out.push({
      count: active.length,
      name: 'Spotting Active',
      detail: `${sumUsedT}/${sumCapT} targets, ${sumUsedB}/${sumCapB} brackets, supporting ${totalSup} ${shooterWord}${noteStr}`,
      tone: suppCount > 0 || fullCount === active.length ? 'debuff' : 'buff',
    });
  }

  if (idle.length === 1 && active.length === 0) {
    const s = idle[0];
    const bPart = s.bracket_cap > 0 ? `0/${s.bracket_cap} brackets` : 'no bracket slots';
    const mods = formatSpotterModifiers(s);
    const bonus =
      !s.is_building && s.fortified_or_garrisoned
        ? `, -${Math.round((1 - vars.spotting.fortified_inf_error_mult) * 100)}% error`
        : '';
    out.push({
      count: 1,
      name: `Spotter Capacity${formatRoleTag(s)}`,
      detail: `0/${s.target_cap} targets, ${bPart}${bonus}${mods}`,
      tone: s.suppressed >= 0.45 ? 'debuff' : 'neutral',
    });
  } else if (idle.length > 0) {
    const sumCapT = idle.reduce((a, s) => a + s.target_cap, 0);
    const sumCapB = idle.reduce((a, s) => a + s.bracket_cap, 0);
    out.push({
      count: idle.length,
      name: 'Idle Spotter Capacity',
      detail: `0/${sumCapT} targets, 0/${sumCapB} brackets`,
      tone: 'neutral',
    });
  }

  return out;
}

function describeIndirectRangeHints(
  sim: SimBridge,
  activeShooterIds: ReadonlySet<number>
): SelectionEffectLine[] {
  const selCount = sim.selection.count;
  if (selCount === 0) return [];

  const u32 = sim.views.unitsU32;
  const f32 = sim.views.unitsF32;
  const smokeClouds = sim.smokeClouds;
  const smokeCount = Math.min(
    sim.telemetry.smokeCloudCount,
    Math.floor(smokeClouds.length / SMOKE_CLOUD_STRIDE_WORDS)
  );

  let count = 0;
  let minDirect = Infinity;
  let maxDirect = 0;
  let minRange = Infinity;
  let maxRange = 0;

  for (let i = 0; i < selCount; i++) {
    const idx = sim.selection.indices[i];
    const b = idx * UNIT_STRIDE_WORDS;
    const id = u32[b + UnitWord.EntityId];
    if (activeShooterIds.has(id)) continue;
    const meta = u32[b + UnitWord.MetaPacked];
    const flags = u32[b + UnitWord.Flags];
    const kind = (meta & 0xff) as UnitKind;
    const isBazooka = kind === UnitKind.Infantry && (flags & UnitFlags.BazookaMode) !== 0;
    if (kind !== UnitKind.Tank && !isBazooka) continue;

    const px = f32[b + UnitWord.PosX];
    const py = f32[b + UnitWord.PosY];
    const pz = f32[b + UnitWord.PosZ];
    let direct = directVisionRange(kind, py);
    if (smokeCount > 0 && isInSmoke(smokeClouds, smokeCount, px, pz)) {
      direct = Math.min(direct, vars.smoke.vision);
    }
    const maxR = unitWeaponRange(kind, isBazooka) * highGroundRangeMult(kind, py);
    if (direct >= maxR - 0.5) continue;

    count++;
    if (direct < minDirect) minDirect = direct;
    if (direct > maxDirect) maxDirect = direct;
    if (maxR < minRange) minRange = maxR;
    if (maxR > maxRange) maxRange = maxR;
  }

  if (count === 0) return [];
  const dStr =
    Math.abs(minDirect - maxDirect) < 0.05
      ? `${fmt1(minDirect)}t`
      : `${fmt1(minDirect)}–${fmt1(maxDirect)}t`;
  const rStr =
    Math.abs(minRange - maxRange) < 0.05
      ? `${fmt1(minRange)}t`
      : `${fmt1(minRange)}–${fmt1(maxRange)}t`;
  return [
    {
      count,
      name: 'Indirect Range',
      detail: `${dStr} direct sight / ${rStr} max (spotters required past ${dStr})`,
      tone: 'neutral',
    },
  ];
}

/**
 * Builds lower-left selection card lines describing indirect-fire state, spotter bandwidth,
 * and direct-sight vs. spotted-fire weapon range for the currently selected units/buildings.
 */
export function collectSpottingEffects(
  sim: SimBridge,
  info: SelectedSpottingInfo
): SelectionEffectLine[] {
  const activeShooterIds = new Set(info.shooters.map((s) => s.unit_id));
  return [
    ...describeShooters(info.shooters),
    ...describeSpotters(info.spotters),
    ...describeIndirectRangeHints(sim, activeShooterIds),
  ];
}
