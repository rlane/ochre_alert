import * as THREE from 'three';
import type { SfxEngine } from '../audio/sfxEngine';
import {
  ARTILLERY_IMPACT_DELAY_SEC,
  ARTILLERY_VISIBLE_RADIUS,
  BUILDING_STRIDE_WORDS,
  BuildingFlags,
  BuildingKind,
  BuildingWord,
  FX_EVENT_STRIDE_WORDS,
  FowState,
  FxEventKind,
  FxEventWord,
  HeaderWord,
  HudWord,
  MAX_BUILDINGS,
  MAX_PROJECTILES,
  MAX_SCRAP,
  MAX_UNITS,
  PROJECTILE_STRIDE_WORDS,
  ProjectileFlags,
  ProjectileKind,
  ProjectileWord,
  SCRAP_STRIDE_WORDS,
  SIM_TICK_DT,
  SMOKE_CLOUD_RADIUS,
  SMOKE_IMPACT_DELAY_SEC,
  ScrapWord,
  TerrainKind,
  UNIT_STRIDE_WORDS,
  UnitFlags,
  UnitKind,
  UnitWord,
} from '../bridge/abi';
import {
  SAME_TEAM_BUILDING_KEEPOUT_TILES,
  getBuildingFootprint,
  type SimBridge,
} from '../bridge/simBridge';
import { pingCodeToKind } from '../net/netProtocol';
import { StrategicIsoCamera } from './camera';
import { FowGhostTracker, computeGhostOpacity } from './fowGhosts';
import { FowOverlay } from './fowOverlay';
import { createLowPolyGeometries, type LowPolyGeometrySet } from './geometries';
import { GpuFrameTimer } from './gpuTimer';
import { ATLAS_GRID, IconIndex, createTacticalIconAtlas } from './iconAtlas';
import {
  SCRAP_COLOR,
  SELECTION_COLOR,
  getIconTeamColor,
  getTeamColor,
  getTeamPrimaryHex,
} from './palette';
import { createProceduralTextureSuite, type ProceduralTextureSuite } from './proceduralTextures';
import { sampleVisualSurfaceInfo } from './roadBridgeMesh';
import { buildTerrainVisuals, type TerrainVisuals } from './terrainMesh';
import {
  BADGE_HOLD_FIRE,
  BADGE_LOF_BLOCKED,
  BADGE_SUPPRESSED,
  VfxLayer,
  type ArtilleryTargetState,
  type BuildGhostState,
  type CraterPlacement,
  type RallyLineState,
} from './vfxLayer';

export interface FormationPreviewState {
  active: boolean;
  x0: number;
  z0: number;
  x1: number;
  z1: number;
  unitCount: number;
}

const MAX_ICONS = MAX_UNITS + MAX_BUILDINGS + 1024;
const MAX_GHOSTS_PER_KIND = 512;
const MAX_RANGE_CIRCLES = 512;
const MAX_ORDER_VERTS = 65536;
const MAX_ORDER_NODES = 2048;
const MAX_KEEPOUT_VERTS = 4096;
const MAX_HEAVY_SHELLS = 512;
const MAX_ARTILLERY_SHELLS = 128;
const MAX_ROCKET_DARTS = 512;
const MAX_CRATERS_PER_FRAME = 6;
const GHOST_ICON_SLATE = new THREE.Color(0x88a4c0);

function getUnitWeaponRange(kind: UnitKind): number {
  switch (kind) {
    case UnitKind.Infantry:
      return 16.0;
    case UnitKind.Tank:
      return 54.0;
    case UnitKind.Helicopter:
      return 21.0;
    case UnitKind.Engineer:
    default:
      return 0;
  }
}

/**
 * Low-Poly 3D Isometric WebGL2 Renderer using Three.js `InstancedMesh`,
 * draped Fog of War overlay, GPU instanced HP/progress bars, explosion VFX,
 * team pings/drawings, and single-draw-call Tactical Icon billboards.
 *
 * Strictly zero per-frame JS object allocations inside `render()`.
 */
export class SceneRenderer {
  public readonly renderer: THREE.WebGLRenderer;
  public readonly gpuTimer: GpuFrameTimer;
  public readonly scene: THREE.Scene;
  public readonly isoCamera: StrategicIsoCamera;
  public readonly vfx: VfxLayer;
  public readonly fowGhosts = new FowGhostTracker();
  public fowOverlay: FowOverlay;
  public omniscientView = false;
  public activeOrderLineCount = 0;
  public activeRangeCircleCount = 0;
  public activeTankShellCount = 0;
  public activeArtilleryShellCount = 0;
  public activeSmokeShellCount = 0;
  public activeRocketCount = 0;
  public getControlGroupForEntity: ((entityId: number) => number) | null = null;
  public onTacticalAlert: ((x: number, z: number, alertKind: number) => void) | null = null;
  public sfx: SfxEngine | null = null;

  private readonly sim: SimBridge;
  private readonly geos: LowPolyGeometrySet;

  // Unit instanced meshes
  private readonly engineerMesh: THREE.InstancedMesh;
  private readonly infantryMesh: THREE.InstancedMesh;
  private readonly sandbagMesh: THREE.InstancedMesh;
  private readonly tankHullMesh: THREE.InstancedMesh;
  private readonly tankTurretMesh: THREE.InstancedMesh;
  private readonly heliBodyMesh: THREE.InstancedMesh;
  private readonly heliRotorMesh: THREE.InstancedMesh;
  private readonly heliTailRotorMesh: THREE.InstancedMesh;
  private readonly heliShadowMesh: THREE.InstancedMesh;
  private readonly heliAmmoPodsMesh: THREE.InstancedMesh;
  private readonly heliEmptyBeaconMesh: THREE.InstancedMesh;

  // Building & scrap instanced meshes
  private readonly barracksMesh: THREE.InstancedMesh;
  private readonly factoryMesh: THREE.InstancedMesh;
  private readonly helipadMesh: THREE.InstancedMesh;
  private readonly civSmallMesh: THREE.InstancedMesh;
  private readonly civLargeMesh: THREE.InstancedMesh;
  private readonly oilDerrickMesh: THREE.InstancedMesh;
  private readonly oilPumpjackMesh: THREE.InstancedMesh;
  private readonly ruinedRubbleMesh: THREE.InstancedMesh;
  private readonly garrisonFlagMesh: THREE.InstancedMesh;
  private readonly scrapMesh: THREE.InstancedMesh;

  // Selection rings (tactical 3D units & buildings), multi-player "your unit" gold accent rings,
  // Engineer Auto-Repair / Auto-Scrap range rings, and 2-pass GPU Stencil firing-range circles
  private readonly selectionRingMesh: THREE.InstancedMesh;
  private readonly ownUnitRingMesh: THREE.InstancedMesh;
  private readonly autoRangeRingMesh: THREE.InstancedMesh;
  private readonly rangeMaskMesh: THREE.InstancedMesh;
  private readonly rangeRingMesh: THREE.InstancedMesh;
  private readonly maxAutoRangeRings = 64;

  // Terrain group, directional shadow light & procedural texture suite
  private readonly sunLight: THREE.DirectionalLight;
  private readonly textures: ProceduralTextureSuite;
  private terrainVisuals: TerrainVisuals;

  // 3D world groups & materials for smooth continuous strategic-zoom cross-fade
  private readonly units3DGroup = new THREE.Group();
  private readonly ghostUnits3DGroup = new THREE.Group();
  private readonly buildings3DGroup = new THREE.Group();
  private readonly unitMat: THREE.MeshPhongMaterial;
  private readonly ghostUnitMat: THREE.MeshLambertMaterial;
  private readonly ghostWorldOpacityUniform = { value: 1.0 };
  private readonly neutralMat: THREE.MeshPhongMaterial;
  private readonly civMat: THREE.MeshPhongMaterial;
  private readonly shadowMat: THREE.MeshBasicMaterial;
  private readonly ammoMat: THREE.MeshBasicMaterial;
  private readonly selRingMat: THREE.MeshBasicMaterial;
  private readonly ownRingMat: THREE.MeshBasicMaterial;
  private readonly autoRingMat: THREE.MeshBasicMaterial;
  private readonly rangeRingMat: THREE.MeshBasicMaterial;

  // FoW last-seen translucent 3D ghost unit pools + per-instance fade alpha attributes
  private readonly ghostEngineerMesh: THREE.InstancedMesh;
  private readonly ghostInfantryMesh: THREE.InstancedMesh;
  private readonly ghostSandbagMesh: THREE.InstancedMesh;
  private readonly ghostTankHullMesh: THREE.InstancedMesh;
  private readonly ghostTankTurretMesh: THREE.InstancedMesh;
  private readonly ghostHeliBodyMesh: THREE.InstancedMesh;
  private readonly ghostHeliRotorMesh: THREE.InstancedMesh;
  private readonly ghostEngAlpha: THREE.InstancedBufferAttribute;
  private readonly ghostInfAlpha: THREE.InstancedBufferAttribute;
  private readonly ghostSandbagAlpha: THREE.InstancedBufferAttribute;
  private readonly ghostTankHullAlpha: THREE.InstancedBufferAttribute;
  private readonly ghostTankTurretAlpha: THREE.InstancedBufferAttribute;
  private readonly ghostHeliBodyAlpha: THREE.InstancedBufferAttribute;
  private readonly ghostHeliRotorAlpha: THREE.InstancedBufferAttribute;

  // Single-draw-call GPU Instanced Tactical Icon Billboards
  private readonly iconMesh: THREE.Mesh;
  private readonly iconGeo: THREE.InstancedBufferGeometry;
  private readonly iconMat: THREE.ShaderMaterial;
  private readonly iconPosBuf = new Float32Array(MAX_ICONS * 3);
  private readonly iconColorBuf = new Float32Array(MAX_ICONS * 3);
  private readonly iconMetaBuf = new Float32Array(MAX_ICONS * 3); // [iconIndex, worldSize, alphaScale]
  private readonly iconPosAttr: THREE.InstancedBufferAttribute;
  private readonly iconColorAttr: THREE.InstancedBufferAttribute;
  private readonly iconMetaAttr: THREE.InstancedBufferAttribute;

  // Dynamic projectile tracers (LineSegments) + 3D Heavy Tank Shells, Artillery Shells & Rocket Darts
  private readonly tracerPositions = new Float32Array(MAX_PROJECTILES * 6);
  private readonly tracerColors = new Float32Array(MAX_PROJECTILES * 6);
  private readonly tracerGeo: THREE.BufferGeometry;
  private readonly tracerLines: THREE.LineSegments;
  private readonly tankShellMesh: THREE.InstancedMesh;
  private readonly artilleryShellMesh: THREE.InstancedMesh;
  private readonly smokeShellMesh: THREE.InstancedMesh;
  private readonly rocketDartMesh: THREE.InstancedMesh;

  // Dynamic selected-unit queued order chain lines (vertex-colored) + waypoint nodes
  private readonly orderPositions = new Float32Array(MAX_ORDER_VERTS * 3);
  private readonly orderColors = new Float32Array(MAX_ORDER_VERTS * 3);
  private readonly orderGeo: THREE.BufferGeometry;
  private readonly orderLines: THREE.LineSegments;
  private readonly orderNodeMesh: THREE.InstancedMesh;

  // Faint translucent 6-tile same-team keep-out perimeter outlines shown during Engineer build placement
  private readonly keepoutPositions = new Float32Array(MAX_KEEPOUT_VERTS * 3);
  private readonly keepoutGeo: THREE.BufferGeometry;
  private readonly keepoutLines: THREE.LineSegments;

  // Formation drag preview visuals (facing-direction arrow shaft + arrowhead + live slot dots)
  private readonly formationLinePositions = new Float32Array(6);
  private readonly formationLineGeo: THREE.BufferGeometry;
  private readonly formationLine: THREE.Line;
  private readonly formationArrowMesh: THREE.Mesh;
  private readonly formationDotsMesh: THREE.InstancedMesh;
  private readonly maxFormationDots = 128;

  // Pre-allocated scratch math objects (zero GC per frame)
  private readonly m4 = new THREE.Matrix4();
  private readonly pos3 = new THREE.Vector3();
  private readonly quat = new THREE.Quaternion();
  private readonly scale3 = new THREE.Vector3();
  private readonly euler = new THREE.Euler(0, 0, 0, 'YXZ');
  private readonly colorScratch = new THREE.Color();
  private readonly camRight = new THREE.Vector3();
  private readonly camUp = new THREE.Vector3();
  private readonly zAxis = new THREE.Vector3(0, 0, 1);
  private readonly dirScratch = new THREE.Vector3();
  private readonly sunForward = new THREE.Vector3(64, -96, 42).normalize();
  private readonly sunRight = new THREE.Vector3();
  private readonly sunUp = new THREE.Vector3();

  // Pre-allocated animation & persistent rubble tracking (zero GC per frame)
  private readonly tankRecoil = new Float32Array(8192);
  private readonly tankWasShooting = new Uint8Array(8192);
  private readonly trackedBuildings = new Map<
    number,
    {
      x: number;
      y: number;
      z: number;
      kind: BuildingKind;
      fpX: number;
      seenFrame: number;
      /** Whether the building was in live vision the last time it was present. */
      inLiveVision: boolean;
      burningSeeded: boolean;
    }
  >();
  private readonly oilDerrickOwners = new Map<number, number>();
  private elapsedSec = 0;
  private frameCounter = 0;
  private lastFxTick = -1;
  private suppressVfxFrames = 0;
  private lastShadowUpdateSec = -1;
  private lastShadowX = Number.NaN;
  private lastShadowZ = Number.NaN;
  private lastShadowsActive = false;
  private cratersSpawnedThisFrame = 0;

