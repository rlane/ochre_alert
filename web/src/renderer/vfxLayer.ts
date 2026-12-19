import * as THREE from 'three';
import { BuildingKind } from '../bridge/abi';
import type { LowPolyGeometrySet } from './geometries';

export type PingKind = 'attack' | 'defend' | 'scrap' | 'repair';

export interface ActivePing {
  x: number;
  z: number;
  kind: PingKind;
  colorHex: number;
  age: number;
  maxAge: number;
}

export interface ActiveDrawStroke {
  points: Float32Array; // [x0, z0, x1, z1, ...]
  pointCount: number;
  colorHex: number;
  age: number;
  maxAge: number;
}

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

interface ExplosionSlot {
  active: boolean;
  x: number;
  y: number;
  z: number;
  age: number;
  maxAge: number;
  maxRadius: number;
  colorHex: number;
}

const MAX_HEALTH_BARS = 2048;
const MAX_GROUP_BADGES = 1024;
const MAX_EXPLOSIONS = 128;
const MAX_ORDER_RIPPLES = 32;
const MAX_DRAW_VERTS = 4096;

function createGroupBadgeAtlas(): THREE.CanvasTexture {
  const cell = 64;
  const cols = 10;
  const canvas = document.createElement('canvas');
  canvas.width = cell * cols;
  canvas.height = cell;
  const ctx = canvas.getContext('2d')!;
  ctx.clearRect(0, 0, canvas.width, canvas.height);

  for (let d = 0; d < cols; d++) {
    const ox = d * cell;
    const pad = 5;
    const w = cell - pad * 2;
    const r = 10;

    ctx.save();
    ctx.beginPath();
    ctx.moveTo(ox + pad + r, pad);
    ctx.lineTo(ox + pad + w - r, pad);
    ctx.quadraticCurveTo(ox + pad + w, pad, ox + pad + w, pad + r);
    ctx.lineTo(ox + pad + w, pad + w - r);
    ctx.quadraticCurveTo(ox + pad + w, pad + w, ox + pad + w - r, pad + w);
    ctx.lineTo(ox + pad + r, pad + w);
    ctx.quadraticCurveTo(ox + pad, pad + w, ox + pad, pad + w - r);
    ctx.lineTo(ox + pad, pad + r);
    ctx.quadraticCurveTo(ox + pad, pad, ox + pad + r, pad);
    ctx.closePath();

    ctx.fillStyle = '#0b121c';
    ctx.fill();
    ctx.lineWidth = 4.5;
    ctx.strokeStyle = '#ffd43b';
    ctx.stroke();

    ctx.fillStyle = '#ffffff';
    ctx.font = '900 38px "JetBrains Mono", ui-monospace, monospace';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(String(d), ox + cell * 0.5, cell * 0.52);
    ctx.restore();
  }

  const tex = new THREE.CanvasTexture(canvas);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.generateMipmaps = true;
  tex.minFilter = THREE.LinearMipmapLinearFilter;
  tex.magFilter = THREE.LinearFilter;
  tex.needsUpdate = true;
  return tex;
}

interface OrderRippleSlot {
  active: boolean;
  x: number;
  z: number;
  age: number;
  maxAge: number;
  colorHex: number;
}

/**
 * Zero-allocation instanced VFX & tactical overlay layer:
 * - World-space billboard HP & construction progress bars (single draw call)
 * - Explosive shockwave rings & blast flashes (instanced pool)
 * - Engineer Build Ghost footprint preview (Barracks / Factory / Helipad)
 * - Production Building Rally Point line + beacon
 * - Team Tactical Pings (Attack / Defend / Scrap / Repair) & Auto-Fading Freehand Drawings
 */
export class VfxLayer {
  public readonly group = new THREE.Group();

  // 1. GPU Instanced Health / Construction / Team-Colored Segmented Garrison Bars (1 draw call!)
  private readonly barMesh: THREE.Mesh;
  private readonly barGeo: THREE.InstancedBufferGeometry;
  private readonly barMat: THREE.ShaderMaterial;
  private readonly barPosBuf = new Float32Array(MAX_HEALTH_BARS * 3);
  private readonly barMetaBuf = new Float32Array(MAX_HEALTH_BARS * 4); // [ratio, width, height, mode+segs]
  private readonly barColorBuf = new Float32Array(MAX_HEALTH_BARS * 3); // custom fill tint (used for team garrison bars)
  private readonly barPosAttr: THREE.InstancedBufferAttribute;
  private readonly barMetaAttr: THREE.InstancedBufferAttribute;
  private readonly barColorAttr: THREE.InstancedBufferAttribute;
  private barCount = 0;

