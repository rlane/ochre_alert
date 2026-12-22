import * as THREE from 'three';
import {
  BUILDING_STRIDE_WORDS,
  BuildingFlags,
  BuildingKind,
  BuildingWord,
  FowState,
  SCRAP_STRIDE_WORDS,
  ScrapWord,
  UNIT_STRIDE_WORDS,
  UnitFlags,
  UnitKind,
  UnitWord,
} from '../bridge/abi';
import {
  BUILDING_COSTS,
  UNIT_COSTS,
  getBuildingProductionOptions,
  getMultiBuildingProductionOptions,
  type SimBridge,
} from '../bridge/simBridge';
import type { StrategicIsoCamera } from '../renderer/camera';
import type { FormationPreviewState } from '../renderer/sceneRenderer';
import type {
  ArtilleryTargetState,
  BuildGhostState,
  PingKind,
  RallyLineState,
} from '../renderer/vfxLayer';

export type ToastLevel = 'info' | 'warn' | 'error';

export interface InputCallbacks {
  onTeamPing?: (x: number, z: number, kind: PingKind) => void;
  onTeamDrawStroke?: (coords: number[]) => void;
  onOrderRipple?: (x: number, z: number, attack: boolean) => void;
  onArtilleryCalled?: (x: number, z: number, isVisible: boolean) => void;
  onSmokeCalled?: (x: number, z: number, isVisible: boolean) => void;
  onToast?: (message: string, level?: ToastLevel) => void;
  onTogglePause?: () => void;
  onToggleHelp?: () => void;
  onCloseHelp?: () => void;
  isHelpOpen?: () => boolean;
  isModalOpen?: () => boolean;
  onToggleMute?: () => void;
  onDownloadPerfStats?: () => void;
  onSaveBugReport?: () => void;
}

export const PRODUCTION_SLOT_KEYS = ['Z', 'X', 'C', 'V'] as const;
export const PRODUCTION_SLOT_CODES = ['KeyZ', 'KeyX', 'KeyC', 'KeyV'] as const;
export { getBuildingProductionOptions, getMultiBuildingProductionOptions };

interface ControlGroupEntry {
  unitIds: number[];
  buildingIds: number[];
}

function unitVisualCenterOffsetY(kind: UnitKind): number {
  switch (kind) {
    case UnitKind.Tank:
      return 0.78;
    case UnitKind.Helicopter:
      return 0.55;
    case UnitKind.Engineer:
    case UnitKind.Infantry:
    default:
      return 0.52;
  }
}

function unitHitRadiusPx(kind: UnitKind): number {
  return kind === UnitKind.Tank || kind === UnitKind.Helicopter ? 36 : 30;
}

/**
 * Full Phase 1-3 RTS input controller with command parity across TACTICAL, MID,
 * and STRATEGIC zoom levels:
 * - WASD / Arrow / MMB camera pan, Wheel zoom-to-cursor
 * - LMB click / double-click / drag box select (units AND buildings)
 * - Context-sensitive RMB (Move, Formation drag, Attack, Repair/Assist, Scrap Collect,
 *   Garrison civilian building, Helipad Reload, Set Building Rally) + Shift-queuing
 * - Engineer Build Placement Ghost (B=Barracks, V=Factory, N=Helipad)
 * - Tactical Pings & Freehand Strategic Drawing
 * - Hotkeys: F=Fortify, U=Ungarrison, R=Heli Reload, E=Cycle Engineer, X=Stop, H=Base, Tab=Zoom
 */
export class InputController {
  public readonly formationPreview: FormationPreviewState = {
    active: false,
    x0: 0,
    z0: 0,
    x1: 0,
    z1: 0,
    unitCount: 0,
  };

  public readonly buildGhost: BuildGhostState = {
    active: false,
    kind: BuildingKind.Barracks,
    x: 0,
    z: 0,
    valid: true,
  };

  public readonly rallyLine: RallyLineState = {
    active: false,
    fromX: 0,
    fromY: 0,
    fromZ: 0,
    toX: 0,
    toY: 0,
    toZ: 0,
  };

  public readonly artilleryTarget: ArtilleryTargetState = {
    active: false,
    mode: 'artillery',
    x: 0,
    z: 0,
    fowState: FowState.Unexplored,
  };

  public activePingMode: PingKind | null = null;
  public drawModeActive = false;

  private readonly canvas: HTMLCanvasElement;
  private readonly boxEl: HTMLDivElement;
  private readonly isoCamera: StrategicIsoCamera;
  private readonly sim: SimBridge;
  private readonly callbacks: InputCallbacks;

  private readonly keysDown = new Set<string>();
  // Stores stable entity_ids for units & buildings (never volatile SoA indices)
  private readonly controlGroups = new Map<number, ControlGroupEntry>();
  private readonly entityToGroup = new Map<number, number>();
  private lastGroupKeyDigit = -1;
  private lastGroupKeyTime = 0;

  private isMiddlePanning = false;
  private lastPanX = 0;
  private lastPanY = 0;

  private isLeftDragging = false;
  private dragStartX = 0;
  private dragStartY = 0;
  private dragCurX = 0;
  private dragCurY = 0;

  private isRightDragging = false;
  private rightShiftQueued = false;

  private isFreehandDrawing = false;
  private activeStrokeCoords: number[] = [];

  private lastClickTime = 0;
  private lastClickUnitIdx = -1;
  private lastClickBuildingTime = 0;
  private lastClickBuildingId = 0;
  private engineerCycleIdx = 0;
  private lastAlertPos: { x: number; z: number } | null = null;

  private lastMouseX = 0;
  private lastMouseY = 0;
  private hasMousePos = false;

  private buildGhostInvalidReason = '';

  private readonly groundHit = new THREE.Vector3();
  private readonly pickRay = new THREE.Ray();
  private readonly pickBox = new THREE.Box3();
  private readonly pickBoxHit = new THREE.Vector3();
  private readonly screenPt = { x: 0, y: 0 };

  constructor(
    canvas: HTMLCanvasElement,
    boxEl: HTMLDivElement,
    isoCamera: StrategicIsoCamera,
    sim: SimBridge,
    callbacks: InputCallbacks = {}
  ) {
    this.canvas = canvas;
    this.boxEl = boxEl;
    this.isoCamera = isoCamera;
    this.sim = sim;
    this.callbacks = callbacks;

    this.bindEvents();
  }

  private bindEvents(): void {
    window.addEventListener('keydown', this.onKeyDown);
    window.addEventListener('keyup', this.onKeyUp);
    this.canvas.addEventListener('wheel', this.onWheel, { passive: false });
    this.canvas.addEventListener('mousedown', this.onMouseDown);
    window.addEventListener('mousemove', this.onMouseMove);
    window.addEventListener('mouseup', this.onMouseUp);
    this.canvas.addEventListener('contextmenu', this.onContextMenu);
  }

  public dispose(): void {
    window.removeEventListener('keydown', this.onKeyDown);
    window.removeEventListener('keyup', this.onKeyUp);
    this.canvas.removeEventListener('wheel', this.onWheel);
    this.canvas.removeEventListener('mousedown', this.onMouseDown);
    window.removeEventListener('mousemove', this.onMouseMove);
    window.removeEventListener('mouseup', this.onMouseUp);
    this.canvas.removeEventListener('contextmenu', this.onContextMenu);
  }

  public startBuildPlacement(kind: BuildingKind): void {
    if (this.sim.getSelectedEntityIdsOfKind(UnitKind.Engineer).length === 0) return;
    this.cancelToolModes();
    this.buildGhost.active = true;
    this.buildGhost.kind = kind;
    this.canvas.style.cursor = 'copy';
  }

  public setPingMode(kind: PingKind | null): void {
    const next = this.activePingMode === kind ? null : kind;
    this.cancelToolModes();
    this.activePingMode = next;
    this.canvas.style.cursor = next ? 'pointer' : 'crosshair';
  }

