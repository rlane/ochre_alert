import * as THREE from 'three';
import {
  ARTILLERY_IMPACT_DELAY_SEC,
  ARTILLERY_SHROUD_RADIUS,
  ARTILLERY_VISIBLE_RADIUS,
  BuildingKind,
  FowState,
  MAX_SMOKE_CLOUDS,
  SMOKE_CLOUD_DURATION_SEC,
  SMOKE_CLOUD_STRIDE_WORDS,
  SMOKE_SHROUD_RADIUS,
  SMOKE_VISIBLE_RADIUS,
  SmokeCloudWord,
} from '../bridge/abi';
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

export interface ArtilleryTargetState {
  active: boolean;
  mode: 'artillery' | 'smoke';
  x: number;
  z: number;
  fowState: FowState;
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
const MAX_SMOKE_PUFFS = 512;
const MAX_WELD_SPARKS = 160;
const MAX_FLYING_TRACERS = 384;
const MAX_SCORCH_CRATERS = 512;
const MAX_RUBBLE_PILES = 128;
const MAX_TREAD_TRACKS = 384;
const MAX_ORDER_RIPPLES = 32;
const MAX_DRAW_VERTS = 4096;
const MAX_ARTILLERY_FLARES = 16;
const ARTY_RETICLE_SEGS = 64;
const ARTY_RETICLE_MAX_VERTS = (ARTY_RETICLE_SEGS + 16) * 2;
const SMOKE_CLOUD_PUFFS_PER_CLOUD = 14;
const MAX_SMOKE_CLOUD_PUFFS = MAX_SMOKE_CLOUDS * SMOKE_CLOUD_PUFFS_PER_CLOUD;

export interface ArtilleryFlareSlot {
  active: boolean;
  x: number;
  y: number;
  z: number;
  radius: number;
  age: number;
  maxAge: number;
  isVisible: boolean;
  isSmoke: boolean;
  smokeAccum: number;
  thumpsFired: number;
  thumpCount: number;
  thumpStartSec: number;
  thumpIntervalSec: number;
}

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
  drag: number;
  age: number;
  maxAge: number;
  startScale: number;
  endScale: number;
  shade: number;
  colorHex: number;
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
  private craterDirtyMin = MAX_SCORCH_CRATERS;
  private craterDirtyMax = -1;

  private readonly rubbleMesh: THREE.InstancedMesh;
  private readonly rubbleXZ = new Float32Array(MAX_RUBBLE_PILES * 2);
  private rubbleWriteIdx = 0;
  private rubbleCount = 0;
  private rubbleDirtyMin = MAX_RUBBLE_PILES;
  private rubbleDirtyMax = -1;

  private readonly treadTrackMesh: THREE.InstancedMesh;
  private treadWriteIdx = 0;
  private treadCount = 0;
  private treadDirtyMin = MAX_TREAD_TRACKS;
  private treadDirtyMax = -1;
  private vfxRandState = 0x9e3779b9;

  // 2d. Subtler Artillery & Smoke Warning Markers (tall rising colored signal smoke plume + crisp ground crosshairs ONLY)
  public readonly artilleryFlares: ArtilleryFlareSlot[] = [];
  private readonly artyFlareCanisterMesh: THREE.InstancedMesh;
  private readonly artyFlareInnerRingMesh: THREE.InstancedMesh;
  private readonly artyFlareCrossMesh: THREE.InstancedMesh;
  private readonly artyFlareCrossMat: THREE.MeshBasicMaterial;
  private readonly artyFlareRingMat: THREE.MeshBasicMaterial;
  private readonly artyFlareCanisterMat: THREE.MeshBasicMaterial;

  // 2e. FoW-Aware Artillery & Smoke Targeting Reticle (ring + crosshair + accuracy label, rendered cleanly above FoW)
  private readonly artyReticleGroup = new THREE.Group();
  private readonly artyReticleLinePos = new Float32Array(ARTY_RETICLE_MAX_VERTS * 3);
  private readonly artyReticleLineGeo: THREE.BufferGeometry;
  private readonly artyReticleLineMat: THREE.LineBasicMaterial;
  private readonly artyReticleLines: THREE.LineSegments;
  private readonly artyReticleDisc: THREE.Mesh;
  private readonly artyReticleDiscMat: THREE.MeshBasicMaterial;
  private readonly artyReticleLabelSprite: THREE.Sprite;
  private readonly artyReticleLabelMat: THREE.SpriteMaterial;
  private readonly artyLabelTexVisible: THREE.CanvasTexture;
  private readonly artyLabelTexShroud: THREE.CanvasTexture;
  private readonly artyLabelTexBlocked: THREE.CanvasTexture;
  private readonly smokeLabelTexVisible: THREE.CanvasTexture;
  private readonly smokeLabelTexShroud: THREE.CanvasTexture;
  private artyReticleLastLabelState = -1;

  // 2f. Active Volumetric 3D Smoke Clouds + Grounded Footprint Mist + Strategic Zoom Smoke Discs
  private readonly smokeCloudPuffGeo: THREE.InstancedBufferGeometry;
  private readonly smokeCloudPuffMat: THREE.ShaderMaterial;
  private readonly smokeCloudPuffMesh: THREE.Mesh;
  private readonly smokeCloudPuffPosRad = new Float32Array(MAX_SMOKE_CLOUD_PUFFS * 4);
  private readonly smokeCloudPuffStyle = new Float32Array(MAX_SMOKE_CLOUD_PUFFS * 3);
  private readonly smokeCloudPuffPosRadAttr: THREE.InstancedBufferAttribute;
  private readonly smokeCloudPuffStyleAttr: THREE.InstancedBufferAttribute;