  // 1b. GPU Instanced Control-Group Digit Badges (1..9 anchored to top-left of selected HP bars)
  private readonly badgeMesh: THREE.Mesh;
  private readonly badgeGeo: THREE.InstancedBufferGeometry;
  private readonly badgeMat: THREE.ShaderMaterial;
  private readonly badgePosBuf = new Float32Array(MAX_GROUP_BADGES * 3);
  private readonly badgeOffsetSizeBuf = new Float32Array(MAX_GROUP_BADGES * 3); // [rightOff, upOff, worldSize]
  private readonly badgeDigitBuf = new Float32Array(MAX_GROUP_BADGES);
  private readonly badgePosAttr: THREE.InstancedBufferAttribute;
  private readonly badgeOffsetSizeAttr: THREE.InstancedBufferAttribute;
  private readonly badgeDigitAttr: THREE.InstancedBufferAttribute;
  private badgeCount = 0;

  // 2. Explosion Rings & Core Flashes
  private readonly explosions: ExplosionSlot[] = [];
  private readonly shockRingMesh: THREE.InstancedMesh;
  private readonly blastCoreMesh: THREE.InstancedMesh;

  // 2b. Ground Move / Attack-Move Command Confirmation Ripples
  private readonly orderRipples: OrderRippleSlot[] = [];
  private readonly orderRippleMesh: THREE.InstancedMesh;

  // 3. Build Ghost Preview
  private readonly ghostGroup = new THREE.Group();
  private readonly ghostBarracks: THREE.Mesh;
  private readonly ghostFactory: THREE.Mesh;
  private readonly ghostHelipad: THREE.Mesh;
  private readonly ghostPad: THREE.Mesh;
  private readonly ghostMat: THREE.MeshBasicMaterial;
  private readonly ghostPadMat: THREE.MeshBasicMaterial;

  // 4. Rally Point Line & Flag
  private readonly rallyLinePositions = new Float32Array(6);
  private readonly rallyLineGeo: THREE.BufferGeometry;
  private readonly rallyLine: THREE.Line;
  private readonly rallyBeacon: THREE.Mesh;

  // 5. Team Pings (animated pulsing rings on ground)
  public readonly pings: ActivePing[] = [];
  private readonly pingRingMesh: THREE.InstancedMesh;
  private readonly pingCoreMesh: THREE.InstancedMesh;
  private readonly maxPings = 32;

  // 6. Freehand Strategic Team Drawings (auto-fading polylines)
  public readonly drawStrokes: ActiveDrawStroke[] = [];
  private readonly drawPositions = new Float32Array(MAX_DRAW_VERTS * 3);
  private readonly drawColors = new Float32Array(MAX_DRAW_VERTS * 3);
  private readonly drawGeo: THREE.BufferGeometry;
  private readonly drawLines: THREE.LineSegments;

  // Scratch math
  private readonly m4 = new THREE.Matrix4();
  private readonly pos3 = new THREE.Vector3();
  private readonly quat = new THREE.Quaternion();
  private readonly scale3 = new THREE.Vector3();
  private readonly colorScratch = new THREE.Color();
  private readonly camRight = new THREE.Vector3();
  private readonly camUp = new THREE.Vector3();