  public setDrawMode(enabled: boolean): void {
    this.cancelToolModes();
    this.drawModeActive = enabled;
    this.canvas.style.cursor = enabled ? 'crosshair' : 'crosshair';
  }

  public setArtilleryMode(enabled: boolean): void {
    if (!enabled) {
      if (this.artilleryTarget.mode === 'artillery') {
        this.artilleryTarget.active = false;
        this.canvas.style.cursor = 'crosshair';
      }
      return;
    }
    if (
      this.sim.localPlayerId === 255 ||
      this.sim.dataSource === 'SPECTATOR' ||
      this.sim.dataSource === 'REPLAY' ||
      this.sim.telemetry.winnerTeam !== null
    ) {
      return;
    }
    const cd = this.sim.getArtilleryCooldownSec();
    if (cd > 0) {
      this.callbacks.onToast?.(`Artillery recharging (${Math.ceil(cd)}s)`, 'warn');
      return;
    }
    const cost = this.sim.getArtilleryCost();
    if (this.sim.getCredits() < cost) {
      this.callbacks.onToast?.(`Insufficient credits ($${cost.toLocaleString()} required)`, 'warn');
      return;
    }
    this.cancelToolModes();
    this.artilleryTarget.mode = 'artillery';
    this.artilleryTarget.active = true;
    this.canvas.style.cursor = 'crosshair';
    const rect = this.canvas.getBoundingClientRect();
    if (this.hasMousePos) {
      this.updateArtilleryTargetAt(this.lastMouseX, this.lastMouseY, rect);
    } else {
      const cx = this.isoCamera.targetX;
      const cz = this.isoCamera.targetZ;
      this.artilleryTarget.x = cx;
      this.artilleryTarget.z = cz;
      this.artilleryTarget.fowState = this.sim.getFowStateAt(cx, cz);
    }
  }

  public toggleArtilleryMode(): void {
    const isArtyActive =
      this.artilleryTarget.active && this.artilleryTarget.mode === 'artillery';
    this.setArtilleryMode(!isArtyActive);
  }

  public setSmokeMode(enabled: boolean): void {
    if (!enabled) {
      if (this.artilleryTarget.mode === 'smoke') {
        this.artilleryTarget.active = false;
        this.canvas.style.cursor = 'crosshair';
      }
      return;
    }
    if (
      this.sim.localPlayerId === 255 ||
      this.sim.dataSource === 'SPECTATOR' ||
      this.sim.dataSource === 'REPLAY' ||
      this.sim.telemetry.winnerTeam !== null
    ) {
      return;
    }
    const cd = this.sim.getSmokeCooldownSec();
    if (cd > 0) {
      this.callbacks.onToast?.(`Smoke recharging (${Math.ceil(cd)}s)`, 'warn');
      return;
    }
    const cost = this.sim.getSmokeCost();
    if (this.sim.getCredits() < cost) {
      this.callbacks.onToast?.(`Insufficient credits ($${cost.toLocaleString()} required)`, 'warn');
      return;
    }
    this.cancelToolModes();
    this.artilleryTarget.mode = 'smoke';
    this.artilleryTarget.active = true;
    this.canvas.style.cursor = 'crosshair';
    const rect = this.canvas.getBoundingClientRect();
    if (this.hasMousePos) {
      this.updateArtilleryTargetAt(this.lastMouseX, this.lastMouseY, rect);
    } else {
      const cx = this.isoCamera.targetX;
      const cz = this.isoCamera.targetZ;
      this.artilleryTarget.x = cx;
      this.artilleryTarget.z = cz;
      this.artilleryTarget.fowState = this.sim.getFowStateAt(cx, cz);
    }
  }

  public toggleSmokeMode(): void {
    const isSmokeActive =
      this.artilleryTarget.active && this.artilleryTarget.mode === 'smoke';
    this.setSmokeMode(!isSmokeActive);
  }

  private updateArtilleryTargetAt(clientX: number, clientY: number, rect: DOMRect): void {
    if (this.isoCamera.screenToGround(clientX, clientY, rect, this.groundHit)) {
      const mapW = this.sim.getMapWidth();
      const mapH = this.sim.getMapHeight();
      const x = Math.max(0.5, Math.min(mapW - 0.5, this.groundHit.x));
      const z = Math.max(0.5, Math.min(mapH - 0.5, this.groundHit.z));
      this.artilleryTarget.x = x;
      this.artilleryTarget.z = z;
      this.artilleryTarget.fowState = this.sim.getFowStateAt(x, z);
    }
  }

  public clearControlGroups(): void {
    this.controlGroups.clear();
    this.entityToGroup.clear();
    this.lastGroupKeyDigit = -1;
    this.lastGroupKeyTime = 0;
    this.lastAlertPos = null;
  }

  public recordTacticalAlert(x: number, z: number): void {
    this.lastAlertPos = { x, z };
  }

  public getLastAlertPos(): { x: number; z: number } | null {
    return this.lastAlertPos ? { ...this.lastAlertPos } : null;
  }

  public jumpToLastAlert(): boolean {
    if (!this.lastAlertPos) return false;
    this.isoCamera.desiredTargetX = this.lastAlertPos.x;
    this.isoCamera.desiredTargetZ = this.lastAlertPos.z;
    if (this.isoCamera.desiredFrustumHalfH > 40) {
      this.isoCamera.desiredFrustumHalfH = 26;
    }
    return true;
  }

  public getControlGroupForEntity(entityId: number): number {
    return this.entityToGroup.get(entityId) ?? 0;
  }

  private rebuildEntityToGroupIndex(): void {
    this.entityToGroup.clear();
    for (let digit = 9; digit >= 1; digit--) {
      const entry = this.controlGroups.get(digit);
      if (!entry) continue;
      for (let i = 0; i < entry.unitIds.length; i++) {
        this.entityToGroup.set(entry.unitIds[i], digit);
      }
      for (let i = 0; i < entry.buildingIds.length; i++) {
        this.entityToGroup.set(entry.buildingIds[i], digit);
      }
    }
  }

  public clearHeldKeys(): void {
    this.keysDown.clear();
    this.isMiddlePanning = false;
    this.isLeftDragging = false;
    this.isRightDragging = false;
    this.formationPreview.active = false;
    this.boxEl.classList.add('hidden');
  }

  public cancelToolModes(): void {
    this.buildGhost.active = false;
    this.artilleryTarget.active = false;
    this.activePingMode = null;
    this.drawModeActive = false;
    this.isFreehandDrawing = false;
    this.activeStrokeCoords.length = 0;
    this.canvas.style.cursor = 'crosshair';
  }

  private isTypingInInput(e: KeyboardEvent): boolean {
    const target = e.target as HTMLElement | null;
    const tag = target?.tagName;
    if (
      target &&
      !target.closest('.hidden') &&
      (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || target.isContentEditable)
    ) {
      return true;
    }
    const active = document.activeElement as HTMLElement | null;
    if (!active || active.closest('.hidden')) {
      return false;
    }
    const activeTag = active.tagName;
    return (
      activeTag === 'INPUT' ||
      activeTag === 'TEXTAREA' ||
      activeTag === 'SELECT' ||
      Boolean(active.isContentEditable)
    );
  }

  private readonly onContextMenu = (e: MouseEvent): void => {
    e.preventDefault();
  };

