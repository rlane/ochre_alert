import * as THREE from 'three';
import { BuildingKind } from '../../bridge/abi';
import type { LowPolyGeometrySet } from '../geometries';

export interface BuildGhostState {
  active: boolean;
  kind: BuildingKind;
  x: number;
  z: number;
  valid: boolean;
}

export interface RallyLineState {
  active: boolean;
  fromX: number;
  fromY: number;
  fromZ: number;
  toX: number;
  toY: number;
  toZ: number;
}

/** The building that the player is about to place: green where it fits, or else red. */
export class BuildGhost {
  public readonly mesh = new THREE.Group();
  private readonly buildings: readonly (readonly [BuildingKind, THREE.Mesh])[];
  private readonly pad: THREE.Mesh;
  private readonly buildingMaterial = new THREE.MeshBasicMaterial({
    transparent: true,
    opacity: 0.52,
    depthWrite: false,
  });
  private readonly padMaterial = new THREE.MeshBasicMaterial({
    transparent: true,
    opacity: 0.25,
    side: THREE.DoubleSide,
    depthWrite: false,
  });

  constructor(geometries: LowPolyGeometrySet) {
    const { buildingMaterial } = this;
    this.buildings = [
      [BuildingKind.Barracks, new THREE.Mesh(geometries.barracks, buildingMaterial)],
      [BuildingKind.Factory, new THREE.Mesh(geometries.factory, buildingMaterial)],
      [BuildingKind.Helipad, new THREE.Mesh(geometries.helipad, buildingMaterial)],
    ];
    const padGeometry = new THREE.PlaneGeometry(1, 1);
    padGeometry.rotateX(-Math.PI * 0.5);
    this.pad = new THREE.Mesh(padGeometry, this.padMaterial);
    this.pad.position.y = 0.08;
    this.mesh.add(...this.buildings.map(([, building]) => building), this.pad);
    this.mesh.visible = false;
    this.mesh.renderOrder = 18;
  }

  public update(state: BuildGhostState, sampleHeight: (x: number, z: number) => number): void {
    this.mesh.visible = state.active;
    if (!state.active) return;
    this.mesh.position.set(state.x, sampleHeight(state.x, state.z), state.z);
    for (const [kind, building] of this.buildings) building.visible = kind === state.kind;
    const size = state.kind === BuildingKind.Factory ? 5.6 : 4.4;
    this.pad.scale.set(size, 1, size);
    const color = state.valid ? 0x4ef28e : 0xff4c4c;
    this.buildingMaterial.color.setHex(color);
    this.padMaterial.color.setHex(color);
  }
}

/** Where units of the selected building go when they are done. */
export class RallyLine {
  public readonly meshes: readonly THREE.Object3D[];
  private readonly line: THREE.Line<THREE.BufferGeometry>;
  private readonly beacon: THREE.Mesh;

  constructor() {
    const lineGeometry = new THREE.BufferGeometry();
    lineGeometry.setAttribute('position', new THREE.BufferAttribute(new Float32Array(6), 3));
    this.line = new THREE.Line(
      lineGeometry,
      new THREE.LineBasicMaterial({
        color: 0xffd43b,
        transparent: true,
        opacity: 0.85,
        depthTest: false,
      })
    );
    this.line.frustumCulled = false;

    const beaconGeometry = new THREE.ConeGeometry(0.65, 2.2, 4);
    beaconGeometry.translate(0, 1.1, 0);
    this.beacon = new THREE.Mesh(
      beaconGeometry,
      new THREE.MeshBasicMaterial({ color: 0xffd43b, depthTest: false })
    );
    this.meshes = [this.line, this.beacon];
    for (const mesh of this.meshes) {
      mesh.visible = false;
      mesh.renderOrder = 19;
    }
  }

  public update(state: RallyLineState, frustumHalfH: number): void {
    this.line.visible = state.active;
    this.beacon.visible = state.active;
    if (!state.active) return;
    const { position } = this.line.geometry.attributes;
    position.setXYZ(0, state.fromX, state.fromY + 1.4, state.fromZ);
    position.setXYZ(1, state.toX, state.toY + 0.45, state.toZ);
    position.needsUpdate = true;
    this.beacon.position.set(state.toX, state.toY + 0.2, state.toZ);
    this.beacon.scale.setScalar(Math.max(1.0, frustumHalfH * 0.025));
  }
}