  constructor(geos: LowPolyGeometrySet) {
    // --- 1. Health / Progress Bars ---
    const quad = new THREE.PlaneGeometry(1, 1);
    this.barGeo = new THREE.InstancedBufferGeometry();
    this.barGeo.index = quad.index;
    this.barGeo.attributes.position = quad.attributes.position;
    this.barGeo.attributes.uv = quad.attributes.uv;

    this.barPosAttr = new THREE.InstancedBufferAttribute(this.barPosBuf, 3);
    this.barPosAttr.setUsage(THREE.DynamicDrawUsage);
    this.barMetaAttr = new THREE.InstancedBufferAttribute(this.barMetaBuf, 4);
    this.barMetaAttr.setUsage(THREE.DynamicDrawUsage);
    this.barColorAttr = new THREE.InstancedBufferAttribute(this.barColorBuf, 3);
    this.barColorAttr.setUsage(THREE.DynamicDrawUsage);
    this.barGeo.setAttribute('aWorldPos', this.barPosAttr);
    this.barGeo.setAttribute('aBarMeta', this.barMetaAttr);
    this.barGeo.setAttribute('aBarColor', this.barColorAttr);
    this.barGeo.instanceCount = 0;

    this.barMat = new THREE.ShaderMaterial({
      uniforms: {
        uCamRight: { value: new THREE.Vector3(1, 0, 0) },
        uCamUp: { value: new THREE.Vector3(0, 1, 0) },
      },
      vertexShader: /* glsl */ `
        attribute vec3 aWorldPos;
        attribute vec4 aBarMeta; // x=ratio, y=worldW, z=worldH, w=mode (0=hp, 1=build, >=2 = garrison segment count)
        attribute vec3 aBarColor;
        uniform vec3 uCamRight;
        uniform vec3 uCamUp;
        varying vec2 vUv;
        varying float vRatio;
        varying float vMode;
        varying vec3 vCustomColor;
        void main() {
          vUv = uv;
          vRatio = clamp(aBarMeta.x, 0.0, 1.0);
          vMode = aBarMeta.w;
          vCustomColor = aBarColor;
          vec3 wp = aWorldPos
            + uCamRight * (position.x * aBarMeta.y)
            + uCamUp * (position.y * aBarMeta.z);
          gl_Position = projectionMatrix * viewMatrix * vec4(wp, 1.0);
        }
      `,
      fragmentShader: /* glsl */ `
        varying vec2 vUv;
        varying float vRatio;
        varying float vMode;
        varying vec3 vCustomColor;
        void main() {
          // Mode < -0.5: High-contrast Empty-Ammo Reload Warning Bar (white border + diagonal amber/black hazard stripes)
          if (vMode < -0.5) {
            if (vUv.x < 0.05 || vUv.x > 0.95 || vUv.y < 0.15 || vUv.y > 0.85) {
              gl_FragColor = vec4(1.0, 1.0, 1.0, 0.98);
              return;
            }
            float stripe = step(0.5, fract((vUv.x * 5.0 + vUv.y * 1.2)));
            vec3 col = mix(vec3(0.08, 0.10, 0.14), vec3(1.0, 0.78, 0.12), stripe);
            gl_FragColor = vec4(col, 0.98);
            return;
          }
          // Dark crisp border
          if (vUv.x < 0.04 || vUv.x > 0.96 || vUv.y < 0.14 || vUv.y > 0.86) {
            gl_FragColor = vec4(0.04, 0.06, 0.10, 0.96);
            return;
          }
          float innerX = (vUv.x - 0.04) / 0.92;
          // Segmented occupancy / ammo pips when vMode >= 2.0 (value = segment count)
          if (vMode >= 2.0) {
            float segs = floor(vMode + 0.5);
            float cellPos = fract(innerX * segs);
            if (cellPos < 0.11 || cellPos > 0.89) {
              gl_FragColor = vec4(0.04, 0.06, 0.10, 0.96);
              return;
            }
            if (innerX > vRatio) {
              gl_FragColor = vec4(0.11, 0.15, 0.21, 0.88);
              return;
            }
            gl_FragColor = vec4(vCustomColor, 0.99);
            return;
          }
          if (innerX > vRatio) {
            gl_FragColor = vec4(0.12, 0.16, 0.22, 0.82);
            return;
          }
          vec3 fillCol;
          if (vMode > 0.5) {
            // Construction progress bar (gold)
            fillCol = vec3(0.95, 0.74, 0.24);
          } else {
            // HP color ramp: green -> amber -> crimson
            fillCol = vRatio > 0.55
              ? vec3(0.24, 0.88, 0.45)
              : (vRatio > 0.28 ? vec3(0.96, 0.72, 0.18) : vec3(0.95, 0.24, 0.24));
          }
          gl_FragColor = vec4(fillCol, 0.95);
        }
      `,
      transparent: true,
      depthTest: false,
      depthWrite: false,
    });

    this.barMesh = new THREE.Mesh(this.barGeo, this.barMat);
    this.barMesh.frustumCulled = false;
    this.barMesh.renderOrder = 22;
    this.group.add(this.barMesh);

    // --- 1b. Instanced Control-Group Digit Badges ---
    this.badgeGeo = new THREE.InstancedBufferGeometry();
    this.badgeGeo.index = quad.index;
    this.badgeGeo.attributes.position = quad.attributes.position;
    this.badgeGeo.attributes.uv = quad.attributes.uv;

    this.badgePosAttr = new THREE.InstancedBufferAttribute(this.badgePosBuf, 3);
    this.badgePosAttr.setUsage(THREE.DynamicDrawUsage);
    this.badgeOffsetSizeAttr = new THREE.InstancedBufferAttribute(this.badgeOffsetSizeBuf, 3);
    this.badgeOffsetSizeAttr.setUsage(THREE.DynamicDrawUsage);
    this.badgeDigitAttr = new THREE.InstancedBufferAttribute(this.badgeDigitBuf, 1);
    this.badgeDigitAttr.setUsage(THREE.DynamicDrawUsage);
    this.badgeGeo.setAttribute('aWorldPos', this.badgePosAttr);
    this.badgeGeo.setAttribute('aOffsetSize', this.badgeOffsetSizeAttr);
    this.badgeGeo.setAttribute('aDigit', this.badgeDigitAttr);
    this.badgeGeo.instanceCount = 0;

    this.badgeMat = new THREE.ShaderMaterial({
      uniforms: {
        uAtlas: { value: createGroupBadgeAtlas() },
        uCamRight: { value: new THREE.Vector3(1, 0, 0) },
        uCamUp: { value: new THREE.Vector3(0, 1, 0) },
      },
      vertexShader: /* glsl */ `
        attribute vec3 aWorldPos;
        attribute vec3 aOffsetSize;
        attribute float aDigit;
        uniform vec3 uCamRight;
        uniform vec3 uCamUp;
        varying vec2 vUv;
        void main() {
          float d = clamp(floor(aDigit + 0.5), 0.0, 9.0);
          vUv = vec2((d + uv.x) * 0.1, uv.y);
          vec3 wp = aWorldPos
            + uCamRight * (aOffsetSize.x + position.x * aOffsetSize.z)
            + uCamUp * (aOffsetSize.y + position.y * aOffsetSize.z);
          gl_Position = projectionMatrix * viewMatrix * vec4(wp, 1.0);
        }
      `,
      fragmentShader: /* glsl */ `
        uniform sampler2D uAtlas;
        varying vec2 vUv;
        void main() {
          vec4 tex = texture2D(uAtlas, vUv);
          if (tex.a < 0.08) discard;
          gl_FragColor = tex;
        }
      `,
      transparent: true,
      depthTest: false,
      depthWrite: false,
    });

    this.badgeMesh = new THREE.Mesh(this.badgeGeo, this.badgeMat);
    this.badgeMesh.frustumCulled = false;
    this.badgeMesh.renderOrder = 23;
    this.group.add(this.badgeMesh);

    // --- 2. Explosions ---
    for (let i = 0; i < MAX_EXPLOSIONS; i++) {
      this.explosions.push({
        active: false,
        x: 0,
        y: 0,
        z: 0,
        age: 0,
        maxAge: 0.4,
        maxRadius: 3,
        colorHex: 0xff922b,
      });
    }

    const shockGeo = new THREE.RingGeometry(0.68, 1.0, 20);
    shockGeo.rotateX(-Math.PI * 0.5);
    this.shockRingMesh = new THREE.InstancedMesh(
      shockGeo,
      new THREE.MeshBasicMaterial({
        color: 0xffffff,
        side: THREE.DoubleSide,
        transparent: true,
        opacity: 0.82,
        depthWrite: false,
      }),
      MAX_EXPLOSIONS
    );
    this.shockRingMesh.count = 0;
    this.shockRingMesh.frustumCulled = false;
    this.shockRingMesh.renderOrder = 16;

    const coreGeo = new THREE.IcosahedronGeometry(0.75, 0);
    this.blastCoreMesh = new THREE.InstancedMesh(
      coreGeo,
      new THREE.MeshBasicMaterial({
        color: 0xffffff,
        transparent: true,
        opacity: 0.88,
        depthWrite: false,
      }),
      MAX_EXPLOSIONS
    );
    this.blastCoreMesh.count = 0;
    this.blastCoreMesh.frustumCulled = false;
    this.blastCoreMesh.renderOrder = 17;
    this.group.add(this.shockRingMesh, this.blastCoreMesh);

    // --- 2b. Ground Order Ripples (Move / Attack-Move feedback) ---
    for (let i = 0; i < MAX_ORDER_RIPPLES; i++) {
      this.orderRipples.push({
        active: false,
        x: 0,
        z: 0,
        age: 0,
        maxAge: 0.55,
        colorHex: 0x4ef28e,
      });
    }
    const rippleGeo = new THREE.RingGeometry(0.72, 1.0, 20);
    rippleGeo.rotateX(-Math.PI * 0.5);
    this.orderRippleMesh = new THREE.InstancedMesh(
      rippleGeo,
      new THREE.MeshBasicMaterial({
        color: 0xffffff,
        side: THREE.DoubleSide,
        transparent: true,
        opacity: 0.88,
        depthTest: false,
      }),
      MAX_ORDER_RIPPLES
    );
    this.orderRippleMesh.count = 0;
    this.orderRippleMesh.frustumCulled = false;
    this.orderRippleMesh.renderOrder = 23;
    this.group.add(this.orderRippleMesh);

    // --- 3. Engineer Build Ghost ---
    this.ghostMat = new THREE.MeshBasicMaterial({
      color: 0x4ef28e,
      transparent: true,
      opacity: 0.52,
      wireframe: false,
      depthWrite: false,
    });
    this.ghostPadMat = new THREE.MeshBasicMaterial({
      color: 0x4ef28e,
      transparent: true,
      opacity: 0.25,
      side: THREE.DoubleSide,
      depthWrite: false,
    });
    this.ghostBarracks = new THREE.Mesh(geos.barracks, this.ghostMat);
    this.ghostFactory = new THREE.Mesh(geos.factory, this.ghostMat);
    this.ghostHelipad = new THREE.Mesh(geos.helipad, this.ghostMat);
    const padGeo = new THREE.PlaneGeometry(1, 1);
    padGeo.rotateX(-Math.PI * 0.5);
    this.ghostPad = new THREE.Mesh(padGeo, this.ghostPadMat);
    this.ghostPad.position.y = 0.08;
    this.ghostGroup.add(this.ghostBarracks, this.ghostFactory, this.ghostHelipad, this.ghostPad);
    this.ghostGroup.visible = false;
    this.ghostGroup.renderOrder = 18;
    this.group.add(this.ghostGroup);

    // --- 4. Production Rally Point ---
    this.rallyLineGeo = new THREE.BufferGeometry();
    this.rallyLineGeo.setAttribute(
      'position',
      new THREE.BufferAttribute(this.rallyLinePositions, 3)
    );
    this.rallyLine = new THREE.Line(
      this.rallyLineGeo,
      new THREE.LineBasicMaterial({ color: 0xffd43b, transparent: true, opacity: 0.85, depthTest: false })
    );
    this.rallyLine.visible = false;
    this.rallyLine.frustumCulled = false;
    this.rallyLine.renderOrder = 19;

    const beaconGeo = new THREE.ConeGeometry(0.65, 2.2, 4);
    beaconGeo.translate(0, 1.1, 0);
    this.rallyBeacon = new THREE.Mesh(
      beaconGeo,
      new THREE.MeshBasicMaterial({ color: 0xffd43b, depthTest: false })
    );
    this.rallyBeacon.visible = false;
    this.rallyBeacon.renderOrder = 19;
    this.group.add(this.rallyLine, this.rallyBeacon);

    // --- 5. Team Pings ---
    const pingGeo = new THREE.RingGeometry(0.76, 1.0, 24);
    pingGeo.rotateX(-Math.PI * 0.5);
    this.pingRingMesh = new THREE.InstancedMesh(
      pingGeo,
      new THREE.MeshBasicMaterial({
        color: 0xffffff,
        side: THREE.DoubleSide,
        transparent: true,
        opacity: 0.9,
        depthTest: false,
      }),
      this.maxPings
    );
    this.pingRingMesh.count = 0;
    this.pingRingMesh.frustumCulled = false;
    this.pingRingMesh.renderOrder = 24;

    const pingCoreGeo = new THREE.OctahedronGeometry(0.75, 0);
    this.pingCoreMesh = new THREE.InstancedMesh(
      pingCoreGeo,
      new THREE.MeshBasicMaterial({ color: 0xffffff, depthTest: false }),
      this.maxPings
    );
    this.pingCoreMesh.count = 0;
    this.pingCoreMesh.frustumCulled = false;
    this.pingCoreMesh.renderOrder = 24;
    this.group.add(this.pingRingMesh, this.pingCoreMesh);

    // --- 6. Freehand Strategic Team Drawings ---
    this.drawGeo = new THREE.BufferGeometry();
    const drawPosAttr = new THREE.BufferAttribute(this.drawPositions, 3);
    drawPosAttr.setUsage(THREE.DynamicDrawUsage);
    const drawColAttr = new THREE.BufferAttribute(this.drawColors, 3);
    drawColAttr.setUsage(THREE.DynamicDrawUsage);
    this.drawGeo.setAttribute('position', drawPosAttr);
    this.drawGeo.setAttribute('color', drawColAttr);
    this.drawGeo.setDrawRange(0, 0);
    this.drawLines = new THREE.LineSegments(
      this.drawGeo,
      new THREE.LineBasicMaterial({
        vertexColors: true,
        transparent: true,
        opacity: 0.92,
        depthTest: false,
      })
    );
    this.drawLines.frustumCulled = false;
    this.drawLines.renderOrder = 26;
    this.group.add(this.drawLines);
  }