  private readonly onKeyDown = (e: KeyboardEvent): void => {
    if (this.callbacks.isModalOpen?.() || this.isTypingInInput(e)) return;
    const code = e.code;
    this.keysDown.add(code);

    if (e.key === '?' || (code === 'Slash' && e.shiftKey)) {
      e.preventDefault();
      this.callbacks.onToggleHelp?.();
      return;
    }

    if (code === 'Escape') {
      if (this.callbacks.isHelpOpen?.()) {
        this.callbacks.onCloseHelp?.();
      } else if (
        this.buildGhost.active ||
        this.artilleryTarget.active ||
        this.activePingMode ||
        this.drawModeActive
      ) {
        this.cancelToolModes();
      } else {
        this.sim.clearSelection();
      }
      return;
    }

    if (code === 'KeyP') {
      if (
        this.sim.dataSource !== 'MULTIPLAYER' &&
        this.sim.dataSource !== 'SPECTATOR' &&
        this.sim.dataSource !== 'REPLAY'
      ) {
        this.callbacks.onTogglePause?.();
      }
      return;
    }

    if (code === 'F9') {
      e.preventDefault();
      if (e.shiftKey) {
        this.callbacks.onDownloadPerfStats?.();
      } else {
        this.callbacks.onSaveBugReport?.();
      }
      return;
    }

    // Index-based positional production shortcuts ([Z], [X], [C], [V]) across 1 or more selected friendly production buildings
    if (this.sim.selectedBuildingIds.length > 0) {
      const slotIdx = (PRODUCTION_SLOT_CODES as readonly string[]).indexOf(code);
      if (slotIdx !== -1) {
        const prods = this.sim.getSelectedProductionBuildings();
        if (prods.length > 0) {
          const options = getMultiBuildingProductionOptions(prods.map((p) => p.kind));
          if (slotIdx < options.length) {
            const unitKind = options[slotIdx];
            if (this.sim.getCredits() >= UNIT_COSTS[unitKind]) {
              this.sim.issueQueueUnitDistributed(unitKind);
            }
            return;
          }
        }
      }
    }

    if (code === 'KeyF') {
      this.sim.issueFortify('fortify');
    } else if (code === 'KeyC') {
      this.sim.issueHoldFire('toggle');
    } else if (code === 'KeyU') {
      if (this.sim.getSelectedEntityIdsOfKind(UnitKind.Infantry).length > 0) {
        this.sim.issueFortify('unfortify');
      } else if (this.sim.selectedBuildingId > 0) {
        const b = this.sim.findBuildingById(this.sim.selectedBuildingId);
        if (b && (b.kind === BuildingKind.Factory || b.kind === BuildingKind.Helipad)) {
          this.sim.issueEjectDocked(this.sim.selectedBuildingId);
        } else {
          this.sim.issueUngarrison(this.sim.selectedBuildingId);
        }
      }
    } else if (code === 'KeyQ') {
      if (this.sim.getSelectedEntityIdsOfKind(UnitKind.Engineer).length > 0) {
        this.sim.issueToggleEngineerAuto('repair', this.isoCamera.targetX, this.isoCamera.targetZ);
      }
    } else if (code === 'KeyG') {
      if (this.sim.getSelectedEntityIdsOfKind(UnitKind.Engineer).length > 0) {
        this.sim.issueToggleEngineerAuto('reclaim', this.isoCamera.targetX, this.isoCamera.targetZ);
      }
    } else if (code === 'KeyX') {
      this.sim.issueStop();
    } else if (code === 'KeyR') {
      const helis = this.sim.getSelectedEntityIdsOfKind(UnitKind.Helicopter);
      const tanks = this.sim.getSelectedEntityIdsOfKind(UnitKind.Tank);
      if (helis.length > 0 || tanks.length > 0) {
        this.sim.issueRepairAtBuilding(0, 0, 0, e.shiftKey);
      }
    } else if (code === 'Space') {
      if (!this.callbacks.isHelpOpen?.()) {
        e.preventDefault();
        this.jumpToLastAlert();
      }
    } else if (code === 'KeyB') {
      this.startBuildPlacement(BuildingKind.Barracks);
    } else if (code === 'KeyV') {
      this.startBuildPlacement(BuildingKind.Factory);
    } else if (code === 'KeyN') {
      this.startBuildPlacement(BuildingKind.Helipad);
    } else if (code === 'KeyK') {
      this.toggleArtilleryMode();
    } else if (code === 'KeyM') {
      this.toggleSmokeMode();
    } else if (code === 'KeyE') {
      this.cycleFriendlyEngineer();
    } else if (code === 'KeyH') {
      this.jumpToHomeBase();
    } else if (code === 'Tab') {
      e.preventDefault();
      if (this.isoCamera.frustumHalfH < 70) {
        this.isoCamera.desiredFrustumHalfH = 142;
        this.isoCamera.desiredTargetX = this.isoCamera.mapWidth * 0.5;
        this.isoCamera.desiredTargetZ = this.isoCamera.mapHeight * 0.5;
      } else {
        this.isoCamera.desiredFrustumHalfH = 22;
      }
    } else if (code.startsWith('Digit')) {
      const digit = Number(code.slice(5));
      if (digit >= 1 && digit <= 9) {
        if (e.ctrlKey || e.metaKey) {
          e.preventDefault();
          const unitIds = this.sim.getSelectedEntityIds();
          const buildingIds = [...this.sim.selectedBuildingIds];
          if (unitIds.length > 0 || buildingIds.length > 0) {
            this.controlGroups.set(digit, { unitIds, buildingIds });
          } else {
            this.controlGroups.delete(digit);
          }
          this.rebuildEntityToGroupIndex();
          this.lastGroupKeyDigit = -1;
        } else {
          const entry = this.controlGroups.get(digit);
          if (entry && (entry.unitIds.length > 0 || entry.buildingIds.length > 0)) {
            let cx = 0;
            let cz = 0;
            let count = 0;

            if (entry.unitIds.length > 0) {
              const res = this.sim.selectUnitsByEntityIds(entry.unitIds);
              if (res.survivingIds.length > 0) {
                cx = res.centroidX;
                cz = res.centroidZ;
                count = res.survivingIds.length;
              }
            }
            if (count === 0 && entry.buildingIds.length > 0) {
              const res = this.sim.selectBuildingsByEntityIds(entry.buildingIds);
              if (res.survivingIds.length > 0) {
                cx = res.centroidX;
                cz = res.centroidZ;
                count = res.survivingIds.length;
              }
            }

            // Preserve bound entity_ids intact (never drop units temporarily garrisoned or hidden!)
            const now = performance.now();
            const isDoubleTap =
              digit === this.lastGroupKeyDigit && now - this.lastGroupKeyTime < 350;
            this.lastGroupKeyDigit = digit;
            this.lastGroupKeyTime = now;
            if (isDoubleTap && count > 0) {
              this.isoCamera.desiredTargetX = cx;
              this.isoCamera.desiredTargetZ = cz;
            }
          }
        }
      }
    }
  };

  private readonly onKeyUp = (e: KeyboardEvent): void => {
    this.keysDown.delete(e.code);
  };

  private readonly onWheel = (e: WheelEvent): void => {
    if (this.callbacks.isModalOpen?.()) return;
    e.preventDefault();
    const rect = this.canvas.getBoundingClientRect();
    this.isoCamera.zoomAtCursor(e.deltaY, e.clientX, e.clientY, rect);
  };

