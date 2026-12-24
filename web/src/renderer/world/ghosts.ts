import * as THREE from 'three';
import { UnitFlags, UnitKind } from '../../bridge/abi';
import { NOBODY, heliRockets } from '../../bridge/records';
import { computeGhostOpacity, FowGhostTracker, type FowGhostRecord } from '../fowGhosts';
import type { LowPolyGeometrySet } from '../geometries';
import { InstancedPool, uploadFirst } from '../instancing';
import { getIconTeamColor, getTeamColor } from '../palette';
import { placed } from '../transforms';
import type { WorldContext } from './frame';
import { FORTIFIED_DEPTH, UNIT_ICON_Y, unitIcon } from './unitLooks';

const MAX_GHOSTS_PER_KIND = 512;
const ICON_TINT = new THREE.Color(0x88a4c0);

/** Enemy units that went into the fog, where they were seen last. */
export class GhostRenderer {
  public readonly group = new THREE.Group();
  public readonly tracker = new FowGhostTracker();
  private readonly worldOpacity = { value: 1 };
  private readonly material = createGhostMaterial(this.worldOpacity);
  private readonly engineers: GhostPool;
  private readonly infantry: GhostPool;
  private readonly sandbags: GhostPool;
  private readonly tankHulls: GhostPool;
  private readonly tankTurrets: GhostPool;
  private readonly heliBodies: GhostPool;
  private readonly heliRotors: GhostPool;
  private readonly pools: readonly GhostPool[];
  private readonly color = new THREE.Color();

  constructor(
    private readonly context: WorldContext,
    geometries: LowPolyGeometrySet
  ) {
    this.engineers = new GhostPool(geometries.engineer, this.material);
    this.infantry = new GhostPool(geometries.infantry, this.material);
    this.sandbags = new GhostPool(geometries.sandbagRing, this.material);
    this.tankHulls = new GhostPool(geometries.tankHull, this.material);
    this.tankTurrets = new GhostPool(geometries.tankTurret, this.material);
    this.heliBodies = new GhostPool(geometries.heliBody, this.material);
    this.heliRotors = new GhostPool(geometries.heliRotor, this.material);
    this.pools = [
      this.engineers,
      this.infantry,
      this.sandbags,
      this.tankHulls,
      this.tankTurrets,
      this.heliBodies,
      this.heliRotors,
    ];
    this.group.add(...this.pools.map((pool) => pool.mesh));
  }

  public update(hasFog: boolean): void {
    const { sim, frame, icons } = this.context;
    const now = sim.getSimTimeSec();
    this.tracker.update(
      sim.views,
      sim.getUnitCount(),
      sim.getMapWidth(),
      sim.getMapHeight(),
      sim.localTeamId,
      now,
      hasFog,
      frame.isOmniscient,
      sim.dataSource === 'SPECTATOR' || sim.localPlayerId === NOBODY
    );

    for (const pool of this.pools) pool.begin();
    for (const ghost of this.tracker.getGhosts().values()) {
      const { kind, team, x, z } = ghost;
      if (!frame.isOnScreen(x, z)) continue;
      const opacity = computeGhostOpacity(Math.max(0, now - ghost.lastSeenSimTimeSec));
      const y =
        kind === UnitKind.Helicopter
          ? ghost.y + sim.tallBuildings.lift(x, ghost.y, z)
          : Math.max(ghost.y, sim.sampleHeight(x, z));
      if (frame.showWorld) this.drawModel(ghost, y, opacity);
      if (frame.showIcons) {
        const look = unitIcon(kind, ghost.flags, heliRockets(ghost.aux));
        getIconTeamColor(team, this.color).lerp(ICON_TINT, 0.45);
        const size = frame.iconScale * look.size;
        icons.add(look.icon, x, y + UNIT_ICON_Y, z, size, this.color, opacity);
      }
    }
    this.group.visible = frame.showWorld;
    this.worldOpacity.value = frame.worldOpacity;
    for (const pool of this.pools) pool.flush();
  }

  public dispose(): void {
    this.material.dispose();
  }