  public beginBars(): void {
    this.barCount = 0;
    this.badgeCount = 0;
  }

  public pushGroupBadge(
    x: number,
    y: number,
    z: number,
    rightOffset: number,
    upOffset: number,
    worldSize: number,
    digit: number
  ): void {
    if (this.badgeCount >= MAX_GROUP_BADGES || digit < 1 || digit > 9) return;
    const i3 = this.badgeCount * 3;
    this.badgePosBuf[i3] = x;
    this.badgePosBuf[i3 + 1] = y;
    this.badgePosBuf[i3 + 2] = z;
    this.badgeOffsetSizeBuf[i3] = rightOffset;
    this.badgeOffsetSizeBuf[i3 + 1] = upOffset;
    this.badgeOffsetSizeBuf[i3 + 2] = worldSize;
    this.badgeDigitBuf[this.badgeCount] = digit;
    this.badgeCount++;
  }

  public pushBar(
    x: number,
    y: number,
    z: number,
    ratio: number,
    worldW: number,
    worldH: number,
    modeOrSegments = 0,
    colorHex = 0x52c4ff
  ): void {
    if (this.barCount >= MAX_HEALTH_BARS) return;
    const i3 = this.barCount * 3;
    this.barPosBuf[i3] = x;
    this.barPosBuf[i3 + 1] = y;
    this.barPosBuf[i3 + 2] = z;
    this.colorScratch.setHex(colorHex);
    this.barColorBuf[i3] = this.colorScratch.r;
    this.barColorBuf[i3 + 1] = this.colorScratch.g;
    this.barColorBuf[i3 + 2] = this.colorScratch.b;
    const i4 = this.barCount * 4;
    this.barMetaBuf[i4] = ratio;
    this.barMetaBuf[i4 + 1] = worldW;
    this.barMetaBuf[i4 + 2] = worldH;
    this.barMetaBuf[i4 + 3] = modeOrSegments;
    this.barCount++;
  }