  private readonly onMouseDown = (e: MouseEvent): void => {
    if (this.callbacks.isModalOpen?.()) return;
    const rect = this.canvas.getBoundingClientRect();

    if (e.button === 1) {
      e.preventDefault();
      this.isMiddlePanning = true;
      this.lastPanX = e.clientX;
      this.lastPanY = e.clientY;
      this.canvas.style.cursor = 'grabbing';
      return;
    }

    if (e.button === 0) {
      // 0. Artillery / Smoke Barrage target confirmation
      if (this.artilleryTarget.active) {
        this.updateArtilleryTargetAt(e.clientX, e.clientY, rect);
        if (this.artilleryTarget.fowState === FowState.Unexplored) {
          this.callbacks.onToast?.('Cannot target unexplored territory', 'error');
          return;
        }
        const tx = this.artilleryTarget.x;
        const tz = this.artilleryTarget.z;
        const isVisible = this.artilleryTarget.fowState === FowState.Visible;
        if (this.artilleryTarget.mode === 'smoke') {
          const cd = this.sim.getSmokeCooldownSec();
          if (cd > 0) {
            this.callbacks.onToast?.(`Smoke recharging (${Math.ceil(cd)}s)`, 'warn');
            this.cancelToolModes();
            return;
          }
          const cost = this.sim.getSmokeCost();
          if (this.sim.getCredits() < cost) {
            this.callbacks.onToast?.(`Insufficient credits ($${cost.toLocaleString()} required)`, 'warn');
            this.cancelToolModes();
            return;
          }
          const ok = this.sim.issueSmokeCall(tx, tz);
          if (ok) {
            this.callbacks.onSmokeCalled?.(tx, tz, isVisible);
          }
        } else {
          const cd = this.sim.getArtilleryCooldownSec();
          if (cd > 0) {
            this.callbacks.onToast?.(`Artillery recharging (${Math.ceil(cd)}s)`, 'warn');
            this.cancelToolModes();
            return;
          }
          const cost = this.sim.getArtilleryCost();
          if (this.sim.getCredits() < cost) {
            this.callbacks.onToast?.(`Insufficient credits ($${cost.toLocaleString()} required)`, 'warn');
            this.cancelToolModes();
            return;
          }
          const ok = this.sim.issueArtilleryCall(tx, tz);
          if (ok) {
            this.callbacks.onArtilleryCalled?.(tx, tz, isVisible);
          }
        }
        this.cancelToolModes();
        return;
      }

      // 1. Tactical Ping placement
      if (this.activePingMode) {
        if (this.isoCamera.screenToGround(e.clientX, e.clientY, rect, this.groundHit)) {
          this.callbacks.onTeamPing?.(this.groundHit.x, this.groundHit.z, this.activePingMode);
        }
        this.cancelToolModes();
        return;
      }

      // 2. Freehand Strategic Drawing (Draw toggle or Alt+LMB drag)
      if (this.drawModeActive || e.altKey) {
        if (this.isoCamera.screenToGround(e.clientX, e.clientY, rect, this.groundHit)) {
          this.isFreehandDrawing = true;
          this.activeStrokeCoords = [this.groundHit.x, this.groundHit.z];
        }
        return;
      }

      // 3. Engineer Build Placement confirmation
      if (this.buildGhost.active) {
        if (this.isoCamera.screenToGround(e.clientX, e.clientY, rect, this.groundHit)) {
          this.updateBuildGhostAt(this.groundHit.x, this.groundHit.z);
          if (this.buildGhost.valid) {
            this.sim.issueBuildOrder(
              this.buildGhost.kind,
              this.buildGhost.x,
              this.buildGhost.z,
              e.shiftKey
            );
            this.callbacks.onOrderRipple?.(this.buildGhost.x, this.buildGhost.z, false);
            if (!e.shiftKey) {
              this.cancelToolModes();
            }
          } else {
            this.callbacks.onToast?.(
              this.buildGhostInvalidReason || 'Cannot place building here',
              'error'
            );
          }
        }
        return;
      }

      this.isLeftDragging = true;
      this.dragStartX = e.clientX;
      this.dragStartY = e.clientY;
      this.dragCurX = e.clientX;
      this.dragCurY = e.clientY;
      return;
    }

    if (e.button === 2) {
      // Cancel active placement/tool modes on RMB
      if (
        this.buildGhost.active ||
        this.artilleryTarget.active ||
        this.activePingMode ||
        this.drawModeActive
      ) {
        this.cancelToolModes();
        return;
      }

      if (!this.isoCamera.screenToGround(e.clientX, e.clientY, rect, this.groundHit)) return;

      // Selected production building(s) -> set rally point on ALL selected friendly production buildings
      if (this.sim.selectedBuildingIds.length > 0) {
        const updated = this.sim.issueSetRallyForSelected(this.groundHit.x, this.groundHit.z);
        if (updated > 0) {
          this.callbacks.onOrderRipple?.(this.groundHit.x, this.groundHit.z, false);
        }
        return;
      }

      if (this.sim.selectedCount === 0) return;

      // Context-sensitive entity right-click check before starting formation drag
      if (this.tryContextRightClick(e.clientX, e.clientY, rect, e.shiftKey)) {
        return;
      }

      this.isRightDragging = true;
      this.rightShiftQueued = e.shiftKey;
      this.formationPreview.active = true;
      this.formationPreview.x0 = this.groundHit.x;
      this.formationPreview.z0 = this.groundHit.z;
      this.formationPreview.x1 = this.groundHit.x;
      this.formationPreview.z1 = this.groundHit.z;
      this.formationPreview.unitCount = this.sim.selectedCount;
    }
  };

  private readonly onMouseMove = (e: MouseEvent): void => {
    this.lastMouseX = e.clientX;
    this.lastMouseY = e.clientY;
    this.hasMousePos = true;
    if (this.callbacks.isModalOpen?.()) return;
    const rect = this.canvas.getBoundingClientRect();

    if (this.isMiddlePanning) {
      const dx = e.clientX - this.lastPanX;
      const dy = e.clientY - this.lastPanY;
      this.lastPanX = e.clientX;
      this.lastPanY = e.clientY;
      this.isoCamera.panByPixels(dx, dy);
      return;
    }

    if (this.isFreehandDrawing) {
      if (this.isoCamera.screenToGround(e.clientX, e.clientY, rect, this.groundHit)) {
        const n = this.activeStrokeCoords.length;
        const lx = this.activeStrokeCoords[n - 2];
        const lz = this.activeStrokeCoords[n - 1];
        if (Math.hypot(this.groundHit.x - lx, this.groundHit.z - lz) >= 1.8) {
          this.activeStrokeCoords.push(this.groundHit.x, this.groundHit.z);
        }
      }
      return;
    }

    if (this.buildGhost.active) {
      if (this.isoCamera.screenToGround(e.clientX, e.clientY, rect, this.groundHit)) {
        this.updateBuildGhostAt(this.groundHit.x, this.groundHit.z);
      }
    }

    if (this.artilleryTarget.active) {
      this.updateArtilleryTargetAt(e.clientX, e.clientY, rect);
    }

    if (this.isLeftDragging) {
      this.dragCurX = e.clientX;
      this.dragCurY = e.clientY;
      const w = Math.abs(this.dragCurX - this.dragStartX);
      const h = Math.abs(this.dragCurY - this.dragStartY);
      if (w > 4 || h > 4) {
        this.boxEl.classList.remove('hidden');
        this.boxEl.style.left = `${Math.min(this.dragStartX, this.dragCurX)}px`;
        this.boxEl.style.top = `${Math.min(this.dragStartY, this.dragCurY)}px`;
        this.boxEl.style.width = `${w}px`;
        this.boxEl.style.height = `${h}px`;
      }
      return;
    }

    if (this.isRightDragging) {
      if (this.isoCamera.screenToGround(e.clientX, e.clientY, rect, this.groundHit)) {
        this.formationPreview.x1 = this.groundHit.x;
        this.formationPreview.z1 = this.groundHit.z;
        this.formationPreview.unitCount = this.sim.selectedCount;
      }
    }
  };

