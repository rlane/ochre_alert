import * as THREE from 'three';
import type { SfxEngine } from '../audio/sfxEngine';
import type { SimBridge, SimUiSync } from '../bridge/simBridge';
import { biomePalette, type BiomePalette } from './biomes';
import { StrategicIsoCamera } from './camera';
import type { FowGhostTracker, FowGhostTrackerSnapshot } from './fowGhosts';
import { FowOverlay } from './fowOverlay';
import { createLowPolyGeometries, type LowPolyGeometrySet } from './geometries';
import { GpuFrameTimer, type GpuPassName } from './gpuTimer';
import { createProceduralTextureSuite, type ProceduralTextureSuite } from './proceduralTextures';
import { buildTerrainVisuals, type DecorVisualState, type TerrainVisuals } from './terrainMesh';
import type { ArtilleryTargetState } from './vfx/artilleryReticle';
import type { DecalsSnapshot } from './vfx/decals';
import type { BuildGhostState, RallyLineState } from './vfx/placementOverlays';
import type { PingKind, TeamMarksSnapshot } from './vfx/teamMarks';
import { VfxLayer } from './vfxLayer';
import { BuildingRenderer } from './world/buildings';
import { BattleEffects } from './world/effects';
import { FormationLine, type FormationPreviewState } from './world/formationLine';
import { WorldFrame, type WorldContext } from './world/frame';
import { GhostRenderer } from './world/ghosts';
import { GroundRings } from './world/groundRings';
import { IconLayer } from './world/icons';
import { KeepoutOutlines } from './world/keepoutOutlines';
import { Lighting } from './world/lighting';
import { WorldMaterials } from './world/materials';
import { OrderPaths } from './world/orderPaths';
import { ProjectileRenderer } from './world/projectiles';
import { ScrapRenderer } from './world/scrap';
import { SpottingOverlay } from './world/spottingOverlay';
import { drawStrikeIcons } from './world/strikeIcons';
import { VisibleSurface } from './world/surface';
import { UnitRenderer } from './world/units';

export interface SavedVisualState {
  decals: DecalsSnapshot;
  fowGhosts: FowGhostTrackerSnapshot;
  teamMarks: TeamMarksSnapshot;
  decor: DecorVisualState;
  fowEnabled: boolean;
  omniscientView: boolean;
}

const PING_KINDS: readonly PingKind[] = ['attack', 'defend', 'scrap', 'repair'];

/** What the player is doing that shows in the world. */
export interface PlayerOverlays {
  formationPreview: FormationPreviewState;
  buildGhost: BuildGhostState;
  rallyLine: RallyLineState;
  artilleryTarget?: ArtilleryTargetState;
}

/**
 * Draws the battle: owns the scene and what is in it, and updates all of it each frame.
 *
 * Thousands of things move, so nothing here has an object of its own in the scene. Things of the
 * same kind share an instanced mesh, which is filled again from the simulation's snapshot every
 * frame.
 */
export class SceneRenderer {
  public readonly renderer: THREE.WebGLRenderer;
  public readonly gpuTimer: GpuFrameTimer;
  public readonly isoCamera: StrategicIsoCamera;
  public readonly vfx: VfxLayer;
  public readonly effects: BattleEffects;
  public readonly projectiles: ProjectileRenderer;
  public readonly orderPaths: OrderPaths;
  public readonly rings: GroundRings;
  public fowOverlay: FowOverlay;
  /** Shows units of all teams, wherever they are. */
  public omniscientView = false;
  /** From 1 to 9, or 0 if the unit or building is in none. */
  public getControlGroupForEntity: (entityId: number) => number = () => 0;

  private readonly scene = new THREE.Scene();
  private readonly frame: WorldFrame;
  private readonly context: WorldContext;
  private readonly lighting: Lighting;
  private readonly geometries: LowPolyGeometrySet;
  private readonly textures: ProceduralTextureSuite;
  private readonly materials: WorldMaterials;
  private readonly surface: VisibleSurface;
  private readonly units: UnitRenderer;
  private readonly ghosts: GhostRenderer;
  private readonly buildings: BuildingRenderer;
  private readonly scrap: ScrapRenderer;
  private readonly icons: IconLayer;
  private readonly keepoutOutlines: KeepoutOutlines;
  private readonly formationLine: FormationLine;
  private readonly spottingOverlay: SpottingOverlay;
  private palette: BiomePalette;
  private terrainVisuals: TerrainVisuals;
  private mutedFrames = 0;
  /** `BuildingWatch.version` for which crops were last cleared from under the buildings. */
  private groundClearedFor = -1;

