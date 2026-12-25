import * as THREE from 'three';
import { ProjectileKind, SIM_TICK_DT, TANK_SHELL_GRAVITY } from '../../bridge/abi';
import { ProjectileRecord } from '../../bridge/records';
import type { LowPolyGeometrySet } from '../geometries';
import { InstancedPool } from '../instancing';
import { placedAlong } from '../transforms';
import type { SmokePuffStyle } from '../vfx/smokePuffs';
import type { WorldContext } from './frame';

const ROCKET_TRAIL = { from: 0.16, to: 0.56, seconds: 0.42, shade: 0.66 };
const ARTILLERY_TRAIL = { from: 0.34, to: 1.25, seconds: 0.72, shade: 0.32 };
const SMOKE_SHELL_TRAIL: SmokePuffStyle = {
  from: 0.24,
  to: 0.96,
  seconds: 0.8,
  shade: 0.86,
  color: 0xd8e4ef,
  rise: 0.45,
  drag: 0.94,
  spread: 0.28,
};
/** How much a tank shell falls faster after one tick, as the distance per tick. */
const SHELL_DROP = TANK_SHELL_GRAVITY * SIM_TICK_DT * SIM_TICK_DT;

/** Shells and rockets. They look larger when zoomed out, to stay visible. */
export class ProjectileRenderer {
  public readonly meshes: readonly THREE.Object3D[];
  private readonly tankShells: InstancedPool;
  private readonly artilleryShells: InstancedPool;
  private readonly smokeShells: InstancedPool;
  private readonly rockets: InstancedPool;
  private readonly pools: readonly InstancedPool[];
  private readonly projectile = new ProjectileRecord();

  constructor(
    private readonly context: WorldContext,
    geometries: LowPolyGeometrySet
  ) {
    const material = new THREE.MeshBasicMaterial({ vertexColors: true });
    const createPool = (
      geometry: THREE.BufferGeometry,
      capacity: number,
      renderOrder: number
    ) => new InstancedPool(geometry, material, capacity, { renderOrder });
    this.tankShells = createPool(geometries.tankShell, 512, 17);
    this.artilleryShells = createPool(geometries.artilleryShell, 128, 18);
    this.smokeShells = createPool(geometries.smokeShell, 128, 18);
    this.rockets = createPool(geometries.rocketDart, 512, 17);
    this.pools = [this.tankShells, this.artilleryShells, this.smokeShells, this.rockets];
    this.meshes = this.pools.map((pool) => pool.mesh);
  }

  /** How many are shown. */
  public get counts() {
    return {
      tankShells: this.tankShells.count,
      artilleryShells: this.artilleryShells.count,
      smokeShells: this.smokeShells.count,
      rockets: this.rockets.count,
    };
  }

  /** Where the tank shells and rockets are shown now. */
  public getPositions(): { kind: 'shell' | 'rocket'; x: number; y: number; z: number }[] {
    const matrix = new THREE.Matrix4();
    const position = new THREE.Vector3();
    const positionsIn = (pool: InstancedPool, kind: 'shell' | 'rocket') =>
      Array.from({ length: pool.count }, (_, i) => {
        pool.mesh.getMatrixAt(i, matrix);
        const { x, y, z } = position.setFromMatrixPosition(matrix);
        return { kind, x, y, z };
      });
    return [...positionsIn(this.tankShells, 'shell'), ...positionsIn(this.rockets, 'rocket')];
  }

  public update(): void {
    const { sim, frame, vfx } = this.context;
    for (const pool of this.pools) pool.begin();
    const showTrails = !frame.isPaused && !frame.isMuted;
    // From 0 to 1: how far the time is between the previous tick and the last one.
    const t = sim.projectileInterpAlpha;
    const sizeFor = (min: number, max: number, perZoom: number) =>
      Math.max(min, Math.min(max, frame.zoom * perZoom));
    const tankShellSize = sizeFor(0.72, 1.32, 0.028);
    const artilleryShellSize = sizeFor(1.35, 2.6, 0.052);
    const smokeShellSize = sizeFor(1.15, 2.2, 0.044);
    const rocketSize = sizeFor(0.88, 1.55, 0.032);

    const count = sim.getProjectileCount();
    for (let index = 0; index < count; index++) {
      const projectile = this.projectile.read(sim.views, index);
      const { kind, team, prevX, prevY, prevZ } = projectile;
      const dx = projectile.x - prevX;
      let dy = projectile.y - prevY;
      const dz = projectile.z - prevZ;
      const x = prevX + dx * t;
      let y = prevY + dy * t;
      const z = prevZ + dz * t;
      const fallsFromSky =
        kind === ProjectileKind.ArtilleryShell || kind === ProjectileKind.SmokeShell;
      // Enemy shells show only where the player sees, or they would give away who fired them.
      if (!fallsFromSky && team !== sim.localTeamId && !frame.isVisible(x, z)) continue;
      switch (kind) {
        case ProjectileKind.TankShell:
          // Between the ticks it follows a parabola, too.
          y += 0.5 * SHELL_DROP * t * (1 - t);
          if (t < 0.999) dy += (0.5 - t) * SHELL_DROP;
          add(this.tankShells, x, y, z, dx, dy, dz, tankShellSize);
          break;
        case ProjectileKind.ArtilleryShell:
          if (showTrails) {
            vfx.smoke.spawn(x, y, z, ARTILLERY_TRAIL);
            vfx.flashes.spawn(x, y, z, 0.85, 0xff7b1a, 0.14);
          }
          add(this.artilleryShells, x, y, z, dx, dy, dz, artilleryShellSize);
          break;
        case ProjectileKind.SmokeShell:
          if (showTrails) vfx.smoke.spawn(x, y, z, SMOKE_SHELL_TRAIL);
          add(this.smokeShells, x, y, z, dx, dy, dz, smokeShellSize);
          break;
        case ProjectileKind.Bazooka:
        case ProjectileKind.HeliRocket:
          if (showTrails && frame.isTurnOf(index, 2)) vfx.smoke.spawn(x, y, z, ROCKET_TRAIL);
          add(this.rockets, x, y, z, dx, dy, dz, rocketSize);
          break;
      }
    }
    for (const pool of this.pools) pool.flush();
  }
}

function add(
  pool: InstancedPool,
  x: number,
  y: number,
  z: number,
  dx: number,
  dy: number,
  dz: number,
  size: number
): void {
  pool.add(placedAlong(x, y, z, dx, dy, dz, size, size, size));
}