  public flushBars(camera: THREE.Camera): void {
    this.barMesh.visible = this.barCount > 0;
    this.badgeMesh.visible = this.badgeCount > 0;
    if (this.barCount === 0 && this.badgeCount === 0) return;
    camera.matrixWorld.extractBasis(this.camRight, this.camUp, this.pos3);
    if (this.barCount > 0) {
      this.barMat.uniforms.uCamRight.value.copy(this.camRight);
      this.barMat.uniforms.uCamUp.value.copy(this.camUp);
      this.barGeo.instanceCount = this.barCount;
      this.barPosAttr.needsUpdate = true;
      this.barMetaAttr.needsUpdate = true;
      this.barColorAttr.needsUpdate = true;
    }
    if (this.badgeCount > 0) {
      this.badgeMat.uniforms.uCamRight.value.copy(this.camRight);
      this.badgeMat.uniforms.uCamUp.value.copy(this.camUp);
      this.badgeGeo.instanceCount = this.badgeCount;
      this.badgePosAttr.needsUpdate = true;
      this.badgeOffsetSizeAttr.needsUpdate = true;
      this.badgeDigitAttr.needsUpdate = true;
    }
  }

  public spawnOrderRipple(x: number, z: number, attack = false): void {
    const col = attack ? 0xff595e : 0x4ef28e;
    for (let i = 0; i < MAX_ORDER_RIPPLES; i++) {
      const slot = this.orderRipples[i];
      if (!slot.active) {
        slot.active = true;
        slot.x = x;
        slot.z = z;
        slot.age = 0;
        slot.maxAge = 0.52;
        slot.colorHex = col;
        return;
      }
    }
    const slot = this.orderRipples[0];
    slot.active = true;
    slot.x = x;
    slot.z = z;
    slot.age = 0;
    slot.maxAge = 0.52;
    slot.colorHex = col;
  }