  constructor(
    canvas: HTMLCanvasElement,
    private readonly sim: SimBridge,
    private readonly sfx: SfxEngine
  ) {
    this.renderer = createWebGLRenderer(canvas);
    this.gpuTimer = new GpuFrameTimer(this.renderer);
    this.timeShadowPass();
    this.isoCamera = new StrategicIsoCamera(
      sim.getMapWidth(),
      sim.getMapHeight(),
      window.innerWidth,
      window.innerHeight
    );
    this.frame = new WorldFrame(sim, this.isoCamera);

    // Where `renderOrder` is the same, the order in which things are created here decides which
    // is drawn first.
    this.scene.background = new THREE.Color(0x0d1520);
    this.palette = biomePalette(sim.getMapFeatures().biome);
    this.lighting = new Lighting(this.isoCamera, this.palette);
    this.geometries = createLowPolyGeometries();
    this.textures = createProceduralTextureSuite(
      this.palette,
      this.renderer.capabilities.getMaxAnisotropy()
    );
    this.terrainVisuals = this.createTerrain();
    this.fowOverlay = this.createFog();
    this.surface = new VisibleSurface(sim, () => this.terrainVisuals.surface);
    this.vfx = new VfxLayer(this.geometries, this.textures.craterDecal);
    this.materials = new WorldMaterials();
    this.rings = new GroundRings(this.geometries);
    this.icons = new IconLayer();
    this.context = {
      sim,
      frame: this.frame,
      vfx: this.vfx,
      sfx,
      icons: this.icons,
      rings: this.rings,
      controlGroupOf: (id) => this.getControlGroupForEntity(id),
    };
    const { context, geometries, materials, surface } = this;
    this.units = new UnitRenderer(context, geometries, materials, (x, z, heading) =>
      this.terrainVisuals.crushUnder(x, z, heading)
    );
    this.ghosts = new GhostRenderer(context, geometries);
    this.buildings = new BuildingRenderer(context, surface, geometries, materials, this.palette);
    this.buildings.onBridgeState = (idx, destroyed) => {
      if (this.terrainVisuals.setBridgeDestroyed(idx, destroyed) && destroyed) {
        const shouldRemove = this.terrainVisuals.bridgeDecalClearer(idx);
        if (shouldRemove) this.vfx.decals.clearArea(shouldRemove);
      }
    };
    this.scrap = new ScrapRenderer(context, geometries, materials);
    this.projectiles = new ProjectileRenderer(context, geometries);
    this.orderPaths = new OrderPaths(context, surface);
    this.spottingOverlay = new SpottingOverlay(context, surface);
    this.keepoutOutlines = new KeepoutOutlines(sim, this.isoCamera, surface);
    this.formationLine = new FormationLine(sim);
    this.effects = new BattleEffects(sim, this.vfx, sfx, surface, this.ghosts.tracker);
    this.scene.add(
      ...this.lighting.lights,
      this.terrainVisuals.group,
      this.fowOverlay.mesh,
      this.vfx.group,
      this.rings.group,
      this.icons.mesh,
      this.units.group,
      this.ghosts.group,
      this.buildings.group,
      this.scrap.mesh,
      ...this.projectiles.meshes,
      ...this.orderPaths.meshes,
      ...this.spottingOverlay.meshes,
      this.keepoutOutlines.mesh,
      ...this.formationLine.meshes
    );
  }

  /** Whether the unit at this index is in the snapshot, but not shown to the user. */
  public isUnitHidden(unitIndex: number): boolean {
    return this.units.isHiddenAt(unitIndex);
  }

  /** Enemy units that were seen, but aren't now. */
  public get fowGhosts(): FowGhostTracker {
    return this.ghosts.tracker;
  }