  private readonly onMouseUp = (e: MouseEvent): void => {
    if (this.callbacks.isModalOpen?.()) return;
    if (e.button === 1 || this.isMiddlePanning) {
      this.isMiddlePanning = false;
      this.canvas.style.cursor = 'crosshair';
    }

    if (e.button === 0 && this.isFreehandDrawing) {
      this.isFreehandDrawing = false;
      if (this.activeStrokeCoords.length >= 4) {
        this.callbacks.onTeamDrawStroke?.([...this.activeStrokeCoords]);
      }
      this.activeStrokeCoords.length = 0;
      return;
    }

    if (e.button === 0 && this.isLeftDragging) {
      this.isLeftDragging = false;
      this.boxEl.classList.add('hidden');
      const rect = this.canvas.getBoundingClientRect();
      const dx = Math.abs(e.clientX - this.dragStartX);
      const dy = Math.abs(e.clientY - this.dragStartY);
      if (dx <= 5 && dy <= 5) {
        this.performPointSelect(e.clientX, e.clientY, rect, e.shiftKey);
      } else {
        this.performBoxSelect(
          Math.min(this.dragStartX, e.clientX),
          Math.min(this.dragStartY, e.clientY),
          Math.max(this.dragStartX, e.clientX),
          Math.max(this.dragStartY, e.clientY),
          rect,
          e.shiftKey
        );
      }
    }

    if (e.button === 2 && this.isRightDragging) {
      this.isRightDragging = false;
      const p = this.formationPreview;
      if (p.active) {
        this.sim.issueFormationLine(p.x0, p.z0, p.x1, p.z1, this.rightShiftQueued);
        this.callbacks.onOrderRipple?.(p.x0, p.z0, false);
        p.active = false;
      }
    }
  };

  private updateBuildGhostAt(wx: number, wz: number): void {
    const mapW = this.sim.getMapWidth();
    const mapH = this.sim.getMapHeight();
    const gx = Math.max(4, Math.min(mapW - 5, Math.round(wx)));
    const gz = Math.max(4, Math.min(mapH - 5, Math.round(wz)));
    this.buildGhost.x = gx;
    this.buildGhost.z = gz;

    const placement = this.sim.checkBuildingPlacement(
      gx,
      gz,
      this.buildGhost.kind,
      this.sim.localTeamId
    );
    let valid = placement.valid;
    this.buildGhostInvalidReason = placement.reason;

    if (valid) {
      const cost = BUILDING_COSTS[this.buildGhost.kind] ?? 1200;
      if (this.sim.getCredits() < cost) {
        valid = false;
        this.buildGhostInvalidReason = `Insufficient credits ($${cost.toLocaleString()} required)`;
      }
    }
    this.buildGhost.valid = valid;
  }

  private hasDamagedSelectedTank(): boolean {
    const u32 = this.sim.views.unitsU32;
    const f32 = this.sim.views.unitsF32;
    for (let i = 0; i < this.sim.selectedCount; i++) {
      const base = this.sim.selectedIndices[i] * UNIT_STRIDE_WORDS;
      if (((u32[base + UnitWord.MetaPacked] & 0xff) as UnitKind) !== UnitKind.Tank) continue;
      if (f32[base + UnitWord.HpRatio] < 0.995) return true;
    }
    return false;
  }

  private tryContextRightClick(
    clientX: number,
    clientY: number,
    rect: DOMRect,
    shiftQueue: boolean
  ): boolean {
    const hasEngineer = this.sim.getSelectedEntityIdsOfKind(UnitKind.Engineer).length > 0;
    const hasInfantry = this.sim.getSelectedEntityIdsOfKind(UnitKind.Infantry).length > 0;
    const hasHeli = this.sim.getSelectedEntityIdsOfKind(UnitKind.Helicopter).length > 0;
    const hasDamagedTank = this.hasDamagedSelectedTank();
    const localTeam = this.sim.localTeamId;

    // 1. Check Buildings under cursor
    const bHit = this.pickBuildingAt(clientX, clientY, rect);
    if (bHit) {
      if (bHit.kind === BuildingKind.OilDerrick) {
        // Oil Derricks are indestructible strategic structures: Engineers capture non-allied derricks;
        // never dispatch AttackEntity onto an Oil Derrick.
        if (hasEngineer && bHit.team !== localTeam) {
          this.sim.issueRepairOrAssist(bHit.entityId, bHit.x, bHit.z, shiftQueue);
          this.callbacks.onOrderRipple?.(bHit.x, bHit.z, false);
          return true;
        }
        return false;
      }
      const isCivilian =
        bHit.kind === BuildingKind.CivilianSmall || bHit.kind === BuildingKind.CivilianLarge;
      if (bHit.team === localTeam) {
        if (
          hasDamagedTank &&
          bHit.kind === BuildingKind.Factory &&
          (bHit.flags & BuildingFlags.UnderConstruction) === 0
        ) {
          this.sim.issueRepairAtBuilding(bHit.entityId, bHit.x, bHit.z, shiftQueue);
          this.callbacks.onOrderRipple?.(bHit.x, bHit.z, false);
          return true;
        }
        if (
          hasHeli &&
          bHit.kind === BuildingKind.Helipad &&
          (bHit.flags & BuildingFlags.UnderConstruction) === 0
        ) {
          this.sim.issueRepairAtBuilding(bHit.entityId, bHit.x, bHit.z, shiftQueue);
          this.callbacks.onOrderRipple?.(bHit.x, bHit.z, false);
          return true;
        }
        if (hasEngineer) {
          const canRepairCivilian =
            isCivilian &&
            (bHit.flags & BuildingFlags.Ruined) === 0 &&
            bHit.hpRatio < 2 / 3 - 1e-4;
          const canRepairStructure =
            !isCivilian &&
            (bHit.hpRatio < 0.99 || (bHit.flags & BuildingFlags.UnderConstruction) !== 0);
          if (canRepairCivilian || canRepairStructure) {
            this.sim.issueRepairOrAssist(bHit.entityId, bHit.x, bHit.z, shiftQueue);
            this.callbacks.onOrderRipple?.(bHit.x, bHit.z, false);
            return true;
          }
        }
      }
      if (hasInfantry && isCivilian && (bHit.flags & BuildingFlags.Ruined) === 0) {
        this.sim.issueGarrison(bHit.entityId, bHit.x, bHit.z, shiftQueue);
        return true;
      }
      if (bHit.team !== localTeam && bHit.team !== 255) {
        this.sim.issueAttackEntity(bHit.entityId, bHit.x, bHit.z, shiftQueue);
        this.callbacks.onOrderRipple?.(bHit.x, bHit.z, true);
        return true;
      }
    }

    // 2. Check Scrap piles under cursor for Engineers
    if (hasEngineer) {
      const sCount = this.sim.getScrapCount();
      const sf32 = this.sim.views.scrapF32;
      const su32 = this.sim.views.scrapU32;
      for (let i = 0; i < sCount; i++) {
        const b = i * SCRAP_STRIDE_WORDS;
        const sx = sf32[b + ScrapWord.PosX];
        const sy = sf32[b + ScrapWord.PosY];
        const sz = sf32[b + ScrapWord.PosZ];
        this.isoCamera.worldToScreen(sx, sy, sz, rect, this.screenPt);
        const dx = this.screenPt.x - clientX;
        const dy = this.screenPt.y - clientY;
        if (dx * dx + dy * dy < 20 * 20) {
          this.sim.issueCollectScrap(su32[b + ScrapWord.EntityId], sx, sz, shiftQueue);
          return true;
        }
      }
    }

    const uCount = this.sim.getUnitCount();
    const uf32 = this.sim.views.unitsF32;
    const uu32 = this.sim.views.unitsU32;

    // 2b. Check Friendly Damaged Tank (< 50% HP) under cursor for Engineers -> Field RepairUnit
    if (hasEngineer) {
      for (let i = 0; i < uCount; i++) {
        const base = i * UNIT_STRIDE_WORDS;
        const flags = uu32[base + UnitWord.Flags];
        if (
          (flags & UnitFlags.Alive) === 0 ||
          (flags & (UnitFlags.Garrisoned | UnitFlags.Docked)) !== 0
        ) {
          continue;
        }
        const meta = uu32[base + UnitWord.MetaPacked];
        const kind = (meta & 0xff) as UnitKind;
        const team = (meta >>> 8) & 0xff;
        if (kind !== UnitKind.Tank || team !== localTeam) continue;
        const hpPacked = uu32[base + UnitWord.HpPacked];
        const hp = hpPacked & 0xffff;
        const maxHp = hpPacked >>> 16;
        const hpRatio = uf32[base + UnitWord.HpRatio];
        const eligible = maxHp > 0 ? hp < maxHp * 0.5 : hpRatio < 0.5;
        if (!eligible) continue;

        const ux = uf32[base + UnitWord.PosX];
        const uy = uf32[base + UnitWord.PosY];
        const uz = uf32[base + UnitWord.PosZ];
        this.isoCamera.worldToScreen(
          ux,
          uy + unitVisualCenterOffsetY(UnitKind.Tank),
          uz,
          rect,
          this.screenPt
        );
        const dx = this.screenPt.x - clientX;
        const dy = this.screenPt.y - clientY;
        if (dx * dx + dy * dy < 32 * 32) {
          this.sim.issueRepairUnit(uu32[base + UnitWord.EntityId], ux, uz, shiftQueue);
          this.callbacks.onOrderRipple?.(ux, uz, false);
          return true;
        }
      }
    }

    // 3. Check Enemy unit under cursor -> AttackEntity
    for (let i = 0; i < uCount; i++) {
      const base = i * UNIT_STRIDE_WORDS;
      const flags = uu32[base + UnitWord.Flags];
      if (
        (flags & UnitFlags.Alive) === 0 ||
        (flags & (UnitFlags.Garrisoned | UnitFlags.Docked)) !== 0
      ) {
        continue;
      }
      const team = (uu32[base + UnitWord.MetaPacked] >>> 8) & 0xff;
      if (team === localTeam) continue;
      const ux = uf32[base + UnitWord.PosX];
      const uy = uf32[base + UnitWord.PosY];
      const uz = uf32[base + UnitWord.PosZ];
      this.isoCamera.worldToScreen(ux, uy, uz, rect, this.screenPt);
      const dx = this.screenPt.x - clientX;
      const dy = this.screenPt.y - clientY;
      if (dx * dx + dy * dy < 24 * 24) {
        this.sim.issueAttackEntity(uu32[base + UnitWord.EntityId], ux, uz, shiftQueue);
        this.callbacks.onOrderRipple?.(ux, uz, true);
        return true;
      }
    }

    return false;
  }

