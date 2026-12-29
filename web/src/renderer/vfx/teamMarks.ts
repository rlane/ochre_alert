import * as THREE from 'three';
import { InstancedPool, LineBuffer } from '../instancing';
import { placed } from '../transforms';

export type PingKind = 'attack' | 'defend' | 'scrap' | 'repair';

const PING_COLORS: Record<PingKind, number> = {
  attack: 0xff4c4c,
  defend: 0x3ba8ff,
  scrap: 0xffd43b,
  repair: 0x4ef28e,
};
const PING_SECONDS = 7.5;
const MAX_PINGS = 32;
const DRAWING_SECONDS = 12;
const MAX_DRAWINGS = 48;

export interface Ping {
  x: number;
  z: number;
  kind: PingKind;
  color: number;
  age: number;
}

export interface Drawing {
  /** `x, z` of each point. */
  points: Float32Array;
  color: number;
  age: number;
  simTick?: number;
}

export interface TeamMarksSnapshot {
  drawings: Array<{ points: number[]; color: number; age: number; simTick: number }>;
}

/** What team members show each other on the map: pings and freehand drawings. */
export class TeamMarks {
  public readonly meshes: readonly THREE.Object3D[];
  public currentSimTick = 0;
  /** Oldest first. */
  public readonly pings: Ping[] = [];
  public readonly drawings: Drawing[] = [];
  private readonly rings: InstancedPool;
  private readonly cores: InstancedPool;
  private readonly lines: LineBuffer;
  private readonly color = new THREE.Color();

  constructor() {
    const ringGeometry = new THREE.RingGeometry(0.76, 1.0, 24);
    ringGeometry.rotateX(-Math.PI * 0.5);
    this.rings = new InstancedPool(
      ringGeometry,
      new THREE.MeshBasicMaterial({
        color: 0xffffff,
        side: THREE.DoubleSide,
        transparent: true,
        opacity: 0.9,
        depthTest: false,
      }),
      MAX_PINGS,
      { colored: true, renderOrder: 24 }
    );
    this.cores = new InstancedPool(
      new THREE.OctahedronGeometry(0.75, 0),
      new THREE.MeshBasicMaterial({ color: 0xffffff, depthTest: false }),
      MAX_PINGS,
      { colored: true, renderOrder: 24 }
    );
    this.lines = new LineBuffer(
      2048,
      new THREE.LineBasicMaterial({
        vertexColors: true,
        transparent: true,
        opacity: 0.92,
        depthTest: false,
      }),
      26
    );
    this.meshes = [this.rings.mesh, this.cores.mesh, this.lines.mesh];
  }

  public addPing(x: number, z: number, kind: PingKind, color = PING_COLORS[kind]): void {
    this.pings.push({ x, z, kind, color, age: 0 });
    if (this.pings.length > MAX_PINGS) this.pings.shift();
  }

  public addPingAtAge(
    x: number,
    z: number,
    kind: PingKind,
    ageSec: number,
    color = PING_COLORS[kind]
  ): void {
    if (ageSec >= PING_SECONDS) return;
    this.pings.push({ x, z, kind, color, age: Math.max(0, ageSec) });
    if (this.pings.length > MAX_PINGS) this.pings.shift();
  }

  /** `coords` has `x, z` of each point. */
  public addDrawing(coords: number[], color: number): void {
    if (coords.length < 4) return;
    this.drawings.push({
      points: new Float32Array(coords),
      color,
      age: 0,
      simTick: this.currentSimTick,
    });
    if (this.drawings.length > MAX_DRAWINGS) this.drawings.shift();
  }

  public rewindToTick(maxTick: number): void {
    this.pings.length = 0;
    this.rings.clear();
    this.cores.clear();
    for (let i = this.drawings.length - 1; i >= 0; i--) {
      if ((this.drawings[i].simTick ?? 0) > maxTick) this.drawings.splice(i, 1);
    }
  }

  public exportState(): TeamMarksSnapshot {
    return {
      drawings: this.drawings.map((d) => ({
        points: Array.from(d.points),
        color: d.color,
        age: d.age,
        simTick: d.simTick ?? 0,
      })),
    };
  }

  public restoreState(snap: TeamMarksSnapshot | undefined): void {
    this.clear();
    if (!snap) return;
    for (const d of snap.drawings.slice(-MAX_DRAWINGS)) {
      if (d.points.length < 4 || d.age >= DRAWING_SECONDS) continue;
      this.drawings.push({
        points: new Float32Array(d.points),
        color: d.color,
        age: Math.max(0, d.age),
        simTick: d.simTick ?? 0,
      });
    }
  }

  public update(
    dt: number,
    frustumHalfH: number,
    sampleHeight: (x: number, z: number) => number
  ): void {
    this.updatePings(dt, frustumHalfH, sampleHeight);
    this.updateDrawings(dt, sampleHeight);
  }

  private updatePings(
    dt: number,
    frustumHalfH: number,
    sampleHeight: (x: number, z: number) => number
  ): void {
    this.rings.begin();
    this.cores.begin();
    const size = Math.max(1.6, frustumHalfH * 0.048);
    for (let i = this.pings.length - 1; i >= 0; i--) {
      const ping = this.pings[i];
      ping.age += dt;
      if (ping.age >= PING_SECONDS) {
        this.pings.splice(i, 1);
        continue;
      }
      const { x, z, age } = ping;
      const y = Math.max(0.5, sampleHeight(x, z)) + 0.6;
      const radius = size * (1.0 + ((age * 2.2) % 1.0) * 2.2);
      const bob = Math.sin(age * 6.0) * 0.6;
      this.color.setHex(ping.color).multiplyScalar(Math.max(0.15, 1.0 - age / PING_SECONDS));
      this.rings.add(placed(x, y, z, 0, radius, 1, radius), this.color);
      this.cores.add(
        placed(x, y + size * 0.65 + bob, z, 0, size * 0.45, size * 0.65, size * 0.45),
        this.color
      );
    }
    this.rings.flush();
    this.cores.flush();
  }

  private updateDrawings(dt: number, sampleHeight: (x: number, z: number) => number): void {
    this.lines.begin();
    const heightAt = (x: number, z: number) => Math.max(0.8, sampleHeight(x, z)) + 1.2;
    for (let i = this.drawings.length - 1; i >= 0; i--) {
      const drawing = this.drawings[i];
      drawing.age += dt;
      if (drawing.age >= DRAWING_SECONDS) {
        this.drawings.splice(i, 1);
        continue;
      }
      const fade = Math.min(1, (DRAWING_SECONDS - drawing.age) / 2.5);
      this.color.setHex(drawing.color).multiplyScalar(0.35 + fade * 0.65);
      const { points } = drawing;
      for (let j = 0; j + 3 < points.length; j += 2) {
        const [ax, az, bx, bz] = [points[j], points[j + 1], points[j + 2], points[j + 3]];
        this.lines.add(ax, heightAt(ax, az), az, bx, heightAt(bx, bz), bz, this.color);
      }
    }
    this.lines.flush();
  }

  public clear(): void {
    this.pings.length = 0;
    this.drawings.length = 0;
    this.rings.clear();
    this.cores.clear();
    this.lines.clear();
  }
}