  /** Time for animations, which stands still while the game is paused. */
  public getAnimationTimeSec(): number {
    return this.frame.seconds;
  }

  /** What stands on the open ground for its looks. */
  public get decorations(): TerrainVisuals['decor']['items'] {
    return this.terrainVisuals.decor.items;
  }

  /** Call when the simulation has another map. */
  public rebuildTerrain(): void {
    this.scene.remove(this.terrainVisuals.group, this.fowOverlay.mesh);
    this.terrainVisuals.dispose();
    this.fowOverlay.dispose();
    this.applyBiome();
    this.isoCamera.setMapSize(this.sim.getMapWidth(), this.sim.getMapHeight());
    this.terrainVisuals = this.createTerrain();
    const hadFog = this.fowOverlay.enabled;
    this.fowOverlay = this.createFog();
    this.fowOverlay.enabled = hadFog;
    this.scene.add(this.terrainVisuals.group, this.fowOverlay.mesh);

    this.vfx.clearAll();
    this.units.clear();
    this.spottingOverlay.clear();
    this.ghosts.tracker.clear();
    this.buildings.clear(this.palette);
    this.effects.reset();
    this.mutedFrames = 0;
    this.groundClearedFor = -1;
    this.lighting.invalidate();
  }

  /**
   * Call when the simulation went on without being drawn, such as in a background tab. The
   * effects of what happened meanwhile are not shown, or they would all come at once.
   */
  public discardAccumulatedVfx(): void {
    this.vfx.clearTransientVfx(false);
    this.vfx.flares.advanceToSimTick(this.sim.getTick());
    this.units.clear();
    this.spottingOverlay.clear();
    this.buildings.watch.restart(this.sim, this.frame.number);
    this.effects.skipTick();
    this.mutedFrames = 2;
  }

  /**
   * Call when the building list is replaced rather than advanced (view switch, replay seek, new
   * baseline), so that buildings missing from the new list are not shown collapsing.
   */
  public forgetTrackedBuildings(): void {
    this.buildings.watch.forget();
    this.buildings.resetUnseenBridges();
  }

  public exportVisualState(): SavedVisualState {
    return {
      decals: this.vfx.decals.exportState(),
      fowGhosts: this.ghosts.tracker.exportState(),
      teamMarks: this.vfx.marks.exportState(),
      decor: this.terrainVisuals.exportDecorState(),
      fowEnabled: this.fowOverlay.enabled,
      omniscientView: this.omniscientView,
    };
  }

  /**
   * Synchronizes every renderer-owned layer cleanly after `loadGame` or `rewindTicks`.
   */
  public syncAfterRestore(
    simUiSync: SimUiSync,
    savedVisuals: SavedVisualState | undefined,
    opts: { isRewind: boolean; targetTick: number }
  ): void {
    this.vfx.clearTransientVfx();
    this.units.clear();
    this.effects.skipTick();
    this.mutedFrames = 2;

    if (opts.isRewind) {
      this.vfx.decals.rewindToTick(opts.targetTick);
      this.vfx.marks.rewindToTick(opts.targetTick);
      this.terrainVisuals.rewindDecor(opts.targetTick);
      this.ghosts.tracker.clear();
    } else {
      this.vfx.decals.restoreState(savedVisuals?.decals);
      this.vfx.marks.restoreState(savedVisuals?.teamMarks);
      this.terrainVisuals.restoreDecorState(savedVisuals?.decor);
      this.ghosts.tracker.restoreState(savedVisuals?.fowGhosts);
      this.terrainVisuals.invalidateFoliage();
      if (savedVisuals) {
        this.fowOverlay.enabled = savedVisuals.fowEnabled;
        this.omniscientView = savedVisuals.omniscientView;
      }
    }

    this.vfx.decals.currentSimTick = opts.targetTick;
    this.vfx.marks.currentSimTick = opts.targetTick;
    this.vfx.flares.currentSimTick = opts.targetTick;
    this.terrainVisuals.setCurrentSimTick(opts.targetTick);

    for (const flare of simUiSync.activeFlares) {
      this.vfx.flares.spawnAtAge(
        flare.x,
        flare.y,
        flare.z,
        flare.totalSec,
        flare.elapsedSec,
        flare.isSmoke
      );
    }
    for (const ping of simUiSync.activePings) {
      const kind = PING_KINDS[ping.kind] ?? 'attack';
      this.vfx.marks.addPingAtAge(ping.x, ping.z, kind, ping.ageSec);
    }
    for (const noise of simUiSync.recentNoises) {
      this.vfx.noises.spawnAtAge(noise.x, noise.z, noise.kind, noise.ageSec);
    }

    this.buildings.syncAfterRestore(this.sim, this.frame.number);
    this.groundClearedFor = -1;
    this.fowOverlay.invalidate();
    this.lighting.invalidate();
  }