  private buildingHitboxDims(kind: BuildingKind): { hx: number; hz: number; h: number } {
    switch (kind) {
      case BuildingKind.Factory:
        return { hx: 2.75, hz: 2.75, h: 3.6 };
      case BuildingKind.Barracks:
        return { hx: 2.15, hz: 2.15, h: 3.1 };
      case BuildingKind.Helipad:
        return { hx: 2.45, hz: 2.45, h: 2.3 };
      case BuildingKind.CivilianLarge:
        return { hx: 2.35, hz: 1.95, h: 3.65 };
      case BuildingKind.OilDerrick:
        return { hx: 2.15, hz: 2.15, h: 4.85 };
      case BuildingKind.CivilianSmall:
      default:
        return { hx: 1.45, hz: 1.35, h: 2.85 };
    }
  }

  private pickBuildingAt(
    clientX: number,
    clientY: number,
    rect: DOMRect
  ): {
    entityId: number;
    kind: BuildingKind;
    team: number;
    owner: number;
    x: number;
    z: number;
    hpRatio: number;
    flags: number;
  } | null {
    const count = this.sim.getBuildingCount();
    const bf32 = this.sim.views.buildingsF32;
    const bu32 = this.sim.views.buildingsU32;
    let best: {
      entityId: number;
      kind: BuildingKind;
      team: number;
      owner: number;
      x: number;
      z: number;
      hpRatio: number;
      flags: number;
    } | null = null;

    // Exact 3D Ray-vs-AABB intersection across each building's full rendered structure volume
    this.isoCamera.screenToRay(clientX, clientY, rect, this.pickRay);
    let bestRayDistSq = Infinity;

    for (let i = 0; i < count; i++) {
      const b = i * BUILDING_STRIDE_WORDS;
      const flagsSize = bu32[b + BuildingWord.FlagsSize];
      const flags = flagsSize & 0xffff;
      if ((flags & BuildingFlags.Alive) === 0 || (flags & BuildingFlags.Ruined) !== 0) continue;

      const meta = bu32[b + BuildingWord.MetaPacked];
      const kind = (meta & 0xff) as BuildingKind;
      const bx = bf32[b + BuildingWord.PosX];
      const by = bf32[b + BuildingWord.PosY];
      const bz = bf32[b + BuildingWord.PosZ];
      const dims = this.buildingHitboxDims(kind);
      const buildProg = bf32[b + BuildingWord.BuildProgress];
      const hScale = (flags & BuildingFlags.UnderConstruction) !== 0 ? Math.max(0.35, buildProg) : 1.0;

      this.pickBox.min.set(bx - dims.hx, by - 0.1, bz - dims.hz);
      this.pickBox.max.set(bx + dims.hx, by + dims.h * hScale, bz + dims.hz);

      const hit = this.pickRay.intersectBox(this.pickBox, this.pickBoxHit);
      if (hit) {
        const d2 = hit.distanceToSquared(this.pickRay.origin);
        if (d2 < bestRayDistSq) {
          bestRayDistSq = d2;
          best = {
            entityId: bu32[b + BuildingWord.EntityId],
            kind,
            team: (meta >>> 8) & 0xff,
            owner: (meta >>> 16) & 0xff,
            x: bx,
            z: bz,
            hpRatio: bf32[b + BuildingWord.HpRatio],
            flags,
          };
        }
      }
    }

    if (best) return best;

    // Fallback icon-click radius at full strategic zoom when 3D meshes crossfade to tactical icons
    if (this.isoCamera.getIconBlend() > 0.55) {
      let bestD2 = 24 * 24;
      for (let i = 0; i < count; i++) {
        const b = i * BUILDING_STRIDE_WORDS;
        const flags = bu32[b + BuildingWord.FlagsSize] & 0xffff;
        if ((flags & BuildingFlags.Alive) === 0 || (flags & BuildingFlags.Ruined) !== 0) continue;
        const bx = bf32[b + BuildingWord.PosX];
        const by = bf32[b + BuildingWord.PosY];
        const bz = bf32[b + BuildingWord.PosZ];
        this.isoCamera.worldToScreen(bx, by + 2.4, bz, rect, this.screenPt);
        const dx = this.screenPt.x - clientX;
        const dy = this.screenPt.y - clientY;
        const d2 = dx * dx + dy * dy;
        if (d2 < bestD2) {
          bestD2 = d2;
          const meta = bu32[b + BuildingWord.MetaPacked];
          best = {
            entityId: bu32[b + BuildingWord.EntityId],
            kind: (meta & 0xff) as BuildingKind,
            team: (meta >>> 8) & 0xff,
            owner: (meta >>> 16) & 0xff,
            x: bx,
            z: bz,
            hpRatio: bf32[b + BuildingWord.HpRatio],
            flags,
          };
        }
      }
    }

    return best;
  }

  private cycleFriendlyEngineer(): void {
    if (this.sim.localPlayerId === 255) return;
    const count = this.sim.getUnitCount();
    const uf32 = this.sim.views.unitsF32;
    const uu32 = this.sim.views.unitsU32;
    const engs: number[] = [];
    for (let i = 0; i < count; i++) {
      const base = i * UNIT_STRIDE_WORDS;
      const flags = uu32[base + UnitWord.Flags];
      if (
        (flags & UnitFlags.Alive) === 0 ||
        (flags & (UnitFlags.Garrisoned | UnitFlags.Docked)) !== 0
      ) {
        continue;
      }
      const meta = uu32[base + UnitWord.MetaPacked];
      const kind = (meta & 0xff) as UnitKind;
      const owner = (meta >>> 16) & 0xff;
      if (kind === UnitKind.Engineer && owner === this.sim.localPlayerId) {
        engs.push(i);
      }
    }
    if (engs.length === 0) return;
    const pick = engs[this.engineerCycleIdx % engs.length];
    this.engineerCycleIdx++;
    this.sim.clearSelection();
    this.sim.setUnitSelectedLocal(pick, true);
    this.sim.refreshSelectedCache();
    const base = pick * UNIT_STRIDE_WORDS;
    this.isoCamera.desiredTargetX = uf32[base + UnitWord.PosX];
    this.isoCamera.desiredTargetZ = uf32[base + UnitWord.PosZ];
    this.isoCamera.desiredFrustumHalfH = Math.min(this.isoCamera.desiredFrustumHalfH, 28);
  }