  public spawnExplosion(x: number, y: number, z: number, radius = 3.2, colorHex = 0xff922b): void {
    for (let i = 0; i < MAX_EXPLOSIONS; i++) {
      const slot = this.explosions[i];
      if (!slot.active) {
        slot.active = true;
        slot.x = x;
        slot.y = y;
        slot.z = z;
        slot.age = 0;
        slot.maxAge = radius > 4 ? 0.55 : 0.34;
        slot.maxRadius = radius;
        slot.colorHex = colorHex;
        return;
      }
    }
  }

  public addPing(x: number, z: number, kind: PingKind, colorHex?: number): void {
    const defaultCol =
      kind === 'attack'
        ? 0xff4c4c
        : kind === 'defend'
          ? 0x3ba8ff
          : kind === 'scrap'
            ? 0xffd43b
            : 0x4ef28e;
    this.pings.push({
      x,
      z,
      kind,
      colorHex: colorHex ?? defaultCol,
      age: 0,
      maxAge: 7.5,
    });
    if (this.pings.length > this.maxPings) {
      this.pings.shift();
    }
  }

  public addDrawStroke(coords: number[], colorHex = 0x52c4ff): void {
    if (coords.length < 4) return;
    this.drawStrokes.push({
      points: new Float32Array(coords),
      pointCount: coords.length >> 1,
      colorHex,
      age: 0,
      maxAge: 12.0,
    });
    if (this.drawStrokes.length > 48) {
      this.drawStrokes.shift();
    }
  }

