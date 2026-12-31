/**
 * Buffers that are filled again every frame and drawn with one call each.
 *
 * All have a fixed capacity, ignore what doesn't fit, and upload only the part in use. Except for
 * `DecalRing`, the pattern is: `begin`, any number of adds, `flush`.
 */

import * as THREE from 'three';

type Attribute = THREE.BufferAttribute;

/** Uploads the first `count` items. */
export function uploadFirst(attribute: Attribute, count: number): void {
  uploadRange(attribute, 0, count);
}

function uploadRange(attribute: Attribute, first: number, count: number): void {
  attribute.clearUpdateRanges();
  attribute.addUpdateRange(first * attribute.itemSize, count * attribute.itemSize);
  attribute.needsUpdate = true;
}

export interface InstancedMeshOptions {
  /** Whether instances have their own colour. */
  colored?: boolean;
  castShadow?: boolean;
  receiveShadow?: boolean;
  renderOrder?: number;
}

/*
 * About the bounding spheres below: with the same `renderOrder`, Three.js draws what is farther
 * away first, and takes the center of the bounding sphere for that, which it computes only once,
 * when the mesh is first drawn. The order would depend on where things were then. With a sphere
 * that is always the same, the mesh that was created first is drawn first.
 */

function createInstancedMesh(
  geometry: THREE.BufferGeometry,
  material: THREE.Material,
  capacity: number,
  { colored, castShadow, receiveShadow, renderOrder }: InstancedMeshOptions
): THREE.InstancedMesh {
  const mesh = new THREE.InstancedMesh(geometry, material, capacity);
  mesh.count = 0;
  // Three.js would test the bounds of the geometry, not of the instances.
  mesh.frustumCulled = false;
  mesh.boundingSphere = new THREE.Sphere();
  mesh.castShadow = castShadow ?? false;
  mesh.receiveShadow = receiveShadow ?? false;
  mesh.renderOrder = renderOrder ?? 0;
  mesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
  if (colored) {
    // From the start, because Three.js compiles another shader once there are colours.
    const colors = new Float32Array(capacity * 3).fill(1);
    mesh.instanceColor = new THREE.InstancedBufferAttribute(colors, 3);
    mesh.instanceColor.setUsage(THREE.DynamicDrawUsage);
  }
  return mesh;
}

/** Copies of one model at different places. */
export class InstancedPool {
  public readonly mesh: THREE.InstancedMesh;
  private used = 0;

  constructor(
    geometry: THREE.BufferGeometry,
    material: THREE.Material,
    public readonly capacity: number,
    options: InstancedMeshOptions = {}
  ) {
    this.mesh = createInstancedMesh(geometry, material, capacity, options);
  }

  /** How many instances were added since `begin`. */
  public get count(): number {
    return this.used;
  }

  public get isFull(): boolean {
    return this.used >= this.capacity;
  }

  public begin(): void {
    this.used = 0;
  }

  /** `color` is for pools with the option `colored`. */
  public add(matrix: THREE.Matrix4, color?: THREE.Color): void {
    if (this.isFull) return;
    this.mesh.setMatrixAt(this.used, matrix);
    if (color) this.mesh.setColorAt(this.used, color);
    this.used++;
  }

  public flush(): void {
    this.mesh.count = this.used;
    if (this.used === 0) return;
    uploadFirst(this.mesh.instanceMatrix, this.used);
    if (this.mesh.instanceColor) uploadFirst(this.mesh.instanceColor, this.used);
  }

  /** Draws nothing until the next `flush`. */
  public clear(): void {
    this.used = 0;
    this.mesh.count = 0;
  }
}

/** Copies of one model that stay until they are the oldest and a new one needs the space. */
export class DecalRing {
  public readonly mesh: THREE.InstancedMesh;
  private next = 0;
  private used = 0;
  private firstChanged = Infinity;
  private lastChanged = -1;

  constructor(
    geometry: THREE.BufferGeometry,
    material: THREE.Material,
    private readonly capacity: number,
    options: InstancedMeshOptions = {}
  ) {
    this.mesh = createInstancedMesh(geometry, material, capacity, options);
  }

  public get count(): number {
    return this.used;
  }

  /** Returns the index of the new instance, which is that of the one it replaces. */
  public add(matrix: THREE.Matrix4): number {
    const index = this.next;
    this.next = (this.next + 1) % this.capacity;
    this.used = Math.max(this.used, index + 1);
    this.mesh.setMatrixAt(index, matrix);
    this.mesh.count = this.used;
    this.firstChanged = Math.min(this.firstChanged, index);
    this.lastChanged = Math.max(this.lastChanged, index);
    return index;
  }

  /** Uploads what was added since the last call. */
  public flush(): void {
    if (this.lastChanged < 0) return;
    const count = this.lastChanged - this.firstChanged + 1;
    uploadRange(this.mesh.instanceMatrix, this.firstChanged, count);
    this.firstChanged = Infinity;
    this.lastChanged = -1;
  }

  public clear(): void {
    this.next = this.used = this.mesh.count = 0;
    this.firstChanged = Infinity;
    this.lastChanged = -1;
  }

