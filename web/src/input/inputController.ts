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
  UNIT_SIZE_SCALE,
  isCivilian,
} from '../bridge/abi';
import { buildingCost, vars } from '../bridge/gameVars';
import { selectedFormationBounds } from '../bridge/formationMemory';
import { footprintOf, roofHeightOf } from '../bridge/looks';
import { isProductionBuilding } from '../bridge/production';
import { heliPassengers } from '../bridge/records';
import type { SimBridge } from '../bridge/simBridge';
import { DEFAULT_FRUSTUM_HALF_H, type StrategicIsoCamera } from '../renderer/camera';
import type { FormationPreviewState } from '../renderer/world/formationLine';
import type { ArtilleryTargetState } from '../renderer/vfx/artilleryReticle';
import type { BuildGhostState, RallyLineState } from '../renderer/vfx/placementOverlays';
import type { PingKind } from '../renderer/vfx/teamMarks';
import { findActionForKey, type Action, type ActionContext } from './hotkeys';

export type ToastLevel = 'info' | 'warn' | 'error';

export interface InputCallbacks {
  onTeamPing?: (x: number, z: number, kind: PingKind) => void;
  onTeamDrawStroke?: (coords: number[]) => void;
  onOrderRipple?: (x: number, z: number, attack: boolean) => void;
  onArtilleryCalled?: (x: number, z: number) => void;
  onSmokeCalled?: (x: number, z: number) => void;
  onToast?: (message: string, level?: ToastLevel) => void;
  onTogglePause?: () => void;
  onToggleHelp?: () => void;
  onOpenConsole?: () => void;
  onCloseHelp?: () => void;
  isHelpOpen?: () => boolean;
  isModalOpen?: () => boolean;
  /** Whether the unit at this index is in the snapshot, but isn't drawn. */
  isUnitHidden?: (unitIndex: number) => boolean;
  onDownloadPerfStats?: () => void;
  onSaveBugReport?: () => void;
}

interface ControlGroupEntry {
  unitIds: number[];
  buildingIds: number[];
}

export interface ControlGroupSnapshot {
  group: number;
  unitIds: number[];
  buildingIds: number[];
}

function unitVisualCenterOffsetY(kind: UnitKind): number {
  switch (kind) {
    case UnitKind.Tank:
      return 0.78 * UNIT_SIZE_SCALE;
    case UnitKind.Helicopter:
      return 0.55 * UNIT_SIZE_SCALE;
    case UnitKind.Engineer:
    case UnitKind.Infantry:
    default:
      return 0.52 * UNIT_SIZE_SCALE;
  }
}

function unitHitRadiusPx(kind: UnitKind): number {
  return kind === UnitKind.Tank || kind === UnitKind.Helicopter ? 36 : 30;
}

/**
 * Turns mouse and keyboard input into camera movement, selections and orders. The keys are in
 * `hotkeys.ts`, except for moving the camera and for control groups. The mouse does this at every
 * zoom level:
 * - WASD / Arrow / MMB camera pan, Wheel zoom-to-cursor
 * - LMB click / double-click / drag box select (units AND buildings)
 * - Context-sensitive RMB (Move, Formation drag, Attack, Repair/Assist, Scrap Collect,
 *   Garrison civilian building, Helipad Reload, Set Building Rally) + Shift-queuing
 * - Engineer Build Placement Ghost
 * - Tactical Pings & Freehand Strategic Drawing
 */
export class InputController {
  public readonly formationPreview: FormationPreviewState = {
    active: false,
    x0: 0,
    z0: 0,
    x1: 0,
    z1: 0,
    unitCount: 0,
    depth: 0,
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
  /** What the actions in `hotkeys.ts` work with. */
  public readonly actionContext: ActionContext;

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
  private lastClickUnitId = 0;
  private lastClickBuildingTime = 0;
  private lastClickBuildingId = 0;
  private engineerCycleIdx = 0;
  private lastAlertPos: { x: number; z: number } | null = null;

  private lastMouseX = 0;
  private lastMouseY = 0;
  private hasMousePos = false;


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
    this.actionContext = { sim, input: this, callbacks };

    this.bindEvents();
  }

  private bindEvents(): void {
    window.addEventListener('keydown', this.onKeyDown);
    window.addEventListener('keyup', this.onKeyUp);
    window.addEventListener('blur', this.onBlur);
    this.canvas.addEventListener('wheel', this.onWheel, { passive: false });
    this.canvas.addEventListener('mousedown', this.onMouseDown);
    window.addEventListener('mousemove', this.onMouseMove);
    window.addEventListener('mouseup', this.onMouseUp);
    this.canvas.addEventListener('contextmenu', this.onContextMenu);
  }

