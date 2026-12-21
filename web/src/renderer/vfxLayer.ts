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

export interface CraterPlacement {
  y: number;
  nx: number;
  ny: number;
  nz: number;
  radius?: number;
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
const MAX_GROUP_BADGES = 2048;
const MAX_CREDIT_POPUPS = 24;
const BADGE_ATLAS_COLS = 13;
export const BADGE_HOLD_FIRE = 10;
export const BADGE_LOF_BLOCKED = 11;
export const BADGE_SUPPRESSED = 12;
const MAX_EXPLOSIONS = 128;
const MAX_MUZZLE_FLASHES = 96;
const MAX_SMOKE_PUFFS = 256;
const MAX_WELD_SPARKS = 160;
const MAX_FLYING_TRACERS = 384;
const MAX_SCORCH_CRATERS = 512;
const MAX_RUBBLE_PILES = 128;
const MAX_TREAD_TRACKS = 384;
const MAX_ORDER_RIPPLES = 32;
const MAX_DRAW_VERTS = 4096;

interface FlyingTracerSlot {
  active: boolean;
  ox: number;
  oy: number;
  oz: number;
  dirX: number;
  dirY: number;
  dirZ: number;
  dist: number;
  traveled: number;
  speed: number;
  streakLen: number;
  width: number;
  colorHex: number;
}

interface MuzzleFlashSlot {
  active: boolean;
  x: number;
  y: number;
  z: number;
  age: number;
  maxAge: number;
  scale: number;
  colorHex: number;
}

interface SmokePuffSlot {
  active: boolean;
  x: number;
  y: number;
  z: number;
  vx: number;
  vy: number;
  vz: number;
  age: number;
  maxAge: number;
  startScale: number;
  endScale: number;
  shade: number;
}

interface WeldSparkSlot {
  active: boolean;
  x: number;
  y: number;
  z: number;
  vx: number;
  vy: number;
  vz: number;
  age: number;
  maxAge: number;
}

function createGroupBadgeAtlas(): THREE.CanvasTexture {
  const cell = 64;
  const cols = BADGE_ATLAS_COLS;
  const canvas = document.createElement('canvas');
  canvas.width = cell * cols;
  canvas.height = cell;
  const ctx = canvas.getContext('2d')!;
  ctx.clearRect(0, 0, canvas.width, canvas.height);

  const drawRoundedBg = (ox: number, fill: string, stroke: string) => {
    const pad = 5;
    const w = cell - pad * 2;
    const r = 10;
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
    ctx.fillStyle = fill;
    ctx.fill();
    ctx.lineWidth = 4.5;
    ctx.strokeStyle = stroke;
    ctx.stroke();
  };

  for (let d = 0; d < 10; d++) {
    const ox = d * cell;
    ctx.save();
    drawRoundedBg(ox, '#0b121c', '#ffd43b');
    ctx.fillStyle = '#ffffff';
    ctx.font = '900 38px "JetBrains Mono", ui-monospace, monospace';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(String(d), ox + cell * 0.5, cell * 0.52);
    ctx.restore();
  }

  // Cell 10: Infantry Hold-Fire / Ambush indicator (muted amber cease-fire reticle pip)
  {
    const ox = BADGE_HOLD_FIRE * cell;
    const cx = ox + cell * 0.5;
    const cy = cell * 0.5;
    ctx.save();
    ctx.beginPath();
    ctx.arc(cx, cy, 22, 0, Math.PI * 2);
    ctx.fillStyle = 'rgba(13, 19, 28, 0.94)';
    ctx.fill();
    ctx.lineWidth = 4.5;
    ctx.strokeStyle = '#e5a93c';
    ctx.stroke();

    // Inner muted-amber cease-fire dot + crisp diagonal bar
    ctx.beginPath();
    ctx.arc(cx, cy, 7.5, 0, Math.PI * 2);
    ctx.fillStyle = '#e5a93c';
    ctx.fill();

    ctx.beginPath();
    ctx.moveTo(cx - 13, cy + 13);
    ctx.lineTo(cx + 13, cy - 13);
    ctx.lineWidth = 5;
    ctx.lineCap = 'round';
    ctx.strokeStyle = '#ffe3a3';
    ctx.stroke();
    ctx.restore();
  }

  // Cell 11: LOF-Blocked friendly-fire safety amber warning badge
  {
    const ox = BADGE_LOF_BLOCKED * cell;
    const cx = ox + cell * 0.5;
    const cy = cell * 0.5;
    ctx.save();
    drawRoundedBg(ox, 'rgba(32, 22, 6, 0.95)', '#ffb703');

    // Crisp amber prohibited-fire ring + diagonal slash
    ctx.beginPath();
    ctx.arc(cx, cy, 15, 0, Math.PI * 2);
    ctx.lineWidth = 4.5;
    ctx.strokeStyle = '#ffb703';
    ctx.stroke();

    ctx.beginPath();
    ctx.moveTo(cx - 10.5, cy - 10.5);
    ctx.lineTo(cx + 10.5, cy + 10.5);
    ctx.lineWidth = 4.5;
    ctx.lineCap = 'round';
    ctx.strokeStyle = '#ffd166';
    ctx.stroke();
    ctx.restore();
  }

  // Cell 12: Subtle heavy-suppression downward chevron pip (muted orange-red, zero clutter)
  {
    const ox = BADGE_SUPPRESSED * cell;
    const cx = ox + cell * 0.5;
    const cy = cell * 0.5;
    ctx.save();
    ctx.beginPath();
    ctx.arc(cx, cy, 22, 0, Math.PI * 2);
    ctx.fillStyle = 'rgba(24, 14, 12, 0.92)';
    ctx.fill();
    ctx.lineWidth = 4;
    ctx.strokeStyle = '#d9643a';
    ctx.stroke();

    // Crisp muted orange-red double downward chevron
    ctx.lineWidth = 4.5;
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    ctx.strokeStyle = '#f28b5b';
    ctx.beginPath();
    ctx.moveTo(cx - 11, cy - 9);
    ctx.lineTo(cx, cy + 1);
    ctx.lineTo(cx + 11, cy - 9);
    ctx.stroke();

    ctx.beginPath();
    ctx.moveTo(cx - 11, cy + 3);
    ctx.lineTo(cx, cy + 13);
    ctx.lineTo(cx + 11, cy + 3);
    ctx.stroke();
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

interface CreditPopupSlot {
  active: boolean;
  x: number;
  y: number;
  z: number;
  age: number;
  maxAge: number;
  sprite: THREE.Sprite;
  mat: THREE.SpriteMaterial;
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
  private barsOpacity = 1.0;

  // 2. Explosions, Muzzle Flashes, Smoke Puffs, Engineer Weld Sparks, Persistent Craters & Rubble
  private readonly explosions: ExplosionSlot[] = [];
  private readonly shockRingMesh: THREE.InstancedMesh;
  private readonly blastCoreMesh: THREE.InstancedMesh;

  private readonly muzzleFlashes: MuzzleFlashSlot[] = [];
  private readonly muzzleFlashMesh: THREE.InstancedMesh;
  private muzzleWriteIdx = 0;

  private readonly smokePuffs: SmokePuffSlot[] = [];
  private readonly smokePuffMesh: THREE.InstancedMesh;
  private smokeWriteIdx = 0;

  private readonly weldSparks: WeldSparkSlot[] = [];
  private readonly weldSparkMesh: THREE.InstancedMesh;
  private sparkWriteIdx = 0;

  private readonly flyingTracers: FlyingTracerSlot[] = [];
  private readonly flyingTracerMesh: THREE.InstancedMesh;
  private tracerWriteIdx = 0;
  private activeFlyingTracerCount = 0;
  private directBoltCount = 0;

  private readonly craterMesh: THREE.InstancedMesh;
  private craterWriteIdx = 0;
  private craterCount = 0;

  private readonly rubbleMesh: THREE.InstancedMesh;
  private readonly rubbleXZ = new Float32Array(MAX_RUBBLE_PILES * 2);
  private rubbleWriteIdx = 0;
  private rubbleCount = 0;

  private readonly treadTrackMesh: THREE.InstancedMesh;
  private treadWriteIdx = 0;
  private treadCount = 0;
  private vfxRandState = 0x9e3779b9;

  // 2b. Ground Move / Attack-Move Command Confirmation Ripples
  private readonly orderRipples: OrderRippleSlot[] = [];
  private readonly orderRippleMesh: THREE.InstancedMesh;

  // 2c. Floating Gold Credit Popups (+$200 / +$250)
  private readonly creditPopups: CreditPopupSlot[] = [];
  private readonly creditPopupTextures = new Map<string, THREE.CanvasTexture>();
  private creditPopupWriteIdx = 0;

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
  private readonly quatTilt = new THREE.Quaternion();
  private readonly quatSpin = new THREE.Quaternion();
  private readonly normScratch = new THREE.Vector3();
  private readonly scale3 = new THREE.Vector3();
  private readonly colorScratch = new THREE.Color();
  private readonly camRight = new THREE.Vector3();
  private readonly camUp = new THREE.Vector3();
  private readonly upAxis = new THREE.Vector3(0, 1, 0);
  private readonly zAxis = new THREE.Vector3(0, 0, 1);
  private readonly dirScratch = new THREE.Vector3();

  constructor(geos: LowPolyGeometrySet, craterDecalTex?: THREE.Texture) {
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
        uOpacity: { value: 1.0 },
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
        varying vec2 vBarSize;
        void main() {
          vUv = uv;
          vRatio = clamp(aBarMeta.x, 0.0, 1.0);
          vMode = aBarMeta.w;
          vCustomColor = aBarColor;
          vBarSize = aBarMeta.yz;
          vec3 wp = aWorldPos
            + uCamRight * (position.x * aBarMeta.y)
            + uCamUp * (position.y * aBarMeta.z);
          gl_Position = projectionMatrix * viewMatrix * vec4(wp, 1.0);
        }
      `,
      fragmentShader: /* glsl */ `
        uniform float uOpacity;
        varying vec2 vUv;
        varying float vRatio;
        varying float vMode;
        varying vec3 vCustomColor;
        varying vec2 vBarSize;
        void main() {
          if (uOpacity <= 0.01) discard;
          // Uniform world-space 4-sided border thickness (identical on left/right/top/bottom regardless of aspect!)
          float borderW = clamp(vBarSize.y * 0.14, 0.032, 0.052);
          float bx = min(0.25, borderW / max(vBarSize.x, 0.001));
          float by = min(0.28, borderW / max(vBarSize.y, 0.001));
          bool inBorder = vUv.x < bx || vUv.x > 1.0 - bx || vUv.y < by || vUv.y > 1.0 - by;

          // Mode < -0.5: High-contrast Empty-Ammo Reload Warning Bar (uniform white border + diagonal amber/black stripes)
          if (vMode < -0.5) {
            if (inBorder) {
              gl_FragColor = vec4(1.0, 1.0, 1.0, 0.98 * uOpacity);
              return;
            }
            float stripe = step(0.5, fract((vUv.x * 5.0 + vUv.y * 1.2)));
            vec3 col = mix(vec3(0.08, 0.10, 0.14), vec3(1.0, 0.78, 0.12), stripe);
            gl_FragColor = vec4(col, 0.98 * uOpacity);
            return;
          }
          // Uniform dark crisp 4-sided border (subtle warm gold highlight rim when vMode ~ 0.25 = "your own unit" in multi-player teams)
          if (inBorder) {
            if (vMode > 0.12 && vMode < 0.4) {
              gl_FragColor = vec4(1.0, 0.86, 0.34, 0.98 * uOpacity);
            } else {
              gl_FragColor = vec4(0.04, 0.06, 0.10, 0.96 * uOpacity);
            }
            return;
          }
          float innerX = (vUv.x - bx) / max(1.0 - 2.0 * bx, 0.001);
          // Segmented occupancy / ammo pips when vMode >= 2.0 (value = segment count)
          if (vMode >= 2.0) {
            float segs = floor(vMode + 0.5);
            float innerWorldW = max(vBarSize.x - 2.0 * borderW, 0.001);
            float segWorldW = innerWorldW / segs;
            float divHalf = min(0.18, (borderW * 0.5) / max(segWorldW, 0.001));
            float cellPos = fract(innerX * segs);
            if (cellPos < divHalf || cellPos > 1.0 - divHalf) {
              gl_FragColor = vec4(0.04, 0.06, 0.10, 0.96 * uOpacity);
              return;
            }
            if (innerX > vRatio) {
              gl_FragColor = vec4(0.11, 0.15, 0.21, 0.88 * uOpacity);
              return;
            }
            gl_FragColor = vec4(vCustomColor, 0.99 * uOpacity);
            return;
          }
          if (innerX > vRatio) {
            gl_FragColor = vec4(0.12, 0.16, 0.22, 0.82 * uOpacity);
            return;
          }
          vec3 fillCol;
          if (vMode > 1.25 && vMode < 1.75) {
            // Custom-colored progress bar (Oil Derrick capture / Production unit training 0..100%)
            fillCol = vCustomColor;
          } else if (vMode > 0.5) {
            // Construction progress bar (gold)
            fillCol = vec3(0.95, 0.74, 0.24);
          } else {
            // HP color ramp: green -> amber -> crimson
            fillCol = vRatio > 0.55
              ? vec3(0.24, 0.88, 0.45)
              : (vRatio > 0.28 ? vec3(0.96, 0.72, 0.18) : vec3(0.95, 0.24, 0.24));
          }
          gl_FragColor = vec4(fillCol, 0.95 * uOpacity);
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
        uOpacity: { value: 1.0 },
      },
      vertexShader: /* glsl */ `
        attribute vec3 aWorldPos;
        attribute vec3 aOffsetSize;
        attribute float aDigit;
        uniform vec3 uCamRight;
        uniform vec3 uCamUp;
        varying vec2 vUv;
        void main() {
          float d = clamp(floor(aDigit + 0.5), 0.0, ${BADGE_ATLAS_COLS - 1}.0);
          vUv = vec2((d + uv.x) / ${BADGE_ATLAS_COLS}.0, uv.y);
          vec3 wp = aWorldPos
            + uCamRight * (aOffsetSize.x + position.x * aOffsetSize.z)
            + uCamUp * (aOffsetSize.y + position.y * aOffsetSize.z);
          gl_Position = projectionMatrix * viewMatrix * vec4(wp, 1.0);
        }
      `,
      fragmentShader: /* glsl */ `
        uniform sampler2D uAtlas;
        uniform float uOpacity;
        varying vec2 vUv;
        void main() {
          if (uOpacity <= 0.01) discard;
          vec4 tex = texture2D(uAtlas, vUv);
          if (tex.a < 0.08) discard;
          gl_FragColor = vec4(tex.rgb, tex.a * uOpacity);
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

    // --- 2a. Muzzle Flashes, Smoke Puffs, Weld Sparks, Persistent Craters & Rubble ---
    for (let i = 0; i < MAX_MUZZLE_FLASHES; i++) {
      this.muzzleFlashes.push({
        active: false,
        x: 0,
        y: 0,
        z: 0,
        age: 0,
        maxAge: 0.08,
        scale: 0.45,
        colorHex: 0xfff3bf,
      });
    }
    this.muzzleFlashMesh = new THREE.InstancedMesh(
      new THREE.OctahedronGeometry(0.45, 0),
      new THREE.MeshBasicMaterial({
        color: 0xffffff,
        transparent: true,
        opacity: 0.95,
        depthWrite: false,
      }),
      MAX_MUZZLE_FLASHES
    );
    this.muzzleFlashMesh.count = 0;
    this.muzzleFlashMesh.frustumCulled = false;
    this.muzzleFlashMesh.renderOrder = 18;

    for (let i = 0; i < MAX_SMOKE_PUFFS; i++) {
      this.smokePuffs.push({
        active: false,
        x: 0,
        y: 0,
        z: 0,
        vx: 0,
        vy: 0,
        vz: 0,
        age: 0,
        maxAge: 0.85,
        startScale: 0.25,
        endScale: 1.15,
        shade: 0.35,
      });
    }
    this.smokePuffMesh = new THREE.InstancedMesh(
      new THREE.IcosahedronGeometry(0.55, 0),
      new THREE.MeshLambertMaterial({
        color: 0xffffff,
        transparent: true,
        opacity: 0.62,
        depthWrite: false,
      }),
      MAX_SMOKE_PUFFS
    );
    this.smokePuffMesh.count = 0;
    this.smokePuffMesh.frustumCulled = false;
    this.smokePuffMesh.renderOrder = 15;

    for (let i = 0; i < MAX_WELD_SPARKS; i++) {
      this.weldSparks.push({
        active: false,
        x: 0,
        y: 0,
        z: 0,
        vx: 0,
        vy: 0,
        vz: 0,
        age: 0,
        maxAge: 0.28,
      });
    }
    this.weldSparkMesh = new THREE.InstancedMesh(
      new THREE.OctahedronGeometry(0.14, 0),
      new THREE.MeshBasicMaterial({
        color: 0xffffff,
        transparent: true,
        opacity: 0.96,
        depthWrite: false,
      }),
      MAX_WELD_SPARKS
    );
    this.weldSparkMesh.count = 0;
    this.weldSparkMesh.frustumCulled = false;
    this.weldSparkMesh.renderOrder = 18;

    // Fast physically flying 3D bullet bolts/pellets (compact pointed projectiles, NEVER long lines!)
    for (let i = 0; i < MAX_FLYING_TRACERS; i++) {
      this.flyingTracers.push({
        active: false,
        ox: 0,
        oy: 0,
        oz: 0,
        dirX: 0,
        dirY: 0,
        dirZ: 1,
        dist: 1,
        traveled: 0,
        speed: 118,
        streakLen: 0.62,
        width: 0.125,
        colorHex: 0x99e1ff,
      });
    }
    this.flyingTracerMesh = new THREE.InstancedMesh(
      geos.bulletBolt,
      new THREE.MeshBasicMaterial({
        color: 0xffffff,
        vertexColors: true,
        transparent: true,
        opacity: 0.96,
        depthWrite: false,
      }),
      MAX_FLYING_TRACERS
    );
    this.flyingTracerMesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
    {
      const white = new THREE.Color(0xffffff);
      for (let i = 0; i < MAX_FLYING_TRACERS; i++) {
        this.flyingTracerMesh.setColorAt(i, white);
      }
      if (this.flyingTracerMesh.instanceColor) {
        this.flyingTracerMesh.instanceColor.setUsage(THREE.DynamicDrawUsage);
        this.flyingTracerMesh.instanceColor.needsUpdate = true;
      }
    }
    this.flyingTracerMesh.count = 0;
    this.flyingTracerMesh.frustumCulled = false;
    this.flyingTracerMesh.renderOrder = 16;

    const craterGeo = craterDecalTex
      ? (() => {
          const g = new THREE.PlaneGeometry(2.6, 2.6);
          g.rotateX(-Math.PI * 0.5);
          return g;
        })()
      : geos.scorchCrater;
    this.craterMesh = new THREE.InstancedMesh(
      craterGeo,
      craterDecalTex
        ? new THREE.MeshLambertMaterial({
            map: craterDecalTex,
            transparent: true,
            depthTest: true,
            depthWrite: false,
            polygonOffset: true,
            polygonOffsetFactor: -5,
            polygonOffsetUnits: -5,
          })
        : new THREE.MeshLambertMaterial({
            vertexColors: true,
            depthTest: true,
            depthWrite: false,
            polygonOffset: true,
            polygonOffsetFactor: -5,
            polygonOffsetUnits: -5,
          }),
      MAX_SCORCH_CRATERS
    );
    this.craterMesh.count = 0;
    this.craterMesh.frustumCulled = false;
    this.craterMesh.renderOrder = 7;

    this.rubbleMesh = new THREE.InstancedMesh(
      geos.rubblePile,
      new THREE.MeshLambertMaterial({ vertexColors: true }),
      MAX_RUBBLE_PILES
    );
    this.rubbleMesh.count = 0;
    this.rubbleMesh.frustumCulled = false;
    this.rubbleMesh.castShadow = true;
    this.rubbleMesh.receiveShadow = true;
    this.rubbleMesh.renderOrder = 7;

    this.treadTrackMesh = new THREE.InstancedMesh(
      geos.treadTrack,
      new THREE.MeshBasicMaterial({
        vertexColors: true,
        transparent: true,
        opacity: 0.34,
        depthWrite: false,
        polygonOffset: true,
        polygonOffsetFactor: -0.5,
        polygonOffsetUnits: -1,
      }),
      MAX_TREAD_TRACKS
    );
    this.treadTrackMesh.count = 0;
    this.treadTrackMesh.frustumCulled = false;
    this.treadTrackMesh.renderOrder = 6;

    this.group.add(
      this.muzzleFlashMesh,
      this.smokePuffMesh,
      this.weldSparkMesh,
      this.flyingTracerMesh,
      this.craterMesh,
      this.rubbleMesh,
      this.treadTrackMesh
    );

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

    // --- 2c. Floating Credit Popups Pool ---
    for (let i = 0; i < MAX_CREDIT_POPUPS; i++) {
      const mat = new THREE.SpriteMaterial({
        transparent: true,
        depthTest: false,
        depthWrite: false,
        opacity: 1,
      });
      const sprite = new THREE.Sprite(mat);
      sprite.visible = false;
      sprite.frustumCulled = false;
      sprite.renderOrder = 28;
      this.group.add(sprite);
      this.creditPopups.push({
        active: false,
        x: 0,
        y: 0,
        z: 0,
        age: 0,
        maxAge: 1.55,
        sprite,
        mat,
      });
    }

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

  public pushStatusBadge(
    x: number,
    y: number,
    z: number,
    rightOffset: number,
    upOffset: number,
    worldSize: number,
    badgeIndex: number
  ): void {
    if (this.badgeCount >= MAX_GROUP_BADGES || badgeIndex < 10 || badgeIndex >= BADGE_ATLAS_COLS) return;
    const i3 = this.badgeCount * 3;
    this.badgePosBuf[i3] = x;
    this.badgePosBuf[i3 + 1] = y;
    this.badgePosBuf[i3 + 2] = z;
    this.badgeOffsetSizeBuf[i3] = rightOffset;
    this.badgeOffsetSizeBuf[i3 + 1] = upOffset;
    this.badgeOffsetSizeBuf[i3 + 2] = worldSize;
    this.badgeDigitBuf[this.badgeCount] = badgeIndex;
    this.badgeCount++;
  }

  private getCreditPopupTexture(label: string): THREE.CanvasTexture {
    const cached = this.creditPopupTextures.get(label);
    if (cached) return cached;
    const canvas = document.createElement('canvas');
    canvas.width = 192;
    canvas.height = 64;
    const ctx = canvas.getContext('2d')!;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.font = '900 40px "JetBrains Mono", ui-monospace, monospace';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.lineJoin = 'round';
    ctx.lineWidth = 8;
    ctx.strokeStyle = 'rgba(8, 12, 18, 0.94)';
    ctx.strokeText(label, 96, 34);
    ctx.fillStyle = '#ffd43b';
    ctx.fillText(label, 96, 34);

    const tex = new THREE.CanvasTexture(canvas);
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.minFilter = THREE.LinearFilter;
    tex.magFilter = THREE.LinearFilter;
    tex.needsUpdate = true;
    if (this.creditPopupTextures.size < 32) {
      this.creditPopupTextures.set(label, tex);
    }
    return tex;
  }

  public spawnCreditPopup(x: number, y: number, z: number, amount: number): void {
    const rounded = Math.round(amount);
    if (rounded <= 0) return;
    const slot = this.creditPopups[this.creditPopupWriteIdx];
    this.creditPopupWriteIdx = (this.creditPopupWriteIdx + 1) % MAX_CREDIT_POPUPS;
    const label = `+$${rounded}`;
    slot.active = true;
    slot.x = x;
    slot.y = Math.max(0.4, y) + 1.8;
    slot.z = z;
    slot.age = 0;
    slot.maxAge = 1.55;
    slot.mat.map = this.getCreditPopupTexture(label);
    slot.mat.opacity = 1;
    slot.mat.needsUpdate = true;
    slot.sprite.position.set(slot.x, slot.y, slot.z);
    slot.sprite.visible = true;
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

  public setBarsOpacity(opacity: number): void {
    const clamped = Math.max(0, Math.min(1, opacity));
    this.barsOpacity = clamped;
    this.barMat.uniforms.uOpacity.value = clamped;
    this.badgeMat.uniforms.uOpacity.value = clamped;
  }

  public flushBars(camera: THREE.Camera): void {
    const show = this.barsOpacity > 0.01;
    this.barMesh.visible = show && this.barCount > 0;
    this.badgeMesh.visible = show && this.badgeCount > 0;
    if (!show || (this.barCount === 0 && this.badgeCount === 0)) return;
    camera.matrixWorld.extractBasis(this.camRight, this.camUp, this.pos3);
    if (this.barCount > 0) {
      this.barMat.uniforms.uCamRight.value.copy(this.camRight);
      this.barMat.uniforms.uCamUp.value.copy(this.camUp);
      this.barGeo.instanceCount = this.barCount;
      this.barPosAttr.clearUpdateRanges();
      this.barPosAttr.addUpdateRange(0, this.barCount * 3);
      this.barPosAttr.needsUpdate = true;
      this.barMetaAttr.clearUpdateRanges();
      this.barMetaAttr.addUpdateRange(0, this.barCount * 4);
      this.barMetaAttr.needsUpdate = true;
      this.barColorAttr.clearUpdateRanges();
      this.barColorAttr.addUpdateRange(0, this.barCount * 3);
      this.barColorAttr.needsUpdate = true;
    }
    if (this.badgeCount > 0) {
      this.badgeMat.uniforms.uCamRight.value.copy(this.camRight);
      this.badgeMat.uniforms.uCamUp.value.copy(this.camUp);
      this.badgeGeo.instanceCount = this.badgeCount;
      this.badgePosAttr.clearUpdateRanges();
      this.badgePosAttr.addUpdateRange(0, this.badgeCount * 3);
      this.badgePosAttr.needsUpdate = true;
      this.badgeOffsetSizeAttr.clearUpdateRanges();
      this.badgeOffsetSizeAttr.addUpdateRange(0, this.badgeCount * 3);
      this.badgeOffsetSizeAttr.needsUpdate = true;
      this.badgeDigitAttr.clearUpdateRanges();
      this.badgeDigitAttr.addUpdateRange(0, this.badgeCount);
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

  private nextRand(): number {
    let x = this.vfxRandState | 0;
    x ^= x << 13;
    x ^= x >>> 17;
    x ^= x << 5;
    this.vfxRandState = x;
    return ((x >>> 0) % 10000) * 0.0001;
  }

  /**
   * Clears all transient in-flight / one-shot VFX (explosions, tracers, muzzle flashes,
   * smoke puffs, sparks, order ripples, floating credit popups) while preserving persistent
   * battlefield decals (craters, rubble, tread tracks) and team pings/drawings.
   */
  public clearTransientVfx(): void {
    for (let i = 0; i < MAX_EXPLOSIONS; i++) this.explosions[i].active = false;
    this.shockRingMesh.count = 0;
    this.blastCoreMesh.count = 0;
    for (let i = 0; i < MAX_MUZZLE_FLASHES; i++) this.muzzleFlashes[i].active = false;
    this.muzzleFlashMesh.count = 0;
    for (let i = 0; i < MAX_SMOKE_PUFFS; i++) this.smokePuffs[i].active = false;
    this.smokePuffMesh.count = 0;
    for (let i = 0; i < MAX_WELD_SPARKS; i++) this.weldSparks[i].active = false;
    this.weldSparkMesh.count = 0;
    for (let i = 0; i < MAX_FLYING_TRACERS; i++) this.flyingTracers[i].active = false;
    this.flyingTracerMesh.count = 0;
    this.activeFlyingTracerCount = 0;
    for (let i = 0; i < MAX_ORDER_RIPPLES; i++) this.orderRipples[i].active = false;
    this.orderRippleMesh.count = 0;
    for (let i = 0; i < MAX_CREDIT_POPUPS; i++) {
      this.creditPopups[i].active = false;
      this.creditPopups[i].sprite.visible = false;
    }
  }

  public clearPersistentDecals(): void {
    this.craterWriteIdx = 0;
    this.craterCount = 0;
    this.craterMesh.count = 0;
    this.rubbleWriteIdx = 0;
    this.rubbleCount = 0;
    this.rubbleMesh.count = 0;
    this.treadWriteIdx = 0;
    this.treadCount = 0;
    this.treadTrackMesh.count = 0;
    this.clearTransientVfx();
    this.pings.length = 0;
    this.pingRingMesh.count = 0;
    this.pingCoreMesh.count = 0;
    this.drawStrokes.length = 0;
    this.drawGeo.setDrawRange(0, 0);
  }

  /**
   * Spawns a small, fast-moving 3D bullet projectile bolt traveling swiftly from muzzle
   * `(ox,oy,oz)` to impact `(ex,ey,ez)` across frames (compact pellet, never a long line!).
   */
  public spawnFlyingTracer(
    ox: number,
    oy: number,
    oz: number,
    ex: number,
    ey: number,
    ez: number,
    isHeliGun: boolean,
    team: number
  ): void {
    const dx = ex - ox;
    const dy = ey - oy;
    const dz = ez - oz;
    const dist = Math.hypot(dx, dy, dz);
    if (dist < 0.25) return;

    const slot = this.flyingTracers[this.tracerWriteIdx];
    this.tracerWriteIdx = (this.tracerWriteIdx + 1) % MAX_FLYING_TRACERS;
    slot.active = true;
    slot.ox = ox;
    slot.oy = oy;
    slot.oz = oz;
    slot.dirX = dx / dist;
    slot.dirY = dy / dist;
    slot.dirZ = dz / dist;
    slot.dist = dist;
    slot.speed = isHeliGun ? 138 : 114;
    slot.streakLen = Math.min(dist, isHeliGun ? 0.88 : 0.58);
    slot.width = isHeliGun ? 0.165 : 0.135;
    // Start cleanly just outside the barrel so the flying pellet reads immediately on frame 1
    slot.traveled = Math.min(dist, slot.streakLen * 0.85);
    slot.colorHex = isHeliGun
      ? 0xffe066
      : team === 0
        ? 0xa8e6ff
        : team === 1
          ? 0xffb3a7
          : team === 2
            ? 0xfff099
            : 0x99f6d4;
  }

  public beginDirectBolts(): void {
    this.directBoltCount = 0;
  }

  /**
   * Appends a single live bullet projectile from the sim projectile buffer (demo/benchmark/mock)
   * directly into the 3D bullet-bolt instanced pool so rifle/MG shots NEVER render as 1px lines.
   */
  public pushDirectBulletBolt(
    x: number,
    y: number,
    z: number,
    dirX: number,
    dirY: number,
    dirZ: number,
    isHeliGun: boolean,
    team: number
  ): void {
    if (this.directBoltCount >= MAX_FLYING_TRACERS) return;
    const width = isHeliGun ? 0.165 : 0.135;
    const len = isHeliGun ? 0.88 : 0.58;
    this.pos3.set(x, y, z);
    const dLen = Math.hypot(dirX, dirY, dirZ);
    if (dLen > 0.001) {
      this.dirScratch.set(dirX / dLen, dirY / dLen, dirZ / dLen);
      this.quat.setFromUnitVectors(this.zAxis, this.dirScratch);
    } else {
      this.quat.identity();
    }
    this.scale3.set(width, width, len);
    this.m4.compose(this.pos3, this.quat, this.scale3);
    this.flyingTracerMesh.setMatrixAt(this.directBoltCount, this.m4);
    this.colorScratch.setHex(
      isHeliGun
        ? 0xffe066
        : team === 0
          ? 0xa8e6ff
          : team === 1
            ? 0xffb3a7
            : team === 2
              ? 0xfff099
              : 0x99f6d4
    );
    this.flyingTracerMesh.setColorAt(this.directBoltCount, this.colorScratch);
    this.directBoltCount++;
  }

  public getActiveFlyingTracerCount(): number {
    return this.activeFlyingTracerCount;
  }

  public spawnTreadTrack(x: number, y: number, z: number, rotY: number): void {
    const idx = this.treadWriteIdx;
    this.treadWriteIdx = (this.treadWriteIdx + 1) % MAX_TREAD_TRACKS;
    if (this.treadCount < MAX_TREAD_TRACKS) this.treadCount++;

    this.pos3.set(x, Math.max(0.32, y) + 0.022, z);
    this.quat.setFromAxisAngle(this.upAxis, rotY);
    this.scale3.set(1, 1, 1);
    this.m4.compose(this.pos3, this.quat, this.scale3);
    this.treadTrackMesh.setMatrixAt(idx, this.m4);
    this.treadTrackMesh.count = this.treadCount;
    this.treadTrackMesh.instanceMatrix.needsUpdate = true;
  }

  public spawnDamageFire(x: number, y: number, z: number, intense = false): void {
    // Rich rising dark charcoal smoke plume + vivid flickering orange-amber fire on <50% HP buildings
    this.spawnSmokePuff(
      x,
      y + 0.15,
      z,
      intense ? 0.44 : 0.34,
      intense ? 1.52 : 1.22,
      intense ? 1.7 : 1.4,
      intense ? 0.05 : 0.09
    );
    // Warm orange roof flame core visible on every <50% HP burn pulse (longer-lived so visible even at 10 FPS)
    this.spawnMuzzleFlash(
      x + (this.nextRand() - 0.5) * 0.75,
      y + 0.2,
      z + (this.nextRand() - 0.5) * 0.75,
      intense ? 0.76 : 0.52,
      intense ? 0xff5a1f : 0xff8c24,
      intense ? 0.36 : 0.28
    );
    if (intense) {
      this.spawnMuzzleFlash(
        x + (this.nextRand() - 0.5) * 1.15,
        y + 0.38,
        z + (this.nextRand() - 0.5) * 1.15,
        0.5,
        0xffb703,
        0.26
      );
    }
  }

  public getCraterCount(): number {
    return this.craterCount;
  }

  public getRubbleCount(): number {
    return this.rubbleCount;
  }

  public spawnMuzzleFlash(
    x: number,
    y: number,
    z: number,
    scale = 0.55,
    colorHex = 0xfff3bf,
    maxAge = 0.09
  ): void {
    const slot = this.muzzleFlashes[this.muzzleWriteIdx];
    this.muzzleWriteIdx = (this.muzzleWriteIdx + 1) % MAX_MUZZLE_FLASHES;
    slot.active = true;
    slot.x = x;
    slot.y = y;
    slot.z = z;
    slot.age = 0;
    slot.maxAge = maxAge;
    slot.scale = scale;
    slot.colorHex = colorHex;
  }

  public spawnSmokePuff(
    x: number,
    y: number,
    z: number,
    startScale = 0.28,
    endScale = 1.15,
    maxAge = 0.85,
    shade = 0.42
  ): void {
    const slot = this.smokePuffs[this.smokeWriteIdx];
    this.smokeWriteIdx = (this.smokeWriteIdx + 1) % MAX_SMOKE_PUFFS;
    slot.active = true;
    slot.x = x + (this.nextRand() - 0.5) * 0.4;
    slot.y = y;
    slot.z = z + (this.nextRand() - 0.5) * 0.4;
    slot.vx = (this.nextRand() - 0.5) * 0.7;
    slot.vy = 1.1 + this.nextRand() * 1.15;
    slot.vz = (this.nextRand() - 0.5) * 0.7;
    slot.age = 0;
    slot.maxAge = maxAge;
    slot.startScale = startScale;
    slot.endScale = endScale;
    slot.shade = shade;
  }

  public spawnWeldSpark(x: number, y: number, z: number): void {
    const slot = this.weldSparks[this.sparkWriteIdx];
    this.sparkWriteIdx = (this.sparkWriteIdx + 1) % MAX_WELD_SPARKS;
    const ang = this.nextRand() * Math.PI * 2;
    const spd = 1.2 + this.nextRand() * 2.2;
    slot.active = true;
    slot.x = x;
    slot.y = y;
    slot.z = z;
    slot.vx = Math.cos(ang) * spd;
    slot.vy = 2.0 + this.nextRand() * 2.1;
    slot.vz = Math.sin(ang) * spd;
    slot.age = 0;
    slot.maxAge = 0.24 + this.nextRand() * 0.12;
  }

  public spawnScorchCrater(
    x: number,
    y: number,
    z: number,
    radius = 1.35,
    nx = 0,
    ny = 1,
    nz = 0
  ): void {
    const idx = this.craterWriteIdx;
    this.craterWriteIdx = (this.craterWriteIdx + 1) % MAX_SCORCH_CRATERS;
    if (this.craterCount < MAX_SCORCH_CRATERS) this.craterCount++;

    this.pos3.set(x, Math.max(0.32, y), z);
    this.normScratch.set(nx, ny, nz);
    const nLen = this.normScratch.length();
    if (nLen > 0.001) {
      this.normScratch.multiplyScalar(1 / nLen);
    } else {
      this.normScratch.set(0, 1, 0);
    }
    this.quatSpin.setFromAxisAngle(this.upAxis, this.nextRand() * Math.PI * 2);
    this.quatTilt.setFromUnitVectors(this.upAxis, this.normScratch);
    this.quat.multiplyQuaternions(this.quatTilt, this.quatSpin);
    const sc = Math.max(0.6, Math.min(2.6, radius * 0.52));
    this.scale3.set(sc, 1, sc);
    this.m4.compose(this.pos3, this.quat, this.scale3);
    this.craterMesh.setMatrixAt(idx, this.m4);
    this.craterMesh.count = this.craterCount;
    this.craterMesh.instanceMatrix.needsUpdate = true;
  }

  public hasRubbleNear(x: number, z: number, radius = 2.0): boolean {
    const r2 = radius * radius;
    for (let i = 0; i < this.rubbleCount; i++) {
      const dx = this.rubbleXZ[i * 2] - x;
      const dz = this.rubbleXZ[i * 2 + 1] - z;
      if (dx * dx + dz * dz <= r2) return true;
    }
    return false;
  }

  public spawnRubblePile(x: number, y: number, z: number, scale = 1.0): void {
    if (this.hasRubbleNear(x, z, 1.8)) return;
    const idx = this.rubbleWriteIdx;
    this.rubbleWriteIdx = (this.rubbleWriteIdx + 1) % MAX_RUBBLE_PILES;
    if (this.rubbleCount < MAX_RUBBLE_PILES) this.rubbleCount++;

    this.rubbleXZ[idx * 2] = x;
    this.rubbleXZ[idx * 2 + 1] = z;
    this.pos3.set(x, Math.max(0.32, y), z);
    this.quat.setFromAxisAngle(this.upAxis, this.nextRand() * Math.PI * 2);
    this.scale3.set(scale, scale, scale);
    this.m4.compose(this.pos3, this.quat, this.scale3);
    this.rubbleMesh.setMatrixAt(idx, this.m4);
    this.rubbleMesh.count = this.rubbleCount;
    this.rubbleMesh.instanceMatrix.needsUpdate = true;
  }

  public spawnExplosion(
    x: number,
    y: number,
    z: number,
    radius = 3.2,
    colorHex = 0xff922b,
    leaveCrater = true,
    groundSurface?: number | CraterPlacement | null
  ): void {
    const surfaceY =
      typeof groundSurface === 'number'
        ? groundSurface
        : groundSurface && typeof groundSurface === 'object'
          ? groundSurface.y
          : null;
    const ringBaseY = surfaceY !== null ? surfaceY : Math.max(0.32, y);
    for (let i = 0; i < MAX_EXPLOSIONS; i++) {
      const slot = this.explosions[i];
      if (!slot.active) {
        slot.active = true;
        slot.x = x;
        slot.y = ringBaseY;
        slot.z = z;
        slot.age = 0;
        slot.maxAge = radius > 4 ? 0.58 : 0.36;
        slot.maxRadius = radius;
        slot.colorHex = colorHex;
        break;
      }
    }

    // 3-Layer RA2 Explosion: hot white-yellow flash core + orange fireball + dark billowing charcoal smoke plume
    const puffCount = radius >= 3.5 ? 4 : 3;
    for (let p = 0; p < puffCount; p++) {
      this.spawnSmokePuff(
        x,
        y + 0.3 + p * 0.2,
        z,
        0.34 + radius * 0.09,
        1.05 + radius * 0.28,
        0.85 + p * 0.2,
        p === 0 ? 0.16 : 0.24 + p * 0.04
      );
    }
    this.spawnMuzzleFlash(x, y + 0.45, z, Math.min(1.8, radius * 0.42), 0xfff3bf);

    if (leaveCrater && groundSurface !== null) {
      const craterY = surfaceY !== null ? surfaceY : y + 0.035;
      if (y - craterY < 2.8) {
        if (groundSurface && typeof groundSurface === 'object') {
          this.spawnScorchCrater(
            x,
            craterY,
            z,
            groundSurface.radius ?? radius,
            groundSurface.nx,
            groundSurface.ny,
            groundSurface.nz
          );
        } else {
          this.spawnScorchCrater(x, craterY, z, radius);
        }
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

    // 1a. Step Muzzle Flashes
    let nMuz = 0;
    for (let i = 0; i < MAX_MUZZLE_FLASHES; i++) {
      const m = this.muzzleFlashes[i];
      if (!m.active) continue;
      m.age += dt;
      if (m.age >= m.maxAge) {
        m.active = false;
        continue;
      }
      const t = m.age / m.maxAge;
      const isFire = m.maxAge > 0.12;
      const sc = isFire
        ? m.scale * (1.05 - t * 0.55)
        : m.scale * (1.15 - t * 0.85);
      this.pos3.set(m.x, isFire ? m.y + t * 0.45 : m.y, m.z);
      this.quat.identity();
      this.scale3.set(sc, isFire ? sc * 1.28 : sc, sc);
      this.m4.compose(this.pos3, this.quat, this.scale3);
      this.muzzleFlashMesh.setMatrixAt(nMuz, this.m4);
      this.colorScratch.setHex(
        isFire ? (t < 0.24 ? 0xffd166 : m.colorHex) : t < 0.45 ? 0xffffff : m.colorHex
      );
      this.muzzleFlashMesh.setColorAt(nMuz, this.colorScratch);
      nMuz++;
    }
    this.muzzleFlashMesh.count = nMuz;
    if (nMuz > 0) {
      this.muzzleFlashMesh.instanceMatrix.needsUpdate = true;
      if (this.muzzleFlashMesh.instanceColor) this.muzzleFlashMesh.instanceColor.needsUpdate = true;
    }

    // 1b. Step Smoke Puffs (explosions, collapses, rocket smoke trails)
    let nSmoke = 0;
    for (let i = 0; i < MAX_SMOKE_PUFFS; i++) {
      const s = this.smokePuffs[i];
      if (!s.active) continue;
      s.age += dt;
      if (s.age >= s.maxAge) {
        s.active = false;
        continue;
      }
      const t = s.age / s.maxAge;
      s.x += s.vx * dt;
      s.y += s.vy * dt;
      s.z += s.vz * dt;
      if (dt > 0) {
        s.vy *= 0.96;
      }
      const sc = s.startScale + (s.endScale - s.startScale) * t;
      const fade = 1.0 - t * 0.72;
      const grey = s.shade * fade + (1.0 - fade) * 0.14;
      this.pos3.set(s.x, s.y, s.z);
      this.quat.identity();
      this.scale3.set(sc, sc * 0.82, sc);
      this.m4.compose(this.pos3, this.quat, this.scale3);
      this.smokePuffMesh.setMatrixAt(nSmoke, this.m4);
      this.colorScratch.setRGB(grey, grey, grey * 1.03);
      this.smokePuffMesh.setColorAt(nSmoke, this.colorScratch);
      nSmoke++;
    }
    this.smokePuffMesh.count = nSmoke;
    if (nSmoke > 0) {
      this.smokePuffMesh.instanceMatrix.needsUpdate = true;
      if (this.smokePuffMesh.instanceColor) this.smokePuffMesh.instanceColor.needsUpdate = true;
    }

    // 1c. Step Engineer Welding Sparks
    let nSpk = 0;
    for (let i = 0; i < MAX_WELD_SPARKS; i++) {
      const k = this.weldSparks[i];
      if (!k.active) continue;
      k.age += dt;
      if (k.age >= k.maxAge) {
        k.active = false;
        continue;
      }
      k.x += k.vx * dt;
      k.y += k.vy * dt;
      k.z += k.vz * dt;
      k.vy -= 9.5 * dt;
      const t = k.age / k.maxAge;
      const sc = 1.15 - t * 0.75;
      this.pos3.set(k.x, Math.max(0.2, k.y), k.z);
      this.quat.identity();
      this.scale3.set(sc, sc, sc);
      this.m4.compose(this.pos3, this.quat, this.scale3);
      this.weldSparkMesh.setMatrixAt(nSpk, this.m4);
      this.colorScratch.setHex(t < 0.45 ? 0xfff9db : 0xffb703);
      this.weldSparkMesh.setColorAt(nSpk, this.colorScratch);
      nSpk++;
    }
    this.weldSparkMesh.count = nSpk;
    if (nSpk > 0) {
      this.weldSparkMesh.instanceMatrix.needsUpdate = true;
      if (this.weldSparkMesh.instanceColor) this.weldSparkMesh.instanceColor.needsUpdate = true;
    }

    // 1c-2. Step Fast Physically Flying 3D Bullet Bolts (frozen cleanly when dt === 0!)
    let nTr = this.directBoltCount;
    for (let i = 0; i < MAX_FLYING_TRACERS; i++) {
      const tr = this.flyingTracers[i];
      if (!tr.active) continue;
      tr.traveled += tr.speed * dt;
      const tail = Math.max(0, tr.traveled - tr.streakLen);
      const head = Math.min(tr.dist, tr.traveled);
      if (tail >= tr.dist || head <= tail + 0.04) {
        tr.active = false;
        continue;
      }
      if (nTr >= MAX_FLYING_TRACERS) continue;
      const segLen = Math.min(tr.streakLen, head - tail);
      const mid = (tail + head) * 0.5;
      this.pos3.set(
        tr.ox + tr.dirX * mid,
        tr.oy + tr.dirY * mid,
        tr.oz + tr.dirZ * mid
      );
      this.dirScratch.set(tr.dirX, tr.dirY, tr.dirZ);
      this.quat.setFromUnitVectors(this.zAxis, this.dirScratch);
      this.scale3.set(tr.width, tr.width, segLen);
      this.m4.compose(this.pos3, this.quat, this.scale3);
      this.flyingTracerMesh.setMatrixAt(nTr, this.m4);
      this.colorScratch.setHex(tr.colorHex);
      this.flyingTracerMesh.setColorAt(nTr, this.colorScratch);
      nTr++;
    }
    this.activeFlyingTracerCount = nTr;
    this.flyingTracerMesh.count = nTr;
    if (nTr > 0) {
      this.flyingTracerMesh.instanceMatrix.clearUpdateRanges();
      this.flyingTracerMesh.instanceMatrix.addUpdateRange(0, nTr * 16);
      this.flyingTracerMesh.instanceMatrix.needsUpdate = true;
      if (this.flyingTracerMesh.instanceColor) {
        this.flyingTracerMesh.instanceColor.clearUpdateRanges();
        this.flyingTracerMesh.instanceColor.addUpdateRange(0, nTr * 3);
        this.flyingTracerMesh.instanceColor.needsUpdate = true;
      }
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

    // 1d. Step Floating Gold Credit Popups (dt === 0 when paused -> frozen cleanly!)
    const popupBaseH = Math.max(1.15, Math.min(3.4, frustumHalfH * 0.052));
    for (let i = 0; i < MAX_CREDIT_POPUPS; i++) {
      const p = this.creditPopups[i];
      if (!p.active) continue;
      p.age += dt;
      if (p.age >= p.maxAge) {
        p.active = false;
        p.sprite.visible = false;
        continue;
      }
      p.y += dt * 2.15;
      const t = p.age / p.maxAge;
      const popScale = t < 0.12 ? 0.78 + (t / 0.12) * 0.28 : 1.0;
      const alpha = t > 0.65 ? Math.max(0, 1.0 - (t - 0.65) / 0.35) : 1.0;
      p.mat.opacity = alpha;
      p.sprite.position.set(p.x, p.y, p.z);
      p.sprite.scale.set(popupBaseH * 3.0 * popScale, popupBaseH * popScale, 1);
      p.sprite.visible = true;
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
      const dPos = this.drawGeo.attributes.position as THREE.BufferAttribute;
      const dCol = this.drawGeo.attributes.color as THREE.BufferAttribute;
      dPos.clearUpdateRanges();
      dPos.addUpdateRange(0, verts * 3);
      dPos.needsUpdate = true;
      dCol.clearUpdateRanges();
      dCol.addUpdateRange(0, verts * 3);
      dCol.needsUpdate = true;
    }
  }
}