  constructor(canvas: HTMLCanvasElement, sim: SimBridge) {
    this.sim = sim;

    const nativeDpr = window.devicePixelRatio || 1;
    // Cap pixelRatio at 1.5 to keep fragment fillrate bounded on HiDPI integrated laptop GPUs,
    // while always keeping hardware MSAA enabled (1.5x alone still shows jagged polygon edges,
    // especially when upscaled onto 2x panels).
    const pixelRatio = Math.min(nativeDpr, 1.5);

    this.renderer = new THREE.WebGLRenderer({
      canvas,
      antialias: true,
      stencil: true,
      powerPreference: 'high-performance',
      alpha: false,
    });
    this.renderer.setPixelRatio(pixelRatio);
    this.renderer.setSize(window.innerWidth, window.innerHeight, false);
    this.renderer.outputColorSpace = THREE.SRGBColorSpace;
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 1.08;
    this.renderer.shadowMap.enabled = true;
    // 4-tap PCFShadowMap + 60Hz shadow updates when stationary cuts iGPU shadow & L2 cache load dramatically
    this.renderer.shadowMap.type = THREE.PCFShadowMap;
    this.renderer.shadowMap.autoUpdate = false;
    this.renderer.shadowMap.needsUpdate = true;
    this.gpuTimer = new GpuFrameTimer(this.renderer);

    // Instrument directional shadow map pass when GPU timer queries are supported
    if (this.gpuTimer.supported) {
      const shadowMap = this.renderer.shadowMap;
      const origShadowRender = shadowMap.render.bind(shadowMap);
      shadowMap.render = (lights: THREE.Light[], scene: THREE.Scene, camera: THREE.Camera) => {
        if (shadowMap.enabled && (shadowMap.autoUpdate || shadowMap.needsUpdate) && lights.length > 0) {
          this.gpuTimer.beginPass('shadow');
          origShadowRender(lights, scene, camera);
          this.gpuTimer.endPass('shadow');
        } else {
          origShadowRender(lights, scene, camera);
        }
      };
    }

    this.scene = new THREE.Scene();
    this.scene.background = new THREE.Color(0x0d1520);

    const mapW = sim.getMapWidth();
    const mapH = sim.getMapHeight();
    this.isoCamera = new StrategicIsoCamera(mapW, mapH, window.innerWidth, window.innerHeight);

    // Classic Red Alert 2 daylight lighting + unified SE directional cast shadows
    const hemi = new THREE.HemisphereLight(0xdcedff, 0x374736, 0.92);
    this.scene.add(hemi);

    this.sunLight = new THREE.DirectionalLight(0xfff3d8, 1.68);
    this.sunLight.position.set(60, 96, 86);
    this.sunLight.castShadow = true;
    // 1024x1024 shadow map fits cleanly inside iGPU L2 cache (4x smaller than 2048x2048)
    this.sunLight.shadow.mapSize.set(1024, 1024);
    this.sunLight.shadow.camera.near = 10;
    this.sunLight.shadow.camera.far = 480;
    this.sunLight.shadow.bias = -0.0005;
    this.sunLight.shadow.normalBias = 0.045;
    this.scene.add(this.sunLight);
    this.scene.add(this.sunLight.target);
    this.sunRight.crossVectors(this.sunForward, THREE.Object3D.DEFAULT_UP).normalize();
    this.sunUp.crossVectors(this.sunRight, this.sunForward).normalize();

    // Soft SE sky-bounce fill light so camera-facing building facades stay warm & readable
    // while preserving crisp NW -> SE directional cast shadows!
    const rim = new THREE.DirectionalLight(0xd6e6ff, 0.52);
    rim.position.set(110, 82, 105);
    this.scene.add(rim);

    // Procedural low-poly geometries + seamless 512x512 procedural albedo/normal textures
    this.geos = createLowPolyGeometries();
    this.textures = createProceduralTextureSuite(this.renderer.capabilities.getMaxAnisotropy());

    // Smooth RA2+ splatted terrain + SDF deep-navy river + 0°/±45°/90° vector roads & 3D bridges + mixed foliage
    this.terrainVisuals = buildTerrainVisuals(
      mapW,
      mapH,
      sim.views.terrainHeights,
      sim.views.terrainTypes,
      sim.views.riverSdf,
      sim.getMapFeatures(),
      this.textures,
      this.geos.tree
    );
    this.scene.add(this.terrainVisuals.group);

    // Draped Fog of War overlay
    this.fowOverlay = new FowOverlay(mapW, mapH, sim.views.terrainHeights);
    this.scene.add(this.fowOverlay.mesh);
    this.attachGpuPassHooks();

    // VFX & Tactical Overlay layer (HP bars, explosions, textured craters, rubble, tread tracks, pings)
    this.vfx = new VfxLayer(this.geos, this.textures.craterDecal);
    this.scene.add(this.vfx.group);

    // 75/25 Team-Color Masked Phong Material (neutral brushed steel/concrete + 25% vivid team trim + neutral specular shine!)
    const unitMat = new THREE.MeshPhongMaterial({
      vertexColors: true,
      shininess: 46,
      specular: new THREE.Color(0x7c828a),
    });
    this.unitMat = unitMat;
    unitMat.onBeforeCompile = (shader) => {
      shader.vertexShader = shader.vertexShader
        .replace(
          '#include <common>',
          `#include <common>
attribute float aTeamMask;`
        )
        .replace(
          '#include <color_vertex>',
          `#if defined( USE_COLOR_ALPHA )
  vColor = vec4( 1.0 );
#elif defined( USE_COLOR ) || defined( USE_INSTANCING_COLOR )
  vColor = vec3( 1.0 );
#endif
#ifdef USE_COLOR
  vColor *= color;
#endif
#ifdef USE_INSTANCING_COLOR
  vColor.xyz *= mix( vec3( 1.0 ), instanceColor.xyz, aTeamMask );
#endif`
        );
    };
    unitMat.customProgramCacheKey = () => 'ochre-ra2-team-mask-v1';

    const neutralMat = new THREE.MeshPhongMaterial({
      vertexColors: true,
      shininess: 22,
      specular: new THREE.Color(0x3b4450),
    });
    this.neutralMat = neutralMat;
    // Dedicated civilian building material (always uses instanceColor; never shares neutralMat with
    // non-instanceColor meshes so Three.js never thrashes USE_INSTANCING_COLOR across draw calls!)
    const civMat = new THREE.MeshPhongMaterial({
      vertexColors: true,
      shininess: 18,
      specular: new THREE.Color(0x3b4450),
    });
    this.civMat = civMat;
    const shadowMat = new THREE.MeshBasicMaterial({
      color: 0x05090e,
      transparent: true,
      opacity: 0.44,
      depthWrite: false,
    });
    this.shadowMat = shadowMat;
    const ammoMat = new THREE.MeshBasicMaterial({ vertexColors: true });
    this.ammoMat = ammoMat;
    const selRingMat = new THREE.MeshBasicMaterial({
      color: SELECTION_COLOR,
      side: THREE.DoubleSide,
      transparent: true,
      opacity: 0.92,
      depthWrite: false,
      depthTest: true,
      polygonOffset: true,
      polygonOffsetFactor: -7,
      polygonOffsetUnits: -7,
    });
    this.selRingMat = selRingMat;

    const makeInst = (
      geo: THREE.BufferGeometry,
      mat: THREE.Material,
      cap: number,
      castShadow = false,
      receiveShadow = false,
      initWhiteColor = false
    ) => {
      const m = new THREE.InstancedMesh(geo, mat, cap);
      m.count = 0;
      m.frustumCulled = false;
      m.castShadow = castShadow;
      m.receiveShadow = receiveShadow;
      m.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
      if (initWhiteColor) {
        const white = new THREE.Color(0xffffff);
        for (let i = 0; i < cap; i++) {
          m.setColorAt(i, white);
        }
        if (m.instanceColor) {
          m.instanceColor.setUsage(THREE.DynamicDrawUsage);
          m.instanceColor.needsUpdate = true;
        }
      }
      return m;
    };

    // Unit InstancedMeshes (all 3D units cast crisp unified directional shadows!)
    this.engineerMesh = makeInst(this.geos.engineer, unitMat, 1024, true, false, true);
    this.infantryMesh = makeInst(this.geos.infantry, unitMat, 2500, true, false, true);
    this.sandbagMesh = makeInst(this.geos.sandbagRing, neutralMat, 2500, true, true);
    this.tankHullMesh = makeInst(this.geos.tankHull, unitMat, 1600, true, true, true);
    this.tankTurretMesh = makeInst(this.geos.tankTurret, unitMat, 1600, true, true, true);
    this.heliBodyMesh = makeInst(this.geos.heliBody, unitMat, 1024, true, false, true);
    this.heliRotorMesh = makeInst(this.geos.heliRotor, neutralMat, 1024, true, false);
    this.heliTailRotorMesh = makeInst(this.geos.heliTailRotor, neutralMat, 1024, false, false);
    this.heliShadowMesh = makeInst(this.geos.heliShadow, shadowMat, 1, false, false);
    this.heliAmmoPodsMesh = makeInst(this.geos.heliAmmoPods, ammoMat, 1, false, false);
    this.heliEmptyBeaconMesh = makeInst(this.geos.heliEmptyBeacon, ammoMat, 1, false, false);
    this.selectionRingMesh = makeInst(this.geos.selectionRing, selRingMat, MAX_UNITS + 64, false, false);
    this.selectionRingMesh.renderOrder = 14;

    // Subtle warm-gold ground accent ring distinguishing YOUR OWN units from allied teammates in multi-player teams
    const ownRingGeo = new THREE.RingGeometry(0.86, 1.02, 24);
    ownRingGeo.rotateX(-Math.PI * 0.5);
    const ownRingMat = new THREE.MeshBasicMaterial({
      color: 0xffe066,
      side: THREE.DoubleSide,
      transparent: true,
      opacity: 0.48,
      depthWrite: false,
      depthTest: true,
      polygonOffset: true,
      polygonOffsetFactor: -6,
      polygonOffsetUnits: -6,
    });
    this.ownRingMat = ownRingMat;
    this.ownUnitRingMesh = makeInst(ownRingGeo, ownRingMat, MAX_UNITS, false, false);
    this.ownUnitRingMesh.renderOrder = 13;

    // 2-Pass GPU Stencil Mask Firing-Range Circles for selected armed units (exact outer union boundary ONLY!)
    const rangeDiskGeo = new THREE.CircleGeometry(1.0, 72);
    rangeDiskGeo.rotateX(-Math.PI * 0.5);
    const rangeMaskMat = new THREE.MeshBasicMaterial({
      color: 0xffffff,
      side: THREE.DoubleSide,
      transparent: true,
      colorWrite: false,
      depthWrite: false,
      depthTest: false,
      stencilWrite: true,
      stencilFunc: THREE.AlwaysStencilFunc,
      stencilRef: 1,
      stencilFail: THREE.KeepStencilOp,
      stencilZFail: THREE.KeepStencilOp,
      stencilZPass: THREE.ReplaceStencilOp,
    });
    this.rangeMaskMesh = makeInst(rangeDiskGeo, rangeMaskMat, MAX_RANGE_CIRCLES, false, false);
    this.rangeMaskMesh.renderOrder = 12;
    this.rangeMaskMesh.visible = false;

    const rangeRingMat = new THREE.MeshBasicMaterial({
      color: 0xf1f5f9,
      side: THREE.DoubleSide,
      transparent: true,
      opacity: 0.3,
      depthWrite: false,
      depthTest: false,
      stencilWrite: true,
      stencilFunc: THREE.NotEqualStencilFunc,
      stencilRef: 1,
      stencilFail: THREE.KeepStencilOp,
      stencilZFail: THREE.KeepStencilOp,
      stencilZPass: THREE.ReplaceStencilOp,
    });
    this.rangeRingMat = rangeRingMat;
    this.rangeRingMesh = makeInst(rangeDiskGeo, rangeRingMat, MAX_RANGE_CIRCLES, false, false);
    this.rangeRingMesh.renderOrder = 13;
    this.rangeRingMesh.visible = false;
    this.scene.add(this.rangeMaskMesh, this.rangeRingMesh);

    const autoRingGeo = new THREE.RingGeometry(0.984, 1.0, 72);
    autoRingGeo.rotateX(-Math.PI * 0.5);
    const autoRingMat = new THREE.MeshBasicMaterial({
      color: 0xffffff,
      side: THREE.DoubleSide,
      transparent: true,
      opacity: 0.56,
      depthWrite: false,
      depthTest: true,
      polygonOffset: true,
      polygonOffsetFactor: -8,
      polygonOffsetUnits: -8,
    });
    this.autoRingMat = autoRingMat;
    this.autoRangeRingMesh = makeInst(
      autoRingGeo,
      autoRingMat,
      this.maxAutoRangeRings,
      false,
      false,
      true
    );
    this.autoRangeRingMesh.renderOrder = 13;

    this.units3DGroup.add(
      this.engineerMesh,
      this.infantryMesh,
      this.sandbagMesh,
      this.tankHullMesh,
      this.tankTurretMesh,
      this.heliBodyMesh,
      this.heliRotorMesh,
      this.heliTailRotorMesh,
      this.heliShadowMesh,
      this.heliAmmoPodsMesh,
      this.heliEmptyBeaconMesh,
      this.selectionRingMesh,
      this.ownUnitRingMesh,
      this.autoRangeRingMesh
    );
    this.scene.add(this.units3DGroup);

    // Translucent cool-desaturated FoW Last-Seen Ghost Unit material (per-instance opacity fade 0.58 -> 0.20)
    const ghostUnitMat = new THREE.MeshLambertMaterial({
      vertexColors: true,
      transparent: true,
      opacity: 1.0,
      depthWrite: false,
    });
    this.ghostUnitMat = ghostUnitMat;
    ghostUnitMat.onBeforeCompile = (shader) => {
      shader.uniforms.uGhostWorldOpacity = this.ghostWorldOpacityUniform;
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
    ghostUnitMat.customProgramCacheKey = () => 'ochre-fow-ghost-unit-v1';

    const makeGhostInst = (
      srcGeo: THREE.BufferGeometry,
      cap: number
    ): { mesh: THREE.InstancedMesh; alphaAttr: THREE.InstancedBufferAttribute } => {
      const geo = new THREE.BufferGeometry();
      if (srcGeo.index) geo.setIndex(srcGeo.index);
      for (const name of Object.keys(srcGeo.attributes)) {
        geo.setAttribute(name, srcGeo.attributes[name]);
      }
      const alphaAttr = new THREE.InstancedBufferAttribute(new Float32Array(cap), 1);
      alphaAttr.setUsage(THREE.DynamicDrawUsage);
      geo.setAttribute('aGhostAlpha', alphaAttr);
      const m = makeInst(geo, ghostUnitMat, cap, false, false, true);
      m.renderOrder = 11;
      return { mesh: m, alphaAttr };
    };

    const gEng = makeGhostInst(this.geos.engineer, MAX_GHOSTS_PER_KIND);
    const gInf = makeGhostInst(this.geos.infantry, MAX_GHOSTS_PER_KIND);
    const gSb = makeGhostInst(this.geos.sandbagRing, MAX_GHOSTS_PER_KIND);
    const gTH = makeGhostInst(this.geos.tankHull, MAX_GHOSTS_PER_KIND);
    const gTT = makeGhostInst(this.geos.tankTurret, MAX_GHOSTS_PER_KIND);
    const gHB = makeGhostInst(this.geos.heliBody, MAX_GHOSTS_PER_KIND);
    const gHR = makeGhostInst(this.geos.heliRotor, MAX_GHOSTS_PER_KIND);
    this.ghostEngineerMesh = gEng.mesh;
    this.ghostEngAlpha = gEng.alphaAttr;
    this.ghostInfantryMesh = gInf.mesh;
    this.ghostInfAlpha = gInf.alphaAttr;
    this.ghostSandbagMesh = gSb.mesh;
    this.ghostSandbagAlpha = gSb.alphaAttr;
    this.ghostTankHullMesh = gTH.mesh;
    this.ghostTankHullAlpha = gTH.alphaAttr;
    this.ghostTankTurretMesh = gTT.mesh;
    this.ghostTankTurretAlpha = gTT.alphaAttr;
    this.ghostHeliBodyMesh = gHB.mesh;
    this.ghostHeliBodyAlpha = gHB.alphaAttr;
    this.ghostHeliRotorMesh = gHR.mesh;
    this.ghostHeliRotorAlpha = gHR.alphaAttr;

    this.ghostUnits3DGroup.add(
      this.ghostEngineerMesh,
      this.ghostInfantryMesh,
      this.ghostSandbagMesh,
      this.ghostTankHullMesh,
      this.ghostTankTurretMesh,
      this.ghostHeliBodyMesh,
      this.ghostHeliRotorMesh
    );
    this.scene.add(this.ghostUnits3DGroup);

    // Building & Scrap InstancedMeshes (buildings cast & receive crisp unified shadows!)
    this.barracksMesh = makeInst(this.geos.barracks, unitMat, 256, true, true, true);
    this.factoryMesh = makeInst(this.geos.factory, unitMat, 256, true, true, true);
    this.helipadMesh = makeInst(this.geos.helipad, unitMat, 256, true, true, true);
    this.civSmallMesh = makeInst(this.geos.civilianSmall, civMat, 512, true, true, true);
    this.civLargeMesh = makeInst(this.geos.civilianLarge, civMat, 512, true, true, true);
    this.oilDerrickMesh = makeInst(this.geos.oilDerrick, unitMat, 64, true, true, true);
    this.oilPumpjackMesh = makeInst(this.geos.oilPumpjackBeam, unitMat, 64, true, true, true);
    this.ruinedRubbleMesh = makeInst(this.geos.rubblePile, neutralMat, 256, true, true);
    this.garrisonFlagMesh = makeInst(this.geos.garrisonFlag, unitMat, 512, true, false, true);
    this.scrapMesh = makeInst(this.geos.scrap, neutralMat, MAX_SCRAP, true, false);

    this.buildings3DGroup.add(
      this.barracksMesh,
      this.factoryMesh,
      this.helipadMesh,
      this.civSmallMesh,
      this.civLargeMesh,
      this.oilDerrickMesh,
      this.oilPumpjackMesh,
      this.ruinedRubbleMesh,
      this.garrisonFlagMesh,
      this.scrapMesh
    );
    this.scene.add(this.buildings3DGroup);

    // GPU Instanced Tactical Icon Billboard layer (1 draw call for all 2,000+ icons!)
    const baseQuad = new THREE.PlaneGeometry(1, 1);
    this.iconGeo = new THREE.InstancedBufferGeometry();
    this.iconGeo.index = baseQuad.index;
    this.iconGeo.attributes.position = baseQuad.attributes.position;
    this.iconGeo.attributes.uv = baseQuad.attributes.uv;

    this.iconPosAttr = new THREE.InstancedBufferAttribute(this.iconPosBuf, 3);
    this.iconPosAttr.setUsage(THREE.DynamicDrawUsage);
    this.iconColorAttr = new THREE.InstancedBufferAttribute(this.iconColorBuf, 3);
    this.iconColorAttr.setUsage(THREE.DynamicDrawUsage);
    this.iconMetaAttr = new THREE.InstancedBufferAttribute(this.iconMetaBuf, 3);
    this.iconMetaAttr.setUsage(THREE.DynamicDrawUsage);

    this.iconGeo.setAttribute('aWorldPos', this.iconPosAttr);
    this.iconGeo.setAttribute('aColor', this.iconColorAttr);
    this.iconGeo.setAttribute('aMeta', this.iconMetaAttr);
    this.iconGeo.instanceCount = 0;

    const atlasTex = createTacticalIconAtlas();
    this.iconMat = new THREE.ShaderMaterial({
      uniforms: {
        uAtlas: { value: atlasTex },
        uGrid: { value: ATLAS_GRID },
        uOpacity: { value: 0.0 },
        uCamRight: { value: new THREE.Vector3(1, 0, 0) },
        uCamUp: { value: new THREE.Vector3(0, 1, 0) },
      },
      vertexShader: /* glsl */ `
        attribute vec3 aWorldPos;
        attribute vec3 aColor;
        attribute vec3 aMeta;

        uniform float uGrid;
        uniform vec3 uCamRight;
        uniform vec3 uCamUp;

        varying vec2 vUv;
        varying vec3 vColor;
        varying float vAlpha;

        void main() {
          float idx = floor(aMeta.x + 0.5);
          float col = mod(idx, uGrid);
          float row = floor(idx / uGrid);
          float cell = 1.0 / uGrid;

          vUv = vec2(
            (col + uv.x) * cell,
            1.0 - (row + 1.0 - uv.y) * cell
          );
          vColor = aColor;
          vAlpha = aMeta.z;

          vec3 worldPos = aWorldPos
            + uCamRight * (position.x * aMeta.y)
            + uCamUp * (position.y * aMeta.y);
          gl_Position = projectionMatrix * viewMatrix * vec4(worldPos, 1.0);
        }
      `,
      fragmentShader: /* glsl */ `
        uniform sampler2D uAtlas;
        uniform float uOpacity;

        varying vec2 vUv;
        varying vec3 vColor;
        varying float vAlpha;

        void main() {
          vec4 tex = texture2D(uAtlas, vUv);
          if (tex.a < 0.08) discard;
          vec3 rgb = tex.rgb * vColor;
          gl_FragColor = vec4(rgb, tex.a * uOpacity * vAlpha);
        }
      `,
      transparent: true,
      depthTest: false,
      depthWrite: false,
    });

    this.iconMesh = new THREE.Mesh(this.iconGeo, this.iconMat);
    this.iconMesh.frustumCulled = false;
    this.iconMesh.renderOrder = 20;
    this.scene.add(this.iconMesh);

    // Ballistic tracers / shells
    this.tracerGeo = new THREE.BufferGeometry();
    const tracerPosAttr = new THREE.BufferAttribute(this.tracerPositions, 3);
    tracerPosAttr.setUsage(THREE.DynamicDrawUsage);
    const tracerColAttr = new THREE.BufferAttribute(this.tracerColors, 3);
    tracerColAttr.setUsage(THREE.DynamicDrawUsage);
    this.tracerGeo.setAttribute('position', tracerPosAttr);
    this.tracerGeo.setAttribute('color', tracerColAttr);
    this.tracerGeo.setDrawRange(0, 0);
    this.tracerLines = new THREE.LineSegments(
      this.tracerGeo,
      new THREE.LineBasicMaterial({
        vertexColors: true,
        transparent: true,
        opacity: 0.9,
      })
    );
    this.tracerLines.frustumCulled = false;
    this.tracerLines.renderOrder = 10;
    this.scene.add(this.tracerLines);

    // Bold 3D Instanced Heavy Tank Shells, Incoming Artillery Shells & Fiery Rocket Darts
    const ordnanceMat = new THREE.MeshBasicMaterial({ vertexColors: true });
    this.tankShellMesh = makeInst(this.geos.tankShell, ordnanceMat, MAX_HEAVY_SHELLS, false, false);
    this.tankShellMesh.renderOrder = 17;
    this.artilleryShellMesh = makeInst(
      this.geos.artilleryShell,
      ordnanceMat,
      MAX_ARTILLERY_SHELLS,
      false,
      false
    );
    this.artilleryShellMesh.renderOrder = 18;
    this.smokeShellMesh = makeInst(
      this.geos.smokeShell,
      ordnanceMat,
      MAX_ARTILLERY_SHELLS,
      false,
      false
    );
    this.smokeShellMesh.renderOrder = 18;
    this.rocketDartMesh = makeInst(this.geos.rocketDart, ordnanceMat, MAX_ROCKET_DARTS, false, false);
    this.rocketDartMesh.renderOrder = 17;
    this.scene.add(
      this.tankShellMesh,
      this.artilleryShellMesh,
      this.smokeShellMesh,
      this.rocketDartMesh
    );

    // Selected unit multi-hop queued order chains (vertex-colored lines + crisp waypoint diamond nodes)
    this.orderGeo = new THREE.BufferGeometry();
    const orderPosAttr = new THREE.BufferAttribute(this.orderPositions, 3);
    orderPosAttr.setUsage(THREE.DynamicDrawUsage);
    const orderColAttr = new THREE.BufferAttribute(this.orderColors, 3);
    orderColAttr.setUsage(THREE.DynamicDrawUsage);
    this.orderGeo.setAttribute('position', orderPosAttr);
    this.orderGeo.setAttribute('color', orderColAttr);
    this.orderGeo.setDrawRange(0, 0);
    this.orderLines = new THREE.LineSegments(
      this.orderGeo,
      new THREE.LineBasicMaterial({
        vertexColors: true,
        transparent: true,
        opacity: 0.84,
        depthWrite: false,
        polygonOffset: true,
        polygonOffsetFactor: -8,
        polygonOffsetUnits: -8,
      })
    );
    this.orderLines.frustumCulled = false;
    this.orderLines.renderOrder = 14;
    this.scene.add(this.orderLines);

    // Subtle translucent 6-tile same-team keep-out outlines shown while Engineer build placement is active
    this.keepoutGeo = new THREE.BufferGeometry();
    const keepoutPosAttr = new THREE.BufferAttribute(this.keepoutPositions, 3);
    keepoutPosAttr.setUsage(THREE.DynamicDrawUsage);
    this.keepoutGeo.setAttribute('position', keepoutPosAttr);
    this.keepoutGeo.setDrawRange(0, 0);
    this.keepoutLines = new THREE.LineSegments(
      this.keepoutGeo,
      new THREE.LineBasicMaterial({
        color: 0xffb703,
        transparent: true,
        opacity: 0.38,
        depthWrite: false,
        polygonOffset: true,
        polygonOffsetFactor: -7,
        polygonOffsetUnits: -7,
      })
    );
    this.keepoutLines.visible = false;
    this.keepoutLines.frustumCulled = false;
    this.keepoutLines.renderOrder = 13;
    this.scene.add(this.keepoutLines);

    const orderNodeGeo = new THREE.CircleGeometry(0.46, 4);
    orderNodeGeo.rotateX(-Math.PI * 0.5);
    this.orderNodeMesh = makeInst(
      orderNodeGeo,
      new THREE.MeshBasicMaterial({
        color: 0xffffff,
        side: THREE.DoubleSide,
        transparent: true,
        opacity: 0.9,
        depthWrite: false,
        polygonOffset: true,
        polygonOffsetFactor: -7,
        polygonOffsetUnits: -7,
      }),
      MAX_ORDER_NODES,
      false,
      false,
      true
    );
    this.orderNodeMesh.renderOrder = 15;
    this.scene.add(this.orderNodeMesh);

    // Right-drag reversed-axis formation facing arrow (shaft + arrowhead) + live slot dots.
    // All 3 MUST be `transparent: true` + `depthTest: false` + `renderOrder = 25` so Three.js
    // sorts them in the transparent queue cleanly ABOVE `FowOverlay` (`renderOrder = 8`)!
    this.formationLineGeo = new THREE.BufferGeometry();
    this.formationLineGeo.setAttribute(
      'position',
      new THREE.BufferAttribute(this.formationLinePositions, 3)
    );
    this.formationLine = new THREE.Line(
      this.formationLineGeo,
      new THREE.LineBasicMaterial({
        color: 0x52ffa0,
        transparent: true,
        opacity: 0.96,
        depthTest: false,
        depthWrite: false,
      })
    );
    this.formationLine.visible = false;
    this.formationLine.frustumCulled = false;
    this.formationLine.renderOrder = 25;
    this.scene.add(this.formationLine);

    const arrowShape = new THREE.Shape();
    arrowShape.moveTo(0, 1.35);
    arrowShape.lineTo(-0.82, -0.75);
    arrowShape.lineTo(0, -0.35);
    arrowShape.lineTo(0.82, -0.75);
    arrowShape.closePath();
    const arrowGeo = new THREE.ShapeGeometry(arrowShape);
    arrowGeo.rotateX(-Math.PI * 0.5);
    // Shape tip originally along +Y -> after rotateX(-PI/2) tip points along -Z; rotateY(PI) so tip aligns with +Z!
    arrowGeo.rotateY(Math.PI);
    this.formationArrowMesh = new THREE.Mesh(
      arrowGeo,
      new THREE.MeshBasicMaterial({
        color: 0x52ffa0,
        side: THREE.DoubleSide,
        depthTest: false,
        depthWrite: false,
        transparent: true,
        opacity: 0.96,
      })
    );
    this.formationArrowMesh.visible = false;
    this.formationArrowMesh.frustumCulled = false;
    this.formationArrowMesh.renderOrder = 25;
    this.scene.add(this.formationArrowMesh);

    const dotGeo = new THREE.CircleGeometry(0.62, 10);
    dotGeo.rotateX(-Math.PI * 0.5);
    this.formationDotsMesh = makeInst(
      dotGeo,
      new THREE.MeshBasicMaterial({
        color: 0x52ffa0,
        side: THREE.DoubleSide,
        transparent: true,
        opacity: 0.95,
        depthTest: false,
        depthWrite: false,
      }),
      this.maxFormationDots
    );
    this.formationDotsMesh.renderOrder = 25;
    this.scene.add(this.formationDotsMesh);
  }

  /**
   * Rebuilds static terrain mesh & Fog of War draped geometry when map changes
   * (e.g. starting a new skirmish seed, connecting to multiplayer, or loading replay).
   */
  public rebuildTerrain(): void {
    this.scene.remove(this.terrainVisuals.group);
    this.terrainVisuals.dispose();
    this.scene.remove(this.fowOverlay.mesh);
    this.fowOverlay.dispose();

    const mapW = this.sim.getMapWidth();
    const mapH = this.sim.getMapHeight();
    this.isoCamera.setMapSize(mapW, mapH);
    this.terrainVisuals = buildTerrainVisuals(
      mapW,
      mapH,
      this.sim.views.terrainHeights,
      this.sim.views.terrainTypes,
      this.sim.views.riverSdf,
      this.sim.getMapFeatures(),
      this.textures,
      this.geos.tree
    );
    this.scene.add(this.terrainVisuals.group);

    this.fowOverlay = new FowOverlay(mapW, mapH, this.sim.views.terrainHeights);
    this.scene.add(this.fowOverlay.mesh);
    this.attachGpuPassHooks();
    this.vfx.clearPersistentDecals();
    this.vfx.clearTransientVfx();
    this.fowGhosts.clear();
    this.trackedBuildings.clear();
    this.oilDerrickOwners.clear();
    this.tankRecoil.fill(0);
    this.tankWasShooting.fill(0);
    this.lastFxTick = -1;
    this.suppressVfxFrames = 0;
    this.rangeMaskMesh.count = 0;
    this.rangeRingMesh.count = 0;
    this.orderNodeMesh.count = 0;
    this.orderLines.geometry.setDrawRange(0, 0);
    this.lastShadowUpdateSec = -1;
    this.renderer.shadowMap.needsUpdate = true;
  }

  private attachGpuPassHooks(): void {
    if (!this.gpuTimer.supported) return;
    const tMesh = this.terrainVisuals.terrainMesh;
    tMesh.onBeforeRender = () => this.gpuTimer.beginPass('terrain');
    tMesh.onAfterRender = () => this.gpuTimer.endPass('terrain');
    const wMesh = this.terrainVisuals.waterMesh;
    if (wMesh) {
      wMesh.onBeforeRender = () => this.gpuTimer.beginPass('water');
      wMesh.onAfterRender = () => this.gpuTimer.endPass('water');
    }
    const fMesh = this.fowOverlay.mesh;
    fMesh.onBeforeRender = () => this.gpuTimer.beginPass('fow');
    fMesh.onAfterRender = () => this.gpuTimer.endPass('fow');
  }

  public resize(width: number, height: number): void {
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 1.5));
    this.renderer.setSize(width, height, false);
    this.isoCamera.resize(width, height);
  }

  private writeEulerMatrix(
    mesh: THREE.InstancedMesh,
    idx: number,
    x: number,
    y: number,
    z: number,
    rx: number,
    ry: number,
    rz: number,
    sx = 1,
    sy = 1,
    sz = 1
  ): void {
    this.pos3.set(x, y, z);
    this.euler.set(rx, ry, rz);
    this.quat.setFromEuler(this.euler);
    this.scale3.set(sx, sy, sz);
    this.m4.compose(this.pos3, this.quat, this.scale3);
    mesh.setMatrixAt(idx, this.m4);
  }

  private writeMatrix(
    mesh: THREE.InstancedMesh,
    idx: number,
    x: number,
    y: number,
    z: number,
    rotY: number,
    sx = 1,
    sy = 1,
    sz = 1
  ): void {
    this.pos3.set(x, y, z);
    this.euler.set(0, rotY, 0);
    this.quat.setFromEuler(this.euler);
    this.scale3.set(sx, sy, sz);
    this.m4.compose(this.pos3, this.quat, this.scale3);
    mesh.setMatrixAt(idx, this.m4);
  }

  private isCellVisible(x: number, z: number): boolean {
    if (this.omniscientView || !this.fowOverlay.enabled) return true;
    const w = this.sim.getMapWidth();
    const h = this.sim.getMapHeight();
    const ix = Math.max(0, Math.min(w - 1, x | 0));
    const iz = Math.max(0, Math.min(h - 1, z | 0));
    return this.sim.views.fowGrid[iz * w + ix] === FowState.Visible;
  }

  private isCellExplored(x: number, z: number): boolean {
    if (this.omniscientView || !this.fowOverlay.enabled) return true;
    const w = this.sim.getMapWidth();
    const h = this.sim.getMapHeight();
    const ix = Math.max(0, Math.min(w - 1, x | 0));
    const iz = Math.max(0, Math.min(h - 1, z | 0));
    return this.sim.views.fowGrid[iz * w + ix] >= FowState.Shroud;
  }

  private pushIcon(
    idx: number,
    x: number,
    y: number,
    z: number,
    icon: IconIndex,
    worldSize: number,
    color: THREE.Color,
    alphaScale = 1.0
  ): number {
    if (idx >= MAX_ICONS) return idx;
    const p3 = idx * 3;
    this.iconPosBuf[p3] = x;
    this.iconPosBuf[p3 + 1] = y;
    this.iconPosBuf[p3 + 2] = z;
    this.iconColorBuf[p3] = color.r;
    this.iconColorBuf[p3 + 1] = color.g;
    this.iconColorBuf[p3 + 2] = color.b;
    this.iconMetaBuf[p3] = icon;
    this.iconMetaBuf[p3 + 1] = worldSize;
    this.iconMetaBuf[p3 + 2] = alphaScale;
    return idx + 1;
  }

  /**
   * Computes exact rendered surface elevation for scorch craters (terrain, urban plazas,
   * paved roads, dirt tracks, and 3D bridge decks/ramps). Returns `null` over open water.
   */
  public sampleCraterSurfaceY(x: number, z: number): number | null {
    const info = sampleVisualSurfaceInfo(
      x,
      z,
      this.sim.getMapWidth(),
      this.sim.getMapHeight(),
      this.sim.views.terrainHeights,
      this.terrainVisuals.surfaceHeights,
      this.sim.views.riverSdf,
      this.sim.views.terrainTypes,
      this.sim.getMapFeatures()
    );
    return info ? info.y + 0.035 : null;
  }

  /**
   * Samples the actual rendered surface elevation (terrain, urban plazas, roads, bridges, and
   * sloped bridge ramps) across the crater footprint (`center` + 4 cardinal + 4 diagonal offsets)
   * to compute the local surface normal/tilt and minimal anti-clipping lift (`+0.035` above
   * the max footprint surface plane — strictly below selection rings `+0.17` and unit bodies).
   */
  public sampleCraterPlacement(x: number, z: number, radius = 3.2): CraterPlacement | null {
    if (this.cratersSpawnedThisFrame >= MAX_CRATERS_PER_FRAME) {
      return null;
    }
    this.cratersSpawnedThisFrame++;
    const w = this.sim.getMapWidth();
    const h = this.sim.getMapHeight();
    const heights = this.sim.views.terrainHeights;
    const ground = this.terrainVisuals.surfaceHeights;
    const riverSdf = this.sim.views.riverSdf;
    const types = this.sim.views.terrainTypes;
    const features = this.sim.getMapFeatures();

    const center = sampleVisualSurfaceInfo(x, z, w, h, heights, ground, riverSdf, types, features);
    if (!center) return null;

    // On bridge decks/ramps, clamp crater scale gently so decals stay cleanly inside the guardrails
    let effectiveRadius = radius;
    if (center.bridgeEdgeClearance !== null) {
      const maxSc = Math.max(0.6, (center.bridgeEdgeClearance + 0.15) / 1.3);
      effectiveRadius = Math.min(radius, maxSc / 0.52);
    }

    const sc = Math.max(0.6, Math.min(2.6, effectiveRadius * 0.52));
    const worldHalfR = 1.3 * sc;
    const r = Math.max(0.55, worldHalfR * 0.75);
    const diag = r * 0.72;
    const edgeR = Math.max(0.7, worldHalfR * 0.94);

    const sampleAt = (sx: number, sz: number): number | null => {
      const s = sampleVisualSurfaceInfo(sx, sz, w, h, heights, ground, riverSdf, types, features);
      return s ? s.y : null;
    };

    const yC = center.y;
    const maxStep = r * 0.85;
    const rawPx = sampleAt(x + r, z);
    const rawNx = sampleAt(x - r, z);
    const rawPz = sampleAt(x, z + r);
    const rawNz = sampleAt(x, z - r);

    const validPx = rawPx !== null && Math.abs(rawPx - yC) <= maxStep ? rawPx : null;
    const validNx = rawNx !== null && Math.abs(rawNx - yC) <= maxStep ? rawNx : null;
    const validPz = rawPz !== null && Math.abs(rawPz - yC) <= maxStep ? rawPz : null;
    const validNz = rawNz !== null && Math.abs(rawNz - yC) <= maxStep ? rawNz : null;

    const yPx = validPx !== null ? validPx : validNx !== null ? 2 * yC - validNx : yC;
    const yNx = validNx !== null ? validNx : validPx !== null ? 2 * yC - validPx : yC;
    const yPz = validPz !== null ? validPz : validNz !== null ? 2 * yC - validNz : yC;
    const yNz = validNz !== null ? validNz : validPz !== null ? 2 * yC - validPz : yC;

    const slopeX = Math.max(-0.75, Math.min(0.75, (yPx - yNx) / (2 * r)));
    const slopeZ = Math.max(-0.75, Math.min(0.75, (yPz - yNz) / (2 * r)));

    // Ensure the fitted tilted quad never dips below convex road crowns, plaza curbs, or bridge ramp knees
    let maxDeficit = 0;
    const checkSample = (ox: number, oz: number, sy: number | null) => {
      if (sy === null) return;
      // Ignore sheer cliff walls or vertical bridge parapets well above the surface
      if (sy > yC + 0.18) return;
      const planeY = yC + slopeX * ox + slopeZ * oz;
      const deficit = sy - planeY;
      if (deficit > maxDeficit) maxDeficit = deficit;
    };

    checkSample(r, 0, rawPx);
    checkSample(-r, 0, rawNx);
    checkSample(0, r, rawPz);
    checkSample(0, -r, rawNz);
    checkSample(diag, diag, sampleAt(x + diag, z + diag));
    checkSample(diag, -diag, sampleAt(x + diag, z - diag));
    checkSample(-diag, diag, sampleAt(x - diag, z + diag));
    checkSample(-diag, -diag, sampleAt(x - diag, z - diag));
    checkSample(edgeR, 0, sampleAt(x + edgeR, z));
    checkSample(-edgeR, 0, sampleAt(x - edgeR, z));
    checkSample(0, edgeR, sampleAt(x, z + edgeR));
    checkSample(0, -edgeR, sampleAt(x, z - edgeR));

    const extraLift = Math.max(0, Math.min(0.085, maxDeficit));
    const nLen = Math.hypot(-slopeX, 1, -slopeZ) || 1;
    return {
      y: yC + extraLift + 0.035,
      nx: -slopeX / nLen,
      ny: 1 / nLen,
      nz: -slopeZ / nLen,
      radius: effectiveRadius,
    };
  }

  /**
   * Samples the draped surface height for waypoint/order lines and keep-out outlines so they
   * cleanly hug hills, ridges, roads, and bridges without ever clipping underneath terrain.
   */
  private sampleOverlaySurfaceY(x: number, z: number, lift = 0.28): number {
    const w = this.sim.getMapWidth();
    const h = this.sim.getMapHeight();
    const ix = Math.max(0, Math.min(w - 1, x | 0));
    const iz = Math.max(0, Math.min(h - 1, z | 0));
    const cell = this.sim.views.terrainTypes[iz * w + ix] as TerrainKind;
    let baseY = Math.max(0.35, this.sim.sampleHeight(x, z));
    if (cell === TerrainKind.Road) {
      baseY += 0.14;
    } else if (cell === TerrainKind.Bridge) {
      baseY = Math.max(baseY + 0.18, 1.92);
    }
    return baseY + lift;
  }

  /**
   * Discards accumulated transient VFX (explosions, tracers, muzzle flashes, smoke,
   * credit popups, collapse bursts) when switching away from or returning to the browser tab
   * so the battlefield resumes calmly with zero explosion/SFX burst.
   */
  public discardAccumulatedVfx(): void {
    this.vfx.clearTransientVfx();
    this.lastFxTick = this.sim.getTick();
    this.suppressVfxFrames = 2;
    this.tankRecoil.fill(0);
    this.tankWasShooting.fill(0);
    // Sync trackedBuildings to currently alive buildings without firing collapse bursts
    this.trackedBuildings.clear();
    const bCount = this.sim.getBuildingCount();
    const bf32 = this.sim.views.buildingsF32;
    const bu32 = this.sim.views.buildingsU32;
    for (let i = 0; i < bCount; i++) {
      const b = i * BUILDING_STRIDE_WORDS;
      const flagsSize = bu32[b + BuildingWord.FlagsSize];
      const bFlags = flagsSize & 0xffff;
      if ((bFlags & BuildingFlags.Alive) === 0 || (bFlags & BuildingFlags.Ruined) !== 0) continue;
      const entityId = bu32[b + BuildingWord.EntityId];
      if (entityId === 0) continue;
      const kind = (bu32[b + BuildingWord.MetaPacked] & 0xff) as BuildingKind;
      const fpX = (flagsSize >>> 16) & 0xff;
      this.trackedBuildings.set(entityId, {
        x: bf32[b + BuildingWord.PosX],
        y: bf32[b + BuildingWord.PosY],
        z: bf32[b + BuildingWord.PosZ],
        kind,
        fpX: fpX > 0 ? fpX : kind === BuildingKind.CivilianLarge || kind === BuildingKind.Factory ? 4 : 3,
        seenFrame: this.frameCounter,
        inLiveVision: false,
        burningSeeded: bf32[b + BuildingWord.HpRatio] < 0.5,
      });
    }
  }

  public getAnimationTimeSec(): number {
    return this.elapsedSec;
  }

  private updateWorldEntities(iconBlend: number, dt: number, isPaused: boolean): void {
    const unitCount = this.sim.getUnitCount();
    const f32 = this.sim.views.unitsF32;
    const u32 = this.sim.views.unitsU32;
    const frustumH = this.isoCamera.frustumHalfH;

    // Smooth continuous opacity cross-fade across frustumHalfH 52 -> 80 (zero abrupt binary popping!):
    // - 3D units, buildings, health/progress bars, selection/range rings, and shadows smoothly fade 1.0 -> 0.0
    // - Only hide 3D draw calls once world3dOpacity <= 0.01 (full strategic zoom)
    // - NATO strategic icons smoothly fade 0.0 -> 1.0
    // - 3D forest trees (conifers & broadleafs) remain 100% visible even in full strategic zoom!
    const world3dOpacity = 1.0 - iconBlend;
    const render3D = world3dOpacity > 0.01;
    const renderBuildings3D = world3dOpacity > 0.01;
    const isCrossfading = world3dOpacity < 0.995;

    this.unitMat.opacity = world3dOpacity;
    this.unitMat.transparent = isCrossfading;
    this.neutralMat.opacity = world3dOpacity;
    this.neutralMat.transparent = isCrossfading;
    this.civMat.opacity = world3dOpacity;
    this.civMat.transparent = isCrossfading;
    this.ammoMat.opacity = world3dOpacity;
    this.ammoMat.transparent = isCrossfading;
    this.shadowMat.opacity = 0.44 * world3dOpacity;
    this.selRingMat.opacity = 0.92 * world3dOpacity;
    this.ownRingMat.opacity = 0.48 * world3dOpacity;
    this.autoRingMat.opacity = 0.56 * world3dOpacity;
    this.rangeRingMat.opacity = 0.3 * world3dOpacity;
    this.vfx.setBarsOpacity(world3dOpacity);

    this.units3DGroup.visible = render3D;
    this.ghostUnits3DGroup.visible = render3D;
    this.ghostWorldOpacityUniform.value = world3dOpacity;
    this.buildings3DGroup.visible = renderBuildings3D;
    // Conifers, broadleafs & rocks stay 100% visible at strategic zoom; only tiny shrubs hide at full strategic zoom
    this.terrainVisuals.setFoliageVisible(render3D);

    let nEng = 0;
    let nInf = 0;
    let nSandbag = 0;
    let nTank = 0;
    let nHeli = 0;
    let nHeliLoaded = 0;
    let nHeliEmpty = 0;
    let nSelRing = 0;
    let nOwnRing = 0;
    let nAutoRing = 0;
    let nRangeCircles = 0;
    let nIcons = 0;
    let nOrderVerts = 0;
    let nOrderNodes = 0;

    const showIcons = iconBlend > 0.01;
    const baseIconScale = frustumH * 0.042;
    const rotorAngle = this.elapsedSec * 19.0;
    const extrapDt = isPaused ? 0 : this.sim.interpolationDeltaSec;
    const localTeam = this.sim.localTeamId;
    const localPlayer = this.sim.localPlayerId;
    const rangeBorderW = Math.max(0.28, Math.min(0.85, frustumH * 0.0115));

    // Detect whether multiple players share the local team (2v2, 4v4, co-op MP) so we show
    // a subtle personal indicator distinguishing YOUR own units from allied teammates' units!
    let hasTeammateOnLocalTeam = false;
    if (localPlayer !== 255) {
      for (let i = 0; i < unitCount; i++) {
        const base = i * UNIT_STRIDE_WORDS;
        if ((u32[base + UnitWord.Flags] & UnitFlags.Alive) === 0) continue;
        const m = u32[base + UnitWord.MetaPacked];
        const t = (m >>> 8) & 0xff;
        const o = (m >>> 16) & 0xff;
        if (t === localTeam && o !== localPlayer && o !== 255) {
          hasTeammateOnLocalTeam = true;
          break;
        }
      }
      if (!hasTeammateOnLocalTeam) {
        const bc = this.sim.getBuildingCount();
        const bu = this.sim.views.buildingsU32;
        for (let i = 0; i < bc; i++) {
          const b = i * BUILDING_STRIDE_WORDS;
          if ((bu[b + BuildingWord.FlagsSize] & BuildingFlags.Alive) === 0) continue;
          const m = bu[b + BuildingWord.MetaPacked];
          const t = (m >>> 8) & 0xff;
          const o = (m >>> 16) & 0xff;
          if (t === localTeam && o !== localPlayer && o !== 255) {
            hasTeammateOnLocalTeam = true;
            break;
          }
        }
      }
    }

    // Exact screen-aligned ground OBB for CPU frustum culling (padded generously so elevated units,
    // tall buildings, helicopters, and NW off-screen shadow casters never pop at viewport edges!)
    const camTx = this.isoCamera.targetX;
    const camTz = this.isoCamera.targetZ;
    const gRx = this.isoCamera.groundRight.x;
    const gRz = this.isoCamera.groundRight.z;
    const gFx = this.isoCamera.groundForward.x;
    const gFz = this.isoCamera.groundForward.z;
    const cullHalfR = frustumH * this.isoCamera.getGroundAspect() + 18;
    const cullHalfF = frustumH / this.isoCamera.getIsoPitchSin() + 20;

    this.vfx.beginBars();

    // --- 1. Units ---
    for (let i = 0; i < unitCount; i++) {
      const base = i * UNIT_STRIDE_WORDS;
      const flags = u32[base + UnitWord.Flags];
      if (
        (flags & UnitFlags.Alive) === 0 ||
        (flags & (UnitFlags.Garrisoned | UnitFlags.Docked)) !== 0
      ) {
        continue;
      }

      const x = f32[base + UnitWord.PosX] + f32[base + UnitWord.VelX] * extrapDt;
      const rawY = f32[base + UnitWord.PosY];
      const z = f32[base + UnitWord.PosZ] + f32[base + UnitWord.VelZ] * extrapDt;
      const meta = u32[base + UnitWord.MetaPacked];
      const kind = (meta & 0xff) as UnitKind;
      // Keep ground units cleanly grounded on sloped terrain (preserving elevated bridge & ramp decks)
      const y = kind === UnitKind.Helicopter ? rawY : Math.max(rawY, this.sim.sampleHeight(x, z));
      const team = (meta >>> 8) & 0xff;
      const owner = (meta >>> 16) & 0xff;
      const rockets = (meta >>> 24) & 0xff;
      const hpRatio = f32[base + UnitWord.HpRatio];
      const isSelected = (flags & UnitFlags.Selected) !== 0;

      // Client-side FoW & stealth filter for enemy units (in addition to server FoW culling)
      if (team !== localTeam && !this.omniscientView) {
        if (!this.isCellVisible(x, z)) continue;
        if ((flags & UnitFlags.Stealth) !== 0 && (flags & UnitFlags.Revealed) === 0) continue;
      }

      // Subtle firing-range circles for selected armed units (2-pass GPU Stencil outer union boundary!)
      // Collected before off-screen unit culling so a circle extending into the viewport never pops out!
      if (isSelected && owner === localPlayer && nRangeCircles < MAX_RANGE_CIRCLES) {
        const wRange = getUnitWeaponRange(kind);
        if (wRange > 0) {
          const ry = Math.max(0.35, this.sim.sampleHeight(x, z)) + 0.24;
          const innerR = Math.max(0.5, wRange - rangeBorderW);
          this.writeMatrix(this.rangeMaskMesh, nRangeCircles, x, ry, z, 0, innerR, 1, innerR);
          this.writeMatrix(this.rangeRingMesh, nRangeCircles, x, ry, z, 0, wRange, 1, wRange);
          nRangeCircles++;
        }
      }

      // Skip off-screen units outside the padded isometric ground OBB (saves CPU matrix math + GPU shadow/main verts!)
      const udx = x - camTx;
      const udz = z - camTz;
      const uAlongR = udx * gRx + udz * gRz;
      const uAlongF = udx * gFx + udz * gFz;
      if (uAlongR < -cullHalfR || uAlongR > cullHalfR || uAlongF < -cullHalfF || uAlongF > cullHalfF) {
        continue;
      }

      if (render3D) {
        const hullHeading = f32[base + UnitWord.HullHeading];
        const turretHeading = f32[base + UnitWord.TurretHeading];
        getTeamColor(team, owner, this.colorScratch);
        const rotY = -hullHeading;

        if (kind === UnitKind.Engineer) {
          this.writeMatrix(this.engineerMesh, nEng, x, y, z, rotY);
          this.engineerMesh.setColorAt(nEng, this.colorScratch);
          if (!isPaused && (flags & UnitFlags.Working) !== 0 && frustumH < 56 && ((this.frameCounter + i) & 3) === 0) {
            const wx = x + Math.cos(hullHeading) * 0.65;
            const wz = z + Math.sin(hullHeading) * 0.65;
            this.vfx.spawnWeldSpark(wx, y + 0.56, wz);
            this.sfx?.playWorld('weld', wx, wz, 0.75);
          }
          nEng++;
        } else if (kind === UnitKind.Infantry) {
          if (flags & UnitFlags.Stealth) {
            this.colorScratch.multiplyScalar(0.76);
            // Subtle crisp overhead friendly-team pip above dense pine canopies so stealth ambushers stay legible
            if (team === localTeam && frustumH < 44) {
              this.vfx.pushBar(x, y + 3.1, z, 1.0, 0.62, 0.36, 2, getTeamPrimaryHex(team));
            }
          }
          // Smooth Infantry Fortify / Unfortify animation using ABI meta byte [24..31] (fortify_progress 0..255)
          const fortProg = rockets / 255;
          const isFortifying = (flags & UnitFlags.Fortifying) !== 0;
          const isFortified = (flags & UnitFlags.Fortified) !== 0;
          const effectiveProg =
            fortProg > 0.004 ? fortProg : isFortified ? 1.0 : isFortifying ? 0.15 : 0.0;

          let infY = y;
          if (isFortifying) {
            const digBob = Math.sin(this.elapsedSec * 14.0 + i) * 0.06;
            infY = y - 0.12 * effectiveProg + digBob;
            if (!isPaused && frustumH < 52 && ((this.frameCounter + i) & 7) === 0) {
              this.vfx.spawnSmokePuff(x, y + 0.18, z, 0.14, 0.42, 0.44, 0.56);
            }
          } else if (isFortified) {
            infY = y - 0.1;
          }

          this.writeMatrix(this.infantryMesh, nInf, x, infY, z, rotY);
          this.infantryMesh.setColorAt(nInf, this.colorScratch);
          nInf++;

          if (effectiveProg > 0.02) {
            const sxz = 0.55 + 0.45 * effectiveProg;
            const sy = Math.max(0.08, effectiveProg);
            this.writeMatrix(this.sandbagMesh, nSandbag, x, y, z, 0, sxz, sy, sxz);
            nSandbag++;
          }
        } else if (kind === UnitKind.Tank) {
          const rSlot = u32[base + UnitWord.EntityId] & 8191;
          if (!isPaused) {
            const isShooting = (flags & UnitFlags.Shooting) !== 0 ? 1 : 0;
            if (isShooting && !this.tankWasShooting[rSlot]) {
              this.tankRecoil[rSlot] = 1.0;
            }
            this.tankWasShooting[rSlot] = isShooting;
            const rec = this.tankRecoil[rSlot];
            if (rec > 0) {
              this.tankRecoil[rSlot] = Math.max(0, rec - dt * 4.5);
            }
          }
          const kick = this.tankRecoil[rSlot] * 0.24;
          const tx = x - Math.cos(turretHeading) * kick;
          const tz = z - Math.sin(turretHeading) * kick;

          this.writeMatrix(this.tankHullMesh, nTank, x, y, z, rotY);
          this.tankHullMesh.setColorAt(nTank, this.colorScratch);
          this.writeMatrix(this.tankTurretMesh, nTank, tx, y, tz, -turretHeading);
          this.tankTurretMesh.setColorAt(nTank, this.colorScratch);
          // Subtle curving tread tracks stamped behind moving tanks on open ground
          if (
            !isPaused &&
            (flags & UnitFlags.Moving) !== 0 &&
            frustumH < 48 &&
            ((this.frameCounter + i) & 7) === 0
          ) {
            const cw = this.sim.getMapWidth();
            const ch = this.sim.getMapHeight();
            const cix = Math.max(0, Math.min(cw - 1, x | 0));
            const ciz = Math.max(0, Math.min(ch - 1, z | 0));
            if ((this.sim.views.terrainTypes[ciz * cw + cix] as TerrainKind) === TerrainKind.Open) {
              this.vfx.spawnTreadTrack(x, y, z, rotY);
            }
          }
          nTank++;
        } else if (kind === UnitKind.Helicopter) {
          const vx = f32[base + UnitWord.VelX];
          const vz = f32[base + UnitWord.VelZ];
          const fwdX = Math.cos(hullHeading);
          const fwdZ = Math.sin(hullHeading);
          const rightX = -fwdZ;
          const rightZ = fwdX;
          const fwdSpd = vx * fwdX + vz * fwdZ;
          const latSpd = vx * rightX + vz * rightZ;
          const pitchZ = -Math.max(-0.1, Math.min(0.18, fwdSpd * 0.016));
          const rollX = Math.max(-0.2, Math.min(0.2, latSpd * 0.028));

          this.writeEulerMatrix(this.heliBodyMesh, nHeli, x, y, z, rollX, rotY, pitchZ);
          this.heliBodyMesh.setColorAt(nHeli, this.colorScratch);
          this.writeEulerMatrix(
            this.heliRotorMesh,
            nHeli,
            x,
            y,
            z,
            rollX * 0.5,
            rotorAngle + i * 0.7,
            pitchZ * 0.5
          );
          const tailX = x - fwdX * 2.44 + rightX * 0.16;
          const tailY = y + 0.84 - Math.sin(pitchZ) * 2.2;
          const tailZ = z - fwdZ * 2.44 + rightZ * 0.16;
          this.writeEulerMatrix(
            this.heliTailRotorMesh,
            nHeli,
            tailX,
            tailY,
            tailZ,
            0,
            rotY,
            rotorAngle * 1.45 + i
          );
          // Single unified directional castShadow from heliBodyMesh + heliRotorMesh (no duplicate offset shadow!)
          // Rocket ammo bar placed cleanly BELOW the helicopter (unambiguous vs HP bar above; no yellow pod attachments)
          if (frustumH < 80) {
            if (rockets > 0) {
              this.vfx.pushBar(x, y - 0.95, z, rockets / 8, 2.2, 0.32, 8, 0xffd43b);
            } else {
              this.vfx.pushBar(x, y - 0.95, z, 1.0, 2.2, 0.36, -1, 0xffd43b);
            }
          }
          nHeli++;
        }

        const isOwnUnitInMultiTeam =
          hasTeammateOnLocalTeam && team === localTeam && owner === localPlayer;
        if (isOwnUnitInMultiTeam && !isSelected && nOwnRing < MAX_UNITS) {
          const ownScale = kind === UnitKind.Tank || kind === UnitKind.Helicopter ? 1.38 : 0.84;
          const ry =
            kind === UnitKind.Helicopter
              ? Math.max(0.35, this.sim.sampleHeight(x, z) + 0.16)
              : y + 0.15;
          this.writeMatrix(this.ownUnitRingMesh, nOwnRing, x, ry, z, 0, ownScale, 1, ownScale);
          nOwnRing++;
        }

        if (isSelected) {
          const ringScale = kind === UnitKind.Tank || kind === UnitKind.Helicopter ? 1.45 : 0.9;
          const ry =
            kind === UnitKind.Helicopter
              ? Math.max(0.35, this.sim.sampleHeight(x, z) + 0.18)
              : y + 0.17;
          this.writeMatrix(this.selectionRingMesh, nSelRing, x, ry, z, 0, ringScale, 1, ringScale);
          nSelRing++;

          // Visible ground scan coverage rings for selected Engineers with Auto-Repair (Q) / Area-Scrap (G)
          if (kind === UnitKind.Engineer) {
            const ringY = Math.max(0.35, y) + 0.22;
            if ((flags & UnitFlags.AutoRepair) !== 0 && nAutoRing < this.maxAutoRangeRings) {
              this.colorScratch.setHex(0x2dd4bf);
              this.writeMatrix(this.autoRangeRingMesh, nAutoRing, x, ringY, z, 0, 26.0, 1, 26.0);
              this.autoRangeRingMesh.setColorAt(nAutoRing, this.colorScratch);
              nAutoRing++;
            }
            if ((flags & UnitFlags.AutoScrap) !== 0 && nAutoRing < this.maxAutoRangeRings) {
              this.colorScratch.setHex(0xf0b429);
              this.writeMatrix(
                this.autoRangeRingMesh,
                nAutoRing,
                x,
                ringY + 0.02,
                z,
                0,
                28.0,
                1,
                28.0
              );
              this.autoRangeRingMesh.setColorAt(nAutoRing, this.colorScratch);
              nAutoRing++;
            }
          }
        }

        const barW = kind === UnitKind.Tank || kind === UnitKind.Helicopter ? 2.0 : 1.25;
        const barH = 0.24;
        const barY = y + (kind === UnitKind.Helicopter ? 2.1 : kind === UnitKind.Tank ? 1.9 : 1.45);
        const showHpBar = (isSelected && frustumH < 80) || (hpRatio < 0.85 && frustumH < 44);

        // Show crisp world-space HP bar when selected (always!) or damaged without cluttering mid-zoom
        // In multi-player teams, your own units' HP bars get a subtle gold rim (`mode = 0.25`)
        if (showHpBar) {
          this.vfx.pushBar(x, barY, z, hpRatio, barW, barH, isOwnUnitInMultiTeam ? 0.25 : 0);
          if (isSelected && this.getControlGroupForEntity) {
            const entityId = u32[base + UnitWord.EntityId];
            const groupNum = this.getControlGroupForEntity(entityId);
            if (groupNum >= 1 && groupNum <= 9) {
              const badgeSize =
                kind === UnitKind.Tank || kind === UnitKind.Helicopter ? 0.72 : 0.62;
              this.vfx.pushGroupBadge(
                x,
                barY,
                z,
                -barW * 0.5 + badgeSize * 0.36,
                barH * 0.5 + badgeSize * 0.44,
                badgeSize,
                groupNum
              );
            }
          }
        }

        // Subtle crisp Hold-Fire ambush indicator on friendly Infantry
        const showHoldFire =
          kind === UnitKind.Infantry &&
          team === localTeam &&
          (flags & UnitFlags.HoldFire) !== 0 &&
          frustumH < 80;
        if (showHoldFire) {
          const hfSize = 0.56;
          this.vfx.pushStatusBadge(
            x,
            barY,
            z,
            showHpBar ? barW * 0.5 + hfSize * 0.6 : 0,
            showHpBar ? 0 : 0.04,
            hfSize,
            BADGE_HOLD_FIRE
          );
        }

        // Subtle crisp heavy-suppression downward chevron pip (FoW-visible friendly & enemy units)
        if ((flags & UnitFlags.Suppressed) !== 0 && frustumH < 80) {
          const supSize = 0.54;
          const supRightOff = showHoldFire
            ? showHpBar
              ? -(barW * 0.5 + supSize * 0.6)
              : -supSize * 0.62
            : showHpBar
              ? barW * 0.5 + supSize * 0.6
              : 0;
          this.vfx.pushStatusBadge(
            x,
            barY,
            z,
            supRightOff,
            showHpBar ? 0 : 0.04,
            supSize,
            BADGE_SUPPRESSED
          );
        }

        // Crisp amber LOF-Blocked friendly-fire safety indicator above friendly units
        if (team === localTeam && (flags & UnitFlags.LofBlocked) !== 0 && frustumH < 80) {
          const lofSize = kind === UnitKind.Tank || kind === UnitKind.Helicopter ? 0.72 : 0.62;
          this.vfx.pushStatusBadge(
            x,
            barY,
            z,
            0,
            showHpBar ? barH * 0.5 + lofSize * 0.58 : 0.46,
            lofSize,
            BADGE_LOF_BLOCKED
          );
        }
      }

      if (showIcons) {
        getIconTeamColor(team, this.colorScratch);
        let iconIdx: IconIndex;
        let sizeMult = 1.0;

        if (kind === UnitKind.Engineer) {
          iconIdx = IconIndex.Engineer;
          sizeMult = 0.82;
        } else if (kind === UnitKind.Infantry) {
          iconIdx = flags & UnitFlags.Fortified ? IconIndex.InfantryFortified : IconIndex.Infantry;
          sizeMult = flags & UnitFlags.Fortified ? 0.92 : 0.76;
        } else if (kind === UnitKind.Tank) {
          iconIdx = IconIndex.Tank;
          sizeMult = 1.08;
        } else {
          iconIdx = rockets > 0 ? IconIndex.HeliLoaded : IconIndex.HeliEmpty;
          sizeMult = 1.12;
        }

        nIcons = this.pushIcon(
          nIcons,
          x,
          y + 2.2,
          z,
          iconIdx,
          baseIconScale * sizeMult,
          this.colorScratch
        );

        if (isSelected) {
          nIcons = this.pushIcon(
            nIcons,
            x,
            y + 2.4,
            z,
            IconIndex.SelectionBracket,
            baseIconScale * sizeMult * 1.45,
            SELECTION_COLOR
          );
        }
      }
    }

    // --- 1b. FoW Last-Seen Ghost Units (client memory, 60s sim-time timeout, both Tactical 3D & Strategic Icons) ---
    const simTimeSec = this.sim.getSimTimeSec();
    const isSpectator = this.sim.dataSource === 'SPECTATOR' || localPlayer === 255;
    this.fowGhosts.update(
      this.sim.views,
      unitCount,
      this.sim.getMapWidth(),
      this.sim.getMapHeight(),
      localTeam,
      simTimeSec,
      this.fowOverlay.enabled,
      this.omniscientView,
      isSpectator
    );

    let nGhostEng = 0;
    let nGhostInf = 0;
    let nGhostSandbag = 0;
    let nGhostTank = 0;
    let nGhostHeli = 0;
    if (this.fowGhosts.count > 0) {
      const gEngAlphaArr = this.ghostEngAlpha.array as Float32Array;
      const gInfAlphaArr = this.ghostInfAlpha.array as Float32Array;
      const gSbAlphaArr = this.ghostSandbagAlpha.array as Float32Array;
      const gTHAlphaArr = this.ghostTankHullAlpha.array as Float32Array;
      const gTTAlphaArr = this.ghostTankTurretAlpha.array as Float32Array;
      const gHBAlphaArr = this.ghostHeliBodyAlpha.array as Float32Array;
      const gHRAlphaArr = this.ghostHeliRotorAlpha.array as Float32Array;

      for (const g of this.fowGhosts.getGhosts().values()) {
        const gdx = g.x - camTx;
        const gdz = g.z - camTz;
        const gAlongR = gdx * gRx + gdz * gRz;
        const gAlongF = gdx * gFx + gdz * gFz;
        if (gAlongR < -cullHalfR || gAlongR > cullHalfR || gAlongF < -cullHalfF || gAlongF > cullHalfF) {
          continue;
        }
        const ghostAlpha = computeGhostOpacity(Math.max(0, simTimeSec - g.lastSeenSimTimeSec));
        const gy =
          g.kind === UnitKind.Helicopter ? g.y : Math.max(g.y, this.sim.sampleHeight(g.x, g.z));

        if (render3D) {
          getTeamColor(g.team, g.owner, this.colorScratch);
          const rotY = -g.hullHeading;
          if (g.kind === UnitKind.Engineer && nGhostEng < MAX_GHOSTS_PER_KIND) {
            this.writeMatrix(this.ghostEngineerMesh, nGhostEng, g.x, gy, g.z, rotY);
            this.ghostEngineerMesh.setColorAt(nGhostEng, this.colorScratch);
            gEngAlphaArr[nGhostEng] = ghostAlpha;
            nGhostEng++;
          } else if (g.kind === UnitKind.Infantry && nGhostInf < MAX_GHOSTS_PER_KIND) {
            const isFortified = (g.flags & UnitFlags.Fortified) !== 0;
            const infY = isFortified ? gy - 0.1 : gy;
            this.writeMatrix(this.ghostInfantryMesh, nGhostInf, g.x, infY, g.z, rotY);
            this.ghostInfantryMesh.setColorAt(nGhostInf, this.colorScratch);
            gInfAlphaArr[nGhostInf] = ghostAlpha;
            nGhostInf++;
            if (isFortified && nGhostSandbag < MAX_GHOSTS_PER_KIND) {
              this.writeMatrix(this.ghostSandbagMesh, nGhostSandbag, g.x, gy, g.z, 0, 1, 1, 1);
              this.ghostSandbagMesh.setColorAt(nGhostSandbag, this.colorScratch);
              gSbAlphaArr[nGhostSandbag] = ghostAlpha * 0.9;
              nGhostSandbag++;
            }
          } else if (g.kind === UnitKind.Tank && nGhostTank < MAX_GHOSTS_PER_KIND) {
            this.writeMatrix(this.ghostTankHullMesh, nGhostTank, g.x, gy, g.z, rotY);
            this.ghostTankHullMesh.setColorAt(nGhostTank, this.colorScratch);
            gTHAlphaArr[nGhostTank] = ghostAlpha;
            this.writeMatrix(this.ghostTankTurretMesh, nGhostTank, g.x, gy, g.z, -g.turretHeading);
            this.ghostTankTurretMesh.setColorAt(nGhostTank, this.colorScratch);
            gTTAlphaArr[nGhostTank] = ghostAlpha;
            nGhostTank++;
          } else if (g.kind === UnitKind.Helicopter && nGhostHeli < MAX_GHOSTS_PER_KIND) {
            this.writeMatrix(this.ghostHeliBodyMesh, nGhostHeli, g.x, gy, g.z, rotY);
            this.ghostHeliBodyMesh.setColorAt(nGhostHeli, this.colorScratch);
            gHBAlphaArr[nGhostHeli] = ghostAlpha;
            this.writeMatrix(this.ghostHeliRotorMesh, nGhostHeli, g.x, gy, g.z, rotY);
            this.ghostHeliRotorMesh.setColorAt(nGhostHeli, this.colorScratch);
            gHRAlphaArr[nGhostHeli] = ghostAlpha * 0.85;
            nGhostHeli++;
          }
        }

        if (showIcons) {
          getIconTeamColor(g.team, this.colorScratch);
          this.colorScratch.lerp(GHOST_ICON_SLATE, 0.45);
          let iconIdx: IconIndex;
          let sizeMult = 1.0;
          if (g.kind === UnitKind.Engineer) {
            iconIdx = IconIndex.Engineer;
            sizeMult = 0.82;
          } else if (g.kind === UnitKind.Infantry) {
            iconIdx =
              g.flags & UnitFlags.Fortified ? IconIndex.InfantryFortified : IconIndex.Infantry;
            sizeMult = g.flags & UnitFlags.Fortified ? 0.92 : 0.76;
          } else if (g.kind === UnitKind.Tank) {
            iconIdx = IconIndex.Tank;
            sizeMult = 1.08;
          } else {
            iconIdx = g.aux > 0 ? IconIndex.HeliLoaded : IconIndex.HeliEmpty;
            sizeMult = 1.12;
          }
          nIcons = this.pushIcon(
            nIcons,
            g.x,
            gy + 2.2,
            g.z,
            iconIdx,
            baseIconScale * sizeMult,
            this.colorScratch,
            ghostAlpha
          );
        }
      }
    }

    // --- 2. Buildings (live sync for construction progress, HP, ruins, selection & garrisons) ---
    const bCount = this.sim.getBuildingCount();
    const bf32 = this.sim.views.buildingsF32;
    const bu32 = this.sim.views.buildingsU32;
    let nBarracks = 0;
    let nFactory = 0;
    let nHelipad = 0;
    let nCivSmall = 0;
    let nCivLarge = 0;
    let nOilDerrick = 0;
    let nRuinedRubble = 0;
    let nGarFlags = 0;

    for (let i = 0; i < bCount; i++) {
      const b = i * BUILDING_STRIDE_WORDS;
      const flagsSize = bu32[b + BuildingWord.FlagsSize];
      const bFlags = flagsSize & 0xffff;
      if ((bFlags & BuildingFlags.Alive) === 0 && (bFlags & BuildingFlags.Ruined) === 0) continue;

      const x = bf32[b + BuildingWord.PosX];
      const y = bf32[b + BuildingWord.PosY];
      const z = bf32[b + BuildingWord.PosZ];
      const hpRatio = bf32[b + BuildingWord.HpRatio];
      const buildProg = bf32[b + BuildingWord.BuildProgress];
      const entityId = bu32[b + BuildingWord.EntityId];
      const meta = bu32[b + BuildingWord.MetaPacked];
      const kind = (meta & 0xff) as BuildingKind;
      const team = (meta >>> 8) & 0xff;
      const owner = (meta >>> 16) & 0xff;
      const garrison = (meta >>> 24) & 0xff;
      const isSelected =
        this.sim.isBuildingSelected(entityId) || (bFlags & BuildingFlags.Selected) !== 0;
      const isRuined = (bFlags & BuildingFlags.Ruined) !== 0;

      // Track live buildings across frames so multi-tick steps that overwrite one-shot
      // BuildingCollapse FX events still reliably leave persistent low-poly rubble piles.
      let trackedInfo = entityId > 0 ? this.trackedBuildings.get(entityId) : undefined;
      if (!isRuined && entityId > 0) {
        if (trackedInfo) {
          trackedInfo.seenFrame = this.frameCounter;
        } else {
          const fpX = (flagsSize >>> 16) & 0xff;
          trackedInfo = {
            x,
            y,
            z,
            kind,
            fpX: fpX > 0 ? fpX : kind === BuildingKind.CivilianLarge || kind === BuildingKind.Factory ? 4 : 3,
            seenFrame: this.frameCounter,
            inLiveVision: false,
            burningSeeded: false,
          };
          this.trackedBuildings.set(entityId, trackedInfo);
        }
      }

      // Explored shroud keeps buildings visible (dimmed); unexplored hides structures
      const inLiveVision = team === localTeam || this.isCellVisible(x, z);
      if (trackedInfo) trackedInfo.inLiveVision = inLiveVision;
      if (!inLiveVision && !this.isCellExplored(x, z)) continue;

      if (kind === BuildingKind.OilDerrick && entityId > 0) {
        const prevTeam = this.oilDerrickOwners.get(entityId);
        if (prevTeam !== undefined && prevTeam !== team && team !== 255) {
          this.sfx?.playWorld('derrickCapture', x, z, 1.15);
        }
        this.oilDerrickOwners.set(entityId, team);
      }

      // Skip off-screen buildings outside the padded ground OBB (after tracking alive/capture state)
      const bdx = x - camTx;
      const bdz = z - camTz;
      const bAlongR = bdx * gRx + bdz * gRz;
      const bAlongF = bdx * gFx + bdz * gFz;
      if (
        bAlongR < -(cullHalfR + 6) ||
        bAlongR > cullHalfR + 6 ||
        bAlongF < -(cullHalfF + 6) ||
        bAlongF > cullHalfF + 6
      ) {
        continue;
      }

      if (renderBuildings3D) {
        const yaw = ((entityId % 4) * Math.PI) * 0.5;
        const heightScale = isRuined
          ? 0.25
          : bFlags & BuildingFlags.UnderConstruction
            ? Math.max(0.22, buildProg)
            : 1.0;

        getTeamColor(team, owner, this.colorScratch);
        if (isRuined) {
          this.colorScratch.setHex(0x4b4843);
        } else if (bFlags & BuildingFlags.UnderConstruction) {
          this.colorScratch.multiplyScalar(0.75);
        } else if (hpRatio < 0.5) {
          this.colorScratch.multiplyScalar(hpRatio < 0.3 ? 0.68 : 0.82);
        }
        if (!inLiveVision) {
          this.colorScratch.multiplyScalar(0.5);
        }

        if (isRuined) {
          const rScale = kind === BuildingKind.CivilianLarge || kind === BuildingKind.Factory ? 1.25 : 0.92;
          if (nRuinedRubble < 256) {
            this.writeMatrix(this.ruinedRubbleMesh, nRuinedRubble++, x, y, z, yaw, rScale, rScale, rScale);
          }
        } else {
          switch (kind) {
            case BuildingKind.Barracks:
              if (nBarracks < 256) {
                this.writeMatrix(this.barracksMesh, nBarracks, x, y, z, team === 1 ? Math.PI : 0, 1, heightScale, 1);
                this.barracksMesh.setColorAt(nBarracks, this.colorScratch);
                nBarracks++;
              }
              break;
            case BuildingKind.Factory:
              if (nFactory < 256) {
                this.writeMatrix(this.factoryMesh, nFactory, x, y, z, team === 1 ? Math.PI : 0, 1, heightScale, 1);
                this.factoryMesh.setColorAt(nFactory, this.colorScratch);
                // Living industrial Factory smokestacks (gentle dark smoke when operational; frozen when paused)
                if (
                  !isPaused &&
                  this.suppressVfxFrames === 0 &&
                  (bFlags & BuildingFlags.UnderConstruction) === 0 &&
                  inLiveVision &&
                  frustumH < 56 &&
                  ((this.frameCounter + i * 3) % 18) === 0
                ) {
                  const flip = team === 1 ? -1 : 1;
                  this.vfx.spawnSmokePuff(
                    x - 1.55 * flip,
                    y + 4.8,
                    z - 1.35 * flip,
                    0.22,
                    0.86,
                    1.25,
                    0.24
                  );
                }
                nFactory++;
              }
              break;
            case BuildingKind.Helipad:
              if (nHelipad < 256) {
                this.writeMatrix(this.helipadMesh, nHelipad, x, y, z, 0, 1, heightScale, 1);
                this.helipadMesh.setColorAt(nHelipad, this.colorScratch);
                nHelipad++;
              }
              break;
            case BuildingKind.CivilianSmall: {
              if (nCivSmall < 512) {
                this.writeMatrix(this.civSmallMesh, nCivSmall, x, y, z, yaw, 1, heightScale, 1);
                this.colorScratch.setHex(hpRatio < 0.3 ? 0x857c75 : hpRatio < 0.5 ? 0xa39a92 : 0xffffff);
                if (!inLiveVision) this.colorScratch.multiplyScalar(0.72);
                this.civSmallMesh.setColorAt(nCivSmall, this.colorScratch);
                nCivSmall++;
              }
              break;
            }
            case BuildingKind.CivilianLarge: {
              if (nCivLarge < 512) {
                this.writeMatrix(this.civLargeMesh, nCivLarge, x, y, z, yaw, 1, heightScale, 1);
                this.colorScratch.setHex(hpRatio < 0.3 ? 0x857c75 : hpRatio < 0.5 ? 0xa39a92 : 0xffffff);
                if (!inLiveVision) this.colorScratch.multiplyScalar(0.72);
                this.civLargeMesh.setColorAt(nCivLarge, this.colorScratch);
                nCivLarge++;
              }
              break;
            }
            case BuildingKind.OilDerrick: {
              if (nOilDerrick < 64) {
                if (team === 255) {
                  // Crisp warm sandstone/ochre neutral trim clearly distinct from sunlit steel & all 4 teams
                  this.colorScratch.setHex(0xdfd6c5);
                } else {
                  // Vibrant canonical team primary color for team-shared strategic Oil Derricks
                  this.colorScratch.setHex(getTeamPrimaryHex(team));
                }
                if (!inLiveVision) {
                  this.colorScratch.multiplyScalar(0.55);
                }
                this.writeMatrix(this.oilDerrickMesh, nOilDerrick, x, y, z, 0, 1, 1, 1);
                this.oilDerrickMesh.setColorAt(nOilDerrick, this.colorScratch);
                // Rocking pumpjack beam ("nodding donkey"): stationary when Neutral, rhythmic when captured!
                const beamAngle =
                  team === 255 ? 0.1 : Math.sin(this.elapsedSec * 2.6 + entityId * 1.17) * 0.28;
                this.writeEulerMatrix(
                  this.oilPumpjackMesh,
                  nOilDerrick,
                  x + 0.68,
                  y + 2.02,
                  z + 0.22,
                  0,
                  0,
                  beamAngle
                );
                this.oilPumpjackMesh.setColorAt(nOilDerrick, this.colorScratch);
                nOilDerrick++;
              }
              break;
            }
          }

          // Civilian building rooftop garrison flag model: always visible in non-FoW AND sticky last-seen in FoW!
          if (
            garrison > 0 &&
            (kind === BuildingKind.CivilianSmall || kind === BuildingKind.CivilianLarge) &&
            nGarFlags < 512
          ) {
            const flagY = kind === BuildingKind.CivilianLarge ? y + 3.05 : y + 2.55;
            const garTeamHex = getTeamPrimaryHex(team);
            this.colorScratch.setHex(garTeamHex);
            if (!inLiveVision) {
              this.colorScratch.multiplyScalar(0.55);
            }
            this.writeMatrix(this.garrisonFlagMesh, nGarFlags, x + 0.35, flagY, z - 0.25, 0.35);
            this.garrisonFlagMesh.setColorAt(nGarFlags, this.colorScratch);
            nGarFlags++;
          }
        }

        if (isSelected && render3D && nSelRing < MAX_UNITS + 64) {
          const rScale =
            kind === BuildingKind.Factory ? 3.5 : kind === BuildingKind.OilDerrick ? 2.95 : 2.75;
          this.writeMatrix(this.selectionRingMesh, nSelRing, x, y + 0.18, z, 0, rScale, 1, rScale);
          nSelRing++;
        }

        // Building HP / Construction / Production / Capture / Garrison bars + RA2 burning/smoking <50% HP storytelling
        if (!isRuined && frustumH < 80) {
          if (kind === BuildingKind.OilDerrick) {
            // Indestructible strategic structure: never render HP bar or damage fire; show capture bar only
            if ((bFlags & BuildingFlags.Capturing) !== 0 && inLiveVision) {
              const capHex = garrison !== 255 ? getTeamPrimaryHex(garrison) : 0x52c4ff;
              this.vfx.pushBar(x, y + 5.25, z, buildProg, 3.8, 0.44, 1.5, capHex);
            }
          } else {
            if (hpRatio >= 0.52 && trackedInfo && trackedInfo.burningSeeded) {
              trackedInfo.burningSeeded = false;
            }
            if (
              !isPaused &&
              hpRatio < 0.5 &&
              (bFlags & BuildingFlags.UnderConstruction) === 0 &&
              inLiveVision
            ) {
              const topY =
                kind === BuildingKind.CivilianLarge || kind === BuildingKind.Factory ? y + 2.95 : y + 2.15;
              const intense = hpRatio < 0.3;
              const burnCadence = intense ? 3 : 5;
              const needsInitialSeed = trackedInfo !== undefined && !trackedInfo.burningSeeded;
              if (needsInitialSeed && trackedInfo) {
                trackedInfo.burningSeeded = true;
                // Seed an immediate rising dark smoke column + roof flame on the first damaged frame
                this.vfx.spawnSmokePuff(x - 0.35, topY + 0.55, z + 0.2, 0.45, 1.35, 1.45, 0.08);
                this.vfx.spawnSmokePuff(x + 0.25, topY + 1.25, z - 0.25, 0.62, 1.48, 1.35, 0.11);
                this.vfx.spawnDamageFire(x, topY, z, intense);
              } else if ((this.frameCounter + i * 3) % burnCadence === 0) {
                const slot = (this.frameCounter + i) % 3;
                const ox = slot === 0 ? -0.45 : slot === 1 ? 0.48 : 0.0;
                const oz = slot === 0 ? 0.35 : slot === 1 ? -0.32 : -0.42;
                this.vfx.spawnDamageFire(x + ox, topY, z + oz, intense);
              }
            }
            const barW = kind === BuildingKind.Factory ? 4.4 : 3.2;
            const barH = 0.36;
            const showHpBar = isSelected || hpRatio < 0.98;
            if (showHpBar) {
              const barY = y + 3.8;
              this.vfx.pushBar(x, barY, z, hpRatio, barW, barH, 0);
              if (isSelected && this.getControlGroupForEntity) {
                const groupNum = this.getControlGroupForEntity(entityId);
                if (groupNum >= 1 && groupNum <= 9) {
                  const badgeSize = 0.92;
                  this.vfx.pushGroupBadge(
                    x,
                    barY,
                    z,
                    -barW * 0.5 + badgeSize * 0.38,
                    barH * 0.5 + badgeSize * 0.44,
                    badgeSize,
                    groupNum
                  );
                }
              }
            }
            if (bFlags & BuildingFlags.UnderConstruction) {
              this.vfx.pushBar(x, y + 4.35, z, buildProg, barW, 0.32, 1);
            } else if (
              inLiveVision &&
              (kind === BuildingKind.Barracks ||
                kind === BuildingKind.Factory ||
                kind === BuildingKind.Helipad)
            ) {
              let nextBarY = showHpBar ? y + 4.38 : y + 3.85;
              if ((bFlags & BuildingFlags.Producing) !== 0) {
                // Active unit production progress bar (meta bits 24..31 = 0..255 progress ratio)
                const prodProg = Math.max(0.02, Math.min(1.0, garrison / 255));
                this.vfx.pushBar(x, nextBarY, z, prodProg, barW, 0.32, 1.5, 0x38bdf8);
                nextBarY += 0.46;
              }
              if (
                (kind === BuildingKind.Factory || kind === BuildingKind.Helipad) &&
                (bFlags & (BuildingFlags.RepairingUnit | BuildingFlags.ReloadingHeli)) !== 0
              ) {
                // Active docked Tank/Heli repair/service progress bar (emerald green, neatly stacked)
                const repProg = Math.max(0.02, Math.min(1.0, buildProg));
                this.vfx.pushBar(x, nextBarY, z, repProg, barW, 0.32, 1.5, 0x34d399);
              }
            }
            if (garrison > 0 && (kind === BuildingKind.CivilianSmall || kind === BuildingKind.CivilianLarge)) {
              const cap = kind === BuildingKind.CivilianLarge ? 12 : 6;
              const flagY = kind === BuildingKind.CivilianLarge ? y + 3.05 : y + 2.55;
              const garTeamHex = getTeamPrimaryHex(team);
              this.colorScratch.setHex(garTeamHex);
              if (!inLiveVision) {
                this.colorScratch.multiplyScalar(0.62);
              }
              this.vfx.pushBar(
                x,
                flagY + 3.2,
                z,
                Math.min(1, garrison / cap),
                kind === BuildingKind.CivilianLarge ? 4.2 : 3.2,
                0.52,
                cap,
                this.colorScratch.getHex()
              );
            }
          }
        }
      }

      if (showIcons && !isRuined) {
        getIconTeamColor(team, this.colorScratch);
        if (!inLiveVision) {
          this.colorScratch.multiplyScalar(0.65);
        }
        let iconIdx = IconIndex.Civilian;
        let mult = 0.88;
        if (kind === BuildingKind.Barracks) {
          iconIdx = IconIndex.Barracks;
          mult = 1.05;
        } else if (kind === BuildingKind.Factory) {
          iconIdx = IconIndex.Factory;
          mult = 1.18;
        } else if (kind === BuildingKind.Helipad) {
          iconIdx = IconIndex.Helipad;
          mult = 1.05;
        } else if (kind === BuildingKind.OilDerrick) {
          iconIdx = IconIndex.OilDerrick;
          mult = 1.14;
          if (team === 255) {
            this.colorScratch.setHex(inLiveVision ? 0xc6d3e3 : 0x778290);
          }
        } else if (kind === BuildingKind.CivilianLarge) {
          mult = 0.88;
        } else {
          mult = 0.72;
        }
        nIcons = this.pushIcon(
          nIcons,
          x,
          y + 3.2,
          z,
          iconIdx,
          baseIconScale * mult,
          this.colorScratch
        );
        if (
          kind === BuildingKind.OilDerrick &&
          (bFlags & BuildingFlags.Capturing) !== 0 &&
          inLiveVision
        ) {
          const capHex = garrison !== 255 ? getTeamPrimaryHex(garrison) : 0x52c4ff;
          this.colorScratch.setHex(capHex);
          const pulse = 1.32 + Math.sin(this.elapsedSec * 7.5 + entityId) * 0.14;
          nIcons = this.pushIcon(
            nIcons,
            x,
            y + 3.4,
            z,
            IconIndex.SelectionBracket,
            baseIconScale * mult * pulse,
            this.colorScratch
          );
        }
        if (isSelected) {
          nIcons = this.pushIcon(
            nIcons,
            x,
            y + 3.4,
            z,
            IconIndex.SelectionBracket,
            baseIconScale * mult * 1.35,
            SELECTION_COLOR
          );
        }
      }
    }

    // Detect any previously alive buildings destroyed between rendered frames
    // (including inside multi-tick stepTicks/catch-up bursts) and spawn persistent rubble.
    if (this.trackedBuildings.size > 0) {
      for (const [bId, info] of this.trackedBuildings) {
        if (info.seenFrame === this.frameCounter) continue;
        this.trackedBuildings.delete(bId);
        if (
          this.isCellExplored(info.x, info.z) &&
          !this.vfx.hasRubbleNear(info.x, info.z, 1.8)
        ) {
          const rScale = Math.max(0.92, Math.min(1.5, info.fpX / 3.4));
          this.vfx.spawnRubblePile(info.x, info.y, info.z, rScale);
          // A building that vanished out of sight fell some time ago: leave rubble, no blast.
          if (this.suppressVfxFrames === 0 && info.inLiveVision) {
            this.vfx.spawnExplosion(
              info.x,
              info.y + 0.4,
              info.z,
              4.2,
              0xff4d4d,
              true,
              this.sampleCraterPlacement(info.x, info.z, 4.2)
            );
            this.sfx?.playWorld('collapse', info.x, info.z, 1.15);
          }
        }
      }
    }

    // --- 3. Scrap Piles (live sync + FoW filter) ---
    const sCount = this.sim.getScrapCount();
    const sf32 = this.sim.views.scrapF32;
    const su32 = this.sim.views.scrapU32;
    let nScrap3D = 0;

    for (let i = 0; i < sCount; i++) {
      const b = i * SCRAP_STRIDE_WORDS;
      const sx = sf32[b + ScrapWord.PosX];
      const sy = sf32[b + ScrapWord.PosY];
      const sz = sf32[b + ScrapWord.PosZ];
      if (!this.isCellVisible(sx, sz)) continue;
      const sdx = sx - camTx;
      const sdz = sz - camTz;
      const sAlongR = sdx * gRx + sdz * gRz;
      const sAlongF = sdx * gFx + sdz * gFz;
      if (sAlongR < -cullHalfR || sAlongR > cullHalfR || sAlongF < -cullHalfF || sAlongF > cullHalfF) {
        continue;
      }

      if (renderBuildings3D) {
        const rot = sf32[b + ScrapWord.Rotation];
        const credits = su32[b + ScrapWord.ValuePacked] & 0xffff;
        const sc = credits >= 250 ? 1.35 : credits >= 150 ? 1.05 : 0.72;
        this.writeMatrix(this.scrapMesh, nScrap3D++, sx, sy, sz, rot, sc, sc, sc);
      }

      if (showIcons) {
        nIcons = this.pushIcon(
          nIcons,
          sx,
          sy + 1.5,
          sz,
          IconIndex.Scrap,
          baseIconScale * 0.72,
          SCRAP_COLOR
        );
      }
    }

    // --- 4. Strategic Map Crosshairs Icons for Active Artillery & Smoke Barrages ---
    if (showIcons) {
      const flares = this.vfx.artilleryFlares;
      for (let i = 0; i < flares.length; i++) {
        const fl = flares[i];
        if (!fl.active) continue;
        const t = fl.age / Math.max(0.1, fl.maxAge);
        const fadeOut = t > 0.88 ? Math.max(0.12, 1.0 - (t - 0.88) / 0.12) : 1.0;
        const fy = Math.max(0.35, this.sim.sampleHeight(fl.x, fl.z));
        this.colorScratch.setHex(fl.isSmoke ? 0x9be2ff : 0xff5a2a);
        nIcons = this.pushIcon(
          nIcons,
          fl.x,
          fy + 3.8,
          fl.z,
          IconIndex.ArtilleryCrosshair,
          baseIconScale * 1.55,
          this.colorScratch,
          fadeOut
        );
      }
    }

    // Flush instanced meshes (upload only active 0..n range; skip empty pools!)
    const flush = (m: THREE.InstancedMesh, n: number, hasColor: boolean) => {
      m.count = n;
      if (n === 0) return;
      m.instanceMatrix.clearUpdateRanges();
      m.instanceMatrix.addUpdateRange(0, n * 16);
      m.instanceMatrix.needsUpdate = true;
      if (hasColor && m.instanceColor) {
        m.instanceColor.clearUpdateRanges();
        m.instanceColor.addUpdateRange(0, n * 3);
        m.instanceColor.needsUpdate = true;
      }
    };

    if (render3D) {
      flush(this.engineerMesh, nEng, true);
      flush(this.infantryMesh, nInf, true);
      flush(this.sandbagMesh, nSandbag, false);
      flush(this.tankHullMesh, nTank, true);
      flush(this.tankTurretMesh, nTank, true);
      flush(this.heliBodyMesh, nHeli, true);
      flush(this.heliRotorMesh, nHeli, false);
      flush(this.heliTailRotorMesh, nHeli, false);
      flush(this.heliShadowMesh, 0, false);
      flush(this.heliAmmoPodsMesh, nHeliLoaded, true);
      flush(this.heliEmptyBeaconMesh, nHeliEmpty, false);
      flush(this.selectionRingMesh, nSelRing, false);
      flush(this.ownUnitRingMesh, nOwnRing, false);
      flush(this.autoRangeRingMesh, nAutoRing, true);

      const flushGhost = (
        m: THREE.InstancedMesh,
        alphaAttr: THREE.InstancedBufferAttribute,
        n: number
      ) => {
        flush(m, n, true);
        if (n > 0) {
          alphaAttr.clearUpdateRanges();
          alphaAttr.addUpdateRange(0, n);
          alphaAttr.needsUpdate = true;
        }
      };
      flushGhost(this.ghostEngineerMesh, this.ghostEngAlpha, nGhostEng);
      flushGhost(this.ghostInfantryMesh, this.ghostInfAlpha, nGhostInf);
      flushGhost(this.ghostSandbagMesh, this.ghostSandbagAlpha, nGhostSandbag);
      flushGhost(this.ghostTankHullMesh, this.ghostTankHullAlpha, nGhostTank);
      flushGhost(this.ghostTankTurretMesh, this.ghostTankTurretAlpha, nGhostTank);
      flushGhost(this.ghostHeliBodyMesh, this.ghostHeliBodyAlpha, nGhostHeli);
      flushGhost(this.ghostHeliRotorMesh, this.ghostHeliRotorAlpha, nGhostHeli);
    }

    // Flush 2-pass GPU Stencil firing-range circles (smoothly fade out 1.0 -> 0.0 into strategic zoom!)
    this.activeRangeCircleCount = nRangeCircles;
    const showRangeRings = nRangeCircles > 0 && render3D;
    this.rangeMaskMesh.visible = showRangeRings;
    this.rangeRingMesh.visible = showRangeRings;
    flush(this.rangeMaskMesh, showRangeRings ? nRangeCircles : 0, false);
    flush(this.rangeRingMesh, showRangeRings ? nRangeCircles : 0, false);

    if (renderBuildings3D) {
      flush(this.barracksMesh, nBarracks, true);
      flush(this.factoryMesh, nFactory, true);
      flush(this.helipadMesh, nHelipad, true);
      flush(this.civSmallMesh, nCivSmall, true);
      flush(this.civLargeMesh, nCivLarge, true);
      flush(this.oilDerrickMesh, nOilDerrick, true);
      flush(this.oilPumpjackMesh, nOilDerrick, true);
      flush(this.ruinedRubbleMesh, nRuinedRubble, false);
      flush(this.garrisonFlagMesh, nGarFlags, true);
      flush(this.scrapMesh, nScrap3D, false);
    }

    this.vfx.flushBars(this.isoCamera.camera);

    // Update GPU tactical icon billboards
    this.iconMesh.visible = showIcons && nIcons > 0;
    if (this.iconMesh.visible) {
      this.isoCamera.camera.matrixWorld.extractBasis(this.camRight, this.camUp, this.pos3);
      this.iconMat.uniforms.uCamRight.value.copy(this.camRight);
      this.iconMat.uniforms.uCamUp.value.copy(this.camUp);
      this.iconMat.uniforms.uOpacity.value = iconBlend;
      this.iconGeo.instanceCount = nIcons;
      this.iconPosAttr.clearUpdateRanges();
      this.iconPosAttr.addUpdateRange(0, nIcons * 3);
      this.iconPosAttr.needsUpdate = true;
      this.iconColorAttr.clearUpdateRanges();
      this.iconColorAttr.addUpdateRange(0, nIcons * 3);
      this.iconColorAttr.needsUpdate = true;
      this.iconMetaAttr.clearUpdateRanges();
      this.iconMetaAttr.addUpdateRange(0, nIcons * 3);
      this.iconMetaAttr.needsUpdate = true;
    }

    // Update multi-hop Shift+RMB queued order chains + waypoint diamond nodes
    // Subdivide every segment every ~1.5 tiles along terrain/road/bridge surface so hills & ridges
    // NEVER occlude the middle of a waypoint path!
    const orderChains = this.sim.getSelectedOrderChains();
    const nodeScale = Math.max(0.75, Math.min(2.1, frustumH * 0.028));
    let activeOrderSegmentCount = 0;
    for (let c = 0; c < orderChains.length; c++) {
      const ch = orderChains[c];
      const wps = ch.waypoints;
      if (!wps || wps.length === 0) continue;
      let prevX = ch.x;
      let prevZ = ch.z;
      for (let w = 0; w < wps.length; w++) {
        const wp = wps[w];
        const nextX = wp.x;
        const nextZ = wp.z;
        const nextY = this.sampleOverlaySurfaceY(nextX, nextZ, 0.28);
        const kindLower = (wp.kind || '').toLowerCase();
        const isAttack = kindLower.includes('attack');
        const isUtility =
          kindLower.includes('build') ||
          kindLower.includes('repair') ||
          kindLower.includes('scrap') ||
          kindLower.includes('reload') ||
          kindLower.includes('garrison');
        this.colorScratch.setHex(isAttack ? 0xff595e : isUtility ? 0xffd43b : 0x4ef28e);

        const segDist = Math.hypot(nextX - prevX, nextZ - prevZ);
        const subSteps = Math.max(1, Math.min(128, Math.ceil(segDist / 1.5)));
        let sx0 = prevX;
        let sz0 = prevZ;
        let sy0 = this.sampleOverlaySurfaceY(sx0, sz0, 0.28);
        let emittedAny = false;
        for (let s = 1; s <= subSteps; s++) {
          const t = s / subSteps;
          const sx1 = prevX + (nextX - prevX) * t;
          const sz1 = prevZ + (nextZ - prevZ) * t;
          const midY = this.sampleOverlaySurfaceY((sx0 + sx1) * 0.5, (sz0 + sz1) * 0.5, 0.28);
          const sy1 = this.sampleOverlaySurfaceY(sx1, sz1, 0.28);
          const lift0 = Math.max(sy0, midY);
          const lift1 = Math.max(sy1, midY);
          if (nOrderVerts + 2 <= MAX_ORDER_VERTS) {
            const o = nOrderVerts * 3;
            this.orderPositions[o] = sx0;
            this.orderPositions[o + 1] = lift0;
            this.orderPositions[o + 2] = sz0;
            this.orderPositions[o + 3] = sx1;
            this.orderPositions[o + 4] = lift1;
            this.orderPositions[o + 5] = sz1;
            this.orderColors[o] = this.colorScratch.r;
            this.orderColors[o + 1] = this.colorScratch.g;
            this.orderColors[o + 2] = this.colorScratch.b;
            this.orderColors[o + 3] = this.colorScratch.r;
            this.orderColors[o + 4] = this.colorScratch.g;
            this.orderColors[o + 5] = this.colorScratch.b;
            nOrderVerts += 2;
            emittedAny = true;
          }
          sx0 = sx1;
          sy0 = sy1;
          sz0 = sz1;
        }
        if (emittedAny) {
          activeOrderSegmentCount++;
        }

        if (nOrderNodes < MAX_ORDER_NODES) {
          this.writeMatrix(
            this.orderNodeMesh,
            nOrderNodes,
            nextX,
            nextY + 0.05,
            nextZ,
            Math.PI * 0.25,
            nodeScale,
            1,
            nodeScale
          );
          this.orderNodeMesh.setColorAt(nOrderNodes, this.colorScratch);
          nOrderNodes++;
        }
        prevX = nextX;
        prevZ = nextZ;
      }
    }

    this.activeOrderLineCount = activeOrderSegmentCount;
    this.orderGeo.setDrawRange(0, nOrderVerts);
    if (nOrderVerts > 0) {
      const orderPosAttr = this.orderGeo.attributes.position as THREE.BufferAttribute;
      const orderColAttr = this.orderGeo.attributes.color as THREE.BufferAttribute;
      orderPosAttr.clearUpdateRanges();
      orderPosAttr.addUpdateRange(0, nOrderVerts * 3);
      orderPosAttr.needsUpdate = true;
      orderColAttr.clearUpdateRanges();
      orderColAttr.addUpdateRange(0, nOrderVerts * 3);
      orderColAttr.needsUpdate = true;
    }
    flush(this.orderNodeMesh, nOrderNodes, true);
  }

  /**
   * Returns current sub-frame rendered positions of all active 3D shells & rockets
   * (zero per-frame overhead — extracted directly from instanced matrices only when queried).
   */
  public getRenderedProjectiles(): Array<{ kind: 'shell' | 'rocket'; x: number; y: number; z: number }> {
    const out: Array<{ kind: 'shell' | 'rocket'; x: number; y: number; z: number }> = [];
    for (let i = 0; i < this.tankShellMesh.count; i++) {
      this.tankShellMesh.getMatrixAt(i, this.m4);
      this.pos3.setFromMatrixPosition(this.m4);
      out.push({ kind: 'shell', x: this.pos3.x, y: this.pos3.y, z: this.pos3.z });
    }
    for (let i = 0; i < this.rocketDartMesh.count; i++) {
      this.rocketDartMesh.getMatrixAt(i, this.m4);
      this.pos3.setFromMatrixPosition(this.m4);
      out.push({ kind: 'rocket', x: this.pos3.x, y: this.pos3.y, z: this.pos3.z });
    }
    return out;
  }

  private updateProjectiles(isPaused: boolean): void {
    const count = this.sim.getProjectileCount();
    const f32 = this.sim.views.projectilesF32;
    const u32 = this.sim.views.projectilesU32;
    const frustumH = this.isoCamera.frustumHalfH;
    const allowVfx = !isPaused && this.suppressVfxFrames === 0;
    const curTick = this.sim.getTick();
    const isNewTick = this.suppressVfxFrames === 0 && curTick !== this.lastFxTick;
    // Smooth sub-tick interpolation factor [0..1] between Prev and Pos (frozen cleanly when paused)
    const alpha = this.sim.projectileInterpAlpha;
    const tankGravityDt2 = 18.0 * SIM_TICK_DT * SIM_TICK_DT;
    // Sleek, crisp Tank shells (scaled down for 2x faster shells, still clearly heftier than bullet bolts)
    const shellScale = Math.max(0.72, Math.min(1.32, frustumH * 0.028));
    const artyShellScale = Math.max(1.35, Math.min(2.6, frustumH * 0.052));
    const smokeShellScale = Math.max(1.15, Math.min(2.2, frustumH * 0.044));
    const rocketScale = Math.max(0.88, Math.min(1.55, frustumH * 0.032));

    this.vfx.beginDirectBolts();

    let verts = 0;
    let nShells = 0;
    let nArtyShells = 0;
    let nSmokeShells = 0;
    let nRockets = 0;
    for (let i = 0; i < count; i++) {
      const pb = i * PROJECTILE_STRIDE_WORDS;
      const meta = u32[pb + ProjectileWord.MetaPacked];
      const kind = (meta & 0xff) as ProjectileKind;
      const team = (meta >>> 8) & 0xff;
      const pFlags = (meta >>> 16) & 0xffff;

      const px = f32[pb + ProjectileWord.PosX];
      const py = f32[pb + ProjectileWord.PosY];
      const pz = f32[pb + ProjectileWord.PosZ];
      const prevX = f32[pb + ProjectileWord.PrevX];
      const prevY = f32[pb + ProjectileWord.PrevY];
      const prevZ = f32[pb + ProjectileWord.PrevZ];

      const dx = px - prevX;
      const dy = py - prevY;
      const dz = pz - prevZ;

      // Sub-frame interpolated world position & tangent direction (zero overshoot, smooth at 60+ FPS!)
      const rx = prevX + dx * alpha;
      let ry = prevY + dy * alpha;
      const rz = prevZ + dz * alpha;
      let dirX = dx;
      let dirY = dy;
      let dirZ = dz;
      if (kind === ProjectileKind.TankShell && alpha < 0.999) {
        // Exact parabolic curve & smooth pitch tangent for TankShell gravity (18.0 m/s^2) over 0.05s tick
        ry += 0.5 * tankGravityDt2 * alpha * (1 - alpha);
        dirY = dy + (0.5 - alpha) * tankGravityDt2;
      }

      // Smoke trail behind rockets and steep fiery smoke trail behind falling artillery shells
      if (
        allowVfx &&
        (kind === ProjectileKind.Bazooka || kind === ProjectileKind.HeliRocket) &&
        ((this.frameCounter + i) & 1) === 0
      ) {
        this.vfx.spawnSmokePuff(rx, ry, rz, 0.16, 0.56, 0.42, 0.66);
      } else if (allowVfx && kind === ProjectileKind.ArtilleryShell) {
        this.vfx.spawnSmokePuff(rx, ry, rz, 0.34, 1.25, 0.72, 0.32);
        this.vfx.spawnMuzzleFlash(rx, ry, rz, 0.85, 0xff7b1a, 0.14);
      } else if (allowVfx && kind === ProjectileKind.SmokeShell) {
        this.vfx.spawnSmokePuff(rx, ry, rz, 0.24, 0.96, 0.8, 0.86, 0xd8e4ef, 0.45, 0.94, 0.28);
      }

      // Spawn crisp explosion shockwaves + scorch craters on explosive impacts (fires on new ticks, including paused stepTicks)
      if (
        (allowVfx || isNewTick) &&
        (pFlags & ProjectileFlags.ImpactedThisTick) !== 0 &&
        (kind === ProjectileKind.TankShell ||
          kind === ProjectileKind.HeliRocket ||
          kind === ProjectileKind.Bazooka ||
          kind === ProjectileKind.ArtilleryShell ||
          kind === ProjectileKind.SmokeShell)
      ) {
        if (kind === ProjectileKind.ArtilleryShell) {
          this.vfx.spawnArtilleryExplosion(
            px,
            py,
            pz,
            5.5,
            this.sampleCraterPlacement(px, pz, 5.5)
          );
          this.sfx?.playWorld('artilleryBoom', px, pz, 1.45);
        } else if (kind === ProjectileKind.SmokeShell) {
          this.vfx.spawnSmokeShellImpact(px, py, pz, SMOKE_CLOUD_RADIUS);
          this.sfx?.playWorld('smokePop', px, pz, 1.0);
        } else {
          const radius =
            kind === ProjectileKind.TankShell
              ? 3.8
              : kind === ProjectileKind.HeliRocket
                ? 3.4
                : 2.2;
          const col = kind === ProjectileKind.TankShell ? 0xffb703 : 0xff6b35;
          this.vfx.spawnExplosion(
            px,
            py,
            pz,
            radius,
            col,
            true,
            this.sampleCraterPlacement(px, pz, radius)
          );
          this.sfx?.playWorld('explosion', px, pz, radius / 3.2);
        }
      }

      // 3D Heavy Tank Shells, Incoming Artillery Shells, Rocket Darts, and Small Fast 3D Bullet Bolts
      const dLen = Math.hypot(dirX, dirY, dirZ);
      if (kind === ProjectileKind.ArtilleryShell && nArtyShells < MAX_ARTILLERY_SHELLS) {
        this.pos3.set(rx, ry, rz);
        if (dLen > 0.001) {
          this.dirScratch.set(dirX / dLen, dirY / dLen, dirZ / dLen);
          this.quat.setFromUnitVectors(this.zAxis, this.dirScratch);
        } else {
          this.quat.identity();
        }
        this.scale3.set(artyShellScale, artyShellScale, artyShellScale);
        this.m4.compose(this.pos3, this.quat, this.scale3);
        this.artilleryShellMesh.setMatrixAt(nArtyShells++, this.m4);
      } else if (kind === ProjectileKind.SmokeShell && nSmokeShells < MAX_ARTILLERY_SHELLS) {
        this.pos3.set(rx, ry, rz);
        if (dLen > 0.001) {
          this.dirScratch.set(dirX / dLen, dirY / dLen, dirZ / dLen);
          this.quat.setFromUnitVectors(this.zAxis, this.dirScratch);
        } else {
          this.quat.identity();
        }
        this.scale3.set(smokeShellScale, smokeShellScale, smokeShellScale);
        this.m4.compose(this.pos3, this.quat, this.scale3);
        this.smokeShellMesh.setMatrixAt(nSmokeShells++, this.m4);
      } else if (kind === ProjectileKind.TankShell && nShells < MAX_HEAVY_SHELLS) {
        this.pos3.set(rx, ry, rz);
        if (dLen > 0.001) {
          this.dirScratch.set(dirX / dLen, dirY / dLen, dirZ / dLen);
          this.quat.setFromUnitVectors(this.zAxis, this.dirScratch);
        } else {
          this.quat.identity();
        }
        this.scale3.set(shellScale, shellScale, shellScale);
        this.m4.compose(this.pos3, this.quat, this.scale3);
        this.tankShellMesh.setMatrixAt(nShells++, this.m4);
      } else if (
        (kind === ProjectileKind.Bazooka || kind === ProjectileKind.HeliRocket) &&
        nRockets < MAX_ROCKET_DARTS
      ) {
        this.pos3.set(rx, ry, rz);
        if (dLen > 0.001) {
          this.dirScratch.set(dirX / dLen, dirY / dLen, dirZ / dLen);
          this.quat.setFromUnitVectors(this.zAxis, this.dirScratch);
        } else {
          this.quat.identity();
        }
        this.scale3.set(rocketScale, rocketScale, rocketScale);
        this.m4.compose(this.pos3, this.quat, this.scale3);
        this.rocketDartMesh.setMatrixAt(nRockets++, this.m4);
      } else if (
        kind === ProjectileKind.RifleTracer ||
        kind === ProjectileKind.HeliGunTracer
      ) {
        // Render sim-buffer bullet tracers (demo/mock) as compact fast 3D bolts, never line segments!
        this.vfx.pushDirectBulletBolt(
          rx,
          ry,
          rz,
          dirX,
          dirY,
          dirZ,
          kind === ProjectileKind.HeliGunTracer,
          team
        );
      }
    }
    // Zero 1px wireframe line segments: Tank shells, Rockets, and Bullet bolts all render as 3D meshes!
    verts = 0;

    this.activeTankShellCount = nShells;
    this.activeArtilleryShellCount = nArtyShells;
    this.activeSmokeShellCount = nSmokeShells;
    this.activeRocketCount = nRockets;
    this.tankShellMesh.count = nShells;
    if (nShells > 0) {
      this.tankShellMesh.instanceMatrix.clearUpdateRanges();
      this.tankShellMesh.instanceMatrix.addUpdateRange(0, nShells * 16);
      this.tankShellMesh.instanceMatrix.needsUpdate = true;
    }
    this.artilleryShellMesh.count = nArtyShells;
    if (nArtyShells > 0) {
      this.artilleryShellMesh.instanceMatrix.clearUpdateRanges();
      this.artilleryShellMesh.instanceMatrix.addUpdateRange(0, nArtyShells * 16);
      this.artilleryShellMesh.instanceMatrix.needsUpdate = true;
    }
    this.smokeShellMesh.count = nSmokeShells;
    if (nSmokeShells > 0) {
      this.smokeShellMesh.instanceMatrix.clearUpdateRanges();
      this.smokeShellMesh.instanceMatrix.addUpdateRange(0, nSmokeShells * 16);
      this.smokeShellMesh.instanceMatrix.needsUpdate = true;
    }
    this.rocketDartMesh.count = nRockets;
    if (nRockets > 0) {
      this.rocketDartMesh.instanceMatrix.clearUpdateRanges();
      this.rocketDartMesh.instanceMatrix.addUpdateRange(0, nRockets * 16);
      this.rocketDartMesh.instanceMatrix.needsUpdate = true;
    }

    // Consume ABI v2 one-shot FxEventRecords (ShotTracer -> flying bullet bolts, ImpactExplosion, ArtilleryFlare, BuildingCollapse)
    if (this.sim.views.headerU32[HeaderWord.AbiVersion] >= 2) {
      const fxCount = this.sim.views.hudU32[HudWord.FxEventCount];
      if (this.suppressVfxFrames === 0) {
        this.lastFxTick = curTick;
      }

      if (isNewTick) {
        const fxF32 = this.sim.views.fxEventsF32;
        const fxU32 = this.sim.views.fxEventsU32;
        for (let i = 0; i < fxCount; i++) {
          const fb = i * FX_EVENT_STRIDE_WORDS;
          const meta = fxU32[fb + FxEventWord.MetaPacked];
          const fxKind = (meta & 0xff) as FxEventKind;
          const projKind = ((meta >>> 8) & 0xff) as ProjectileKind;
          const team = (meta >>> 16) & 0xff;

          const ox = fxF32[fb + FxEventWord.PosX];
          const oy = fxF32[fb + FxEventWord.PosY];
          const oz = fxF32[fb + FxEventWord.PosZ];

          if (fxKind === FxEventKind.ShotTracer) {
            const ex = fxF32[fb + FxEventWord.EndX];
            const ey = fxF32[fb + FxEventWord.EndY];
            const ez = fxF32[fb + FxEventWord.EndZ];
            this.vfx.spawnFlyingTracer(
              ox,
              oy,
              oz,
              ex,
              ey,
              ez,
              projKind === ProjectileKind.HeliGunTracer,
              team
            );
            this.vfx.spawnMuzzleFlash(ox, oy, oz, 0.38, 0xfff3bf);
            this.sfx?.playWorld('rifle', ox, oz, 0.85);
          } else if (fxKind === FxEventKind.OrdnanceLaunch) {
            if (projKind === ProjectileKind.TankShell) {
              this.vfx.spawnMuzzleFlash(ox, oy, oz, 0.96, 0xffd43b);
              this.vfx.spawnSmokePuff(ox, oy, oz, 0.26, 0.78, 0.48, 0.58);
              this.sfx?.playWorld('tankCannon', ox, oz, 1.0);
            } else {
              this.vfx.spawnMuzzleFlash(ox, oy, oz, 0.62, 0xff922b);
              this.vfx.spawnSmokePuff(ox, oy, oz, 0.22, 0.68, 0.5, 0.65);
              this.sfx?.playWorld('rocket', ox, oz, 0.95);
            }
          } else if (fxKind === FxEventKind.ImpactExplosion) {
            this.playImpactFx(ox, oy, oz, projKind, fxF32[fb + FxEventWord.ScaleOrAge]);
          } else if (fxKind === FxEventKind.ArtilleryFlare) {
            const strikeKind = (meta >>> 8) & 0xff;
            const isSmoke = strikeKind === 1;
            const scatterRadius = fxF32[fb + FxEventWord.EndX] || ARTILLERY_VISIBLE_RADIUS;
            const defaultDur = isSmoke ? SMOKE_IMPACT_DELAY_SEC : ARTILLERY_IMPACT_DELAY_SEC;
            const durationSec =
              fxF32[fb + FxEventWord.EndY] || fxF32[fb + FxEventWord.ScaleOrAge] || defaultDur;
            const isVisible = fxF32[fb + FxEventWord.EndZ] >= 0.5;
            this.playArtilleryFlareFx(ox, oy, oz, scatterRadius, durationSec, isVisible, isSmoke);
            this.onTacticalAlert?.(ox, oz, FxEventKind.ArtilleryFlare);
          } else if (fxKind === FxEventKind.BuildingCollapse) {
            this.playBuildingCollapseFx(
              ox,
              oy,
              oz,
              fxF32[fb + FxEventWord.ScaleOrAge],
              fxF32[fb + FxEventWord.EndY]
            );
          } else if (fxKind === FxEventKind.UnitDeath) {
            this.playUnitDeathFx(ox, oy, oz, projKind as unknown as UnitKind);
          } else if (fxKind === FxEventKind.CreditPopup) {
            const playerId = (meta >>> 24) & 0xff;
            if (
              playerId === this.sim.localPlayerId ||
              (playerId === 255 && team === this.sim.localTeamId)
            ) {
              const amount = Math.round(
                fxF32[fb + FxEventWord.EndX] || fxF32[fb + FxEventWord.ScaleOrAge]
              );
              if (amount > 0) {
                this.vfx.spawnCreditPopup(ox, oy, oz, amount);
              }
            }
          } else if (fxKind === FxEventKind.TacticalAlert) {
            const alertKind = (meta >>> 8) & 0xff;
            const playerId = (meta >>> 24) & 0xff;
            if (
              team === this.sim.localTeamId &&
              (playerId === this.sim.localPlayerId || playerId === 255)
            ) {
              this.onTacticalAlert?.(ox, oz, alertKind);
            }
          } else if (fxKind === FxEventKind.MapPing) {
            const pingCode = (meta >>> 8) & 0xff;
            const playerId = (meta >>> 24) & 0xff;
            if (playerId !== this.sim.localPlayerId) {
              this.vfx.addPing(ox, oz, pingCodeToKind(pingCode));
              this.sfx?.playUi('ping');
              this.onTacticalAlert?.(ox, oz, FxEventKind.MapPing);
            }
          }
        }
      }
    }

    this.tracerGeo.setDrawRange(0, verts);
    if (verts > 0) {
      const tPosAttr = this.tracerGeo.attributes.position as THREE.BufferAttribute;
      const tColAttr = this.tracerGeo.attributes.color as THREE.BufferAttribute;
      tPosAttr.clearUpdateRanges();
      tPosAttr.addUpdateRange(0, verts * 3);
      tPosAttr.needsUpdate = true;
      tColAttr.clearUpdateRanges();
      tColAttr.addUpdateRange(0, verts * 3);
      tColAttr.needsUpdate = true;
    }
  }

  /**
   * Call when the building list is replaced rather than advanced (view switch, replay seek, new
   * baseline), so that buildings missing from the new list are not shown collapsing.
   */
  public forgetTrackedBuildings(): void {
    this.trackedBuildings.clear();
  }

  // One-shot effects, shared by the offline FX buffer and the multiplayer callbacks in main.ts.

  public playImpactFx(
    x: number,
    y: number,
    z: number,
    kind: ProjectileKind,
    eventRadius: number
  ): void {
    const radius = Math.max(1.8, eventRadius || 3.2);
    if (kind === ProjectileKind.ArtilleryShell) {
      const r = Math.max(5.5, radius);
      this.vfx.spawnArtilleryExplosion(x, y, z, r, this.sampleCraterPlacement(x, z, r));
      this.sfx?.playWorld('artilleryBoom', x, z, 1.45);
    } else if (kind === ProjectileKind.SmokeShell) {
      this.vfx.spawnSmokeShellImpact(x, y, z, Math.max(4.0, eventRadius || SMOKE_CLOUD_RADIUS));
      this.sfx?.playWorld('smokePop', x, z, 1.0);
    } else {
      const crater = this.sampleCraterPlacement(x, z, radius);
      this.vfx.spawnExplosion(x, y, z, radius, 0xff922b, true, crater);
      this.sfx?.playWorld('explosion', x, z, radius / 3.2);
    }
  }

  public playBuildingCollapseFx(
    x: number,
    y: number,
    z: number,
    eventRadius: number,
    footprintX: number
  ): void {
    const radius = Math.max(3.6, eventRadius || 4.8);
    const rubbleScale = Math.max(0.85, Math.min(1.55, (footprintX || 3.6) / 3.4));
    const crater = this.sampleCraterPlacement(x, z, radius);
    this.vfx.spawnExplosion(x, y, z, radius, 0xff4d4d, true, crater);
    this.vfx.spawnRubblePile(x, this.sim.sampleHeight(x, z), z, rubbleScale);
    this.sfx?.playWorld('collapse', x, z, 1.25);
  }

  public playUnitDeathFx(x: number, y: number, z: number, kind: UnitKind): void {
    this.fowGhosts.notifyUnitDeath(x, z, 1.5);
    if (kind === UnitKind.Helicopter) {
      this.vfx.spawnExplosion(x, y, z, 3.6, 0xff6b35, false);
      this.sfx?.playWorld('explosion', x, z, 1.15);
    } else if (kind === UnitKind.Tank) {
      const crater = this.sampleCraterPlacement(x, z, 3.2);
      this.vfx.spawnExplosion(x, y, z, 3.2, 0xff922b, true, crater);
      this.sfx?.playWorld('explosion', x, z, 1.05);
    } else {
      this.vfx.spawnSmokePuff(x, y + 0.3, z, 0.22, 0.62, 0.55, 0.35);
    }
  }

  public playArtilleryFlareFx(
    x: number,
    y: number,
    z: number,
    scatterRadius: number,
    durationSec: number,
    isVisible: boolean,
    isSmoke: boolean
  ): void {
    this.vfx.spawnArtilleryFlare(x, y, z, scatterRadius, durationSec, isVisible, isSmoke);
    this.sfx?.playWorld(isSmoke ? 'smokeFlare' : 'artilleryFlare', x, z, 1.15);
  }

  public updateFormationPreview(preview: FormationPreviewState): void {
    if (!preview.active || preview.unitCount === 0) {
      this.formationLine.visible = false;
      this.formationArrowMesh.visible = false;
      this.formationDotsMesh.count = 0;
      this.sim.clearFormationPreviewCache();
      return;
    }

    const y0 = this.sim.sampleHeight(preview.x0, preview.z0) + 0.45;
    const y1 = this.sim.sampleHeight(preview.x1, preview.z1) + 0.45;

    this.formationLinePositions[0] = preview.x0;
    this.formationLinePositions[1] = y0;
    this.formationLinePositions[2] = preview.z0;
    this.formationLinePositions[3] = preview.x1;
    this.formationLinePositions[4] = y1;
    this.formationLinePositions[5] = preview.z1;
    (this.formationLineGeo.attributes.position as THREE.BufferAttribute).needsUpdate = true;
    this.formationLine.visible = true;

    const dx = preview.x1 - preview.x0;
    const dz = preview.z1 - preview.z0;
    const len = Math.hypot(dx, dz);
    const dotScale = Math.max(0.8, this.isoCamera.frustumHalfH * 0.025);

    if (len < 1.0) {
      this.formationArrowMesh.visible = false;
      this.writeMatrix(this.formationDotsMesh, 0, preview.x0, y0, preview.z0, 0, dotScale, 1, dotScale);
      this.formationDotsMesh.count = 1;
      this.formationDotsMesh.instanceMatrix.needsUpdate = true;
      return;
    }

    // Crisp facing-direction arrowhead at drag tip `(x1, z1)` pointing along `start -> end`
    const ux = dx / len;
    const uz = dz / len;
    const arrowScale = Math.max(0.85, Math.min(2.6, this.isoCamera.frustumHalfH * 0.038));
    this.formationArrowMesh.position.set(preview.x1, y1 + 0.05, preview.z1);
    this.formationArrowMesh.rotation.set(0, Math.atan2(ux, uz), 0);
    this.formationArrowMesh.scale.set(arrowScale, 1, arrowScale);
    this.formationArrowMesh.visible = true;

    // Use exact multi-row, radius-aware, terrain-snapped slots from `rts-wasm::preview_formation_slots`
    const exactSlots = this.sim.getFormationPreviewSlots(preview.x0, preview.z0, preview.x1, preview.z1);
    if (exactSlots && exactSlots.length >= 2) {
      const n = Math.min(exactSlots.length >> 1, this.maxFormationDots);
      for (let i = 0; i < n; i++) {
        const fx = exactSlots[i * 2];
        const fz = exactSlots[i * 2 + 1];
        const fy = this.sim.sampleHeight(fx, fz) + 0.42;
        this.writeMatrix(this.formationDotsMesh, i, fx, fy, fz, 0, dotScale, 1, dotScale);
      }
      this.formationDotsMesh.count = n;
    } else {
      // Reversed-axis fallback matching sim contract: short drag (<=4) -> 8 abreast 2x wide spacing,
      // long drag (>=22) -> 1 abreast single-file column facing (ux, uz) anchored at (x0, z0)
      const n = Math.min(preview.unitCount, this.maxFormationDots);
      const tNarrow = Math.max(0, Math.min(1, (len - 4.0) / 18.0));
      const perRow = Math.max(1, Math.min(n, Math.round(8 - 7 * tNarrow)));
      const latStep = 2.8 * (2.7 - 1.7 * tNarrow);
      const rowStep = 2.8 * (2.0 - 1.0 * tNarrow);
      // Right vector = (-uz, ux), Back vector = (-ux, -uz)
      const rightX = -uz;
      const rightZ = ux;
      for (let i = 0; i < n; i++) {
        const row = (i / perRow) | 0;
        const col = i % perRow;
        const rowCount = Math.min(perRow, n - row * perRow);
        const colOff = (col - (rowCount - 1) * 0.5) * latStep;
        const fx = preview.x0 + rightX * colOff - ux * row * rowStep;
        const fz = preview.z0 + rightZ * colOff - uz * row * rowStep;
        const fy = this.sim.sampleHeight(fx, fz) + 0.42;
        this.writeMatrix(this.formationDotsMesh, i, fx, fy, fz, 0, dotScale, 1, dotScale);
      }
      this.formationDotsMesh.count = n;
    }
    this.formationDotsMesh.instanceMatrix.needsUpdate = true;
  }

  private updateBuildKeepoutOutlines(buildGhost: BuildGhostState): void {
    if (!buildGhost.active) {
      this.keepoutLines.visible = false;
      this.keepoutGeo.setDrawRange(0, 0);
      return;
    }

    const bCount = this.sim.getBuildingCount();
    const bf32 = this.sim.views.buildingsF32;
    const bu32 = this.sim.views.buildingsU32;
    const localTeam = this.sim.localTeamId;
    const mapW = this.sim.getMapWidth();
    const mapH = this.sim.getMapHeight();
    let nVerts = 0;

    const pushDrapedEdge = (ax: number, az: number, bx: number, bz: number) => {
      const len = Math.hypot(bx - ax, bz - az);
      const steps = Math.max(2, Math.min(16, Math.ceil(len / 2.0)));
      let x0 = ax;
      let z0 = az;
      let y0 = this.sampleOverlaySurfaceY(x0, z0, 0.22);
      for (let s = 1; s <= steps; s++) {
        const t = s / steps;
        const x1 = ax + (bx - ax) * t;
        const z1 = az + (bz - az) * t;
        const y1 = this.sampleOverlaySurfaceY(x1, z1, 0.22);
        if (nVerts + 2 <= MAX_KEEPOUT_VERTS) {
          const o = nVerts * 3;
          this.keepoutPositions[o] = x0;
          this.keepoutPositions[o + 1] = y0;
          this.keepoutPositions[o + 2] = z0;
          this.keepoutPositions[o + 3] = x1;
          this.keepoutPositions[o + 4] = y1;
          this.keepoutPositions[o + 5] = z1;
          nVerts += 2;
        }
        x0 = x1;
        y0 = y1;
        z0 = z1;
      }
    };

    for (let i = 0; i < bCount && nVerts + 16 <= MAX_KEEPOUT_VERTS; i++) {
      const b = i * BUILDING_STRIDE_WORDS;
      const bFlags = bu32[b + BuildingWord.FlagsSize] & 0xffff;
      if ((bFlags & BuildingFlags.Alive) === 0 || (bFlags & BuildingFlags.Ruined) !== 0) continue;
      const meta = bu32[b + BuildingWord.MetaPacked];
      const bKind = (meta & 0xff) as BuildingKind;
      const bTeam = (meta >>> 8) & 0xff;
      if (
        bTeam !== localTeam ||
        (bKind !== BuildingKind.Barracks &&
          bKind !== BuildingKind.Factory &&
          bKind !== BuildingKind.Helipad)
      ) {
        continue;
      }
      const bx = bf32[b + BuildingWord.PosX];
      const bz = bf32[b + BuildingWord.PosZ];
      // Only outline same-team buildings within 52 tiles of the ghost or camera center
      if (
        Math.hypot(bx - buildGhost.x, bz - buildGhost.z) > 52 &&
        Math.hypot(bx - this.isoCamera.targetX, bz - this.isoCamera.targetZ) > 58
      ) {
        continue;
      }
      const [fpX, fpZ] = getBuildingFootprint(bKind);
      const rx = fpX * 0.5 + SAME_TEAM_BUILDING_KEEPOUT_TILES;
      const rz = fpZ * 0.5 + SAME_TEAM_BUILDING_KEEPOUT_TILES;
      const xMin = Math.max(1, bx - rx);
      const xMax = Math.min(mapW - 2, bx + rx);
      const zMin = Math.max(1, bz - rz);
      const zMax = Math.min(mapH - 2, bz + rz);
      pushDrapedEdge(xMin, zMin, xMax, zMin);
      pushDrapedEdge(xMax, zMin, xMax, zMax);
      pushDrapedEdge(xMax, zMax, xMin, zMax);
      pushDrapedEdge(xMin, zMax, xMin, zMin);
    }

    this.keepoutLines.visible = nVerts > 0;
    this.keepoutGeo.setDrawRange(0, nVerts);
    if (nVerts > 0) {
      const attr = this.keepoutGeo.attributes.position as THREE.BufferAttribute;
      attr.clearUpdateRanges();
      attr.addUpdateRange(0, nVerts * 3);
      attr.needsUpdate = true;
    }
  }

  public render(
    dt: number,
    formationPreview: FormationPreviewState,
    buildGhost: BuildGhostState,
    rallyLine: RallyLineState,
    isPaused = false,
    artilleryTarget?: ArtilleryTargetState
  ): void {
    this.cratersSpawnedThisFrame = 0;
    const animDt = isPaused ? 0 : dt;
    this.elapsedSec += animDt;
    if (!isPaused) {
      this.frameCounter++;
    }
    this.isoCamera.update(dt);
    this.terrainVisuals.updateWaterTime(this.elapsedSec);
    this.sfx?.updateListener(
      this.isoCamera.targetX,
      this.isoCamera.targetZ,
      this.isoCamera.frustumHalfH,
      this.isoCamera.camera.position.x,
      this.isoCamera.camera.position.y,
      this.isoCamera.camera.position.z
    );

    const iconBlend = this.isoCamera.getIconBlend();
    const world3dOpacity = 1.0 - iconBlend;

    // Update exact screen-covering directional shadows with smooth opacity fade across frustumHalfH 52 -> 80
    // (only disabling shadow pass once world3dOpacity <= 0.01 at full strategic zoom!)
    const frustumH = this.isoCamera.frustumHalfH;
    const shadowsActive = world3dOpacity > 0.01;
    this.sunLight.shadow.intensity = world3dOpacity;
    this.sunLight.castShadow = shadowsActive;
    if (shadowsActive) {
      const visR = frustumH * this.isoCamera.getGroundAspect() + 14;
      const visF = frustumH / this.isoCamera.getIsoPitchSin() + 14;
      const gR = this.isoCamera.groundRight;
      const gF = this.isoCamera.groundForward;
      // Exact half-extents of the visible ground rectangle projected into sun light space
      const halfW = Math.max(
        26,
        Math.abs(gR.x * this.sunRight.x + gR.z * this.sunRight.z) * visR +
          Math.abs(gF.x * this.sunRight.x + gF.z * this.sunRight.z) * visF +
          8
      );
      const halfH = Math.max(
        26,
        Math.abs(gR.x * this.sunUp.x + gR.z * this.sunUp.z) * visR +
          Math.abs(gF.x * this.sunUp.x + gF.z * this.sunUp.z) * visF +
          10
      );
      const texelW = (halfW * 2) / 1024;
      const texelH = (halfH * 2) / 1024;
      const texelStep = Math.max(texelW, texelH);
      const sx = Math.round(this.isoCamera.targetX / texelStep) * texelStep;
      const sz = Math.round(this.isoCamera.targetZ / texelStep) * texelStep;
      const sc = this.sunLight.shadow.camera;
      let shadowDirty = !this.lastShadowsActive || this.lastShadowUpdateSec < 0;
      if (Math.abs(sc.right - halfW) > 0.75 || Math.abs(sc.top - halfH) > 0.75) {
        sc.left = -halfW;
        sc.right = halfW;
        sc.top = halfH;
        sc.bottom = -halfH;
        sc.updateProjectionMatrix();
        shadowDirty = true;
      }
      if (
        shadowDirty ||
        Math.abs(sx - this.lastShadowX) > 1e-3 ||
        Math.abs(sz - this.lastShadowZ) > 1e-3 ||
        this.elapsedSec - this.lastShadowUpdateSec >= 1 / 62
      ) {
        // Sun from NW-high -> casts crisp unified SE/E Red Alert 2 shadows!
        const sunScale = Math.max(1.0, Math.max(halfW, halfH) / 96);
        this.sunLight.position.set(sx - 64 * sunScale, 96 * sunScale, sz - 42 * sunScale);
        this.sunLight.target.position.set(sx, 0, sz);
        this.sunLight.target.updateMatrixWorld();
        this.renderer.shadowMap.needsUpdate = true;
        this.lastShadowX = sx;
        this.lastShadowZ = sz;
        this.lastShadowUpdateSec = this.elapsedSec;
      }
    }
    this.lastShadowsActive = shadowsActive;

    // Sync draped Fog of War texture AND hide/dim forest trees, shrubs & rocks cleanly in FoW
    this.fowOverlay.sync(this.sim.views.fowGrid, this.omniscientView);
    this.terrainVisuals.syncTreeFow(this.sim.views.fowGrid, this.omniscientView, this.fowOverlay.enabled);

    this.updateWorldEntities(iconBlend, animDt, isPaused);
    this.updateProjectiles(isPaused);
    this.updateFormationPreview(formationPreview);
    this.updateBuildKeepoutOutlines(buildGhost);

    this.vfx.syncSmokeClouds(
      this.sim.smokeClouds,
      this.sim.getSmokeCloudCount(),
      animDt,
      iconBlend,
      (x, z) => this.sim.sampleHeight(x, z),
      (x, z) => this.isCellExplored(x, z)
    );

    this.vfx.update(
      animDt,
      this.isoCamera.frustumHalfH,
      (x, z) => this.sim.sampleHeight(x, z),
      buildGhost,
      rallyLine,
      artilleryTarget,
      iconBlend,
      (tx, tz, isSmoke) => {
        this.sfx?.playWorld(
          isSmoke ? 'smokeThump' : 'artilleryThump',
          tx,
          tz,
          isSmoke ? 1.25 : 1.45
        );
      }
    );

    if (this.suppressVfxFrames > 0) {
      this.suppressVfxFrames--;
    }

    this.gpuTimer.beginFrame();
    this.renderer.render(this.scene, this.isoCamera.camera);
    this.gpuTimer.endFrame();
  }

  public dispose(): void {
    this.gpuTimer.dispose();
    this.terrainVisuals.dispose();
    this.textures.dispose();
    this.fowOverlay.dispose();
    this.ghostUnitMat.dispose();
    this.renderer.dispose();
  }
}