  public update(
    dt: number,
    frustumHalfH: number,
    sampleHeight: (x: number, z: number) => number,
    buildGhost: BuildGhostState,
    rallyLine: RallyLineState
  ): void {
    // 1. Step Explosions
    let nExp = 0;
    for (let i = 0; i < MAX_EXPLOSIONS; i++) {
      const e = this.explosions[i];
      if (!e.active) continue;
      e.age += dt;
      if (e.age >= e.maxAge) {
        e.active = false;
        continue;
      }
      const t = e.age / e.maxAge;
      const ringR = e.maxRadius * (0.25 + t * 0.95);
      const coreR = e.maxRadius * 0.52 * (1 - t);

      this.pos3.set(e.x, e.y + 0.22, e.z);
      this.quat.identity();
      this.scale3.set(ringR, 1, ringR);
      this.m4.compose(this.pos3, this.quat, this.scale3);
      this.shockRingMesh.setMatrixAt(nExp, this.m4);
      this.colorScratch.setHex(e.colorHex).multiplyScalar(1 - t * 0.55);
      this.shockRingMesh.setColorAt(nExp, this.colorScratch);

      this.pos3.set(e.x, e.y + 0.55 + t * 0.8, e.z);
      this.scale3.set(coreR, coreR, coreR);
      this.m4.compose(this.pos3, this.quat, this.scale3);
      this.blastCoreMesh.setMatrixAt(nExp, this.m4);
      this.colorScratch.setHex(t < 0.35 ? 0xfff3bf : e.colorHex);
      this.blastCoreMesh.setColorAt(nExp, this.colorScratch);
      nExp++;
    }
    this.shockRingMesh.count = nExp;
    this.blastCoreMesh.count = nExp;
    if (nExp > 0) {
      this.shockRingMesh.instanceMatrix.needsUpdate = true;
      this.blastCoreMesh.instanceMatrix.needsUpdate = true;
      if (this.shockRingMesh.instanceColor) this.shockRingMesh.instanceColor.needsUpdate = true;
      if (this.blastCoreMesh.instanceColor) this.blastCoreMesh.instanceColor.needsUpdate = true;
    }

    // 1b. Step Ground Order Confirmation Ripples
    let nRip = 0;
    const rippleBase = Math.max(1.2, frustumHalfH * 0.042);
    for (let i = 0; i < MAX_ORDER_RIPPLES; i++) {
      const r = this.orderRipples[i];
      if (!r.active) continue;
      r.age += dt;
      if (r.age >= r.maxAge) {
        r.active = false;
        continue;
      }
      const t = r.age / r.maxAge;
      const rad = rippleBase * (1.35 - t * 0.95);
      const ry = Math.max(0.35, sampleHeight(r.x, r.z)) + 0.32;
      this.pos3.set(r.x, ry, r.z);
      this.quat.identity();
      this.scale3.set(rad, 1, rad);
      this.m4.compose(this.pos3, this.quat, this.scale3);
      this.orderRippleMesh.setMatrixAt(nRip, this.m4);
      this.colorScratch.setHex(r.colorHex).multiplyScalar(1.0 - t * 0.55);
      this.orderRippleMesh.setColorAt(nRip, this.colorScratch);
      nRip++;
    }
    this.orderRippleMesh.count = nRip;
    if (nRip > 0) {
      this.orderRippleMesh.instanceMatrix.needsUpdate = true;
      if (this.orderRippleMesh.instanceColor) this.orderRippleMesh.instanceColor.needsUpdate = true;
    }

    // 2. Build Ghost
    if (buildGhost.active) {
      const gy = sampleHeight(buildGhost.x, buildGhost.z);
      this.ghostGroup.visible = true;
      this.ghostGroup.position.set(buildGhost.x, gy, buildGhost.z);
      this.ghostBarracks.visible = buildGhost.kind === BuildingKind.Barracks;
      this.ghostFactory.visible = buildGhost.kind === BuildingKind.Factory;
      this.ghostHelipad.visible = buildGhost.kind === BuildingKind.Helipad;
      const fp = buildGhost.kind === BuildingKind.Factory ? 5.6 : 4.4;
      this.ghostPad.scale.set(fp, 1, fp);
      const col = buildGhost.valid ? 0x4ef28e : 0xff4c4c;
      this.ghostMat.color.setHex(col);
      this.ghostPadMat.color.setHex(col);
    } else {
      this.ghostGroup.visible = false;
    }

    // 3. Rally Point
    if (rallyLine.active) {
      this.rallyLinePositions[0] = rallyLine.fromX;
      this.rallyLinePositions[1] = rallyLine.fromY + 1.4;
      this.rallyLinePositions[2] = rallyLine.fromZ;
      this.rallyLinePositions[3] = rallyLine.toX;
      this.rallyLinePositions[4] = rallyLine.toY + 0.45;
      this.rallyLinePositions[5] = rallyLine.toZ;
      (this.rallyLineGeo.attributes.position as THREE.BufferAttribute).needsUpdate = true;
      this.rallyLine.visible = true;
      this.rallyBeacon.visible = true;
      this.rallyBeacon.position.set(rallyLine.toX, rallyLine.toY + 0.2, rallyLine.toZ);
      const s = Math.max(1.0, frustumHalfH * 0.025);
      this.rallyBeacon.scale.set(s, s, s);
    } else {
      this.rallyLine.visible = false;
      this.rallyBeacon.visible = false;
    }

    // 4. Team Pings
    let nPings = 0;
    const pingBaseScale = Math.max(1.6, frustumHalfH * 0.048);
    for (let i = this.pings.length - 1; i >= 0; i--) {
      const p = this.pings[i];
      p.age += dt;
      if (p.age >= p.maxAge) {
        this.pings.splice(i, 1);
        continue;
      }
      const py = Math.max(0.5, sampleHeight(p.x, p.z)) + 0.6;
      const pulse = 1.0 + ((p.age * 2.2) % 1.0) * 2.2;
      const fade = Math.max(0.15, 1.0 - p.age / p.maxAge);

      this.pos3.set(p.x, py, p.z);
      this.quat.identity();
      this.scale3.set(pingBaseScale * pulse, 1, pingBaseScale * pulse);
      this.m4.compose(this.pos3, this.quat, this.scale3);
      this.pingRingMesh.setMatrixAt(nPings, this.m4);
      this.colorScratch.setHex(p.colorHex).multiplyScalar(fade);
      this.pingRingMesh.setColorAt(nPings, this.colorScratch);

      const bob = Math.sin(p.age * 6.0) * 0.6;
      this.pos3.set(p.x, py + pingBaseScale * 0.65 + bob, p.z);
      this.scale3.set(pingBaseScale * 0.45, pingBaseScale * 0.65, pingBaseScale * 0.45);
      this.m4.compose(this.pos3, this.quat, this.scale3);
      this.pingCoreMesh.setMatrixAt(nPings, this.m4);
      this.pingCoreMesh.setColorAt(nPings, this.colorScratch);
      nPings++;
    }
    this.pingRingMesh.count = nPings;
    this.pingCoreMesh.count = nPings;
    if (nPings > 0) {
      this.pingRingMesh.instanceMatrix.needsUpdate = true;
      this.pingCoreMesh.instanceMatrix.needsUpdate = true;
      if (this.pingRingMesh.instanceColor) this.pingRingMesh.instanceColor.needsUpdate = true;
      if (this.pingCoreMesh.instanceColor) this.pingCoreMesh.instanceColor.needsUpdate = true;
    }

    // 5. Freehand Team Drawings
    let verts = 0;
    for (let i = this.drawStrokes.length - 1; i >= 0; i--) {
      const st = this.drawStrokes[i];
      st.age += dt;
      if (st.age >= st.maxAge) {
        this.drawStrokes.splice(i, 1);
        continue;
      }
      const fade = Math.min(1, (st.maxAge - st.age) / 2.5);
      this.colorScratch.setHex(st.colorHex).multiplyScalar(0.35 + fade * 0.65);

      for (let j = 0; j < st.pointCount - 1 && verts + 2 <= MAX_DRAW_VERTS; j++) {
        const ax = st.points[j * 2];
        const az = st.points[j * 2 + 1];
        const bx = st.points[(j + 1) * 2];
        const bz = st.points[(j + 1) * 2 + 1];
        const ay = Math.max(0.8, sampleHeight(ax, az)) + 1.2;
        const by = Math.max(0.8, sampleHeight(bx, bz)) + 1.2;

        const o = verts * 3;
        this.drawPositions[o] = ax;
        this.drawPositions[o + 1] = ay;
        this.drawPositions[o + 2] = az;
        this.drawPositions[o + 3] = bx;
        this.drawPositions[o + 4] = by;
        this.drawPositions[o + 5] = bz;

        this.drawColors[o] = this.colorScratch.r;
        this.drawColors[o + 1] = this.colorScratch.g;
        this.drawColors[o + 2] = this.colorScratch.b;
        this.drawColors[o + 3] = this.colorScratch.r;
        this.drawColors[o + 4] = this.colorScratch.g;
        this.drawColors[o + 5] = this.colorScratch.b;
        verts += 2;
      }
    }
    this.drawGeo.setDrawRange(0, verts);
    if (verts > 0) {
      (this.drawGeo.attributes.position as THREE.BufferAttribute).needsUpdate = true;
      (this.drawGeo.attributes.color as THREE.BufferAttribute).needsUpdate = true;
    }
  }
}