  public dispose(): void {
    window.removeEventListener('keydown', this.onKeyDown);
    window.removeEventListener('keyup', this.onKeyUp);
    window.removeEventListener('blur', this.onBlur);
    this.canvas.removeEventListener('wheel', this.onWheel);
    this.canvas.removeEventListener('mousedown', this.onMouseDown);
    window.removeEventListener('mousemove', this.onMouseMove);
    window.removeEventListener('mouseup', this.onMouseUp);
    this.canvas.removeEventListener('contextmenu', this.onContextMenu);
  }

  public startBuildPlacement(kind: BuildingKind): void {
    if (this.sim.selection.unitIdsOfKind(UnitKind.Engineer).length === 0) return;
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

  public exportControlGroups(): ControlGroupSnapshot[] {
    const out: ControlGroupSnapshot[] = [];
    for (const [group, entry] of this.controlGroups.entries()) {
      out.push({
        group,
        unitIds: [...entry.unitIds],
        buildingIds: [...entry.buildingIds],
      });
    }
    return out;
  }

  public restoreControlGroups(groups: readonly ControlGroupSnapshot[] | undefined): void {
    this.controlGroups.clear();
    this.entityToGroup.clear();
    this.lastGroupKeyDigit = -1;
    this.lastGroupKeyTime = 0;
    if (!groups) return;
    for (const g of groups) {
      if (g.group < 1 || g.group > 9) continue;
      if (g.unitIds.length === 0 && g.buildingIds.length === 0) continue;
      this.controlGroups.set(g.group, {
        unitIds: [...g.unitIds],
        buildingIds: [...g.buildingIds],
      });
    }
    this.rebuildEntityToGroupIndex();
  }

  public setLastAlertPos(pos: { x: number; z: number } | null | undefined): void {
    this.lastAlertPos = pos ? { x: pos.x, z: pos.z } : null;
  }

  public resetTransientState(): void {
    this.clearHeldKeys();
    this.cancelToolModes();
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

  /** Keyups are not delivered while unfocused, so held keys would otherwise stay stuck. */
  private readonly onBlur = (): void => {
    this.keysDown.clear();
  };

  private readonly onContextMenu = (e: MouseEvent): void => {
    e.preventDefault();
  };

  private adjustFormationDepth(delta: number): void {
    const { maxGroup, defaultDepth } = selectedFormationBounds(this.sim);
    const cur = this.formationPreview.depth > 0 ? this.formationPreview.depth : defaultDepth;
    this.formationPreview.depth = Math.max(1, Math.min(maxGroup, cur + delta));
  }

  private readonly onKeyDown = (e: KeyboardEvent): void => {
    if (this.callbacks.isModalOpen?.() || this.isTypingInInput(e)) return;
    if (this.isRightDragging && this.formationPreview.active) {
      if (
        e.code === 'KeyE' ||
        e.code === 'Equal' ||
        e.code === 'BracketRight' ||
        e.code === 'NumpadAdd'
      ) {
        e.preventDefault();
        this.adjustFormationDepth(1);
        return;
      }
      if (
        e.code === 'KeyQ' ||
        e.code === 'Minus' ||
        e.code === 'BracketLeft' ||
        e.code === 'NumpadSubtract'
      ) {
        e.preventDefault();
        this.adjustFormationDepth(-1);
        return;
      }
    }
    this.keysDown.add(e.code);
    // Some keyboards have the slash on a digit.
    const digit = e.key === '/' ? undefined : /^Digit([1-9])$/.exec(e.code)?.[1];
    if (digit !== undefined) {
      if (e.repeat) return;
      if (e.ctrlKey || e.metaKey) {
        e.preventDefault();
        this.bindControlGroup(Number(digit));
      } else {
        this.recallControlGroup(Number(digit));
      }
      return;
    }

    const action = findActionForKey(e, this.actionContext);
    if (!action) return;
    if (action.hotkey?.preventDefault) e.preventDefault();
    // Holding a key must not re-trigger toggles, purchases or orders.
    if (!e.repeat) this.runAction(action, e.shiftKey);
  };

  public runAction(action: Action, shift = false): void {
    action.run(this.actionContext, shift);
  }

  /** Leaves the help screen or the current tool; without either, clears the selection. */
  public cancel(): void {
    if (this.callbacks.isHelpOpen?.()) {
      this.callbacks.onCloseHelp?.();
    } else if (this.isToolActive()) {
      this.cancelToolModes();
    } else {
      this.sim.selection.clear();
    }
  }

  private isToolActive(): boolean {
    return (
      this.buildGhost.active ||
      this.artilleryTarget.active ||
      this.activePingMode !== null ||
      this.drawModeActive
    );
  }

  public toggleMapZoom(): void {
    if (this.isoCamera.frustumHalfH < 70) {
      this.isoCamera.desiredFrustumHalfH = 142;
      this.isoCamera.desiredTargetX = this.isoCamera.mapWidth * 0.5;
      this.isoCamera.desiredTargetZ = this.isoCamera.mapHeight * 0.5;
    } else {
      this.isoCamera.desiredFrustumHalfH = DEFAULT_FRUSTUM_HALF_H;
    }
  }

  private bindControlGroup(digit: number): void {
    const unitIds = this.sim.selection.unitIds();
    const buildingIds = [...this.sim.selection.buildingIds];
    if (unitIds.length > 0 || buildingIds.length > 0) {
      this.controlGroups.set(digit, { unitIds, buildingIds });
    } else {
      this.controlGroups.delete(digit);
    }
    this.rebuildEntityToGroupIndex();
    this.lastGroupKeyDigit = -1;
  }

  /** Selects the group; the second time in quick succession, also looks at it. */
  private recallControlGroup(digit: number): void {
    const entry = this.controlGroups.get(digit);
    if (!entry) return;
    // The group keeps the IDs that were not found: those units may only be garrisoned.
    let group = entry.unitIds.length > 0 ? this.sim.selection.selectUnits(entry.unitIds) : null;
    if (!group?.survivingIds.length && entry.buildingIds.length > 0) {
      group = this.sim.selection.selectBuildings(entry.buildingIds);
    }

    const now = performance.now();
    const isDoubleTap = digit === this.lastGroupKeyDigit && now - this.lastGroupKeyTime < 350;
    this.lastGroupKeyDigit = digit;
    this.lastGroupKeyTime = now;
    if (isDoubleTap && group && group.survivingIds.length > 0) {
      this.isoCamera.desiredTargetX = group.centroidX;
      this.isoCamera.desiredTargetZ = group.centroidZ;
    }
  }

  private readonly onKeyUp = (e: KeyboardEvent): void => {
    this.keysDown.delete(e.code);
  };

  private readonly onWheel = (e: WheelEvent): void => {
    if (this.callbacks.isModalOpen?.()) return;
    e.preventDefault();
    if (this.isRightDragging && this.formationPreview.active) {
      if (e.deltaY < 0) {
        this.adjustFormationDepth(1);
      } else if (e.deltaY > 0) {
        this.adjustFormationDepth(-1);
      }
      return;
    }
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
          const ok = this.sim.commands.callSmoke(tx, tz);
          if (ok) {
            this.callbacks.onSmokeCalled?.(tx, tz);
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
          const ok = this.sim.commands.callArtillery(tx, tz);
          if (ok) {
            this.callbacks.onArtilleryCalled?.(tx, tz);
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
          this.moveBuildGhostTo(this.groundHit.x, this.groundHit.z);
          void this.buildAtGhost(e.shiftKey);
        }
        return;
      }

      // 4. Ctrl+click force attack on intact bridges, buildings, or units
      if (
        (e.ctrlKey || e.metaKey) &&
        this.sim.isPlaying &&
        this.sim.selection.count > 0 &&
        this.sim.selection.buildingIds.length === 0 &&
        this.tryForceAttackClick(e.clientX, e.clientY, rect, e.shiftKey)
      ) {
        e.preventDefault();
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
      if (this.isToolActive()) {
        this.cancelToolModes();
        return;
      }
      if (!this.sim.isPlaying) return;

      if (!this.isoCamera.screenToGround(e.clientX, e.clientY, rect, this.groundHit)) return;

      // Selected production building(s) -> set rally point on ALL selected friendly production buildings
      if (this.sim.selection.buildingIds.length > 0) {
        const updated = this.sim.commands.setRallyForSelected(this.groundHit.x, this.groundHit.z);
        if (updated > 0) {
          this.callbacks.onOrderRipple?.(this.groundHit.x, this.groundHit.z, false);
        }
        return;
      }

      if (this.sim.selection.count === 0) return;

      // Context-sensitive entity right-click check before starting formation drag
      if (this.tryContextRightClick(e.clientX, e.clientY, rect, e.shiftKey, e.ctrlKey)) {
        return;
      }

      const unitIds = this.sim.selection.unitIds();
      const { maxGroup, defaultDepth } = selectedFormationBounds(this.sim);
      const remembered = this.sim.commands.formationMemory.lookup(unitIds);
      const initialDepth = remembered
        ? Math.max(1, Math.min(maxGroup, remembered.depth))
        : defaultDepth;

      this.isRightDragging = true;
      this.rightShiftQueued = e.shiftKey;
      this.formationPreview.active = true;
      this.formationPreview.x0 = this.groundHit.x;
      this.formationPreview.z0 = this.groundHit.z;
      this.formationPreview.x1 = this.groundHit.x;
      this.formationPreview.z1 = this.groundHit.z;
      this.formationPreview.unitCount = this.sim.selection.count;
      this.formationPreview.depth = initialDepth;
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
        this.moveBuildGhostTo(this.groundHit.x, this.groundHit.z);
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
        this.formationPreview.unitCount = this.sim.selection.count;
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
        this.sim.commands.formationLine(p.x0, p.z0, p.x1, p.z1, this.rightShiftQueued, p.depth);
        this.callbacks.onOrderRipple?.(p.x0, p.z0, false);
        p.active = false;
      }
    }
  };

  private moveBuildGhostTo(wx: number, wz: number): void {
    const mapW = this.sim.getMapWidth();
    const mapH = this.sim.getMapHeight();
    this.buildGhost.x = Math.max(4, Math.min(mapW - 5, Math.round(wx)));
    this.buildGhost.z = Math.max(4, Math.min(mapH - 5, Math.round(wz)));
  }

  /** What the player lacks for the building, or an empty string. */
  private missingCredits(kind: BuildingKind): string {
    const cost = buildingCost(kind);
    if (this.sim.getCredits() >= cost) return '';
    return `Insufficient credits ($${cost.toLocaleString()} required)`;
  }

  /** Orders the building, or tells the player why it can't stand there. */
  private async buildAtGhost(shiftQueue: boolean): Promise<void> {
    const { kind, x, z } = this.buildGhost;
    const placement = await this.sim.placement.ask(x, z, kind);
    const problem = placement.reason || this.missingCredits(kind);
    if (problem) {
      this.callbacks.onToast?.(problem, 'error');
      return;
    }
    this.sim.commands.build(kind, x, z, shiftQueue);
    this.callbacks.onOrderRipple?.(x, z, false);
    if (!shiftQueue) this.cancelToolModes();
  }

  private hasDamagedSelectedTank(): boolean {
    const u32 = this.sim.views.unitsU32;
    const f32 = this.sim.views.unitsF32;
    for (let i = 0; i < this.sim.selection.count; i++) {
      const base = this.sim.selection.indices[i] * UNIT_STRIDE_WORDS;
      if (((u32[base + UnitWord.MetaPacked] & 0xff) as UnitKind) !== UnitKind.Tank) continue;
      if (f32[base + UnitWord.HpRatio] < 0.995) return true;
    }
    return false;
  }

  private tryContextRightClick(
    clientX: number,
    clientY: number,
    rect: DOMRect,
    shiftQueue: boolean,
    /**
     * Sends engineers inside damaged buildings too, instead of repairing them from outside, and
     * lets helicopters land to unload.
     */
    ctrl: boolean
  ): boolean {
    const hasEngineer = this.sim.selection.unitIdsOfKind(UnitKind.Engineer).length > 0;
    const hasInfantry = this.sim.selection.unitIdsOfKind(UnitKind.Infantry).length > 0;
    const hasHeli = this.sim.selection.unitIdsOfKind(UnitKind.Helicopter).length > 0;
    const hasDamagedTank = this.hasDamagedSelectedTank();
    const localTeam = this.sim.localTeamId;

    // 1. Check Buildings under cursor
    const bHit = this.pickBuildingAt(clientX, clientY, rect);
    if (bHit) {
      if (bHit.kind === BuildingKind.OilDerrick) {
        // Oil Derricks are indestructible strategic structures: Engineers capture non-allied derricks;
        // never dispatch AttackEntity onto an Oil Derrick.
        if (hasEngineer && bHit.team !== localTeam) {
          this.sim.commands.repairOrAssist(bHit.entityId, bHit.x, bHit.z, shiftQueue);
          this.callbacks.onOrderRipple?.(bHit.x, bHit.z, false);
          return true;
        }
        return false;
      }
      if (bHit.kind === BuildingKind.Bridge) {
        const isRuined = (bHit.flags & BuildingFlags.Ruined) !== 0;
        if (ctrl && !isRuined && this.sim.selection.count > 0) {
          this.sim.commands.attackEntity(bHit.entityId, bHit.x, bHit.z, shiftQueue);
          this.callbacks.onOrderRipple?.(bHit.x, bHit.z, true);
          return true;
        }
        if (hasEngineer && (isRuined || bHit.hpRatio < 0.99)) {
          this.sim.commands.repairOrAssist(bHit.entityId, bHit.x, bHit.z, shiftQueue);
          this.callbacks.onOrderRipple?.(bHit.x, bHit.z, false);
          return true;
        }
        return false;
      }
      const hitCivilian = isCivilian(bHit.kind);
      if (bHit.team === localTeam) {
        if (
          hasDamagedTank &&
          bHit.kind === BuildingKind.Factory &&
          (bHit.flags & BuildingFlags.UnderConstruction) === 0
        ) {
          this.sim.commands.repairAtBuilding(bHit.entityId, bHit.x, bHit.z, shiftQueue);
          this.callbacks.onOrderRipple?.(bHit.x, bHit.z, false);
          return true;
        }
        if (
          hasHeli &&
          bHit.kind === BuildingKind.Helipad &&
          (bHit.flags & BuildingFlags.UnderConstruction) === 0
        ) {
          this.sim.commands.repairAtBuilding(bHit.entityId, bHit.x, bHit.z, shiftQueue);
          this.callbacks.onOrderRipple?.(bHit.x, bHit.z, false);
          return true;
        }
        if (hasEngineer) {
          const canRepairCivilian =
            hitCivilian &&
            !ctrl &&
            (bHit.flags & BuildingFlags.Ruined) === 0 &&
            bHit.hpRatio < vars.repair.garrison_max - 1e-4;
          const canRepairStructure =
            !hitCivilian &&
            (bHit.hpRatio < 0.99 || (bHit.flags & BuildingFlags.UnderConstruction) !== 0);
          if (canRepairCivilian || canRepairStructure) {
            this.sim.commands.repairOrAssist(bHit.entityId, bHit.x, bHit.z, shiftQueue);
            this.callbacks.onOrderRipple?.(bHit.x, bHit.z, false);
            return true;
          }
        }
      }
      if ((hasInfantry || hasEngineer) && hitCivilian && (bHit.flags & BuildingFlags.Ruined) === 0) {
        this.sim.commands.garrison(bHit.entityId, bHit.x, bHit.z, shiftQueue);
        return true;
      }
      if (bHit.team !== localTeam && bHit.team !== 255) {
        this.sim.commands.attackEntity(bHit.entityId, bHit.x, bHit.z, shiftQueue);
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
          this.sim.commands.collectScrap(su32[b + ScrapWord.EntityId], sx, sz, shiftQueue);
          return true;
        }
      }
    }

    const uf32 = this.sim.views.unitsF32;
    const uu32 = this.sim.views.unitsU32;

    // 2b. Check Friendly Damaged Tank (< 50% HP) under cursor for Engineers -> Field RepairUnit
    if (hasEngineer) {
      const idx = this.pickUnitAt(clientX, clientY, rect, (base, kind, team) => {
        if (kind !== UnitKind.Tank || team !== localTeam) return false;
        const hpPacked = uu32[base + UnitWord.HpPacked];
        const maxHp = hpPacked >>> 16;
        return maxHp > 0
          ? (hpPacked & 0xffff) < maxHp * 0.5
          : uf32[base + UnitWord.HpRatio] < 0.5;
      });
      if (idx !== -1) {
        const base = idx * UNIT_STRIDE_WORDS;
        const ux = uf32[base + UnitWord.PosX];
        const uz = uf32[base + UnitWord.PosZ];
        this.sim.commands.repairUnit(uu32[base + UnitWord.EntityId], ux, uz, shiftQueue);
        this.callbacks.onOrderRipple?.(ux, uz, false);
        return true;
      }
    }

    // 3. Check Enemy unit under cursor -> AttackEntity
    const enemyIdx = this.pickUnitAt(clientX, clientY, rect, (_b, _k, team) => team !== localTeam);
    if (enemyIdx !== -1) {
      const base = enemyIdx * UNIT_STRIDE_WORDS;
      const ux = uf32[base + UnitWord.PosX];
      const uz = uf32[base + UnitWord.PosZ];
      this.sim.commands.attackEntity(uu32[base + UnitWord.EntityId], ux, uz, shiftQueue);
      this.callbacks.onOrderRipple?.(ux, uz, true);
      return true;
    }

    // 4. Infantry and engineers board an own helicopter, or helicopters pick up own ones. Not
    // with tanks selected too, when the click is more likely meant for the ground.
    const hasPeople = hasInfantry || hasEngineer;
    const hasTank = this.sim.selection.unitIdsOfKind(UnitKind.Tank).length > 0;
    if (!hasTank && (hasPeople || hasHeli)) {
      const idx = this.pickUnitAt(clientX, clientY, rect, (_base, kind, _team, owner) => {
        if (owner !== this.sim.localPlayerId || kind === UnitKind.Tank) return false;
        return (kind === UnitKind.Helicopter) === hasPeople;
      });
      if (idx !== -1) {
        const base = idx * UNIT_STRIDE_WORDS;
        this.sim.commands.loadTransport(uu32[base + UnitWord.EntityId], shiftQueue);
        this.callbacks.onOrderRipple?.(
          uf32[base + UnitWord.PosX],
          uf32[base + UnitWord.PosZ],
          false
        );
        return true;
      }
    }

    // 5. Ctrl: helicopters let their passengers out here. They may still have to pick them up.
    const hasPassengers = this.sim.selection
      .basesOfKind(UnitKind.Helicopter)
      .some((base) => heliPassengers(uu32[base + UnitWord.MetaPacked] >>> 24) > 0);
    if (ctrl && hasHeli && (hasPassengers || shiftQueue)) {
      const { x, z } = this.groundHit;
      this.sim.commands.unloadTransport({ x, z }, shiftQueue);
      this.callbacks.onOrderRipple?.(x, z, false);
      return true;
    }

    return false;
  }