  public getHomeFocusPoint(): { x: number; z: number } | null {
    const localPlayer = this.sim.localPlayerId;
    const localTeam = this.sim.localTeamId;

    // 1. Prefer Player 0's own starting Engineer or own units (at skirmish start there are 0 buildings)
    const uCount = this.sim.getUnitCount();
    const uf32 = this.sim.views.unitsF32;
    const uu32 = this.sim.views.unitsU32;
    let firstOwnedUnit: { x: number; z: number } | null = null;
    for (let i = 0; i < uCount; i++) {
      const base = i * UNIT_STRIDE_WORDS;
      if ((uu32[base + UnitWord.Flags] & UnitFlags.Alive) === 0) continue;
      const meta = uu32[base + UnitWord.MetaPacked];
      const kind = (meta & 0xff) as UnitKind;
      const owner = (meta >>> 16) & 0xff;
      if (owner === localPlayer) {
        const pt = { x: uf32[base + UnitWord.PosX], z: uf32[base + UnitWord.PosZ] };
        if (kind === UnitKind.Engineer) return pt;
        if (!firstOwnedUnit) firstOwnedUnit = pt;
      }
    }

    // 2. Own production buildings
    const bCount = this.sim.getBuildingCount();
    const bf32 = this.sim.views.buildingsF32;
    const bu32 = this.sim.views.buildingsU32;
    for (let i = 0; i < bCount; i++) {
      const b = i * BUILDING_STRIDE_WORDS;
      const owner = (bu32[b + BuildingWord.MetaPacked] >>> 16) & 0xff;
      if (owner === localPlayer) {
        return { x: bf32[b + BuildingWord.PosX], z: bf32[b + BuildingWord.PosZ] };
      }
    }

    if (firstOwnedUnit) return firstOwnedUnit;

    // 3. Fallback to any friendly team building
    for (let i = 0; i < bCount; i++) {
      const b = i * BUILDING_STRIDE_WORDS;
      const team = (bu32[b + BuildingWord.MetaPacked] >>> 8) & 0xff;
      if (team === localTeam) {
        return { x: bf32[b + BuildingWord.PosX], z: bf32[b + BuildingWord.PosZ] };
      }
    }
    return null;
  }

  /**
   * Automatically selects the local player's starting Engineer at match start so
   * the Engineer build command card is immediately active on tick 0.
   */
  public selectStartingEngineer(): boolean {
    if (this.sim.localPlayerId === 255) return false;
    const count = this.sim.getUnitCount();
    const uu32 = this.sim.views.unitsU32;
    for (let i = 0; i < count; i++) {
      const base = i * UNIT_STRIDE_WORDS;
      const flags = uu32[base + UnitWord.Flags];
      if (
        (flags & UnitFlags.Alive) === 0 ||
        (flags & (UnitFlags.Garrisoned | UnitFlags.Docked)) !== 0
      ) {
        continue;
      }
      const meta = uu32[base + UnitWord.MetaPacked];
      const kind = (meta & 0xff) as UnitKind;
      const owner = (meta >>> 16) & 0xff;
      if (kind === UnitKind.Engineer && owner === this.sim.localPlayerId) {
        const entityId = uu32[base + UnitWord.EntityId];
        if (entityId > 0) {
          this.sim.selectUnitsByEntityIds([entityId]);
          return true;
        }
      }
    }
    return false;
  }

  public jumpToHomeBase(immediate = false): void {
    const pt = this.getHomeFocusPoint();
    const tx = pt?.x ?? 44;
    const tz = pt?.z ?? 46;
    if (immediate) {
      this.isoCamera.setZoomImmediate(22, tx, tz);
    } else {
      this.isoCamera.desiredTargetX = tx;
      this.isoCamera.desiredTargetZ = tz;
      this.isoCamera.desiredFrustumHalfH = 24;
    }
  }

  private performBoxSelect(
    minX: number,
    minY: number,
    maxX: number,
    maxY: number,
    rect: DOMRect,
    additive: boolean
  ): void {
    const count = this.sim.getUnitCount();
    const f32 = this.sim.views.unitsF32;
    const u32 = this.sim.views.unitsU32;
    const localPlayer = this.sim.localPlayerId;

    if (!additive) {
      this.sim.clearSelection();
    }
    if (localPlayer === 255) {
      this.sim.refreshSelectedCache();
      return;
    }

    const extrapDt = this.sim.interpolationDeltaSec;
    // Strictly select only units owned by the human player (`owner === localPlayerId`)
    for (let i = 0; i < count; i++) {
      const base = i * UNIT_STRIDE_WORDS;
      const flags = u32[base + UnitWord.Flags];
      if (
        (flags & UnitFlags.Alive) === 0 ||
        (flags & (UnitFlags.Garrisoned | UnitFlags.Docked)) !== 0
      ) {
        continue;
      }
      const owner = (u32[base + UnitWord.MetaPacked] >>> 16) & 0xff;
      if (owner !== localPlayer) continue;

      const kind = (u32[base + UnitWord.MetaPacked] & 0xff) as UnitKind;
      this.isoCamera.worldToScreen(
        f32[base + UnitWord.PosX] + f32[base + UnitWord.VelX] * extrapDt,
        f32[base + UnitWord.PosY] + unitVisualCenterOffsetY(kind),
        f32[base + UnitWord.PosZ] + f32[base + UnitWord.VelZ] * extrapDt,
        rect,
        this.screenPt
      );
      if (
        this.screenPt.x >= minX &&
        this.screenPt.x <= maxX &&
        this.screenPt.y >= minY &&
        this.screenPt.y <= maxY
      ) {
        this.sim.setUnitSelectedLocal(i, true);
      }
    }

    this.sim.refreshSelectedCache();
  }