  private readonly smokeCloudBaseGeo: THREE.InstancedBufferGeometry;
  private readonly smokeCloudBaseMat: THREE.ShaderMaterial;
  private readonly smokeCloudBaseMesh: THREE.Mesh;
  private readonly smokeCloudStratGeo: THREE.InstancedBufferGeometry;
  private readonly smokeCloudStratMat: THREE.ShaderMaterial;
  private readonly smokeCloudStratMesh: THREE.Mesh;
  private readonly smokeCloudDiscPosRad = new Float32Array(MAX_SMOKE_CLOUDS * 4);
  private readonly smokeCloudDiscAlpha = new Float32Array(MAX_SMOKE_CLOUDS);
  private readonly smokeCloudDiscPosRadAttr: THREE.InstancedBufferAttribute;
  private readonly smokeCloudDiscAlphaAttr: THREE.InstancedBufferAttribute;
  private smokeCloudAnimTime = 0;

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
        drag: 0.96,
        age: 0,
        maxAge: 0.85,
        startScale: 0.25,
        endScale: 1.15,
        shade: 0.35,
        colorHex: 0,
      });
    }
    this.smokePuffMesh = new THREE.InstancedMesh(
      new THREE.IcosahedronGeometry(0.55, 0),
      new THREE.MeshLambertMaterial({
        color: 0xffffff,
        transparent: true,
        opacity: 0.72,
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

    // --- 7. Subtler Artillery & Smoke Warning Markers (tall rising colored signal smoke plume + crisp ground crosshairs ONLY) ---
    for (let i = 0; i < MAX_ARTILLERY_FLARES; i++) {
      this.artilleryFlares.push({
        active: false,
        x: 0,
        y: 0,
        z: 0,
        radius: ARTILLERY_VISIBLE_RADIUS,
        age: 0,
        maxAge: ARTILLERY_IMPACT_DELAY_SEC,
        isVisible: true,
        isSmoke: false,
        smokeAccum: 0,
        thumpsFired: 0,
        thumpCount: 6,
        thumpStartSec: 2.2,
        thumpIntervalSec: 0.5,
      });
    }
    const flareCanisterGeo = new THREE.CylinderGeometry(0.18, 0.22, 0.56, 10);
    this.artyFlareCanisterMat = new THREE.MeshBasicMaterial({
      color: 0xffffff,
      transparent: true,
      opacity: 0.92,
      depthTest: true,
      depthWrite: false,
    });
    this.artyFlareCanisterMesh = new THREE.InstancedMesh(
      flareCanisterGeo,
      this.artyFlareCanisterMat,
      MAX_ARTILLERY_FLARES
    );
    this.artyFlareCanisterMesh.count = 0;
    this.artyFlareCanisterMesh.frustumCulled = false;
    this.artyFlareCanisterMesh.renderOrder = 22;

    const flareInnerRingGeo = new THREE.RingGeometry(0.84, 1.0, 36);
    flareInnerRingGeo.rotateX(-Math.PI * 0.5);
    this.artyFlareRingMat = new THREE.MeshBasicMaterial({
      color: 0xffffff,
      side: THREE.DoubleSide,
      transparent: true,
      opacity: 0.88,
      depthTest: false,
      depthWrite: false,
      polygonOffset: true,
      polygonOffsetFactor: -4,
      polygonOffsetUnits: -4,
    });
    this.artyFlareInnerRingMesh = new THREE.InstancedMesh(
      flareInnerRingGeo,
      this.artyFlareRingMat,
      MAX_ARTILLERY_FLARES
    );
    this.artyFlareInnerRingMesh.count = 0;
    this.artyFlareInnerRingMesh.frustumCulled = false;
    this.artyFlareInnerRingMesh.renderOrder = 24;

    // Crisp gapped tactical ground crosshairs (+) centered on the target
    const flareCrossGeo = new THREE.BufferGeometry();
    const cw = 0.085;
    const gap = 0.24;
    const cl = 1.0;
    flareCrossGeo.setAttribute(
      'position',
      new THREE.Float32BufferAttribute(
        [
          // -X arm
          -cl, 0, -cw,  -gap, 0, -cw,  -gap, 0, cw,
          -cl, 0, -cw,  -gap, 0, cw,  -cl, 0, cw,
          // +X arm
          gap, 0, -cw,  cl, 0, -cw,  cl, 0, cw,
          gap, 0, -cw,  cl, 0, cw,  gap, 0, cw,
          // -Z arm
          -cw, 0, -cl,  cw, 0, -cl,  cw, 0, -gap,
          -cw, 0, -cl,  cw, 0, -gap,  -cw, 0, -gap,
          // +Z arm
          -cw, 0, gap,  cw, 0, gap,  cw, 0, cl,
          -cw, 0, gap,  cw, 0, cl,  -cw, 0, cl,
        ],
        3
      )
    );
    this.artyFlareCrossMat = new THREE.MeshBasicMaterial({
      color: 0xffffff,
      side: THREE.DoubleSide,
      transparent: true,
      opacity: 0.9,
      depthTest: false,
      depthWrite: false,
      polygonOffset: true,
      polygonOffsetFactor: -4,
      polygonOffsetUnits: -4,
    });
    this.artyFlareCrossMesh = new THREE.InstancedMesh(
      flareCrossGeo,
      this.artyFlareCrossMat,
      MAX_ARTILLERY_FLARES
    );
    this.artyFlareCrossMesh.count = 0;
    this.artyFlareCrossMesh.frustumCulled = false;
    this.artyFlareCrossMesh.renderOrder = 24;

    {
      const white = new THREE.Color(0xffffff);
      const flareMeshes = [
        this.artyFlareCanisterMesh,
        this.artyFlareInnerRingMesh,
        this.artyFlareCrossMesh,
      ];
      for (const mesh of flareMeshes) {
        for (let i = 0; i < MAX_ARTILLERY_FLARES; i++) {
          mesh.setColorAt(i, white);
        }
        if (mesh.instanceColor) {
          mesh.instanceColor.setUsage(THREE.DynamicDrawUsage);
          mesh.instanceColor.needsUpdate = true;
        }
      }
    }
    this.group.add(
      this.artyFlareInnerRingMesh,
      this.artyFlareCrossMesh,
      this.artyFlareCanisterMesh
    );

    // --- 7b. Active Volumetric 3D Smoke Clouds + Grounded Footprint Mist + Strategic Smoke Discs ---
    const puffSrcGeo = new THREE.IcosahedronGeometry(1.0, 2);
    this.smokeCloudPuffGeo = new THREE.InstancedBufferGeometry();
    if (puffSrcGeo.index) this.smokeCloudPuffGeo.index = puffSrcGeo.index;
    this.smokeCloudPuffGeo.attributes.position = puffSrcGeo.attributes.position;
    this.smokeCloudPuffGeo.attributes.normal = puffSrcGeo.attributes.normal;
    this.smokeCloudPuffPosRadAttr = new THREE.InstancedBufferAttribute(this.smokeCloudPuffPosRad, 4);
    this.smokeCloudPuffPosRadAttr.setUsage(THREE.DynamicDrawUsage);
    this.smokeCloudPuffStyleAttr = new THREE.InstancedBufferAttribute(this.smokeCloudPuffStyle, 3);
    this.smokeCloudPuffStyleAttr.setUsage(THREE.DynamicDrawUsage);
    this.smokeCloudPuffGeo.setAttribute('aPuffPosRad', this.smokeCloudPuffPosRadAttr);
    this.smokeCloudPuffGeo.setAttribute('aPuffStyle', this.smokeCloudPuffStyleAttr);
    this.smokeCloudPuffGeo.instanceCount = 0;

    this.smokeCloudPuffMat = new THREE.ShaderMaterial({
      uniforms: {
        uWorldOpacity: { value: 1.0 },
      },
      vertexShader: /* glsl */ `
        attribute vec4 aPuffPosRad;
        attribute vec3 aPuffStyle;
        varying vec3 vWorldNormal;
        varying vec3 vViewNormal;
        varying float vAlpha;
        varying float vShade;
        varying float vLocalY;
        void main() {
          vAlpha = aPuffStyle.x;
          vShade = aPuffStyle.z;
          vLocalY = position.y;
          vec3 localPos = vec3(position.x, position.y * aPuffStyle.y, position.z) * aPuffPosRad.w;
          vec3 wp = aPuffPosRad.xyz + localPos;
          vec3 n = normalize(vec3(normal.x, normal.y / max(aPuffStyle.y, 0.25), normal.z));
          vWorldNormal = n;
          vViewNormal = normalize(mat3(viewMatrix) * n);
          gl_Position = projectionMatrix * viewMatrix * vec4(wp, 1.0);
        }
      `,
      fragmentShader: /* glsl */ `
        uniform float uWorldOpacity;
        varying vec3 vWorldNormal;
        varying vec3 vViewNormal;
        varying float vAlpha;
        varying float vShade;
        varying float vLocalY;
        void main() {
          float a = vAlpha * uWorldOpacity;
          if (a <= 0.01) discard;
          vec3 sunDir = normalize(vec3(-0.52, 0.78, -0.34));
          float ndl = dot(normalize(vWorldNormal), sunDir) * 0.5 + 0.5;
          float topGrad = smoothstep(-0.85, 0.85, vLocalY);
          vec3 shadowCol = vec3(0.56, 0.61, 0.68);
          vec3 litCol = vec3(0.92, 0.95, 0.98);
          vec3 col = mix(shadowCol, litCol, clamp(ndl * 0.65 + topGrad * 0.35, 0.0, 1.0));
          col *= (0.90 + 0.14 * vShade);
          float facing = abs(normalize(vViewNormal).z);
          float edgeSoft = smoothstep(0.10, 0.72, facing);
          float finalAlpha = clamp(a * (0.28 + 0.68 * edgeSoft), 0.0, 0.90);
          gl_FragColor = vec4(col, finalAlpha);
        }
      `,
      transparent: true,
      depthTest: true,
      depthWrite: false,
    });
    this.smokeCloudPuffMesh = new THREE.Mesh(this.smokeCloudPuffGeo, this.smokeCloudPuffMat);
    this.smokeCloudPuffMesh.frustumCulled = false;
    this.smokeCloudPuffMesh.visible = false;
    this.smokeCloudPuffMesh.renderOrder = 16;

    const smokeDiscSrc = new THREE.CircleGeometry(1.0, 32);
    smokeDiscSrc.rotateX(-Math.PI * 0.5);
    this.smokeCloudDiscPosRadAttr = new THREE.InstancedBufferAttribute(this.smokeCloudDiscPosRad, 4);
    this.smokeCloudDiscPosRadAttr.setUsage(THREE.DynamicDrawUsage);
    this.smokeCloudDiscAlphaAttr = new THREE.InstancedBufferAttribute(this.smokeCloudDiscAlpha, 1);
    this.smokeCloudDiscAlphaAttr.setUsage(THREE.DynamicDrawUsage);

    const makeSmokeDiscGeo = () => {
      const g = new THREE.InstancedBufferGeometry();
      if (smokeDiscSrc.index) g.index = smokeDiscSrc.index;
      g.attributes.position = smokeDiscSrc.attributes.position;
      g.setAttribute('aDiscPosRad', this.smokeCloudDiscPosRadAttr);
      g.setAttribute('aDiscAlpha', this.smokeCloudDiscAlphaAttr);
      g.instanceCount = 0;
      return g;
    };

    const smokeDiscVert = /* glsl */ `
      attribute vec4 aDiscPosRad;
      attribute float aDiscAlpha;
      varying vec2 vLocalXZ;
      varying float vAlpha;
      void main() {
        vLocalXZ = position.xz;
        vAlpha = aDiscAlpha;
        vec3 wp = aDiscPosRad.xyz + vec3(position.x * aDiscPosRad.w, 0.0, position.z * aDiscPosRad.w);
        gl_Position = projectionMatrix * viewMatrix * vec4(wp, 1.0);
      }
    `;

    this.smokeCloudBaseGeo = makeSmokeDiscGeo();
    this.smokeCloudBaseMat = new THREE.ShaderMaterial({
      uniforms: { uOpacity: { value: 1.0 } },
      vertexShader: smokeDiscVert,
      fragmentShader: /* glsl */ `
        uniform float uOpacity;
        varying vec2 vLocalXZ;
        varying float vAlpha;
        void main() {
          float r = length(vLocalXZ);
          float a = vAlpha * uOpacity;
          if (r > 1.0 || a <= 0.01) discard;
          float feather = smoothstep(1.0, 0.52, r);
          float rim = smoothstep(0.98, 0.86, r) * (1.0 - smoothstep(0.86, 0.78, r)) * 0.25;
          vec3 col = mix(vec3(0.76, 0.82, 0.88), vec3(0.90, 0.93, 0.96), feather);
          gl_FragColor = vec4(col, clamp((feather * 0.44 + rim) * a, 0.0, 0.65));
        }
      `,
      transparent: true,
      depthTest: true,
      depthWrite: false,
      polygonOffset: true,
      polygonOffsetFactor: -4,
      polygonOffsetUnits: -4,
    });
    this.smokeCloudBaseMesh = new THREE.Mesh(this.smokeCloudBaseGeo, this.smokeCloudBaseMat);
    this.smokeCloudBaseMesh.frustumCulled = false;
    this.smokeCloudBaseMesh.visible = false;
    this.smokeCloudBaseMesh.renderOrder = 14;

    this.smokeCloudStratGeo = makeSmokeDiscGeo();
    this.smokeCloudStratMat = new THREE.ShaderMaterial({
      uniforms: { uOpacity: { value: 0.0 } },
      vertexShader: smokeDiscVert,
      fragmentShader: /* glsl */ `
        uniform float uOpacity;
        varying vec2 vLocalXZ;
        varying float vAlpha;
        void main() {
          float r = length(vLocalXZ);
          float a = vAlpha * uOpacity;
          if (r > 1.0 || a <= 0.01) discard;
          float core = smoothstep(1.0, 0.35, r);
          float rim = smoothstep(1.0, 0.90, r) * (1.0 - smoothstep(0.90, 0.78, r));
          vec3 col = mix(vec3(0.74, 0.82, 0.90), vec3(0.92, 0.95, 0.98), core);
          float finalAlpha = clamp((core * 0.56 + rim * 0.36) * a, 0.0, 0.78);
          gl_FragColor = vec4(col, finalAlpha);
        }
      `,
      transparent: true,
      depthTest: false,
      depthWrite: false,
    });
    this.smokeCloudStratMesh = new THREE.Mesh(this.smokeCloudStratGeo, this.smokeCloudStratMat);
    this.smokeCloudStratMesh.frustumCulled = false;
    this.smokeCloudStratMesh.visible = false;
    this.smokeCloudStratMesh.renderOrder = 19;

    this.group.add(this.smokeCloudBaseMesh, this.smokeCloudPuffMesh, this.smokeCloudStratMesh);

    // --- 8. FoW-Aware Artillery & Smoke Targeting Reticle ---
    this.artyReticleLineGeo = new THREE.BufferGeometry();
    const artyPosAttr = new THREE.BufferAttribute(this.artyReticleLinePos, 3);
    artyPosAttr.setUsage(THREE.DynamicDrawUsage);
    this.artyReticleLineGeo.setAttribute('position', artyPosAttr);
    this.artyReticleLineGeo.setDrawRange(0, 0);
    this.artyReticleLineMat = new THREE.LineBasicMaterial({
      color: 0xffc83d,
      transparent: true,
      opacity: 0.96,
      depthTest: false,
      depthWrite: false,
    });
    this.artyReticleLines = new THREE.LineSegments(this.artyReticleLineGeo, this.artyReticleLineMat);
    this.artyReticleLines.frustumCulled = false;
    this.artyReticleLines.renderOrder = 26;

    const artyDiscGeo = new THREE.CircleGeometry(1.0, 56);
    artyDiscGeo.rotateX(-Math.PI * 0.5);
    this.artyReticleDiscMat = new THREE.MeshBasicMaterial({
      color: 0xffc83d,
      side: THREE.DoubleSide,
      transparent: true,
      opacity: 0.11,
      depthTest: false,
      depthWrite: false,
    });
    this.artyReticleDisc = new THREE.Mesh(artyDiscGeo, this.artyReticleDiscMat);
    this.artyReticleDisc.frustumCulled = false;
    this.artyReticleDisc.renderOrder = 25;

    this.artyLabelTexVisible = this.createReticleLabelTexture('HIGH ACCURACY', '#ffd43b', '#1b1406');
    this.artyLabelTexShroud = this.createReticleLabelTexture('LOW ACCURACY — SHROUD', '#ff922b', '#221105');
    this.artyLabelTexBlocked = this.createReticleLabelTexture('UNEXPLORED', '#ff595e', '#26080a');
    this.smokeLabelTexVisible = this.createReticleLabelTexture('SMOKE — HIGH ACCURACY', '#9be2ff', '#091824');
    this.smokeLabelTexShroud = this.createReticleLabelTexture('SMOKE — LOW ACCURACY', '#7cb3d9', '#0b1622');

    this.artyReticleLabelMat = new THREE.SpriteMaterial({
      map: this.artyLabelTexVisible,
      transparent: true,
      depthTest: false,
      depthWrite: false,
    });
    this.artyReticleLabelSprite = new THREE.Sprite(this.artyReticleLabelMat);
    this.artyReticleLabelSprite.frustumCulled = false;
    this.artyReticleLabelSprite.renderOrder = 27;

    this.artyReticleGroup.add(
      this.artyReticleDisc,
      this.artyReticleLines,
      this.artyReticleLabelSprite
    );
    this.artyReticleGroup.visible = false;
    this.group.add(this.artyReticleGroup);
  }

  private createReticleLabelTexture(
    text: string,
    fgColor: string,
    bgColor: string
  ): THREE.CanvasTexture {
    const canvas = document.createElement('canvas');
    canvas.width = 512;
    canvas.height = 72;
    const ctx = canvas.getContext('2d')!;
    ctx.clearRect(0, 0, canvas.width, canvas.height);

    ctx.font = '800 30px "JetBrains Mono", ui-monospace, monospace';
    const textW = Math.min(476, Math.ceil(ctx.measureText(text).width) + 34);
    const rx = (canvas.width - textW) * 0.5;
    const ry = 10;
    const rh = 52;

    ctx.fillStyle = bgColor;
    ctx.globalAlpha = 0.88;
    ctx.fillRect(rx, ry, textW, rh);
    ctx.globalAlpha = 1.0;
    ctx.strokeStyle = fgColor;
    ctx.lineWidth = 3;
    ctx.strokeRect(rx + 1.5, ry + 1.5, textW - 3, rh - 3);

    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillStyle = fgColor;
    ctx.fillText(text, canvas.width * 0.5, canvas.height * 0.5 + 1);

    const tex = new THREE.CanvasTexture(canvas);
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.minFilter = THREE.LinearFilter;
    tex.magFilter = THREE.LinearFilter;
    tex.needsUpdate = true;
    return tex;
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
    this.creditPopupTextures.set(label, tex);
    if (this.creditPopupTextures.size > 32) this.evictUnusedCreditPopupTexture(tex);
    return tex;
  }

  /** Frees the oldest cached label that no visible popup is using. */
  private evictUnusedCreditPopupTexture(keep: THREE.CanvasTexture): void {
    for (const [label, tex] of this.creditPopupTextures) {
      if (tex === keep || this.creditPopups.some((p) => p.active && p.mat.map === tex)) continue;
      tex.dispose();
      this.creditPopupTextures.delete(label);
      return;
    }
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
    for (let i = 0; i < MAX_ARTILLERY_FLARES; i++) {
      this.artilleryFlares[i].active = false;
    }
    this.artyFlareCanisterMesh.count = 0;
    this.artyFlareInnerRingMesh.count = 0;
    this.artyFlareCrossMesh.count = 0;
    this.smokeCloudPuffMesh.visible = false;
    this.smokeCloudPuffGeo.instanceCount = 0;
    this.smokeCloudBaseMesh.visible = false;
    this.smokeCloudBaseGeo.instanceCount = 0;
    this.smokeCloudStratMesh.visible = false;
    this.smokeCloudStratGeo.instanceCount = 0;
  }

  public clearPersistentDecals(): void {
    this.craterWriteIdx = 0;
    this.craterCount = 0;
    this.craterDirtyMin = MAX_SCORCH_CRATERS;
    this.craterDirtyMax = -1;
    this.craterMesh.count = 0;
    this.rubbleWriteIdx = 0;
    this.rubbleCount = 0;
    this.rubbleDirtyMin = MAX_RUBBLE_PILES;
    this.rubbleDirtyMax = -1;
    this.rubbleMesh.count = 0;
    this.treadWriteIdx = 0;
    this.treadCount = 0;
    this.treadDirtyMin = MAX_TREAD_TRACKS;
    this.treadDirtyMax = -1;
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
    if (idx < this.treadDirtyMin) this.treadDirtyMin = idx;
    if (idx > this.treadDirtyMax) this.treadDirtyMax = idx;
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
    shade = 0.42,
    colorHex = 0,
    vyOverride?: number,
    dragOverride = 0.96,
    driftSpread = 0.7,
    vxBias = 0,
    vzBias = 0
  ): void {
    const slot = this.smokePuffs[this.smokeWriteIdx];
    this.smokeWriteIdx = (this.smokeWriteIdx + 1) % MAX_SMOKE_PUFFS;
    slot.active = true;
    slot.x = x + (this.nextRand() - 0.5) * 0.35;
    slot.y = y;
    slot.z = z + (this.nextRand() - 0.5) * 0.35;
    slot.vx = vxBias + (this.nextRand() - 0.5) * driftSpread;
    slot.vy = vyOverride !== undefined ? vyOverride : 1.1 + this.nextRand() * 1.15;
    slot.vz = vzBias + (this.nextRand() - 0.5) * driftSpread;
    slot.drag = dragOverride;
    slot.age = 0;
    slot.maxAge = maxAge;
    slot.startScale = startScale;
    slot.endScale = endScale;
    slot.shade = shade;
    slot.colorHex = colorHex;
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
    if (idx < this.craterDirtyMin) this.craterDirtyMin = idx;
    if (idx > this.craterDirtyMax) this.craterDirtyMax = idx;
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
    if (idx < this.rubbleDirtyMin) this.rubbleDirtyMin = idx;
    if (idx > this.rubbleDirtyMax) this.rubbleDirtyMax = idx;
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

  public spawnArtilleryFlare(
    x: number,
    y: number,
    z: number,
    radius = ARTILLERY_VISIBLE_RADIUS,
    durationSec = ARTILLERY_IMPACT_DELAY_SEC,
    isVisible = true,
    isSmoke = false
  ): void {
    const clampedRadius = Math.max(4.0, Math.min(32.0, radius || ARTILLERY_VISIBLE_RADIUS));
    const clampedDuration = Math.max(1.0, durationSec || ARTILLERY_IMPACT_DELAY_SEC);
    const clampedY = Math.max(0.32, y);

    // Deduplicate against an immediately-triggered local flare at the same coordinates
    for (let i = 0; i < MAX_ARTILLERY_FLARES; i++) {
      const existing = this.artilleryFlares[i];
      if (!existing.active || existing.age > 1.2 || existing.isSmoke !== isSmoke) continue;
      const dx = existing.x - x;
      const dz = existing.z - z;
      if (dx * dx + dz * dz <= 4.0) {
        existing.y = clampedY;
        existing.radius = clampedRadius;
        existing.maxAge = clampedDuration;
        existing.isVisible = isVisible;
        return;
      }
    }

    let slot = this.artilleryFlares[0];
    for (let i = 0; i < MAX_ARTILLERY_FLARES; i++) {
      if (!this.artilleryFlares[i].active) {
        slot = this.artilleryFlares[i];
        break;
      }
      if (this.artilleryFlares[i].age > slot.age) {
        slot = this.artilleryFlares[i];
      }
    }
    slot.active = true;
    slot.x = x;
    slot.y = clampedY;
    slot.z = z;
    slot.radius = clampedRadius;
    slot.age = 0;
    slot.maxAge = clampedDuration;
    slot.isVisible = isVisible;
    slot.isSmoke = isSmoke;
    slot.smokeAccum = 0;
    slot.thumpsFired = 0;
    slot.thumpCount = isSmoke ? 4 : 6;
    slot.thumpStartSec = isSmoke ? 1.5 : 2.2;
    slot.thumpIntervalSec = 0.5;

    // Seed initial ground-level colored signal smoke wisps so the plume grows steadily from the ground to ~14-16 units tall over 5 seconds
    const smokeCol = isSmoke ? 0xcad9e8 : 0xdc3e1f;
    for (let p = 0; p < 2; p++) {
      this.spawnSmokePuff(
        x + (this.nextRand() - 0.5) * 0.25,
        slot.y + 0.18 + p * 0.22,
        z + (this.nextRand() - 0.5) * 0.25,
        0.34,
        1.5,
        5.2,
        0.65,
        smokeCol,
        3.0 + this.nextRand() * 0.45,
        0.996,
        0.32,
        0.22,
        0.12
      );
    }
  }

  /**
   * Muffled smoke canister pop & billowing pale grey-white puff ring on `SmokeShell` ground impact
   * (zero damage, zero crater, zero fireball!).
   */
  public spawnSmokeShellImpact(x: number, y: number, z: number, radius = 7.0): void {
    const baseY = Math.max(0.32, y) + 0.25;
    const count = 10;
    const colors = [0xdbe5ef, 0xc8d5e2, 0xe8eff6];
    for (let i = 0; i < count; i++) {
      const ang = (i / count) * Math.PI * 2 + this.nextRand() * 0.4;
      const dist = 0.4 + this.nextRand() * Math.min(2.6, radius * 0.35);
      this.spawnSmokePuff(
        x + Math.cos(ang) * dist,
        baseY + this.nextRand() * 0.45,
        z + Math.sin(ang) * dist,
        0.75,
        2.35,
        1.75 + this.nextRand() * 0.4,
        0.82,
        colors[i % colors.length],
        1.15 + this.nextRand() * 0.85,
        0.95,
        0.8,
        Math.cos(ang) * 2.4,
        Math.sin(ang) * 2.4
      );
    }
  }

  /**
   * Syncs live simulation smoke clouds (`hudU32[19]` count, `[x, z, radius, remainingSec]` per cloud)
   * into lush, billowing volumetric 3D cloud clusters (tactical zoom) and soft pale-grey smoke discs
   * (strategic zoom), swelling smoothly over the first 1.5s and dissipating smoothly over the final 3.5s.
   */
  public syncSmokeClouds(
    smokeClouds: Float32Array,
    cloudCount: number,
    dt: number,
    iconBlend: number,
    sampleHeight: (x: number, z: number) => number,
    isExplored: (x: number, z: number) => boolean
  ): void {
    this.smokeCloudAnimTime += dt;
    const clampedCount = Math.max(0, Math.min(MAX_SMOKE_CLOUDS, cloudCount | 0));
    const world3dOpacity = 1.0 - iconBlend;
    const show3D = world3dOpacity > 0.01;
    const showStrat = iconBlend > 0.01;

    if (clampedCount === 0) {
      this.smokeCloudPuffMesh.visible = false;
      this.smokeCloudPuffGeo.instanceCount = 0;
      this.smokeCloudBaseMesh.visible = false;
      this.smokeCloudBaseGeo.instanceCount = 0;
      this.smokeCloudStratMesh.visible = false;
      this.smokeCloudStratGeo.instanceCount = 0;
      return;
    }

    let nPuffs = 0;
    let nDiscs = 0;
    const tAnim = this.smokeCloudAnimTime;

    for (let i = 0; i < clampedCount; i++) {
      const off = i * SMOKE_CLOUD_STRIDE_WORDS;
      const cx = smokeClouds[off + SmokeCloudWord.PosX];
      const cz = smokeClouds[off + SmokeCloudWord.PosZ];
      const radius = smokeClouds[off + SmokeCloudWord.Radius];
      const remaining = smokeClouds[off + SmokeCloudWord.RemainingSec];
      if (!(radius > 0.25) || !(remaining > 0.0)) continue;
      if (!isExplored(cx, cz)) continue;

      const elapsed = Math.max(0, SMOKE_CLOUD_DURATION_SEC - remaining);
      const rawIn = Math.min(1.0, elapsed / 1.5);
      const swellIn = rawIn * rawIn * (3.0 - 2.0 * rawIn);
      const rawOut = Math.min(1.0, Math.max(0.0, remaining / 3.5));
      const fadeOut = rawOut * rawOut * (3.0 - 2.0 * rawOut);
      const envelope = swellIn * fadeOut;
      if (envelope <= 0.005) continue;

      const gy = Math.max(0.32, sampleHeight(cx, cz));
      const effRadius = radius * (0.38 + 0.62 * swellIn);
      const seed = cx * 0.37 + cz * 0.61;

      // Grounded base disc & strategic zoom overlay disc share exact footprint buffers
      const d4 = nDiscs * 4;
      this.smokeCloudDiscPosRad[d4] = cx;
      this.smokeCloudDiscPosRad[d4 + 1] = gy + 0.16;
      this.smokeCloudDiscPosRad[d4 + 2] = cz;
      this.smokeCloudDiscPosRad[d4 + 3] = effRadius;
      this.smokeCloudDiscAlpha[nDiscs] = envelope;
      nDiscs++;

      if (!show3D) continue;

      const pushPuff = (
        px: number,
        py: number,
        pz: number,
        prad: number,
        alpha: number,
        yStretch: number,
        shade: number
      ) => {
        if (nPuffs >= MAX_SMOKE_CLOUD_PUFFS) return;
        const p4 = nPuffs * 4;
        const p3 = nPuffs * 3;
        this.smokeCloudPuffPosRad[p4] = px;
        this.smokeCloudPuffPosRad[p4 + 1] = py;
        this.smokeCloudPuffPosRad[p4 + 2] = pz;
        this.smokeCloudPuffPosRad[p4 + 3] = prad;
        this.smokeCloudPuffStyle[p3] = alpha;
        this.smokeCloudPuffStyle[p3 + 1] = yStretch;
        this.smokeCloudPuffStyle[p3 + 2] = shade;
        nPuffs++;
      };

      // 1. Dense billowing central dome (rises ~5-6.5 units high at full swell)
      const coreBob = Math.sin(tAnim * 0.85 + seed) * 0.25;
      pushPuff(
        cx,
        gy + (2.3 + coreBob) * (0.45 + 0.55 * swellIn),
        cz,
        effRadius * 0.54,
        envelope * 0.92,
        0.78,
        0.95
      );

      // 2. Inner ring of 6 elevated churning cloud lobes (4.5-6.8 units tall crest)
      for (let k = 0; k < 6; k++) {
        const ang = (k / 6) * Math.PI * 2 + seed * 0.7 + Math.sin(tAnim * 0.35 + k) * 0.14;
        const ringR = effRadius * (0.36 + 0.08 * Math.sin(seed + k * 2.1));
        const px = cx + Math.cos(ang) * ringR;
        const pz = cz + Math.sin(ang) * ringR;
        const pgy = Math.max(0.32, sampleHeight(px, pz));
        const bob = Math.sin(tAnim * 1.05 + seed + k * 1.3) * 0.32;
        const h = (2.6 + (k & 1) * 1.15 + bob) * (0.42 + 0.58 * swellIn);
        const prad = effRadius * (0.37 + 0.05 * Math.cos(tAnim * 0.9 + k * 1.7));
        pushPuff(px, pgy + h, pz, prad, envelope * 0.84, 0.72, 0.6 + (k % 3) * 0.2);
      }

      // 3. Outer ring of 7 perimeter billowing lobes covering the exact `radius = 7.0` footprint
      for (let k = 0; k < 7; k++) {
        const ang = (k / 7) * Math.PI * 2 + seed * 1.3 + 0.45 - Math.cos(tAnim * 0.3 + k) * 0.11;
        const ringR = effRadius * 0.68;
        const px = cx + Math.cos(ang) * ringR;
        const pz = cz + Math.sin(ang) * ringR;
        const pgy = Math.max(0.32, sampleHeight(px, pz));
        const bob = Math.cos(tAnim * 0.95 + seed * 1.4 + k * 1.1) * 0.24;
        const h = (1.55 + (k % 2) * 0.75 + bob) * (0.45 + 0.55 * swellIn);
        const prad = effRadius * (0.33 + 0.04 * Math.sin(tAnim * 0.8 + k * 2.3));
        pushPuff(px, pgy + h, pz, prad, envelope * 0.74, 0.64, 0.35 + (k % 3) * 0.22);
      }
    }

    this.smokeCloudPuffMat.uniforms.uWorldOpacity.value = world3dOpacity;
    this.smokeCloudPuffMesh.visible = show3D && nPuffs > 0;
    this.smokeCloudPuffGeo.instanceCount = nPuffs;
    if (show3D && nPuffs > 0) {
      this.smokeCloudPuffPosRadAttr.clearUpdateRanges();
      this.smokeCloudPuffPosRadAttr.addUpdateRange(0, nPuffs * 4);
      this.smokeCloudPuffPosRadAttr.needsUpdate = true;
      this.smokeCloudPuffStyleAttr.clearUpdateRanges();
      this.smokeCloudPuffStyleAttr.addUpdateRange(0, nPuffs * 3);
      this.smokeCloudPuffStyleAttr.needsUpdate = true;
    }

    this.smokeCloudBaseMat.uniforms.uOpacity.value = world3dOpacity;
    this.smokeCloudBaseMesh.visible = show3D && nDiscs > 0;
    this.smokeCloudBaseGeo.instanceCount = nDiscs;

    this.smokeCloudStratMat.uniforms.uOpacity.value = iconBlend;
    this.smokeCloudStratMesh.visible = showStrat && nDiscs > 0;
    this.smokeCloudStratGeo.instanceCount = nDiscs;

    if (nDiscs > 0) {
      this.smokeCloudDiscPosRadAttr.clearUpdateRanges();
      this.smokeCloudDiscPosRadAttr.addUpdateRange(0, nDiscs * 4);
      this.smokeCloudDiscPosRadAttr.needsUpdate = true;
      this.smokeCloudDiscAlphaAttr.clearUpdateRanges();
      this.smokeCloudDiscAlphaAttr.addUpdateRange(0, nDiscs);
      this.smokeCloudDiscAlphaAttr.needsUpdate = true;
    }
  }

  public spawnArtilleryExplosion(
    x: number,
    y: number,
    z: number,
    radius = 5.5,
    groundSurface?: number | CraterPlacement | null
  ): void {
    const r = Math.max(5.0, radius);
    // Primary massive fiery shockwave + scorched crater
    this.spawnExplosion(x, y, z, r, 0xff5a1f, true, groundSurface);
    // Secondary bright incandescent inner blast wave
    const surfaceY =
      typeof groundSurface === 'number'
        ? groundSurface
        : groundSurface && typeof groundSurface === 'object'
          ? groundSurface.y
          : Math.max(0.32, y);
    for (let i = 0; i < MAX_EXPLOSIONS; i++) {
      const slot = this.explosions[i];
      if (!slot.active) {
        slot.active = true;
        slot.x = x;
        slot.y = surfaceY + 0.08;
        slot.z = z;
        slot.age = 0;
        slot.maxAge = 0.78;
        slot.maxRadius = r * 1.28;
        slot.colorHex = 0xffd166;
        break;
      }
    }
    // Tall billowing smoke column + blinding central fireball flashes
    this.spawnMuzzleFlash(x, y + 0.9, z, 2.35, 0xfffce8, 0.24);
    this.spawnMuzzleFlash(x, y + 1.5, z, 1.85, 0xff6b1a, 0.38);
    for (let p = 0; p < 7; p++) {
      const spread = p * 0.28;
      this.spawnSmokePuff(
        x + (this.nextRand() - 0.5) * spread,
        y + 0.5 + p * 0.65,
        z + (this.nextRand() - 0.5) * spread,
        0.55 + p * 0.14,
        1.85 + p * 0.32,
        1.35 + p * 0.18,
        p < 2 ? 0.14 : 0.22 + p * 0.03
      );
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
    rallyLine: RallyLineState,
    artilleryTarget?: ArtilleryTargetState,
    iconBlend = 0,
    onDistantThump?: (x: number, z: number, isSmoke: boolean) => void
  ): void {
    // 0. Flush deferred partial GPU buffer updates for persistent decals (craters, rubble, tread tracks)
    if (this.craterDirtyMax >= this.craterDirtyMin) {
      this.craterMesh.instanceMatrix.clearUpdateRanges();
      this.craterMesh.instanceMatrix.addUpdateRange(
        this.craterDirtyMin * 16,
        (this.craterDirtyMax - this.craterDirtyMin + 1) * 16
      );
      this.craterMesh.instanceMatrix.needsUpdate = true;
      this.craterDirtyMin = MAX_SCORCH_CRATERS;
      this.craterDirtyMax = -1;
    }
    if (this.rubbleDirtyMax >= this.rubbleDirtyMin) {
      this.rubbleMesh.instanceMatrix.clearUpdateRanges();
      this.rubbleMesh.instanceMatrix.addUpdateRange(
        this.rubbleDirtyMin * 16,
        (this.rubbleDirtyMax - this.rubbleDirtyMin + 1) * 16
      );
      this.rubbleMesh.instanceMatrix.needsUpdate = true;
      this.rubbleDirtyMin = MAX_RUBBLE_PILES;
      this.rubbleDirtyMax = -1;
    }
    if (this.treadDirtyMax >= this.treadDirtyMin) {
      this.treadTrackMesh.instanceMatrix.clearUpdateRanges();
      this.treadTrackMesh.instanceMatrix.addUpdateRange(
        this.treadDirtyMin * 16,
        (this.treadDirtyMax - this.treadDirtyMin + 1) * 16
      );
      this.treadTrackMesh.instanceMatrix.needsUpdate = true;
      this.treadDirtyMin = MAX_TREAD_TRACKS;
      this.treadDirtyMax = -1;
    }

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
      this.shockRingMesh.instanceMatrix.clearUpdateRanges();
      this.shockRingMesh.instanceMatrix.addUpdateRange(0, nExp * 16);
      this.shockRingMesh.instanceMatrix.needsUpdate = true;
      this.blastCoreMesh.instanceMatrix.clearUpdateRanges();
      this.blastCoreMesh.instanceMatrix.addUpdateRange(0, nExp * 16);
      this.blastCoreMesh.instanceMatrix.needsUpdate = true;
      if (this.shockRingMesh.instanceColor) {
        this.shockRingMesh.instanceColor.clearUpdateRanges();
        this.shockRingMesh.instanceColor.addUpdateRange(0, nExp * 3);
        this.shockRingMesh.instanceColor.needsUpdate = true;
      }
      if (this.blastCoreMesh.instanceColor) {
        this.blastCoreMesh.instanceColor.clearUpdateRanges();
        this.blastCoreMesh.instanceColor.addUpdateRange(0, nExp * 3);
        this.blastCoreMesh.instanceColor.needsUpdate = true;
      }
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
      this.muzzleFlashMesh.instanceMatrix.clearUpdateRanges();
      this.muzzleFlashMesh.instanceMatrix.addUpdateRange(0, nMuz * 16);
      this.muzzleFlashMesh.instanceMatrix.needsUpdate = true;
      if (this.muzzleFlashMesh.instanceColor) {
        this.muzzleFlashMesh.instanceColor.clearUpdateRanges();
        this.muzzleFlashMesh.instanceColor.addUpdateRange(0, nMuz * 3);
        this.muzzleFlashMesh.instanceColor.needsUpdate = true;
      }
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
        s.vy *= Math.pow(s.drag, dt * 60.0);
      }
      const sc = s.startScale + (s.endScale - s.startScale) * t;
      const fade = 1.0 - t * 0.72;
      const grey = s.shade * fade + (1.0 - fade) * 0.14;
      this.pos3.set(s.x, s.y, s.z);
      this.quat.identity();
      this.scale3.set(sc, sc * 0.82, sc);
      this.m4.compose(this.pos3, this.quat, this.scale3);
      this.smokePuffMesh.setMatrixAt(nSmoke, this.m4);
      if (s.colorHex !== 0) {
        this.colorScratch.setHex(s.colorHex).multiplyScalar(0.52 + 0.48 * fade);
      } else {
        this.colorScratch.setRGB(grey, grey, grey * 1.03);
      }
      this.smokePuffMesh.setColorAt(nSmoke, this.colorScratch);
      nSmoke++;
    }
    this.smokePuffMesh.count = nSmoke;
    if (nSmoke > 0) {
      this.smokePuffMesh.instanceMatrix.clearUpdateRanges();
      this.smokePuffMesh.instanceMatrix.addUpdateRange(0, nSmoke * 16);
      this.smokePuffMesh.instanceMatrix.needsUpdate = true;
      if (this.smokePuffMesh.instanceColor) {
        this.smokePuffMesh.instanceColor.clearUpdateRanges();
        this.smokePuffMesh.instanceColor.addUpdateRange(0, nSmoke * 3);
        this.smokePuffMesh.instanceColor.needsUpdate = true;
      }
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
      this.weldSparkMesh.instanceMatrix.clearUpdateRanges();
      this.weldSparkMesh.instanceMatrix.addUpdateRange(0, nSpk * 16);
      this.weldSparkMesh.instanceMatrix.needsUpdate = true;
      if (this.weldSparkMesh.instanceColor) {
        this.weldSparkMesh.instanceColor.clearUpdateRanges();
        this.weldSparkMesh.instanceColor.addUpdateRange(0, nSpk * 3);
        this.weldSparkMesh.instanceColor.needsUpdate = true;
      }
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
      this.orderRippleMesh.instanceMatrix.clearUpdateRanges();
      this.orderRippleMesh.instanceMatrix.addUpdateRange(0, nRip * 16);
      this.orderRippleMesh.instanceMatrix.needsUpdate = true;
      if (this.orderRippleMesh.instanceColor) {
        this.orderRippleMesh.instanceColor.clearUpdateRanges();
        this.orderRippleMesh.instanceColor.addUpdateRange(0, nRip * 3);
        this.orderRippleMesh.instanceColor.needsUpdate = true;
      }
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
      this.pingRingMesh.instanceMatrix.clearUpdateRanges();
      this.pingRingMesh.instanceMatrix.addUpdateRange(0, nPings * 16);
      this.pingRingMesh.instanceMatrix.needsUpdate = true;
      this.pingCoreMesh.instanceMatrix.clearUpdateRanges();
      this.pingCoreMesh.instanceMatrix.addUpdateRange(0, nPings * 16);
      this.pingCoreMesh.instanceMatrix.needsUpdate = true;
      if (this.pingRingMesh.instanceColor) {
        this.pingRingMesh.instanceColor.clearUpdateRanges();
        this.pingRingMesh.instanceColor.addUpdateRange(0, nPings * 3);
        this.pingRingMesh.instanceColor.needsUpdate = true;
      }
      if (this.pingCoreMesh.instanceColor) {
        this.pingCoreMesh.instanceColor.clearUpdateRanges();
        this.pingCoreMesh.instanceColor.addUpdateRange(0, nPings * 3);
        this.pingCoreMesh.instanceColor.needsUpdate = true;
      }
    }

    // 4b. Step Subtler Artillery & Smoke Warning Markers (tall rising colored signal smoke plume + crisp ground crosshairs ONLY + pause-aware distant battery thumps)
    const world3dOpacity = 1.0 - iconBlend;
    this.artyFlareCanisterMat.opacity = 0.9 * world3dOpacity;
    this.artyFlareRingMat.opacity = 0.86 * world3dOpacity;
    this.artyFlareCrossMat.opacity = 0.9 * world3dOpacity;
    const showGroundFlare3D = world3dOpacity > 0.02;

    let nFlares = 0;
    for (let i = 0; i < MAX_ARTILLERY_FLARES; i++) {
      const fl = this.artilleryFlares[i];
      if (!fl.active) continue;
      fl.age += dt;
      if (fl.age >= fl.maxAge) {
        fl.active = false;
        continue;
      }

      // Pause-aware distant howitzer/mortar battery firing thumps (only advances while dt > 0!)
      if (dt > 0) {
        while (
          fl.thumpsFired < fl.thumpCount &&
          fl.age >= fl.thumpStartSec + fl.thumpsFired * fl.thumpIntervalSec
        ) {
          fl.thumpsFired++;
          onDistantThump?.(fl.x, fl.z, fl.isSmoke);
        }
      }

      const t = fl.age / fl.maxAge;
      const fadeOut = t > 0.88 ? Math.max(0.08, 1.0 - (t - 0.88) / 0.12) : 1.0;

      const fy = Math.max(0.35, sampleHeight(fl.x, fl.z));
      // Continuous colored signal smoke plume growing steadily from ground to ~14-16 units tall over 5 seconds
      if (dt > 0 && fl.age < fl.maxAge - 0.5) {
        fl.smokeAccum += dt;
        while (fl.smokeAccum >= 0.11) {
          fl.smokeAccum -= 0.11;
          const r = this.nextRand();
          const smokeCol = fl.isSmoke
            ? r > 0.5
              ? 0xcbdbe8
              : 0xdce8f2
            : r > 0.5
              ? 0xd9381e
              : 0xe84f24;
          this.spawnSmokePuff(
            fl.x + (this.nextRand() - 0.5) * 0.28,
            fy + 0.18,
            fl.z + (this.nextRand() - 0.5) * 0.28,
            0.34,
            1.58,
            5.2,
            fl.isSmoke ? 0.82 : 0.58,
            smokeCol,
            3.05 + this.nextRand() * 0.5,
            0.996,
            0.34,
            0.24,
            0.14
          );
        }
      }

      if (!showGroundFlare3D) continue;

      const markerHex = fl.isSmoke ? 0x9be2ff : 0xff5a2a;
      const canisterHex = fl.isSmoke ? 0x9fb5c8 : 0xc93a1e;

      // Grounded subtle signal smoke canister at center
      this.pos3.set(fl.x, fy + 0.24, fl.z);
      this.quat.setFromAxisAngle(this.zAxis, 0.25);
      this.scale3.set(1, 1, 1);
      this.m4.compose(this.pos3, this.quat, this.scale3);
      this.artyFlareCanisterMesh.setMatrixAt(nFlares, this.m4);
      this.colorScratch.setHex(canisterHex).multiplyScalar(fadeOut);
      this.artyFlareCanisterMesh.setColorAt(nFlares, this.colorScratch);

      // Crisp ground crosshairs at target center (NO giant oscillating danger ring or vertical light cone!)
      this.quat.identity();
      const innerR = 1.65;
      this.pos3.set(fl.x, fy + 0.32, fl.z);
      this.scale3.set(innerR, 1, innerR);
      this.m4.compose(this.pos3, this.quat, this.scale3);
      this.artyFlareInnerRingMesh.setMatrixAt(nFlares, this.m4);
      this.colorScratch.setHex(markerHex).multiplyScalar(fadeOut);
      this.artyFlareInnerRingMesh.setColorAt(nFlares, this.colorScratch);

      const crossR = 2.45;
      this.pos3.set(fl.x, fy + 0.34, fl.z);
      this.scale3.set(crossR, 1, crossR);
      this.m4.compose(this.pos3, this.quat, this.scale3);
      this.artyFlareCrossMesh.setMatrixAt(nFlares, this.m4);
      this.colorScratch.setHex(markerHex).multiplyScalar(fadeOut);
      this.artyFlareCrossMesh.setColorAt(nFlares, this.colorScratch);

      nFlares++;
    }
    const flareMeshes = [
      this.artyFlareCanisterMesh,
      this.artyFlareInnerRingMesh,
      this.artyFlareCrossMesh,
    ];
    for (const mesh of flareMeshes) {
      mesh.visible = showGroundFlare3D && nFlares > 0;
      mesh.count = nFlares;
      if (nFlares > 0) {
        mesh.instanceMatrix.clearUpdateRanges();
        mesh.instanceMatrix.addUpdateRange(0, nFlares * 16);
        mesh.instanceMatrix.needsUpdate = true;
        if (mesh.instanceColor) {
          mesh.instanceColor.clearUpdateRanges();
          mesh.instanceColor.addUpdateRange(0, nFlares * 3);
          mesh.instanceColor.needsUpdate = true;
        }
      }
    }

    // 4c. FoW-Aware Artillery & Smoke Targeting Reticle
    if (artilleryTarget && artilleryTarget.active) {
      this.artyReticleGroup.visible = true;
      const cx = artilleryTarget.x;
      const cz = artilleryTarget.z;
      const fow = artilleryTarget.fowState;
      const isSmokeMode = artilleryTarget.mode === 'smoke';
      const isVisible = fow === FowState.Visible;
      const isShroud = fow === FowState.Shroud;
      const radius = isShroud
        ? isSmokeMode
          ? SMOKE_SHROUD_RADIUS
          : ARTILLERY_SHROUD_RADIUS
        : isSmokeMode
          ? SMOKE_VISIBLE_RADIUS
          : ARTILLERY_VISIBLE_RADIUS;
      const colorHex = isSmokeMode
        ? isVisible
          ? 0x9be2ff
          : isShroud
            ? 0x7cb3d9
            : 0xff4444
        : isVisible
          ? 0xffc83d
          : isShroud
            ? 0xff8c24
            : 0xff4444;

      this.artyReticleLineMat.color.setHex(colorHex);
      this.artyReticleDiscMat.color.setHex(colorHex);
      this.artyReticleDiscMat.opacity = isVisible ? 0.11 : isShroud ? 0.07 : 0.13;

      const centerY = Math.max(0.35, sampleHeight(cx, cz)) + 0.55;
      this.artyReticleDisc.position.set(cx, centerY - 0.04, cz);
      this.artyReticleDisc.scale.set(radius, 1, radius);

      let v = 0;
      const pos = this.artyReticleLinePos;
      const pushSeg = (ax: number, az: number, bx: number, bz: number) => {
        if (v + 2 > ARTY_RETICLE_MAX_VERTS) return;
        const ay = Math.max(0.35, sampleHeight(ax, az)) + 0.58;
        const by = Math.max(0.35, sampleHeight(bx, bz)) + 0.58;
        const o = v * 3;
        pos[o] = ax;
        pos[o + 1] = ay;
        pos[o + 2] = az;
        pos[o + 3] = bx;
        pos[o + 4] = by;
        pos[o + 5] = bz;
        v += 2;
      };

      const step = (Math.PI * 2) / ARTY_RETICLE_SEGS;
      for (let i = 0; i < ARTY_RETICLE_SEGS; i++) {
        // Dashed ring for Shroud (low accuracy), solid ring for Visible & Unexplored
        if (isShroud && (i & 1) === 1) continue;
        const a0 = i * step;
        const a1 = (i + 1) * step;
        pushSeg(
          cx + Math.cos(a0) * radius,
          cz + Math.sin(a0) * radius,
          cx + Math.cos(a1) * radius,
          cz + Math.sin(a1) * radius
        );
      }

      if (isVisible || isShroud) {
        // Crisp tactical crosshair arms (inner + outer ticks)
        const innerGap = Math.max(1.1, radius * 0.14);
        const armOuter = radius * 0.58;
        pushSeg(cx - armOuter, cz, cx - innerGap, cz);
        pushSeg(cx + innerGap, cz, cx + armOuter, cz);
        pushSeg(cx, cz - armOuter, cx, cz - innerGap);
        pushSeg(cx, cz + innerGap, cx, cz + armOuter);
        // Outer cardinal notch ticks protruding slightly outside the ring
        const tick = Math.max(0.9, radius * 0.12);
        pushSeg(cx - radius - tick, cz, cx - radius + tick * 0.5, cz);
        pushSeg(cx + radius - tick * 0.5, cz, cx + radius + tick, cz);
        pushSeg(cx, cz - radius - tick, cx, cz - radius + tick * 0.5);
        pushSeg(cx, cz + radius - tick * 0.5, cx, cz + radius + tick);
      } else {
        // Bold red blocked X across the reticle for Unexplored
        const xr = radius * 0.65;
        pushSeg(cx - xr, cz - xr, cx + xr, cz + xr);
        pushSeg(cx - xr, cz + xr, cx + xr, cz - xr);
      }

      this.artyReticleLineGeo.setDrawRange(0, v);
      const attr = this.artyReticleLineGeo.attributes.position as THREE.BufferAttribute;
      attr.clearUpdateRanges();
      attr.addUpdateRange(0, v * 3);
      attr.needsUpdate = true;

      const labelStateKey = (isSmokeMode ? 16 : 0) | fow;
      if (this.artyReticleLastLabelState !== labelStateKey) {
        this.artyReticleLastLabelState = labelStateKey;
        this.artyReticleLabelMat.map = isVisible
          ? isSmokeMode
            ? this.smokeLabelTexVisible
            : this.artyLabelTexVisible
          : isShroud
            ? isSmokeMode
              ? this.smokeLabelTexShroud
              : this.artyLabelTexShroud
            : this.artyLabelTexBlocked;
        this.artyReticleLabelMat.needsUpdate = true;
      }
      const labelH = Math.max(1.6, Math.min(8.5, frustumHalfH * 0.068));
      this.artyReticleLabelSprite.position.set(cx, centerY + 1.8 + frustumHalfH * 0.04, cz);
      this.artyReticleLabelSprite.scale.set(labelH * (512 / 72), labelH, 1);
    } else {
      this.artyReticleGroup.visible = false;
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