  /**
   * Index of the accepted unit drawn nearest the cursor, or -1. Used for both selecting and
   * ordering so that the two always agree on what is under the cursor.
   */
  private pickUnitAt(
    clientX: number,
    clientY: number,
    rect: DOMRect,
    accept: (base: number, kind: UnitKind, team: number, owner: number) => boolean
  ): number {
    const f32 = this.sim.views.unitsF32;
    const u32 = this.sim.views.unitsU32;
    const count = this.sim.getUnitCount();
    const extrapDt = this.sim.interpolationDeltaSec;
    let bestIdx = -1;
    let bestDistSq = Infinity;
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
      const kind = (meta & 0xff) as UnitKind;
      if (!accept(base, kind, (meta >>> 8) & 0xff, (meta >>> 16) & 0xff)) continue;
      const x = f32[base + UnitWord.PosX] + f32[base + UnitWord.VelX] * extrapDt;
      const z = f32[base + UnitWord.PosZ] + f32[base + UnitWord.VelZ] * extrapDt;
      const y = this.sim.tallBuildings.drawnY(kind, x, f32[base + UnitWord.PosY], z);
      this.isoCamera.worldToScreen(
        x,
        y + unitVisualCenterOffsetY(kind),
        z,
        rect,
        this.screenPt
      );
      const dx = this.screenPt.x - clientX;
      const dy = this.screenPt.y - clientY;
      const d2 = dx * dx + dy * dy;
      const maxR = unitHitRadiusPx(kind);
      if (d2 <= maxR * maxR && d2 < bestDistSq) {
        bestDistSq = d2;
        bestIdx = i;
      }
    }
    return bestIdx;
  }

  /** Force-attack the intact bridge, building, or unit under the cursor (Ctrl+LMB). */
  private tryForceAttackClick(
    clientX: number,
    clientY: number,
    rect: DOMRect,
    shiftQueue: boolean
  ): boolean {
    const bHit = this.pickBuildingAt(clientX, clientY, rect);
    if (
      bHit &&
      bHit.kind !== BuildingKind.OilDerrick &&
      (bHit.flags & BuildingFlags.Ruined) === 0
    ) {
      this.sim.commands.attackEntity(bHit.entityId, bHit.x, bHit.z, shiftQueue);
      this.callbacks.onOrderRipple?.(bHit.x, bHit.z, true);
      return true;
    }

    const unitIdx = this.pickUnitAt(clientX, clientY, rect, () => true);
    if (unitIdx !== -1) {
      const base = unitIdx * UNIT_STRIDE_WORDS;
      const uf32 = this.sim.views.unitsF32;
      const uu32 = this.sim.views.unitsU32;
      const ux = uf32[base + UnitWord.PosX];
      const uz = uf32[base + UnitWord.PosZ];
      this.sim.commands.attackEntity(uu32[base + UnitWord.EntityId], ux, uz, shiftQueue);
      this.callbacks.onOrderRipple?.(ux, uz, true);
      return true;
    }
    return false;
  }

  private buildingHitboxDims(
    kind: BuildingKind,
    look: number
  ): { hx: number; hz: number; h: number } {
    if (kind === BuildingKind.Bridge) {
      return { hx: 6.5, hz: 6.5, h: 2.2 };
    }
    const footprint = footprintOf(look);
    if (footprint) {
      const [sizeX, sizeZ] = footprint;
      return { hx: sizeX * 0.48, hz: sizeZ * 0.48, h: roofHeightOf(look) ?? 2.85 };
    }
    switch (kind) {
      case BuildingKind.Factory:
        return { hx: 2.75, hz: 2.75, h: 3.6 };
      case BuildingKind.Barracks:
        return { hx: 2.15, hz: 2.15, h: 3.1 };
      case BuildingKind.Helipad:
        return { hx: 2.45, hz: 2.45, h: 2.3 };
      case BuildingKind.CivilianLarge:
        return { hx: 2.35, hz: 1.95, h: 3.65 };
      case BuildingKind.CivilianBlock:
        return { hx: 2.85, hz: 2.85, h: 4.9 };
      case BuildingKind.CivilianTower:
        return { hx: 3.6, hz: 3.6, h: 8.0 };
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
      const meta = bu32[b + BuildingWord.MetaPacked];
      const kind = (meta & 0xff) as BuildingKind;
      if ((flags & BuildingFlags.Alive) === 0) continue;
      if ((flags & BuildingFlags.Ruined) !== 0 && kind !== BuildingKind.Bridge) continue;
      const bx = bf32[b + BuildingWord.PosX];
      const by = bf32[b + BuildingWord.PosY];
      const bz = bf32[b + BuildingWord.PosZ];
      const look = flagsSize >>> 24;
      const dims = this.buildingHitboxDims(kind, look);
      const buildProg = bf32[b + BuildingWord.BuildProgress];
      const hScale = (flags & BuildingFlags.UnderConstruction) !== 0 ? Math.max(0.35, buildProg) : 1.0;

      const bridgeSpan =
        kind === BuildingKind.Bridge ? this.sim.getMapFeatures?.()?.bridges[look] : undefined;
      let hit: THREE.Vector3 | null = null;
      if (bridgeSpan) {
        const halfW = bridgeSpan.width * 0.5 + 0.35;
        const deckTop = Math.max(by + 0.8, bridgeSpan.deck_height + 0.85);
        const deckBot = Math.min(by - 0.1, bridgeSpan.deck_height - 0.4);
        const sx = bridgeSpan.x1 - bridgeSpan.x0;
        const sz = bridgeSpan.z1 - bridgeSpan.z0;
        const len = Math.hypot(sx, sz);
        if (len > 0.01) {
          const fx = sx / len;
          const fz = sz / len;
          const rx0 = this.pickRay.origin.x - bridgeSpan.x0;
          const rz0 = this.pickRay.origin.z - bridgeSpan.z0;
          const oAlong = rx0 * fx + rz0 * fz;
          const oPerp = -rx0 * fz + rz0 * fx;
          const dAlong = this.pickRay.direction.x * fx + this.pickRay.direction.z * fz;
          const dPerp = -this.pickRay.direction.x * fz + this.pickRay.direction.z * fx;
          let tMin = 0;
          let tMax = Infinity;
          const slab = (o: number, d: number, lo: number, hi: number): boolean => {
            if (Math.abs(d) < 1e-8) return o >= lo && o <= hi;
            const a = (lo - o) / d;
            const b = (hi - o) / d;
            tMin = Math.max(tMin, Math.min(a, b));
            tMax = Math.min(tMax, Math.max(a, b));
            return tMin <= tMax;
          };
          if (
            slab(oAlong, dAlong, -bridgeSpan.ramp_len, len + bridgeSpan.ramp_len) &&
            slab(this.pickRay.origin.y, this.pickRay.direction.y, deckBot, deckTop) &&
            slab(oPerp, dPerp, -halfW, halfW)
          ) {
            hit = this.pickBoxHit.copy(this.pickRay.origin).addScaledVector(this.pickRay.direction, tMin);
          }
        } else {
          this.pickBox.min.set(bx - dims.hx, deckBot, bz - dims.hz);
          this.pickBox.max.set(bx + dims.hx, deckTop, bz + dims.hz);
          hit = this.pickRay.intersectBox(this.pickBox, this.pickBoxHit);
        }
      } else {
        this.pickBox.min.set(bx - dims.hx, by - 0.1, bz - dims.hz);
        this.pickBox.max.set(bx + dims.hx, by + dims.h * hScale, bz + dims.hz);
        hit = this.pickRay.intersectBox(this.pickBox, this.pickBoxHit);
      }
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

  public cycleFriendlyEngineer(): void {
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
    this.sim.selection.clear();
    this.sim.selection.setUnit(pick, true);
    this.sim.selection.refresh();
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
          this.sim.selection.selectUnits([entityId]);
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
      this.isoCamera.setZoomImmediate(DEFAULT_FRUSTUM_HALF_H, tx, tz);
    } else {
      this.isoCamera.desiredTargetX = tx;
      this.isoCamera.desiredTargetZ = tz;
      this.isoCamera.desiredFrustumHalfH = DEFAULT_FRUSTUM_HALF_H;
    }
  }

  private canSelectUnit(unitIndex: number): boolean {
    const meta = this.sim.views.unitsU32[unitIndex * UNIT_STRIDE_WORDS + UnitWord.MetaPacked];
    return this.sim.canSelect((meta >>> 16) & 0xff) && !this.callbacks.isUnitHidden?.(unitIndex);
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

    if (!additive) {
      this.sim.selection.clear();
    }

    const extrapDt = this.sim.interpolationDeltaSec;
    for (let i = 0; i < count; i++) {
      const base = i * UNIT_STRIDE_WORDS;
      const flags = u32[base + UnitWord.Flags];
      if (
        (flags & UnitFlags.Alive) === 0 ||
        (flags & (UnitFlags.Garrisoned | UnitFlags.Docked)) !== 0
      ) {
        continue;
      }
      if (!this.canSelectUnit(i)) continue;

      const kind = (u32[base + UnitWord.MetaPacked] & 0xff) as UnitKind;
      const x = f32[base + UnitWord.PosX] + f32[base + UnitWord.VelX] * extrapDt;
      const z = f32[base + UnitWord.PosZ] + f32[base + UnitWord.VelZ] * extrapDt;
      const y = this.sim.tallBuildings.drawnY(kind, x, f32[base + UnitWord.PosY], z);
      this.isoCamera.worldToScreen(
        x,
        y + unitVisualCenterOffsetY(kind),
        z,
        rect,
        this.screenPt
      );
      if (
        this.screenPt.x >= minX &&
        this.screenPt.x <= maxX &&
        this.screenPt.y >= minY &&
        this.screenPt.y <= maxY
      ) {
        this.sim.selection.setUnit(i, true);
      }
    }

    this.sim.selection.refresh();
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
    const localTeam = this.sim.localTeamId;

    const bestIdx = this.pickUnitAt(clientX, clientY, rect, (base) =>
      this.canSelectUnit(base / UNIT_STRIDE_WORDS)
    );

    if (bestIdx === -1) {
      // Allow selecting own production buildings (single, Shift+Click multi, Double-Click all visible same type),
      // friendly/neutral civilian buildings (for ungarrison), or any Oil Derrick (for status/capture inspection)
      const bHit = this.pickBuildingAt(clientX, clientY, rect);
      if (
        bHit &&
        (this.sim.canSelect(bHit.owner) ||
          bHit.kind === BuildingKind.OilDerrick ||
          (isCivilian(bHit.kind) &&
            (bHit.team === localTeam || bHit.team === 255)))
      ) {
        const isOwnedProd = this.sim.canSelect(bHit.owner) && isProductionBuilding(bHit.kind);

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
            if ((meta & 0xff) !== bHit.kind || ((meta >>> 16) & 0xff) !== bHit.owner) continue;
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
            this.sim.selection.selectBuildings(sameTypeIds);
          }
          return;
        }

        this.sim.selection.selectBuilding(bHit.entityId, additive && isOwnedProd);
        return;
      }
      if (!additive) this.sim.selection.clear();
      this.sim.selection.refresh();
      return;
    }

    const now = performance.now();
    const clickedId = u32[bestIdx * UNIT_STRIDE_WORDS + UnitWord.EntityId];
    const isDoubleClick = clickedId === this.lastClickUnitId && now - this.lastClickTime < 350;
    this.lastClickTime = now;
    this.lastClickUnitId = clickedId;

    if (!additive) {
      this.sim.selection.clear();
    }

    if (isDoubleClick) {
      const meta = u32[bestIdx * UNIT_STRIDE_WORDS + UnitWord.MetaPacked];
      const targetKind = (meta & 0xff) as UnitKind;
      const targetOwner = (meta >>> 16) & 0xff;
      for (let i = 0; i < count; i++) {
        const base = i * UNIT_STRIDE_WORDS;
        const f = u32[base + UnitWord.Flags];
        if ((f & UnitFlags.Alive) === 0 || (f & (UnitFlags.Garrisoned | UnitFlags.Docked)) !== 0) {
          continue;
        }
        const m = u32[base + UnitWord.MetaPacked];
        if ((m & 0xff) !== targetKind || ((m >>> 16) & 0xff) !== targetOwner) continue;
        if (!this.canSelectUnit(i)) continue;
        const x = f32[base + UnitWord.PosX];
        const z = f32[base + UnitWord.PosZ];
        this.isoCamera.worldToScreen(
          x,
          this.sim.tallBuildings.drawnY(targetKind, x, f32[base + UnitWord.PosY], z),
          z,
          rect,
          this.screenPt
        );
        if (
          this.screenPt.x >= rect.left &&
          this.screenPt.x <= rect.right &&
          this.screenPt.y >= rect.top &&
          this.screenPt.y <= rect.bottom
        ) {
          this.sim.selection.setUnit(i, true);
        }
      }
    } else {
      const alreadySelected =
        (u32[bestIdx * UNIT_STRIDE_WORDS + UnitWord.Flags] & UnitFlags.Selected) !== 0;
      this.sim.selection.setUnit(bestIdx, additive ? !alreadySelected : true);
    }

    this.sim.selection.refresh();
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
    if (this.buildGhost.active) {
      const { kind, x, z } = this.buildGhost;
      this.buildGhost.valid =
        this.sim.placement.check(x, z, kind).valid && this.missingCredits(kind) === '';
    }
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
    const bId = this.sim.selection.buildingId;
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
