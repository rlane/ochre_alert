import * as THREE from 'three';
import { InstancedPool } from '../instancing';
import { placed } from '../transforms';
import { random } from './random';
import { Slots, advance, type Slot } from './slots';

interface Spark extends Slot {
  x: number;
  y: number;
  z: number;
  vx: number;
  vy: number;
  vz: number;
}

/** Sparks that fly off where an Engineer works, and fall to the ground. */
export class WeldSparks {
  private readonly pool = new InstancedPool(
    new THREE.OctahedronGeometry(0.14, 0),
    new THREE.MeshBasicMaterial({
      color: 0xffffff,
      transparent: true,
      opacity: 0.96,
      depthWrite: false,
    }),
    160,
    { colored: true, renderOrder: 18 }
  );
  private readonly slots = new Slots<Spark>(this.pool.capacity, () => ({
    active: false,
    age: 0,
    maxAge: 0,
    x: 0,
    y: 0,
    z: 0,
    vx: 0,
    vy: 0,
    vz: 0,
  }));
  private readonly color = new THREE.Color();

  public get mesh(): THREE.Object3D {
    return this.pool.mesh;
  }

  public spawn(x: number, y: number, z: number): void {
    const angle = random() * Math.PI * 2;
    const speed = 1.2 + random() * 2.2;
    const vy = 2.0 + random() * 2.1;
    const spark = this.slots.start(0.24 + random() * 0.12);
    spark.x = x;
    spark.y = y;
    spark.z = z;
    spark.vx = Math.cos(angle) * speed;
    spark.vy = vy;
    spark.vz = Math.sin(angle) * speed;
  }

  public update(dt: number): void {
    this.pool.begin();
    for (const spark of this.slots.all) {
      if (!advance(spark, dt)) continue;
      spark.x += spark.vx * dt;
      spark.y += spark.vy * dt;
      spark.z += spark.vz * dt;
      spark.vy -= 9.5 * dt;
      const t = spark.age / spark.maxAge;
      const size = 1.15 - t * 0.75;
      this.color.setHex(t < 0.45 ? 0xfff9db : 0xffb703);
      this.pool.add(
        placed(spark.x, Math.max(0.2, spark.y), spark.z, 0, size, size, size),
        this.color
      );
    }
    this.pool.flush();
  }

  public clear(): void {
    this.slots.clear();
    this.pool.clear();
  }
}