  private performPointSelect(
    clientX: number,
    clientY: number,
    rect: DOMRect,
    additive: boolean
  ): void {
    const count = this.sim.getUnitCount();
    const f32 = this.sim.views.unitsF32;
    const u32 = this.sim.views.unitsU32;
    const localPlayer = this.sim.localPlayerId;
    const localTeam = this.sim.localTeamId;

    let bestIdx = -1;
    let bestDistSq = Infinity;

    const extrapDt = this.sim.interpolationDeltaSec;
    if (localPlayer !== 255) {
      for (let i = 0; i < count; i++) {
        const base = i * UNIT_STRIDE_WORDS;
        const flags = u32[base + UnitWord.Flags];
        if (
          (flags & UnitFlags.Alive) === 0 ||
          (flags & (UnitFlags.Garrisoned | UnitFlags.Docked)) !== 0
        ) {
          continue;
        }
        const meta = u32[base + UnitWord.MetaPacked];
        const owner = (meta >>> 16) & 0xff;
        if (owner !== localPlayer) continue;
        const kind = (meta & 0xff) as UnitKind;
        const maxR = unitHitRadiusPx(kind);

        this.isoCamera.worldToScreen(
          f32[base + UnitWord.PosX] + f32[base + UnitWord.VelX] * extrapDt,
          f32[base + UnitWord.PosY] + unitVisualCenterOffsetY(kind),
          f32[base + UnitWord.PosZ] + f32[base + UnitWord.VelZ] * extrapDt,
          rect,
          this.screenPt
        );
        const dx = this.screenPt.x - clientX;
        const dy = this.screenPt.y - clientY;
        const d2 = dx * dx + dy * dy;
        if (d2 <= maxR * maxR && d2 < bestDistSq) {
          bestDistSq = d2;
          bestIdx = i;
        }
      }
    }

    if (bestIdx === -1) {
      // Allow selecting own production buildings (single, Shift+Click multi, Double-Click all visible same type),
      // friendly/neutral civilian buildings (for ungarrison), or any Oil Derrick (for status/capture inspection)
      const bHit = this.pickBuildingAt(clientX, clientY, rect);
      if (
        bHit &&
        (bHit.owner === localPlayer ||
          bHit.kind === BuildingKind.OilDerrick ||
          ((bHit.kind === BuildingKind.CivilianSmall || bHit.kind === BuildingKind.CivilianLarge) &&
            (bHit.team === localTeam || bHit.team === 255)))
      ) {
        const isOwnedProd =
          bHit.owner === localPlayer &&
          (bHit.kind === BuildingKind.Barracks ||
            bHit.kind === BuildingKind.Factory ||
            bHit.kind === BuildingKind.Helipad);

        const now = performance.now();
        const isDoubleClickBldg =
          isOwnedProd &&
          bHit.entityId === this.lastClickBuildingId &&
          now - this.lastClickBuildingTime < 350;
        this.lastClickBuildingId = bHit.entityId;
        this.lastClickBuildingTime = now;

        if (isDoubleClickBldg) {
          const sameTypeIds: number[] = [];
          const bCount = this.sim.getBuildingCount();
          const bf32 = this.sim.views.buildingsF32;
          const bu32 = this.sim.views.buildingsU32;
          for (let i = 0; i < bCount; i++) {
            const b = i * BUILDING_STRIDE_WORDS;
            const flags = bu32[b + BuildingWord.FlagsSize] & 0xffff;
            if ((flags & BuildingFlags.Alive) === 0) continue;
            const meta = bu32[b + BuildingWord.MetaPacked];
            if ((meta & 0xff) !== bHit.kind || ((meta >>> 16) & 0xff) !== localPlayer) continue;
            this.isoCamera.worldToScreen(
              bf32[b + BuildingWord.PosX],
              bf32[b + BuildingWord.PosY] + 1.2,
              bf32[b + BuildingWord.PosZ],
              rect,
              this.screenPt
            );
            if (
              this.screenPt.x >= rect.left &&
              this.screenPt.x <= rect.right &&
              this.screenPt.y >= rect.top &&
              this.screenPt.y <= rect.bottom
            ) {
              sameTypeIds.push(bu32[b + BuildingWord.EntityId]);
            }
          }
          if (sameTypeIds.length > 0) {
            this.sim.selectBuildingsByEntityIds(sameTypeIds);
          }
          return;
        }

        this.sim.selectBuilding(bHit.entityId, additive && isOwnedProd);
        return;
      }
      if (!additive) this.sim.clearSelection();
      this.sim.refreshSelectedCache();
      return;
    }

    const now = performance.now();
    const isDoubleClick = bestIdx === this.lastClickUnitIdx && now - this.lastClickTime < 350;
    this.lastClickTime = now;
    this.lastClickUnitIdx = bestIdx;

    if (!additive) {
      this.sim.clearSelection();
    }

    if (isDoubleClick) {
      const meta = u32[bestIdx * UNIT_STRIDE_WORDS + UnitWord.MetaPacked];
      const targetKind = (meta & 0xff) as UnitKind;
      for (let i = 0; i < count; i++) {
        const base = i * UNIT_STRIDE_WORDS;
        const f = u32[base + UnitWord.Flags];
        if ((f & UnitFlags.Alive) === 0 || (f & (UnitFlags.Garrisoned | UnitFlags.Docked)) !== 0) {
          continue;
        }
        const m = u32[base + UnitWord.MetaPacked];
        if ((m & 0xff) !== targetKind || ((m >>> 16) & 0xff) !== localPlayer) continue;
        this.isoCamera.worldToScreen(
          f32[base + UnitWord.PosX],
          f32[base + UnitWord.PosY],
          f32[base + UnitWord.PosZ],
          rect,
          this.screenPt
        );
        if (
          this.screenPt.x >= rect.left &&
          this.screenPt.x <= rect.right &&
          this.screenPt.y >= rect.top &&
          this.screenPt.y <= rect.bottom
        ) {
          this.sim.setUnitSelectedLocal(i, true);
        }
      }
    } else {
      const alreadySelected =
        (u32[bestIdx * UNIT_STRIDE_WORDS + UnitWord.Flags] & UnitFlags.Selected) !== 0;
      this.sim.setUnitSelectedLocal(bestIdx, additive ? !alreadySelected : true);
    }

    this.sim.refreshSelectedCache();
  }

  public isCameraInteracting(): boolean {
    return (
      this.isMiddlePanning ||
      this.isLeftDragging ||
      this.isRightDragging ||
      this.keysDown.has('KeyW') ||
      this.keysDown.has('KeyA') ||
      this.keysDown.has('KeyS') ||
      this.keysDown.has('KeyD') ||
      this.keysDown.has('ArrowUp') ||
      this.keysDown.has('ArrowDown') ||
      this.keysDown.has('ArrowLeft') ||
      this.keysDown.has('ArrowRight')
    );
  }

  public update(dt: number): void {
    if (!this.callbacks.isModalOpen?.()) {
      let panRight = 0;
      let panUp = 0;
      if (this.keysDown.has('KeyD') || this.keysDown.has('ArrowRight')) panRight += 1;
      if (this.keysDown.has('KeyA') || this.keysDown.has('ArrowLeft')) panRight -= 1;
      if (this.keysDown.has('KeyW') || this.keysDown.has('ArrowUp')) panUp += 1;
      if (this.keysDown.has('KeyS') || this.keysDown.has('ArrowDown')) panUp -= 1;

      if (panRight !== 0 || panUp !== 0) {
        const len = Math.hypot(panRight, panUp);
        const speed = this.isoCamera.frustumHalfH * 1.65 * Math.min(dt, 0.05);
        this.isoCamera.panByScreenAxes((panRight / len) * speed, (panUp / len) * speed);
      }
    }

    if (this.artilleryTarget.active) {
      const isSmoke = this.artilleryTarget.mode === 'smoke';
      const cd = isSmoke ? this.sim.getSmokeCooldownSec() : this.sim.getArtilleryCooldownSec();
      const cost = isSmoke ? this.sim.getSmokeCost() : this.sim.getArtilleryCost();
      if (
        cd > 0 ||
        this.sim.getCredits() < cost ||
        this.sim.dataSource === 'SPECTATOR' ||
        this.sim.dataSource === 'REPLAY' ||
        this.sim.telemetry.winnerTeam !== null
      ) {
        this.cancelToolModes();
      } else {
        this.artilleryTarget.fowState = this.sim.getFowStateAt(
          this.artilleryTarget.x,
          this.artilleryTarget.z
        );
      }
    }

    // Update rally point visual when a production building with a rally is selected
    const bId = this.sim.selectedBuildingId;
    if (bId > 0) {
      const b = this.sim.findBuildingById(bId);
      const rally = this.sim.buildingRallyPoints.get(bId);
      if (b && rally) {
        this.rallyLine.active = true;
        this.rallyLine.fromX = b.x;
        this.rallyLine.fromY = b.y;
        this.rallyLine.fromZ = b.z;
        this.rallyLine.toX = rally.x;
        this.rallyLine.toY = this.sim.sampleHeight(rally.x, rally.z);
        this.rallyLine.toZ = rally.z;
      } else {
        this.rallyLine.active = false;
      }
    } else {
      this.rallyLine.active = false;
    }
  }
}