  private drawModel(ghost: FowGhostRecord, y: number, opacity: number): void {
    const { x, z } = ghost;
    const rotY = -ghost.hullHeading;
    const color = getTeamColor(ghost.team, ghost.owner, this.color);
    switch (ghost.kind) {
      case UnitKind.Engineer:
        this.engineers.add(placed(x, y, z, rotY), color, opacity);
        break;
      case UnitKind.Infantry:
        if (ghost.flags & UnitFlags.Fortified) {
          this.infantry.add(placed(x, y - FORTIFIED_DEPTH, z, rotY), color, opacity);
          this.sandbags.add(placed(x, y, z), color, opacity * 0.9);
        } else {
          this.infantry.add(placed(x, y, z, rotY), color, opacity);
        }
        break;
      case UnitKind.Tank:
        this.tankHulls.add(placed(x, y, z, rotY), color, opacity);
        this.tankTurrets.add(placed(x, y, z, -ghost.turretHeading), color, opacity);
        break;
      case UnitKind.Helicopter:
        this.heliBodies.add(placed(x, y, z, rotY), color, opacity);
        this.heliRotors.add(placed(x, y, z, rotY), color, opacity * 0.85);
        break;
    }
  }
}

/** Instances with their own opacity. */
class GhostPool {
  private readonly pool: InstancedPool;
  private readonly opacities: THREE.InstancedBufferAttribute;

  constructor(model: THREE.BufferGeometry, material: THREE.Material) {
    // Shares the vertices with `model`, which has no opacities.
    const geometry = new THREE.BufferGeometry();
    geometry.setIndex(model.index);
    for (const [name, attribute] of Object.entries(model.attributes)) {
      geometry.setAttribute(name, attribute);
    }
    this.opacities = new THREE.InstancedBufferAttribute(new Float32Array(MAX_GHOSTS_PER_KIND), 1);
    this.opacities.setUsage(THREE.DynamicDrawUsage);
    geometry.setAttribute('aGhostAlpha', this.opacities);
    this.pool = new InstancedPool(geometry, material, MAX_GHOSTS_PER_KIND, {
      colored: true,
      renderOrder: 11,
    });
  }

  public get mesh(): THREE.Object3D {
    return this.pool.mesh;
  }

  public begin(): void {
    this.pool.begin();
  }

  public add(matrix: THREE.Matrix4, color: THREE.Color, opacity: number): void {
    if (this.pool.isFull) return;
    this.opacities.setX(this.pool.count, opacity);
    this.pool.add(matrix, color);
  }

  public flush(): void {
    this.pool.flush();
    if (this.pool.count > 0) uploadFirst(this.opacities, this.pool.count);
  }
}

function createGhostMaterial(worldOpacity: THREE.IUniform<number>): THREE.Material {
  const material = new THREE.MeshLambertMaterial({
    vertexColors: true,
    transparent: true,
    opacity: 1.0,
    depthWrite: false,
  });
  material.onBeforeCompile = (shader) => {
    shader.uniforms.uGhostWorldOpacity = worldOpacity;
    shader.vertexShader = shader.vertexShader
      .replace(
        '#include <common>',
        `#include <common>
attribute float aTeamMask;
attribute float aGhostAlpha;
varying float vGhostAlpha;`
      )
      .replace(
        '#include <color_vertex>',
        `vGhostAlpha = aGhostAlpha;
#if defined( USE_COLOR_ALPHA )
  vColor = vec4( 1.0 );
#elif defined( USE_COLOR ) || defined( USE_INSTANCING_COLOR )
  vColor = vec3( 1.0 );
#endif
#ifdef USE_COLOR
  vColor *= color;
#endif
#ifdef USE_INSTANCING_COLOR
  vec3 coolGhost = vec3( 0.54, 0.70, 0.86 );
  vec3 teamGhost = mix( coolGhost, instanceColor.xyz, 0.42 + 0.36 * aTeamMask );
  vColor.xyz = mix( vColor.xyz * coolGhost, teamGhost, 0.58 );
#endif`
      );
    shader.fragmentShader = shader.fragmentShader
      .replace(
        '#include <common>',
        `#include <common>
uniform float uGhostWorldOpacity;
varying float vGhostAlpha;`
      )
      .replace(
        '#include <color_fragment>',
        `#include <color_fragment>
diffuseColor.a *= clamp( vGhostAlpha * uGhostWorldOpacity, 0.0, 1.0 );`
      );
  };
  material.customProgramCacheKey = () => 'ochre-fow-ghost-unit-v1';
  return material;
}
