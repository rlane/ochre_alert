import {
  SMOKE_CLOUD_STRIDE_WORDS,
  SmokeCloudWord,
  TerrainKind,
  UNIT_STRIDE_WORDS,
  UnitFlags,
  UnitKind,
  UnitWord,
} from '../bridge/abi';
import { vars } from '../bridge/gameVars';
import { heliRockets } from '../bridge/records';
import type { SimBridge } from '../bridge/simBridge';

export type EffectTone = 'buff' | 'neutral' | 'debuff';

export interface SelectionEffectLine {
  count: number;
  name: string;
  detail: string;
  tone: EffectTone;
}

const HIGH_GROUND_MIN_EXTRA_Y = 0.15;

function isPointInSmoke(
  smokeClouds: Float32Array,
  smokeCount: number,
  px: number,
  pz: number
): boolean {
  for (let i = 0; i < smokeCount; i++) {
    const base = i * SMOKE_CLOUD_STRIDE_WORDS;
    const rem = smokeClouds[base + SmokeCloudWord.RemainingSec];
    if (rem <= 0) continue;
    const cx = smokeClouds[base + SmokeCloudWord.PosX];
    const cz = smokeClouds[base + SmokeCloudWord.PosZ];
    const r = smokeClouds[base + SmokeCloudWord.Radius];
    const dx = px - cx;
    const dz = pz - cz;
    if (dx * dx + dz * dz <= r * r) return true;
  }
  return false;
}

/**
 * Collects all active combat, cover, terrain, and status effects for the currently selected units.
 * Returns one entry per distinct effect, ordered by tactical relevance.
 */