  /**
   * Drops every active instance matching `shouldRemove`, compacting the rest in place.
   * `onCopy` runs whenever a kept instance moves from `from` to `to`.
   */
  public removeWhere(
    shouldRemove: (elements: Float32Array, offset: number) => boolean,
    onCopy?: (fromIndex: number, toIndex: number) => void
  ): number {
    if (this.used === 0) return 0;
    const array = this.mesh.instanceMatrix.array as Float32Array;
    let kept = 0;
    for (let i = 0; i < this.used; i++) {
      const srcOffset = i * 16;
      if (shouldRemove(array, srcOffset)) continue;
      if (kept !== i) {
        array.copyWithin(kept * 16, srcOffset, srcOffset + 16);
        onCopy?.(i, kept);
      }
      kept++;
    }
    const removed = this.used - kept;
    if (removed === 0) return 0;
    this.used = kept;
    this.next = kept % this.capacity;
    this.mesh.count = kept;
    if (kept > 0) {
      this.firstChanged = 0;
      this.lastChanged = kept - 1;
    } else {
      this.firstChanged = Infinity;
      this.lastChanged = -1;
    }
    return removed;
  }
}

/** Separate line segments. They have colours if the material has `vertexColors`. */
export class LineBuffer {
  public readonly mesh: THREE.LineSegments;
  private readonly positions: THREE.BufferAttribute;
  private readonly colors: THREE.BufferAttribute | null;
  private used = 0;

  constructor(
    private readonly maxSegments: number,
    material: THREE.LineBasicMaterial,
    renderOrder: number
  ) {
    const geometry = new THREE.BufferGeometry();
    const createAttribute = (name: string) => {
      const attribute = new THREE.BufferAttribute(new Float32Array(maxSegments * 6), 3);
      attribute.setUsage(THREE.DynamicDrawUsage);
      geometry.setAttribute(name, attribute);
      return attribute;
    };
    this.positions = createAttribute('position');
    this.colors = material.vertexColors ? createAttribute('color') : null;
    geometry.boundingSphere = new THREE.Sphere();
    this.mesh = new THREE.LineSegments(geometry, material);
    this.mesh.visible = false;
    this.mesh.frustumCulled = false;
    this.mesh.renderOrder = renderOrder;
  }

  /** How many segments were added since `begin`. */
  public get count(): number {
    return this.used;
  }

  public get isFull(): boolean {
    return this.used >= this.maxSegments;
  }

  public begin(): void {
    this.used = 0;
  }

  public add(
    ax: number,
    ay: number,
    az: number,
    bx: number,
    by: number,
    bz: number,
    color?: THREE.Color
  ): void {
    if (this.isFull) return;
    const vertex = this.used * 2;
    this.positions.setXYZ(vertex, ax, ay, az);
    this.positions.setXYZ(vertex + 1, bx, by, bz);
    if (this.colors && color) {
      this.colors.setXYZ(vertex, color.r, color.g, color.b);
      this.colors.setXYZ(vertex + 1, color.r, color.g, color.b);
    }
    this.used++;
  }

  public flush(): void {
    this.mesh.visible = this.used > 0;
    this.mesh.geometry.setDrawRange(0, this.used * 2);
    if (this.used === 0) return;
    uploadFirst(this.positions, this.used * 2);
    if (this.colors) uploadFirst(this.colors, this.used * 2);
  }

  /** Draws nothing until the next `flush`. */
  public clear(): void {
    this.used = 0;
    this.mesh.visible = false;
  }
}

/**
 * A geometry with per-instance attributes for a shader of ours. `sizes` has the number of floats
 * of each attribute.
 */
export class InstancedAttributes<Name extends string> {
  public readonly geometry = new THREE.InstancedBufferGeometry();
  private readonly attributes: Record<Name, THREE.InstancedBufferAttribute>;
  private used = 0;

  constructor(
    shape: THREE.BufferGeometry,
    private readonly capacity: number,
    sizes: Record<Name, number>
  ) {
    this.geometry.setIndex(shape.index);
    for (const [name, attribute] of Object.entries(shape.attributes)) {
      this.geometry.setAttribute(name, attribute);
    }
    this.attributes = {} as Record<Name, THREE.InstancedBufferAttribute>;
    for (const name of Object.keys(sizes) as Name[]) {
      const size = sizes[name];
      const values = new Float32Array(capacity * size);
      const attribute = new THREE.InstancedBufferAttribute(values, size);
      attribute.setUsage(THREE.DynamicDrawUsage);
      this.attributes[name] = attribute;
      this.geometry.setAttribute(name, attribute);
    }
    this.geometry.instanceCount = 0;
  }

  /** How many instances were added since `begin`. */
  public get count(): number {
    return this.used;
  }

  public begin(): void {
    this.used = 0;
  }

  /** Starts another instance, unless it doesn't fit. Set each of its attributes after this. */
  public add(): boolean {
    if (this.used >= this.capacity) return false;
    this.used++;
    return true;
  }

  /** Sets an attribute of the last instance. Values after the attribute's size are ignored. */
  public set(name: Name, x: number, y = 0, z = 0, w = 0): void {
    const attribute = this.attributes[name];
    const size = attribute.itemSize;
    const array = attribute.array;
    const offset = (this.used - 1) * size;
    array[offset] = x;
    if (size > 1) array[offset + 1] = y;
    if (size > 2) array[offset + 2] = z;
    if (size > 3) array[offset + 3] = w;
  }

  public flush(): void {
    this.geometry.instanceCount = this.used;
    if (this.used === 0) return;
    for (const name in this.attributes) uploadFirst(this.attributes[name], this.used);
  }

  /** Draws nothing until the next `flush`. */
  public clear(): void {
    this.used = 0;
    this.geometry.instanceCount = 0;
  }
}

/** Uniforms for shaders that turn their instances towards the camera. */
export class CameraAxisUniforms {
  public readonly uCamRight = { value: new THREE.Vector3(1, 0, 0) };
  public readonly uCamUp = { value: new THREE.Vector3(0, 1, 0) };
  private readonly backward = new THREE.Vector3();

  public update(camera: THREE.Camera): void {
    camera.matrixWorld.extractBasis(this.uCamRight.value, this.uCamUp.value, this.backward);
  }
}