  public resize(width: number, height: number): void {
    this.renderer.setPixelRatio(getPixelRatio());
    this.renderer.setSize(width, height, false);
    this.isoCamera.resize(width, height);
  }

  /** Draws a frame, `dt` seconds after the last one. */
  public render(dt: number, overlays: PlayerOverlays, isPaused: boolean): void {
    const { sim, sfx, frame, isoCamera, fowOverlay, terrainVisuals, vfx } = this;
    const { fowGrid } = sim.views;
    frame.start(dt, isPaused);
    frame.isMuted = this.mutedFrames > 0;
    if (this.mutedFrames > 0) this.mutedFrames--;
    isoCamera.update(dt);
    frame.look(this.omniscientView, fowOverlay.enabled);
    const { position } = isoCamera.camera;
    sfx.updateListener(
      isoCamera.targetX,
      isoCamera.targetZ,
      isoCamera.frustumHalfH,
      position.x,
      position.y,
      position.z
    );

    this.surface.startFrame();
    const simTick = sim.getTick();
    vfx.decals.currentSimTick = simTick;
    vfx.marks.currentSimTick = simTick;
    vfx.flares.currentSimTick = simTick;
    terrainVisuals.setCurrentSimTick(simTick);
    if (this.lighting.update(frame.worldOpacity, frame.seconds)) {
      this.renderer.shadowMap.needsUpdate = true;
    }
    terrainVisuals.updateWaterTime(frame.seconds);
    terrainVisuals.setFoliageVisible(frame.showWorld, frame.zoom);
    terrainVisuals.syncTreeFow(
      fowGrid,
      this.sim.views.terrainTypes,
      this.omniscientView,
      fowOverlay.enabled
    );
    terrainVisuals.decor.update(frame);
    fowOverlay.sync(fowGrid, this.omniscientView);

    this.updateWorld();
    this.orderPaths.update();
    this.spottingOverlay.update();
    this.formationLine.update(overlays.formationPreview, frame.zoom);
    this.keepoutOutlines.update(overlays.buildGhost);

    vfx.smokeClouds.update(
      sim.smokeClouds,
      sim.getSmokeCloudCount(),
      frame.dt,
      frame.iconBlend,
      (x, z) => sim.sampleHeight(x, z),
      (x, z) => frame.isExplored(x, z)
    );
    vfx.update({
      dt: frame.dt,
      frustumHalfH: frame.zoom,
      iconBlend: frame.iconBlend,
      sampleHeight: (x, z) => sim.sampleHeight(x, z),
      buildGhost: overlays.buildGhost,
      rallyLine: overlays.rallyLine,
      artilleryTarget: overlays.artilleryTarget,
      onDistantThump: (x, z, isSmoke) => {
        sfx.playWorld(isSmoke ? 'smokeThump' : 'artilleryThump', x, z, isSmoke ? 1.25 : 1.45);
      },
    });

    this.gpuTimer.beginFrame();
    this.renderer.render(this.scene, isoCamera.camera);
    // Three.js uploads instances once per frame number, and raises the number just before it draws
    // the shadows. Without this, what cast a shadow now would count as uploaded in the next frame
    // too, which would draw new instance counts with old instances: trees deep in the fog.
    this.renderer.info.render.frame++;
    this.gpuTimer.endFrame();
  }

