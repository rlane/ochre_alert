import * as THREE from 'three';
import { MAX_UNITS } from '../../bridge/abi';
import type { LowPolyGeometrySet } from '../geometries';
import { InstancedPool } from '../instancing';
import { SELECTION_COLOR } from '../palette';
import { placed } from '../transforms';

const SELECTION_OPACITY = 0.92;
const OWN_UNIT_OPACITY = 0.48;
const WORK_AREA_OPACITY = 0.56;
const WEAPON_RANGE_OPACITY = 0.3;
const DIRECT_SIGHT_OPACITY = 0.36;

/** Rings on the ground around units and buildings. */
export class GroundRings {
  public readonly group = new THREE.Group();
  private readonly selectionMaterial = ringMaterial(SELECTION_COLOR, -7);
  private readonly ownUnitMaterial = ringMaterial(0xffe066, -6);
  private readonly workAreaMaterial = ringMaterial(0xffffff, -8);
  private readonly weaponRangeMaterial = new THREE.MeshBasicMaterial({
    color: 0xf1f5f9,
    side: THREE.DoubleSide,
    transparent: true,
    depthWrite: false,
    depthTest: false,
    ...stencil(THREE.NotEqualStencilFunc, 0x01),
  });
  private readonly directSightMaterial = new THREE.MeshBasicMaterial({
    color: 0x67e8f9,
    side: THREE.DoubleSide,
    transparent: true,
    depthWrite: false,
    depthTest: false,
    ...stencil(THREE.NotEqualStencilFunc, 0x02),
  });
  private readonly selections: InstancedPool;
  private readonly ownUnits: InstancedPool;
  private readonly workAreas: InstancedPool;
  // Overlapping ranges are drawn as one area with one border: the disks inside the borders go to
  // the stencil buffer first, and then larger disks are drawn where the stencil is still empty.
  private readonly weaponRangeInsides: InstancedPool;
  private readonly weaponRanges: InstancedPool;
  private readonly directSightInsides: InstancedPool;
  private readonly directSightRanges: InstancedPool;
  private readonly pools: readonly InstancedPool[];

  constructor(geometries: LowPolyGeometrySet) {
    // Those with the same `renderOrder` are drawn in the order in which they are created here.
    this.selections = new InstancedPool(
      geometries.selectionRing,
      this.selectionMaterial,
      MAX_UNITS + 64,
      { renderOrder: 14 }
    );
    this.ownUnits = new InstancedPool(
      flat(new THREE.RingGeometry(0.86, 1.02, 24)),
      this.ownUnitMaterial,
      MAX_UNITS,
      { renderOrder: 13 }
    );
    this.workAreas = new InstancedPool(
      flat(new THREE.RingGeometry(0.984, 1, 72)),
      this.workAreaMaterial,
      64,
      { colored: true, renderOrder: 13 }
    );
    const disk = flat(new THREE.CircleGeometry(1, 72));
    this.weaponRangeInsides = new InstancedPool(
      disk,
      new THREE.MeshBasicMaterial({
        color: 0xffffff,
        side: THREE.DoubleSide,
        transparent: true,
        colorWrite: false,
        depthWrite: false,
        depthTest: false,
        ...stencil(THREE.AlwaysStencilFunc, 0x01),
      }),
      512,
      { renderOrder: 12 }
    );
    this.weaponRanges = new InstancedPool(disk, this.weaponRangeMaterial, 512, {
      renderOrder: 13,
    });
    this.directSightInsides = new InstancedPool(
      disk,
      new THREE.MeshBasicMaterial({
        color: 0xffffff,
        side: THREE.DoubleSide,
        transparent: true,
        colorWrite: false,
        depthWrite: false,
        depthTest: false,
        ...stencil(THREE.AlwaysStencilFunc, 0x02),
      }),
      512,
      { renderOrder: 12 }
    );
    this.directSightRanges = new InstancedPool(disk, this.directSightMaterial, 512, {
      renderOrder: 13,
    });
    this.pools = [
      this.selections,
      this.ownUnits,
      this.workAreas,
      this.weaponRangeInsides,
      this.weaponRanges,
      this.directSightInsides,
      this.directSightRanges,
    ];
    this.group.add(...this.pools.map((pool) => pool.mesh));
  }

  /** How many units have their weapon range shown. */
  public get weaponRangeCount(): number {
    return this.weaponRanges.count;
  }

  public begin(): void {
    for (const pool of this.pools) pool.begin();
  }

  /** `y` is the height of the ring in all of these. */
  public addSelection(x: number, y: number, z: number, radius: number): void {
    this.selections.add(placed(x, y, z, 0, radius, 1, radius));
  }

  /** Marks a unit as the player's own, among those of allies. */
  public addOwnUnit(x: number, y: number, z: number, radius: number): void {
    this.ownUnits.add(placed(x, y, z, 0, radius, 1, radius));
  }

  /** Shows where an engineer looks for work. */
  public addWorkArea(x: number, y: number, z: number, radius: number, color: THREE.Color): void {
    this.workAreas.add(placed(x, y, z, 0, radius, 1, radius), color);
  }

  public addWeaponRange(x: number, y: number, z: number, range: number, border: number): void {
    const inside = Math.max(0.5, range - border);
    this.weaponRangeInsides.add(placed(x, y, z, 0, inside, 1, inside));
    this.weaponRanges.add(placed(x, y, z, 0, range, 1, range));
  }

  public addDirectSightRange(
    x: number,
    y: number,
    z: number,
    range: number,
    border: number
  ): void {
    const inside = Math.max(0.5, range - border);
    this.directSightInsides.add(placed(x, y, z, 0, inside, 1, inside));
    this.directSightRanges.add(placed(x, y, z, 0, range, 1, range));
  }

  /** `opacity` is that of the world. */
  public flush(opacity: number): void {
    this.group.visible = opacity > 0.01;
    this.selectionMaterial.opacity = SELECTION_OPACITY * opacity;
    this.ownUnitMaterial.opacity = OWN_UNIT_OPACITY * opacity;
    this.workAreaMaterial.opacity = WORK_AREA_OPACITY * opacity;
    this.weaponRangeMaterial.opacity = WEAPON_RANGE_OPACITY * opacity;
    this.directSightMaterial.opacity = DIRECT_SIGHT_OPACITY * opacity;
    for (const pool of this.pools) pool.flush();
  }
}

function flat(geometry: THREE.BufferGeometry): THREE.BufferGeometry {
  return geometry.rotateX(-Math.PI * 0.5);
}

/** `depthOffset` lifts it off the ground: less than zero is nearer to the camera. */
function ringMaterial(
  color: THREE.ColorRepresentation,
  depthOffset: number
): THREE.MeshBasicMaterial {
  return new THREE.MeshBasicMaterial({
    color,
    side: THREE.DoubleSide,
    transparent: true,
    depthWrite: false,
    polygonOffset: true,
    polygonOffsetFactor: depthOffset,
    polygonOffsetUnits: depthOffset,
  });
}

/** Draws where `func` allows, and marks `bit` in the stencil buffer. */
function stencil(func: THREE.StencilFunc, bit: number): THREE.MaterialParameters {
  return {
    stencilWrite: true,
    stencilFunc: func,
    stencilRef: bit,
    stencilFuncMask: bit,
    stencilWriteMask: bit,
    stencilFail: THREE.KeepStencilOp,
    stencilZFail: THREE.KeepStencilOp,
    stencilZPass: THREE.ReplaceStencilOp,
  };
}