export function collectSelectionEffects(sim: SimBridge): SelectionEffectLine[] {
  const selCount = sim.selection.count;
  if (selCount === 0) return [];

  const u32 = sim.views.unitsU32;
  const f32 = sim.views.unitsF32;
  const terrainTypes = sim.views.terrainTypes;
  const mapW = sim.getMapWidth();
  const mapH = sim.getMapHeight();
  const hasTerrain = mapW > 0 && mapH > 0 && terrainTypes.length >= mapW * mapH;
  const smokeClouds = sim.smokeClouds;
  const smokeCount = Math.min(
    sim.telemetry.smokeCloudCount,
    Math.floor(smokeClouds.length / SMOKE_CLOUD_STRIDE_WORDS)
  );

  const buckets = new Map<string, SelectionEffectLine>();
  const add = (key: string, name: string, detail: string, tone: EffectTone): void => {
    const existing = buckets.get(key);
    if (existing) {
      existing.count++;
    } else {
      buckets.set(key, { count: 1, name, detail, tone });
    }
  };

  let highGroundCount = 0;
  let highGroundMinY = Infinity;
  let highGroundMaxY = 0;

  const fortDmgRed = Math.round((1 - vars.cover.fortified_mult) * 100);
  const fortSpreadRed = Math.round((1 - vars.weapons.rifle.spread.fortified_mult) * 100);
  const coverSuppRed = Math.round((1 - vars.suppression.in_cover_mult) * 100);
  const forestDmgRed = Math.round((1 - vars.cover.forest_mult) * 100);
  const cropsDmgRed = Math.round((1 - vars.cover.crops_mult) * 100);
  const suppSpreadInc = Math.round(vars.suppression.spread_increase * 100);
  const suppMoveSlow = Math.round(vars.suppression.move_slow * 100);
  const suppTankReloadInc = Math.round(vars.suppression.tank_reload_increase * 100);
  const smokeVis = Number(vars.smoke.vision.toFixed(1));

  for (let i = 0; i < selCount; i++) {
    const idx = sim.selection.indices[i];
    const base = idx * UNIT_STRIDE_WORDS;
    const meta = u32[base + UnitWord.MetaPacked];
    const flags = u32[base + UnitWord.Flags];
    const kind = (meta & 0xff) as UnitKind;
    const aux = meta >>> 24;
    const px = f32[base + UnitWord.PosX];
    const py = f32[base + UnitWord.PosY];
    const pz = f32[base + UnitWord.PosZ];

    let cell: TerrainKind = TerrainKind.Open;
    if (hasTerrain) {
      const tx = Math.max(0, Math.min(mapW - 1, Math.floor(px)));
      const tz = Math.max(0, Math.min(mapH - 1, Math.floor(pz)));
      cell = terrainTypes[tz * mapW + tx];
    }

    const isFortified = kind === UnitKind.Infantry && (flags & UnitFlags.Fortified) !== 0;
    const isFortifying = kind === UnitKind.Infantry && (flags & UnitFlags.Fortifying) !== 0;

    if (isFortified) {
      add(
        'fortified',
        'Fortified',
        `${fortDmgRed}% damage reduction, -${fortSpreadRed}% spread, -${coverSuppRed}% suppression`,
        'buff'
      );
    }
    if (isFortifying) {
      if (isFortified) {
        add(
          'unfortifying',
          'Unfortifying',
          'packing up sandbags (immobile, cannot fire)',
          'neutral'
        );
      } else {
        add('fortifying', 'Fortifying', 'digging in sandbags (immobile, cannot fire)', 'neutral');
      }
    }

    if (cell === TerrainKind.Forest) {
      if (kind === UnitKind.Infantry) {
        add(
          'forest-cover',
          'Forest Cover',
          `${forestDmgRed}% damage reduction, stealthed, -15% move speed`,
          'buff'
        );
      } else if (kind === UnitKind.Engineer) {
        add('forest-slow', 'In Forest', '-15% move speed', 'debuff');
      }
    } else if (cell === TerrainKind.Crops && kind === UnitKind.Infantry) {
      add(
        'fields-cover',
        'Fields Cover',
        `${cropsDmgRed}% damage reduction, light stealth`,
        'buff'
      );
    } else if (cell === TerrainKind.Ford && kind !== UnitKind.Helicopter) {
      add('ford-slow', 'Wading Ford', '-28% move speed', 'debuff');
    }

    if (smokeCount > 0 && isPointInSmoke(smokeClouds, smokeCount, px, pz)) {
      add('in-smoke', 'In Smoke', `concealed, vision reduced to ${smokeVis} tiles`, 'neutral');
    }

    if (kind !== UnitKind.Helicopter) {
      const extraY = py - 1.0;
      if (extraY >= HIGH_GROUND_MIN_EXTRA_Y) {
        highGroundCount++;
        if (extraY < highGroundMinY) highGroundMinY = extraY;
        if (extraY > highGroundMaxY) highGroundMaxY = extraY;
      }
      if (cell === TerrainKind.Road || cell === TerrainKind.Bridge) {
        if (kind === UnitKind.Tank) {
          add('road-tank', 'On Road', '+28% move speed', 'buff');
        } else {
          add('road-foot', 'On Road', '+20% move speed', 'buff');
        }
      }
    }

    if ((flags & UnitFlags.Suppressed) !== 0) {
      if (kind === UnitKind.Tank) {
        add(
          'suppressed-tank',
          'Suppressed',
          `+${suppSpreadInc}% spread, +${suppTankReloadInc}% reload time`,
          'debuff'
        );
      } else if (kind === UnitKind.Helicopter) {
        add('suppressed-heli', 'Suppressed', `+${suppSpreadInc}% spread`, 'debuff');
      } else {
        add(
          'suppressed-foot',
          'Suppressed',
          `+${suppSpreadInc}% spread, -${suppMoveSlow}% move speed`,
          'debuff'
        );
      }
    }

    if ((flags & UnitFlags.Revealed) !== 0) {
      add('revealed', 'Revealed', 'stealth broken (firing or enemy nearby)', 'debuff');
    }

    if ((flags & UnitFlags.LofBlocked) !== 0) {
      add('lof-blocked', 'Line of Fire Blocked', 'allies in firing lane', 'debuff');
    }

    if (kind === UnitKind.Infantry && (flags & UnitFlags.HoldFire) !== 0) {
      add('hold-fire', 'Hold Fire', 'ambush mode (no auto-fire)', 'neutral');
    }

    if (kind === UnitKind.Helicopter && heliRockets(aux) === 0) {
      add('out-of-rockets', 'Out of Rockets', 'return to Helipad to rearm', 'debuff');
    }
  }

  const orderedKeys = [
    'fortified',
    'fortifying',
    'unfortifying',
    'forest-cover',
    'fields-cover',
    'in-smoke',
    'road-tank',
    'road-foot',
    'forest-slow',
    'suppressed-foot',
    'suppressed-tank',
    'suppressed-heli',
    'revealed',
    'lof-blocked',
    'hold-fire',
    'out-of-rockets',
  ];

  const out: SelectionEffectLine[] = [];
  for (const key of orderedKeys) {
    if (key === 'road-tank' && highGroundCount > 0) {
      out.push(formatHighGround(highGroundCount, highGroundMinY, highGroundMaxY));
      highGroundCount = 0;
    }
    const line = buckets.get(key);
    if (line) out.push(line);
  }
  if (highGroundCount > 0) {
    out.push(formatHighGround(highGroundCount, highGroundMinY, highGroundMaxY));
  }
  return out;
}

function formatHighGround(count: number, minExtraY: number, maxExtraY: number): SelectionEffectLine {
  const minRangePct = Math.round(minExtraY * vars.fog.high_ground_range * 100);
  const maxRangePct = Math.round(maxExtraY * vars.fog.high_ground_range * 100);
  const minVis = Number((minExtraY * vars.fog.high_ground_vision).toFixed(1));
  const maxVis = Number((maxExtraY * vars.fog.high_ground_vision).toFixed(1));
  const rangeStr =
    minRangePct === maxRangePct ? `+${minRangePct}%` : `+${minRangePct}–${maxRangePct}%`;
  const visStr = minVis === maxVis ? `+${minVis}` : `+${minVis}–${maxVis}`;
  return {
    count,
    name: 'High Ground',
    detail: `${rangeStr} weapon range, ${visStr} vision`,
    tone: 'buff',
  };
}

/** Formats one effect line for display (with `Nx ` prefix when multiple units are selected). */
export function formatSelectionEffectText(line: SelectionEffectLine, totalSelected: number): string {
  const prefix = totalSelected > 1 ? `${line.count}x ` : '';
  return `${prefix}${line.name}: ${line.detail}`;
}
