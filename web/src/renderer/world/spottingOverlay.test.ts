import * as THREE from 'three';
import { describe, expect, test } from 'vitest';
import { UnitKind } from '../../bridge/abi';
import type { RadioLinkInfo, SelectedSpottingInfo, SpottedShooterInfo } from '../../bridge/spottingInfo';
import type { WorldContext } from './frame';
import { SpottingOverlay } from './spottingOverlay';
import type { VisibleSurface } from './surface';

function makeContext(info: SelectedSpottingInfo, dt = 0.016): WorldContext {
  return {
    sim: {
      spotting: {
        getSelected: () => info,
      },
    },
    frame: {
      dt,
      seconds: 1.0,
      zoom: 40,
      worldOpacity: 1.0,
    },
  } as unknown as WorldContext;
}

const flatSurface = {
  markHeight: (_x: number, _z: number, lift = 0) => lift,
} as unknown as VisibleSurface;

function makeShooter(unitId: number, targetId: number, errorRadius: number): SpottedShooterInfo {
  return {
    unit_id: unitId,
    kind: UnitKind.Tank,
    x: 80,
    z: 128,
    target_id: targetId,
    aim_x: 124,
    aim_z: 128,
    error_radius: errorRadius,
    initial_error_radius: 4.0,
    bracket_steps: 1,
    bracket_max_steps: 4,
    primary_spotter_id: 99,
    primary_spotter_x: 118,
    primary_spotter_z: 134,
    bracket_spotter_id: 99,
    spotter_count: 1,
    report_age_sec: 0.4,
    pending_call_in: false,
    in_smoke: false,
  };
}

function makeLink(fromId: number, toId: number, isBracketed = true): RadioLinkInfo {
  return {
    from_id: fromId,
    to_id: toId,
    from_x: 118,
    from_y: 0,
    from_z: 134,
    to_x: 80,
    to_y: 0,
    to_z: 128,
    is_bracketed: isBracketed,
  };
}

describe('SpottingOverlay', () => {
  test('deduplicates translucent error discs per unique target_id', () => {
    const info: SelectedSpottingInfo = {
      tick: 20,
      shooters: Array.from({ length: 10 }, (_, i) => makeShooter(i + 1, 500, 1.5 + i * 0.2)),
      spotters: [],
      radio_links: [],
    };
    const overlay = new SpottingOverlay(makeContext(info), flatSurface);
    overlay.update();

    const discsMesh = overlay.meshes[0] as THREE.InstancedMesh;
    expect(discsMesh.count).toBe(1);

    // Adding a second distinct target emits exactly 2 discs.
    info.shooters.push(makeShooter(11, 501, 2.5));
    overlay.update();
    expect(discsMesh.count).toBe(2);
  });

  test('renders dotted radio carrier arcs without flying packets', () => {
    const info: SelectedSpottingInfo = {
      tick: 50,
      shooters: [],
      spotters: [],
      radio_links: [makeLink(99, 1, true), makeLink(98, 2, false)],
    };
    const overlay = new SpottingOverlay(makeContext(info), flatSurface);
    expect(overlay.meshes).toHaveLength(3);
    overlay.update();

    const carriersMesh = overlay.meshes[2] as THREE.LineSegments;
    // Each arc draws 8 dashed segments (16 vertices).
    expect(carriersMesh.geometry.drawRange.count).toBe(32);

    overlay.clear();
    info.radio_links = [];
    overlay.update();
    expect(carriersMesh.geometry.drawRange.count).toBe(0);
  });
});