  /** Everything that comes from the simulation's snapshot. */
  private updateWorld(): void {
    const { frame, rings, icons, vfx } = this;
    const { camera } = this.isoCamera;
    this.materials.setOpacity(frame.worldOpacity);
    vfx.bars.begin();
    rings.begin();
    icons.begin();
    this.units.update();
    this.ghosts.update(this.fowOverlay.enabled);
    this.buildings.update();
    this.clearUnderBuildings();
    this.scrap.update();
    if (frame.showIcons) drawStrikeIcons(this.context);
    rings.flush(frame.worldOpacity);
    icons.flush(camera, frame.iconBlend);
    vfx.bars.flush(camera, frame.worldOpacity);
    this.projectiles.update();
    if (!frame.isMuted) this.effects.playSimEvents();
  }

  /** Hides crops and decorations where buildings stand, and brings them back when the buildings are gone. */
  private clearUnderBuildings(): void {
    const { watch } = this.buildings;
    if (this.groundClearedFor === watch.version) return;
    this.groundClearedFor = watch.version;
    this.terrainVisuals.clearUnder(
      Array.from(watch.standing, ({ x, z, sizeX, sizeZ }) => ({
        x,
        z,
        halfX: sizeX / 2,
        halfZ: sizeZ / 2,
      }))
    );
  }

  public dispose(): void {
    this.gpuTimer.dispose();
    this.terrainVisuals.dispose();
    this.textures.dispose();
    this.fowOverlay.dispose();
    this.ghosts.dispose();
    this.renderer.dispose();
  }

  private applyBiome(): void {
    const palette = biomePalette(this.sim.getMapFeatures().biome);
    if (palette === this.palette) return;
    this.palette = palette;
    this.lighting.setBiome(palette);
    this.textures.setBiome(palette);
  }

  private createTerrain(): TerrainVisuals {
    const { sim } = this;
    const { terrainHeights, terrainTypes, riverSdf } = sim.views;
    const terrain = buildTerrainVisuals(
      sim.getMapWidth(),
      sim.getMapHeight(),
      terrainHeights,
      terrainTypes,
      riverSdf,
      sim.getMapFeatures(),
      this.textures,
      this.geometries.tree,
      this.palette,
      sim.getMapBuildings()
    );
    this.timePass(terrain.terrainMesh, 'terrain');
    if (terrain.waterMesh) this.timePass(terrain.waterMesh, 'water');
    return terrain;
  }

  private createFog(): FowOverlay {
    const { sim } = this;
    const fog = new FowOverlay(sim.getMapWidth(), sim.getMapHeight(), sim.views.terrainHeights);
    this.timePass(fog.mesh, 'fow');
    return fog;
  }

  /** Measures how long the GPU takes to draw `mesh`. */
  private timePass(mesh: THREE.Object3D, name: GpuPassName): void {
    if (!this.gpuTimer.supported) return;
    mesh.onBeforeRender = () => this.gpuTimer.beginPass(name);
    mesh.onAfterRender = () => this.gpuTimer.endPass(name);
  }

  private timeShadowPass(): void {
    const { gpuTimer } = this;
    const { shadowMap } = this.renderer;
    if (!gpuTimer.supported) return;
    const render = shadowMap.render.bind(shadowMap);
    shadowMap.render = (lights: THREE.Light[], scene: THREE.Scene, camera: THREE.Camera) => {
      const isDrawn = shadowMap.enabled && shadowMap.needsUpdate && lights.length > 0;
      if (isDrawn) gpuTimer.beginPass('shadow');
      render(lights, scene, camera);
      if (isDrawn) gpuTimer.endPass('shadow');
    };
  }
}

/** Not more than 1.5, because integrated GPUs can't fill that many pixels. */
function getPixelRatio(): number {
  return Math.min(window.devicePixelRatio || 1, 1.5);
}

function createWebGLRenderer(canvas: HTMLCanvasElement): THREE.WebGLRenderer {
  const renderer = new THREE.WebGLRenderer({
    canvas,
    antialias: true,
    stencil: true,
    powerPreference: 'high-performance',
    alpha: false,
  });
  renderer.setPixelRatio(getPixelRatio());
  renderer.setSize(window.innerWidth, window.innerHeight, false);
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.08;
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFShadowMap;
  // `Lighting` says when the shadows have changed.
  renderer.shadowMap.autoUpdate = false;
  renderer.shadowMap.needsUpdate = true;
  return renderer;
}
