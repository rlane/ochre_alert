import * as THREE from 'three';
import './styles.css';
import { SfxEngine } from './audio/sfxEngine';
import {
  DEFAULT_AI_DIFFICULTY,
  DEFAULT_AI_PROFILE_ID,
  type ActiveBotProfileInfo,
  type AiProfileInfo,
} from './bridge/aiCatalog';
import {
  getRecentClientErrors,
  installClientDiagnostics,
} from './bridge/clientDiagnostics';
import {
  ARTILLERY_IMPACT_DELAY_SEC,
  ARTILLERY_SHROUD_RADIUS,
  ARTILLERY_VISIBLE_RADIUS,
  BUILDING_STRIDE_WORDS,
  BuildingKind,
  BuildingWord,
  ProjectileKind,
  SMOKE_IMPACT_DELAY_SEC,
  SMOKE_SHROUD_RADIUS,
  SMOKE_VISIBLE_RADIUS,
  UNIT_STRIDE_WORDS,
  UnitFlags,
  UnitKind,
  UnitWord,
} from './bridge/abi';
import type { MapFeatures } from './bridge/mapFeatures';
import {
  SimBridge,
  type PathingTelemetryReport,
  type UnitOrderChain,
} from './bridge/simBridge';
import { InputController } from './input/inputController';
import {
  clearMpSession,
  loadSavedMpSession,
  saveMpSession,
  type SavedMultiplayerSession,
} from './net/mpSessionStorage';
import { NetClient } from './net/netClient';
import {
  NET_IMPACT_BUILDING_COLLAPSE,
  NET_IMPACT_UNIT_DEATH,
  pingKindToCode,
} from './net/netProtocol';
import { ReplayPlayer } from './net/replayPlayer';
import type { GpuPerfStats } from './renderer/gpuTimer';
import { getTeamPrimaryHex } from './renderer/palette';
import { SceneRenderer } from './renderer/sceneRenderer';
import type { PingKind } from './renderer/vfxLayer';
import { BugReportModal } from './ui/bugReportModal';
import { HudOverlay } from './ui/hud';
import { showLoadFailure } from './ui/loadFailure';
import { LobbyModal, type LobbyTabId, type SkirmishLaunchConfig } from './ui/lobbyModal';
import { resolveGameServerUrl } from './net/serverUrl';

installClientDiagnostics();

export interface HudLayoutAudit {
  ok: boolean;
  viewport: { width: number; height: number };
  topBarHeight: number;
  overlaps: Array<{ a: string; b: string }>;
  overflows: Array<{ el: string; edge: string; delta: number }>;
  clipped: Array<{ el: string; scrollW: number; clientW: number }>;
}

export interface SelectedSummary {
  unitCount: number;
  buildingId: number;
  byKind: { engineer: number; infantry: number; tank: number; helicopter: number };
  entityIds: number[];
}

export interface VisibleEntitySample {
  units: Array<{
    entityId: number;
    kind: number;
    team: number;
    owner: number;
    x: number;
    y: number;
    z: number;
    sx: number;
    sy: number;
    flags: number;
    rockets: number;
    hpRatio: number;
  }>;
  buildings: Array<{
    entityId: number;
    kind: number;
    team: number;
    owner: number;
    x: number;
    y: number;
    z: number;
    sx: number;
    sy: number;
    hpRatio: number;
    buildProgress: number;
    garrison: number;
    flags: number;
  }>;
}

export interface RendererPerfStats {
  calls: number;
  triangles: number;
  geometries: number;
  textures: number;
  renderMs: { p50: number; p95: number; p99: number; last: number };
  gpuMs: GpuPerfStats;
  simStepMs: { p50: number; p95: number; p99: number; last: number };
  fps: number;
  pixelRatio: number;
  nativeDevicePixelRatio: number;
  antialias: boolean;
  msaaSamples: number;
  canvasSize: { width: number; height: number };
  viewportSize: { width: number; height: number };
  webglRenderer: string | null;
  jsHeapMB: number | null;
  unitCount: number;
  buildingCount: number;
  craterCount: number;
  rubbleCount: number;
  zoomMode: string;
  frustumHalfH: number;
}

declare global {
  interface Window {
    __RTS__?: {
      setZoom: (frustumHalfH: number, targetX?: number, targetZ?: number) => void;
      jumpHome: () => void;
      openLobby: (tab?: LobbyTabId | 'multiplayer') => void;
      closeLobby: () => void;
      canPlaceBuilding: (gx: number, gz: number, kind: BuildingKind, teamId?: number) => boolean;
      startSkirmish: (
        seed?: number,
        playerCount?: number,
        teamCount?: number,
        botProfiles?: string[],
        mapWidth?: number,
        mapHeight?: number,
        aiDifficulty?: number
      ) => Promise<void>;
      startBenchmarkDemo: (seed?: number, unitCount?: number) => Promise<void>;
      getAiCatalog: () => AiProfileInfo[];
      getActiveBotProfiles: () => ActiveBotProfileInfo[];
      getPlayerIncome: (playerId: number) => number;
      getAudioTelemetry: () => {
        maxVoices: number;
        priorityHeadroomVoices: number;
        artilleryPriority: number;
        priorityDuckCount: number;
        priorityPreemptCount: number;
        combatDuckActive: boolean;
      };
      loadScenario: (name: string) => Promise<boolean>;
      loadCheckpoint: (bytes: Uint8Array | number[]) => Promise<boolean>;
      saveCheckpoint: () => Promise<number[] | null>;
      loadBugReportJson: (jsonStr: string) => Promise<boolean>;
      setPaused: (paused: boolean) => Promise<void>;
      isPaused: () => boolean;
      stepTicks: (count: number) => Promise<number>;
      getPathingTelemetry: () => Promise<PathingTelemetryReport>;
      getMapFeatures: () => MapFeatures;
      previewFormationSlots: (x0: number, z0: number, x1: number, z1: number) => Promise<number[]>;
      issueFormationLine: (x0: number, z0: number, x1: number, z1: number, shiftQueue?: boolean) => void;
      resetMotionMetrics: () => Promise<void>;
      projectWorldToScreen: (
        x: number,
        y: number,
        z: number
      ) => { x: number; y: number; visible: boolean };
      screenToWorld: (px: number, py: number) => { x: number; z: number } | null;
      getHudLayoutAudit: () => HudLayoutAudit;
      getSelectedSummary: () => SelectedSummary;
      getSelectedBuildingIds: () => number[];
      isHelpOpen: () => boolean;
      isBugReportModalOpen: () => boolean;
      openBugReportModal: () => void;
      isSkirmishPaused: () => boolean;
      getControlGroupForEntity: (entityId: number) => number;
      getRenderedFrameCount: () => number;
      getVisibleEntitiesSample: (limit?: number) => VisibleEntitySample;
      getActiveOrderLineCount: () => number;
      getSelectedOrderChains: () => readonly UnitOrderChain[];
      getActiveFlyingTracerCount: () => number;
      getActiveRangeCircleCount: () => number;
      getActiveTankShellCount: () => number;
      getActiveArtilleryShellCount: () => number;
      getActiveSmokeShellCount: () => number;
      getSmokeCloudCount: () => number;
      getActiveRocketCount: () => number;
      getFowGhostCount: () => number;
      getFowGhosts: () => Array<{
        unitId: number;
        kind: number;
        team: number;
        owner: number;
        x: number;
        y: number;
        z: number;
        lastSeenSimTimeSec: number;
      }>;
      getBandwidthKBps: () => { rxKBps: number; txKBps: number };
      issueArtilleryCall: (x: number, z: number) => boolean;
      setArtilleryMode: (enabled: boolean) => void;
      isArtilleryModeActive: () => boolean;
      getArtilleryStatus: () => { cooldownSec: number; cost: number; active: boolean };
      issueSmokeCall: (x: number, z: number) => boolean;
      setSmokeMode: (enabled: boolean) => void;
      isSmokeModeActive: () => boolean;
      getSmokeStatus: () => {
        cooldownSec: number;
        cost: number;
        active: boolean;
        cloudCount: number;
      };
      getRenderedProjectiles: () => Array<{ kind: 'shell' | 'rocket'; x: number; y: number; z: number }>;
      isStartupLobbyOpen: () => boolean;
      getFps: () => number;
      getRendererPerfStats: () => RendererPerfStats;
      downloadPerfStats: () => RendererPerfStats;
      exportBugReportJson: (description?: string, screenshotPngB64?: string) => Promise<string | null>;
      saveBugReport: (description?: string, screenshotPngB64?: string) => Promise<string | null>;
      getAnimationTimeSec: () => number;
      isPausedInteractionBoostActive: () => boolean;
      isAudioPaused: () => boolean;
      isMuted: () => boolean;
      setMuted: (muted: boolean) => void;
      connectMultiplayer: (url: string, name?: string, team?: number, spectator?: boolean) => void;
      startMultiplayerMatch: (
        seed?: number,
        teamCount?: number,
        aiBackfill?: boolean,
        aiProfile?: string,
        aiDifficulty?: number
      ) => void;
      simulateDisconnect: () => void;
      disconnectMultiplayer: () => void;
      addPing: (x: number, z: number, kind?: PingKind) => void;
      getActivePingCount: () => number;
      getLastAlertPosition: () => { x: number; z: number } | null;
      toggleFow: () => void;
      setOmniscient: (enabled: boolean) => void;
      selectOwnedUnits: () => number;
      issueMoveSelected: (x: number, z: number) => void;
      issueBuildOrder: (kind: BuildingKind, x: number, z: number) => boolean;
      getOwnedUnits: () => Array<{
        entityId: number;
        kind: number;
        team: number;
        owner: number;
        x: number;
        z: number;
        flags: number;
      }>;
      getOwnedBuildings: () => Array<{
        entityId: number;
        kind: number;
        team: number;
        owner: number;
        x: number;
        z: number;
        buildProgress: number;
        flags: number;
      }>;
      getStatus: () => {
        crossOriginIsolated: boolean;
        sharedArrayBuffer: boolean;
        linearMemoryShared: boolean;
        dataSource: string;
        isDemoMode: boolean;
        isPaused: boolean;
        parallelEnabled: boolean;
        localPlayerId: number;
        localTeamId: number;
        mapWidth: number;
        mapHeight: number;
        unitCount: number;
        buildingCount: number;
        scrapCount: number;
        ownedUnitCount: number;
        ownedBuildingCount: number;
        zoomMode: string;
        frustumHalfH: number;
        cameraTargetX: number;
        cameraTargetZ: number;
        tick: number;
        credits: number;
        incomePerSec: number;
        netPhase: string;
        rttMs: number;
        baselineCount: number;
        deltaCount: number;
        reconnectToken: string;
        fowEnabled: boolean;
      };
    };
  }
}

async function bootstrap(): Promise<void> {
  const canvas = document.getElementById('viewport') as HTMLCanvasElement | null;
  const boxEl = document.getElementById('selection-box') as HTMLDivElement | null;
  const hudRoot = document.getElementById('hud-root') as HTMLDivElement | null;
  const appRoot = document.getElementById('app') as HTMLDivElement | null;

  if (!canvas || !boxEl || !hudRoot || !appRoot) {
    throw new Error('Missing required DOM mount elements');
  }

  // Default boot: playable 1v1 Offline Skirmish — Human (Player 0, Team 0) vs. 1 AI (Player 1, Team 1)
  const sim = new SimBridge();
  const initSim = async (...args: Parameters<SimBridge['init']>): Promise<void> => {
    try {
      await sim.init(...args);
    } catch (err) {
      showLoadFailure(appRoot, err);
      throw err;
    }
  };
  await initSim(1337, 0, 2, 2, [DEFAULT_AI_PROFILE_ID]);

  const replay = new ReplayPlayer();
  const sfx = new SfxEngine();
  const sceneRenderer = new SceneRenderer(canvas, sim);
  sceneRenderer.sfx = sfx;
  sceneRenderer.omniscientView = false;
  sceneRenderer.fowOverlay.enabled = true;

  let hud: HudOverlay;
  let lobbyModal: LobbyModal;
  let bugReportModal: BugReportModal;
  let input: InputController;
  let matchStartGen = 0;
  let activeMpSeed = -1;

  const clearSavedMpSession = () => {
    clearMpSession();
    lobbyModal?.setSavedSession(null);
  };

  let lastRenderMs = 0;
  let renderedFrameCount = 0;
  let gameOverAutoPaused = false;

  const setPausedSafe = async (paused: boolean): Promise<void> => {
    try {
      await Promise.race([
        sim.setPaused(paused),
        new Promise<void>((resolve) => window.setTimeout(resolve, 400)),
      ]);
    } catch {
      // Never allow pause RPC errors to block UI state transitions
    }
  };

  const netClient = new NetClient({
    onPhaseChange: (phase, detail) => {
      hud?.setConnectionBanner(phase, detail);
    },
    onServerStatus: (status) => {
      lobbyModal.setServerStatus(status);
    },
    onLobbyList: (list) => {
      lobbyModal.updateLobbyList(list);
    },
    onLobbyDetail: (detail) => {
      lobbyModal.updateLobbyDetail(detail);
    },
    onLobbyLeft: (left) => {
      lobbyModal.handleLobbyLeft(left);
    },
    onMatchSession: (session) => {
      const saved: SavedMultiplayerSession = {
        serverHost: lobbyModal.getServerHost(),
        matchId: session.match_id,
        matchName: session.match_name,
        reconnectToken: session.reconnect_token,
        playerId: session.player_id,
        teamId: session.team_id,
        commanderName: lobbyModal.getCommanderName(),
        isSpectator: session.is_spectator,
        savedAt: Date.now(),
      };
      saveMpSession(saved);
      lobbyModal.setSavedSession(saved);
    },
    onLobbyError: (err) => {
      if (err.code === 'rejoin_failed') {
        clearSavedMpSession();
        activeMpSeed = -1;
        hud.setConnectionBanner('DISCONNECTED');
        if (!lobbyModal.visible) {
          lobbyModal.open('join');
        }
        lobbyModal.showLobbyError(err.message || 'Unable to rejoin match.');
        hud.showToast(err.message || 'Unable to rejoin match.', 'warn');
        return;
      }
      lobbyModal.showLobbyError(err.message);
    },
    onBaseline: () => sceneRenderer.forgetTrackedBuildings(),
    onShotFx: (fx) => {
      if (document.hidden) return;
      sceneRenderer.vfx.spawnFlyingTracer(
        fx.x0,
        fx.y0,
        fx.z0,
        fx.x1,
        fx.y1,
        fx.z1,
        fx.kind === ProjectileKind.HeliGunTracer,
        fx.teamId
      );
      sceneRenderer.vfx.spawnMuzzleFlash(fx.x0, fx.y0, fx.z0, 0.38, 0xfff3bf);
      sfx.playWorld('rifle', fx.x0, fx.z0, 0.85);
    },
    onMatchStart: (start) => {
      const gen = ++matchStartGen;
      const targetMode = start.isSpectator ? 'SPECTATOR' : 'MULTIPLAYER';
      const isMidMatchReconnect =
        sim.dataSource === targetMode &&
        sim.views === netClient.views &&
        activeMpSeed === Number(start.mapSeed) &&
        sim.getMapWidth() === start.mapWidth &&
        sim.getMapHeight() === start.mapHeight &&
        !lobbyModal.visible;

      sim.localPlayerId = start.localPlayerId;
      sim.localTeamId = start.localTeamId;
      sim.telemetry.winnerTeam = null;
      gameOverAutoPaused = false;
      sceneRenderer.omniscientView = start.isSpectator;
      lastRenderMs = 0;
      sfx.setPaused(false);
      void setPausedSafe(false);
      activeMpSeed = Number(start.mapSeed);

      if (lobbyModal.visible) {
        lobbyModal.handleLobbyLeft();
        lobbyModal.close();
      } else {
        lobbyModal.handleLobbyLeft();
      }

      // Seamless mid-match transient auto-reconnect: keep existing terrain & camera intact!
      if (isMidMatchReconnect) {
        sceneRenderer.discardAccumulatedVfx();
        hud.showToast('Reconnected to match', 'info');
        return;
      }

      void (async () => {
        const playerCount = Math.max(start.players.length, start.teamCount);
        try {
          await sim.prepareMultiplayerTerrain(
            netClient.views,
            Number(start.mapSeed),
            start.mapWidth,
            start.mapHeight,
            playerCount,
            start.teamCount
          );
        } catch (err) {
          showLoadFailure(appRoot, err);
          throw err;
        }
        if (gen !== matchStartGen || netClient.phase !== 'IN_MATCH') {
          return;
        }
        sim.multiplayerTeams = start.players
          .filter((p) => !p.isSpectator)
          .map((p) => p.teamId);
        sim.attachExternalMode(
          targetMode,
          netClient.views,
          start.isSpectator ? null : netClient,
          (dt) => netClient.stepInterpolation(dt)
        );
        // Re-assert authoritative player/team IDs AFTER attachExternalMode so syncHudFromAbiV2()
        // running during await prepareMultiplayerTerrain() can never clobber a Joiner back to 0!
        sim.localPlayerId = start.localPlayerId;
        sim.localTeamId = start.localTeamId;
        netClient.stepInterpolation(0);
        sceneRenderer.rebuildTerrain();
        if (!start.isSpectator) {
          input.jumpToHomeBase(true);
          input.selectStartingEngineer();
          window.setTimeout(() => {
            if (gen !== matchStartGen || netClient.phase !== 'IN_MATCH') return;
            input.jumpToHomeBase(true);
            input.selectStartingEngineer();
          }, 220);
        }
      })();
    },
    onImpact: (imp) => {
      if (imp.kind === NET_IMPACT_UNIT_DEATH) {
        // Runs even while hidden: it also clears the dead unit's fog ghost.
        sceneRenderer.playUnitDeathFx(imp.x, imp.y, imp.z, imp.flags);
        return;
      }
      if (document.hidden) return;
      if (imp.kind === NET_IMPACT_BUILDING_COLLAPSE) {
        sceneRenderer.playBuildingCollapseFx(imp.x, imp.y, imp.z, imp.radius, imp.flags >> 1);
      } else {
        sceneRenderer.playImpactFx(imp.x, imp.y, imp.z, imp.kind, imp.radius);
      }
    },
    onArtilleryFlare: (fl) => {
      if (document.hidden) return;
      const isSmoke = fl.strikeKind === 1;
      const durationSec = isSmoke ? SMOKE_IMPACT_DELAY_SEC : ARTILLERY_IMPACT_DELAY_SEC;
      sceneRenderer.playArtilleryFlareFx(
        fl.x,
        fl.y,
        fl.z,
        fl.scatterRadius,
        durationSec,
        fl.isVisible,
        isSmoke
      );
      input.recordTacticalAlert(fl.x, fl.z);
    },
    onCreditPopup: (cp) => {
      if (document.hidden) return;
      if (
        cp.amount > 0 &&
        (cp.playerId === sim.localPlayerId ||
          (cp.playerId === 255 && cp.teamId === sim.localTeamId))
      ) {
        sceneRenderer.vfx.spawnCreditPopup(cp.x, cp.y, cp.z, cp.amount);
      }
    },
    onTacticalAlert: (ta) => {
      if (
        ta.teamId === sim.localTeamId &&
        (ta.playerId === sim.localPlayerId || ta.playerId === 255)
      ) {
        input.recordTacticalAlert(ta.x, ta.z);
      }
    },
    onTeamPing: (p) => {
      sceneRenderer.vfx.addPing(p.x, p.z, p.kind);
      input.recordTacticalAlert(p.x, p.z);
      if (p.playerId !== sim.localPlayerId) {
        sfx.playUi('ping');
      }
    },
    onTeamDraw: (d) => {
      sceneRenderer.vfx.addDrawStroke(d.coords, getTeamPrimaryHex(d.teamId));
    },
    onEconomy: (eco) => {
      Object.assign(sim.telemetry, eco);
    },
    onProductionQueues: (queues) => {
      sim.buildingQueues.clear();
      for (const [bId, items] of queues) {
        sim.buildingQueues.set(bId, items);
      }
    },
    onMatchEnded: (winnerTeam) => {
      sim.telemetry.winnerTeam = winnerTeam;
      clearSavedMpSession();
      activeMpSeed = -1;
      gameOverAutoPaused = true;
      lastRenderMs = 0;
      sfx.setPaused(true);
      void setPausedSafe(true);
    },
  });

  input = new InputController(canvas, boxEl, sceneRenderer.isoCamera, sim, {
    onTeamPing: (x, z, kind) => {
      sceneRenderer.vfx.addPing(x, z, kind);
      input.recordTacticalAlert(x, z);
      if (netClient.phase === 'IN_MATCH') {
        netClient.sendTeamPing(x, z, kind);
      } else {
        sim.issueMapPing(pingKindToCode(kind), x, z);
      }
      sfx.playUi('ping');
    },
    onTeamDrawStroke: (coords) => {
      sceneRenderer.vfx.addDrawStroke(coords, getTeamPrimaryHex(sim.localTeamId));
      netClient.sendTeamDrawStroke(coords);
    },
    onOrderRipple: (x, z, attack) => {
      sceneRenderer.vfx.spawnOrderRipple(x, z, attack);
      sfx.playUi('orderConfirm');
    },
    onArtilleryCalled: (x, z, isVisible) => {
      const gy = sim.sampleHeight(x, z);
      sceneRenderer.vfx.spawnArtilleryFlare(
        x,
        gy,
        z,
        isVisible ? ARTILLERY_VISIBLE_RADIUS : ARTILLERY_SHROUD_RADIUS,
        ARTILLERY_IMPACT_DELAY_SEC,
        isVisible,
        false
      );
      sfx.playWorld('artilleryFlare', x, z, 1.15);
      input.recordTacticalAlert(x, z);
    },
    onSmokeCalled: (x, z, isVisible) => {
      const gy = sim.sampleHeight(x, z);
      sceneRenderer.vfx.spawnArtilleryFlare(
        x,
        gy,
        z,
        isVisible ? SMOKE_VISIBLE_RADIUS : SMOKE_SHROUD_RADIUS,
        SMOKE_IMPACT_DELAY_SEC,
        isVisible,
        true
      );
      sfx.playWorld('smokeFlare', x, z, 1.1);
      input.recordTacticalAlert(x, z);
    },
    onToast: (message, level) => {
      hud.showToast(message, level);
    },
    onTogglePause: () => {
      lastRenderMs = 0;
      const nextPaused = !sim.isPaused;
      sfx.setPaused(nextPaused);
      void sim.setPaused(nextPaused);
    },
    onToggleHelp: () => {
      hud.toggleHelp();
    },
    onCloseHelp: () => {
      hud.closeHelp();
    },
    isHelpOpen: () => hud.isHelpOpen(),
    isModalOpen: () => Boolean(bugReportModal?.isOpen || lobbyModal?.visible),
    onDownloadPerfStats: () => {
      downloadPerfStats();
    },
    onSaveBugReport: () => {
      void openBugReportDialog();
    },
  });

  sceneRenderer.getControlGroupForEntity = (entityId) => input.getControlGroupForEntity(entityId);
  sceneRenderer.onTacticalAlert = (x, z) => {
    input.recordTacticalAlert(x, z);
  };

  // Immediately center camera on Player 0's starting Engineer & select it on boot!
  input.jumpToHomeBase(true);
  input.selectStartingEngineer();

  /** Starts another match with the last skirmish's settings on a new map. */
  let rematch = (newSeed: number): Promise<void> => launchSkirmishMatch(newSeed, 2, 2);

  const launchSkirmishMatch = async (
    seed: number,
    playerCount: number,
    teamCount: number,
    botProfiles?: readonly string[],
    mapWidth?: number,
    mapHeight?: number,
    aiDifficulty = DEFAULT_AI_DIFFICULTY
  ): Promise<void> => {
    rematch = (newSeed) =>
      launchSkirmishMatch(
        newSeed,
        playerCount,
        teamCount,
        botProfiles,
        mapWidth,
        mapHeight,
        aiDifficulty
      );
    lobbyModal.close();
    netClient.disconnect(true);
    clearSavedMpSession();
    activeMpSeed = -1;
    sim.telemetry.winnerTeam = null;
    gameOverAutoPaused = false;
    sim.localPlayerId = 0;
    sim.localTeamId = 0;
    sceneRenderer.omniscientView = false;
    sceneRenderer.fowOverlay.enabled = true;
    input.clearControlGroups();
    await initSim(
      seed,
      0,
      playerCount,
      teamCount,
      botProfiles,
      mapWidth,
      mapHeight,
      aiDifficulty
    );
    sfx.setPaused(false);
    await sim.setPaused(false);
    lobbyModal.setAiCatalog(sim.getAiCatalog());
    sceneRenderer.rebuildTerrain();
    input.jumpToHomeBase(true);
    input.selectStartingEngineer();
  };

  const launchBenchmarkDemo = async (seed: number, unitCount: number) => {
    lobbyModal.close();
    netClient.disconnect(true);
    clearSavedMpSession();
    activeMpSeed = -1;
    sim.telemetry.winnerTeam = null;
    gameOverAutoPaused = false;
    sim.localPlayerId = 0;
    sim.localTeamId = 0;
    sceneRenderer.omniscientView = true;
    sceneRenderer.fowOverlay.enabled = false;
    input.clearControlGroups();
    await initSim(seed, unitCount);
    sfx.setPaused(false);
    await sim.setPaused(false);
    sceneRenderer.rebuildTerrain();
    sceneRenderer.isoCamera.setZoomImmediate(22, sim.getMapWidth() * 0.5, sim.getMapHeight() * 0.45);
  };

  /** Runs a scenario or checkpoint load; on failure tells the player and reopens the lobby. */
  const tryLocalLoad = async (load: () => Promise<boolean>): Promise<boolean> => {
    let reason = 'the WebAssembly simulation is not available';
    try {
      // Multiplayer and replays shut the local simulation down.
      if (!sim.hasLocalSim) await sim.init(1337, 0, 2, 2);
      if (await load()) return true;
    } catch (err) {
      reason = err instanceof Error ? err.message : String(err);
    }
    hud.showToast(`Could not load: ${reason}`, 'warn');
    lobbyModal.open('replay');
    return false;
  };

  const playReplay = (): void => {
    netClient.disconnect(true);
    clearSavedMpSession();
    activeMpSeed = -1;
    sim.telemetry.winnerTeam = null;
    gameOverAutoPaused = false;
    input.clearControlGroups();
    replay.playing = true;
    sceneRenderer.omniscientView = true;
    sfx.setPaused(false);
    sim.attachExternalMode('REPLAY', replay.views, null, (dt) => replay.step(dt));
    void setPausedSafe(false);
    sceneRenderer.rebuildTerrain();
  };

  const loadScenarioByName = async (name: string): Promise<boolean> => {
    lobbyModal.close();
    netClient.disconnect(true);
    clearSavedMpSession();
    activeMpSeed = -1;
    sim.telemetry.winnerTeam = null;
    gameOverAutoPaused = false;
    input.clearControlGroups();
    if (!(await tryLocalLoad(() => sim.loadScenario(name)))) return false;
    sfx.setPaused(false);
    await sim.setPaused(false);
    sceneRenderer.omniscientView = name === 'strategic_zoom_32p';
    sceneRenderer.fowOverlay.enabled = name !== 'strategic_zoom_32p';
    sceneRenderer.rebuildTerrain();
    if (name === 'strategic_zoom_32p') {
      sceneRenderer.isoCamera.setZoomImmediate(142, 128, 128);
    } else if (name === 'bridge_pathing' || name === 'infantry_bridge') {
      sceneRenderer.isoCamera.setZoomImmediate(24, 128, 128);
    } else {
      input.jumpToHomeBase(true);
    }
    hud.showToast(`Loaded scenario: ${name}`, 'info');
    return true;
  };

  const loadCheckpointBytes = async (bytes: Uint8Array): Promise<boolean> => {
    lobbyModal.close();
    netClient.disconnect(true);
    clearSavedMpSession();
    activeMpSeed = -1;
    sim.telemetry.winnerTeam = null;
    gameOverAutoPaused = false;
    input.clearControlGroups();
    if (!(await tryLocalLoad(() => sim.loadCheckpoint(bytes)))) return false;
    sfx.setPaused(false);
    await sim.setPaused(false);
    sceneRenderer.omniscientView = false;
    sceneRenderer.fowOverlay.enabled = true;
    sceneRenderer.rebuildTerrain();
    input.jumpToHomeBase(true);
    hud.showToast('Loaded .oastate replay checkpoint', 'info');
    return true;
  };

  const loadBugReportJson = async (jsonStr: string): Promise<boolean> => {
    lobbyModal.close();
    netClient.disconnect(true);
    clearSavedMpSession();
    activeMpSeed = -1;
    sim.telemetry.winnerTeam = null;
    gameOverAutoPaused = false;
    input.clearControlGroups();
    const ok = await sim.loadBugReportState(jsonStr);
    if (!ok) return false;
    let parsed: {
      local_player_id?: number;
      local_team_id?: number;
      client_meta?: {
        camera?: { targetX?: number; targetZ?: number; frustumHalfH?: number };
        ui?: { fowEnabled?: boolean; omniscientView?: boolean };
      };
    } | null;
    try {
      parsed = JSON.parse(jsonStr);
    } catch {
      parsed = null;
    }
    if (typeof parsed?.local_player_id === 'number') {
      sim.localPlayerId = parsed.local_player_id;
    }
    if (typeof parsed?.local_team_id === 'number') {
      sim.localTeamId = parsed.local_team_id;
    }
    sceneRenderer.omniscientView = Boolean(parsed?.client_meta?.ui?.omniscientView ?? false);
    sceneRenderer.fowOverlay.enabled = parsed?.client_meta?.ui?.fowEnabled ?? true;
    sceneRenderer.rebuildTerrain();
    const cam = parsed?.client_meta?.camera;
    if (
      cam &&
      typeof cam.frustumHalfH === 'number' &&
      typeof cam.targetX === 'number' &&
      typeof cam.targetZ === 'number'
    ) {
      sceneRenderer.isoCamera.setZoomImmediate(cam.frustumHalfH, cam.targetX, cam.targetZ);
    } else {
      input.jumpToHomeBase(true);
    }
    lastRenderMs = 0;
    return true;
  };

  const loadBugReportFromFile = async (
    file: File
  ): Promise<{ ok: boolean; error?: string }> => {
    let text: string;
    try {
      text = await file.text();
    } catch {
      return { ok: false, error: 'Unable to read selected file.' };
    }

    let parsed: Record<string, unknown>;
    try {
      const raw = JSON.parse(text);
      if (!raw || typeof raw !== 'object' || Array.isArray(raw)) {
        return { ok: false, error: 'Invalid bug report: expected a JSON object.' };
      }
      parsed = raw as Record<string, unknown>;
    } catch {
      return { ok: false, error: 'Invalid bug report: file is not valid JSON.' };
    }

    if (parsed.format !== undefined && parsed.format !== 'ochre-alert-bug-report') {
      return {
        ok: false,
        error: `Unsupported file format ${JSON.stringify(parsed.format)}. Expected an Ochre Alert .oabug.json file.`,
      };
    }

    const stateB64 = parsed.current_state_b64;
    if (typeof stateB64 !== 'string' || stateB64.trim().length === 0) {
      return {
        ok: false,
        error: 'Invalid bug report: missing current_state_b64 snapshot.',
      };
    }

    const wasPaused = sim.isPaused;
    try {
      if (
        sim.dataSource === 'MULTIPLAYER' ||
        sim.dataSource === 'SPECTATOR' ||
        sim.dataSource === 'REPLAY'
      ) {
        await sim.init(1337, 0, 2, 2);
      }

      // Freeze worker BEFORE restoring state so zero ticks elapse after load
      lastRenderMs = 0;
      sfx.setPaused(true);
      await sim.setPaused(true);

      const ok = await loadBugReportJson(text);
      if (!ok) {
        if (!wasPaused) {
          sfx.setPaused(false);
          await sim.setPaused(false);
        }
        return { ok: false, error: 'Failed to load bug report state into simulation.' };
      }

      // Guarantee paused at exact restored tick
      lastRenderMs = 0;
      sfx.setPaused(true);
      await sim.setPaused(true);

      const tick = sim.getTick();
      const rawDesc = typeof parsed.description === 'string' ? parsed.description.trim() : '';
      const shortDesc =
        rawDesc.length > 48 ? `${rawDesc.slice(0, 47).trimEnd()}…` : rawDesc;
      const toastMsg = shortDesc
        ? `Loaded bug report (tick ${tick}) — paused · "${shortDesc}"`
        : `Loaded bug report (tick ${tick}) — paused`;
      hud.showToast(toastMsg, 'info');
      return { ok: true };
    } catch (err) {
      if (!wasPaused) {
        sfx.setPaused(false);
        void sim.setPaused(false);
      }
      const detail = err instanceof Error ? err.message : String(err);
      return { ok: false, error: `Invalid or corrupted bug report: ${detail}` };
    }
  };

  lobbyModal = new LobbyModal(appRoot, {
    onStartSkirmish: (cfg: SkirmishLaunchConfig) => {
      if (cfg.isBenchmark) {
        void launchBenchmarkDemo(cfg.seed, cfg.benchmarkUnits);
      } else {
        void launchSkirmishMatch(
          cfg.seed,
          cfg.playerCount,
          cfg.teamCount,
          cfg.botProfiles,
          cfg.mapWidth,
          cfg.mapHeight,
          cfg.aiDifficulty
        );
      }
    },
    onEnsureServerConnected: (serverHost) => {
      netClient.connectLobbyServer(resolveGameServerUrl(serverHost));
    },
    onStopServerAutoConnect: () => {
      netClient.stopLobbyAutoConnect();
    },
    onCreateMatch: (matchName, maxPlayers, commanderName, mapSeed, mapSize) => {
      clearSavedMpSession();
      netClient.sendLobbyJson({
        type: 'create_match',
        match_name: matchName,
        max_players: maxPlayers,
        commander_name: commanderName,
        map_seed: mapSeed,
        map_size: mapSize,
      });
    },
    onJoinLobby: (matchId, commanderName) => {
      clearSavedMpSession();
      netClient.sendLobbyJson({
        type: 'join_lobby',
        match_id: matchId,
        commander_name: commanderName,
      });
    },
    onLeaveLobby: () => {
      netClient.sendLobbyJson({ type: 'leave_lobby' });
    },
    onUpdateLobbySettings: (settings) => {
      netClient.sendLobbyJson({
        type: 'update_lobby_settings',
        ...settings,
      });
    },
    onAssignSlot: (slotIndex, occupant) => {
      netClient.sendLobbyJson({
        type: 'assign_slot',
        slot_index: slotIndex,
        occupant,
      });
    },
    onTakeSlot: (slotIndex) => {
      netClient.sendLobbyJson({
        type: 'take_slot',
        slot_index: slotIndex,
      });
    },
    onSpectateLobby: () => {
      netClient.sendLobbyJson({ type: 'spectate' });
    },
    onStartHostedMatch: () => {
      netClient.sendLobbyJson({ type: 'start_match' });
    },
    onRejoinMatch: (session) => {
      netClient.rejoinMatch(
        resolveGameServerUrl(session.serverHost),
        session.matchId,
        session.reconnectToken,
        lobbyModal.getCommanderName(),
        session.matchName
      );
    },
    onDismissSavedSession: () => {
      clearSavedMpSession();
    },
    onStartLocalReplay: () => {
      if (replay.totalKeyframes === 0) {
        replay.captureKeyframe(sim.views);
      }
      replay.scrubTo(0);
      playReplay();
    },
    onLoadReplayFile: (file) => {
      void replay.loadFile(file).then((ok) => {
        if (ok) {
          playReplay();
        } else {
          hud.showToast(`${file.name} is not a replay this viewer can play`, 'warn');
          lobbyModal.open('replay');
        }
      });
    },
    onLoadScenario: (name) => {
      void loadScenarioByName(name);
    },
    onLoadCheckpointFile: (file) => {
      void file.arrayBuffer().then((buf) => loadCheckpointBytes(new Uint8Array(buf)));
    },
    onLoadBugReportFile: (file) => loadBugReportFromFile(file),
  });
  lobbyModal.setAiCatalog(sim.getAiCatalog());

  hud = new HudOverlay(hudRoot, sim, sceneRenderer.isoCamera, input, replay, {
    onOpenLobby: () => {
      lobbyModal.updateReplayCount(replay.totalKeyframes);
      lobbyModal.open();
    },
    onSpectatorViewChange: (view) => {
      sceneRenderer.forgetTrackedBuildings();
      if (view === 'omniscient') {
        sceneRenderer.omniscientView = true;
        if (netClient.phase === 'IN_MATCH') netClient.sendSetSpectatorView(255);
      } else {
        sceneRenderer.omniscientView = false;
        sim.localTeamId = view;
        if (netClient.phase === 'IN_MATCH') netClient.sendSetSpectatorView(view);
      }
    },
    onExitReplay: () => {
      replay.playing = false;
      void launchSkirmishMatch(1337, 2, 2);
    },
    onRematch: () => {
      void rematch(Math.floor(Math.random() * 99999) + 1);
    },
    onToggleMute: () => sfx.toggleMute(),
    onLeaveReconnectingMatch: () => {
      netClient.disconnect(true);
      clearSavedMpSession();
      activeMpSeed = -1;
      hud.setConnectionBanner('DISCONNECTED');
      lobbyModal.open('join');
    },
  });

  sim.onWorkerCrash = () => {
    hud.showToast('The simulation crashed. Start a new match to continue.', 'warn');
    lobbyModal.open();
  };
  replay.onSeek = () => sceneRenderer.forgetTrackedBuildings();

  // Check localStorage for an active multiplayer session so browser refresh / tab reopen offers instant Rejoin
  const savedMpSession = loadSavedMpSession();
  if (savedMpSession) {
    lobbyModal.setSavedSession(savedMpSession);
  }
  // Start game with Lobby modal open over an opaque solid black background (sim paused until match launch)
  sfx.setPaused(true);
  await sim.setPaused(true);
  lobbyModal.openStartup();

  const getOwnedUnits = () => {
    const out: Array<{
      entityId: number;
      kind: number;
      team: number;
      owner: number;
      x: number;
      z: number;
      flags: number;
    }> = [];
    const count = sim.getUnitCount();
    const f32 = sim.views.unitsF32;
    const u32 = sim.views.unitsU32;
    for (let i = 0; i < count; i++) {
      const base = i * UNIT_STRIDE_WORDS;
      const flags = u32[base + UnitWord.Flags];
      if ((flags & UnitFlags.Alive) === 0) continue;
      const meta = u32[base + UnitWord.MetaPacked];
      const owner = (meta >>> 16) & 0xff;
      if (owner === sim.localPlayerId) {
        out.push({
          entityId: u32[base + UnitWord.EntityId],
          kind: meta & 0xff,
          team: (meta >>> 8) & 0xff,
          owner,
          x: f32[base + UnitWord.PosX],
          z: f32[base + UnitWord.PosZ],
          flags,
        });
      }
    }
    return out;
  };

  const getOwnedBuildings = () => {
    const out: Array<{
      entityId: number;
      kind: number;
      team: number;
      owner: number;
      x: number;
      z: number;
      buildProgress: number;
      flags: number;
    }> = [];
    const count = sim.getBuildingCount();
    const f32 = sim.views.buildingsF32;
    const u32 = sim.views.buildingsU32;
    for (let i = 0; i < count; i++) {
      const b = i * BUILDING_STRIDE_WORDS;
      const meta = u32[b + BuildingWord.MetaPacked];
      const owner = (meta >>> 16) & 0xff;
      if (owner === sim.localPlayerId) {
        out.push({
          entityId: u32[b + BuildingWord.EntityId],
          kind: meta & 0xff,
          team: (meta >>> 8) & 0xff,
          owner,
          x: f32[b + BuildingWord.PosX],
          z: f32[b + BuildingWord.PosZ],
          buildProgress: f32[b + BuildingWord.BuildProgress],
          flags: u32[b + BuildingWord.FlagsSize] & 0xffff,
        });
      }
    }
    return out;
  };

  const groundScratch = new THREE.Vector3();
  const screenScratch = { x: 0, y: 0 };

  const projectWorldToScreen = (x: number, y: number, z: number) => {
    const rect = canvas.getBoundingClientRect();
    sceneRenderer.isoCamera.worldToScreen(x, y, z, rect, screenScratch);
    const visible =
      screenScratch.x >= rect.left &&
      screenScratch.x <= rect.right &&
      screenScratch.y >= rect.top &&
      screenScratch.y <= rect.bottom;
    return { x: screenScratch.x, y: screenScratch.y, visible };
  };

  const screenToWorld = (px: number, py: number) => {
    const rect = canvas.getBoundingClientRect();
    const hit = sceneRenderer.isoCamera.screenToGround(px, py, rect, groundScratch);
    return hit ? { x: groundScratch.x, z: groundScratch.z } : null;
  };

  const getHudLayoutAudit = (): HudLayoutAudit => {
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const panels = Array.from(hudRoot.querySelectorAll<HTMLElement>('.hud-panel')).filter((el) => {
      const style = window.getComputedStyle(el);
      const r = el.getBoundingClientRect();
      return style.display !== 'none' && style.visibility !== 'hidden' && r.width > 0 && r.height > 0;
    });

    const labelOf = (el: HTMLElement) =>
      el.id ||
      Array.from(el.classList)
        .filter((c) => c !== 'hud-panel')
        .join('.') ||
      el.tagName.toLowerCase();

    const overlaps: Array<{ a: string; b: string }> = [];
    const overflows: Array<{ el: string; edge: string; delta: number }> = [];
    const clipped: Array<{ el: string; scrollW: number; clientW: number }> = [];

    for (let i = 0; i < panels.length; i++) {
      const ra = panels[i].getBoundingClientRect();
      const la = labelOf(panels[i]);
      if (ra.left < -1) overflows.push({ el: la, edge: 'left', delta: Math.round(-ra.left) });
      if (ra.top < -1) overflows.push({ el: la, edge: 'top', delta: Math.round(-ra.top) });
      if (ra.right > vw + 1)
        overflows.push({ el: la, edge: 'right', delta: Math.round(ra.right - vw) });
      if (ra.bottom > vh + 1)
        overflows.push({ el: la, edge: 'bottom', delta: Math.round(ra.bottom - vh) });

      for (let j = i + 1; j < panels.length; j++) {
        const rb = panels[j].getBoundingClientRect();
        const interX = Math.min(ra.right, rb.right) - Math.max(ra.left, rb.left);
        const interY = Math.min(ra.bottom, rb.bottom) - Math.max(ra.top, rb.top);
        if (interX > 2 && interY > 2) {
          overlaps.push({ a: la, b: labelOf(panels[j]) });
        }
      }
    }

    const controls = Array.from(hudRoot.querySelectorAll<HTMLElement>('.cmd-btn, .badge')).filter(
      (el) => {
        const style = window.getComputedStyle(el);
        const r = el.getBoundingClientRect();
        return style.display !== 'none' && r.width > 0 && r.height > 0;
      }
    );
    for (const c of controls) {
      if (c.scrollWidth > c.clientWidth + 3) {
        clipped.push({
          el: c.id || c.textContent?.trim().slice(0, 20) || 'btn',
          scrollW: c.scrollWidth,
          clientW: c.clientWidth,
        });
      }
    }

    const topBar = hudRoot.querySelector<HTMLElement>('.hud-top');
    const topBarHeight = topBar ? Math.round(topBar.getBoundingClientRect().height) : 0;

    return {
      ok: overlaps.length === 0 && overflows.length === 0 && clipped.length === 0,
      viewport: { width: vw, height: vh },
      topBarHeight,
      overlaps,
      overflows,
      clipped,
    };
  };

  const getSelectedSummary = (): SelectedSummary => {
    const byKind = { engineer: 0, infantry: 0, tank: 0, helicopter: 0 };
    const entityIds: number[] = [];
    const u32 = sim.views.unitsU32;
    for (let i = 0; i < sim.selectedCount; i++) {
      const idx = sim.selectedIndices[i];
      const base = idx * UNIT_STRIDE_WORDS;
      entityIds.push(u32[base + UnitWord.EntityId]);
      const kind = (u32[base + UnitWord.MetaPacked] & 0xff) as UnitKind;
      if (kind === UnitKind.Engineer) byKind.engineer++;
      else if (kind === UnitKind.Infantry) byKind.infantry++;
      else if (kind === UnitKind.Tank) byKind.tank++;
      else if (kind === UnitKind.Helicopter) byKind.helicopter++;
    }
    return {
      unitCount: sim.selectedCount,
      buildingId: sim.selectedBuildingId,
      byKind,
      entityIds,
    };
  };

  const getVisibleEntitiesSample = (limit = 64): VisibleEntitySample => {
    const units: VisibleEntitySample['units'] = [];
    const buildings: VisibleEntitySample['buildings'] = [];
    const rect = canvas.getBoundingClientRect();

    const uCount = sim.getUnitCount();
    const uf32 = sim.views.unitsF32;
    const uu32 = sim.views.unitsU32;
    const extrapDt = sim.interpolationDeltaSec;
    for (let i = 0; i < uCount && units.length < limit; i++) {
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
      const x = uf32[base + UnitWord.PosX] + uf32[base + UnitWord.VelX] * extrapDt;
      const y = uf32[base + UnitWord.PosY];
      const z = uf32[base + UnitWord.PosZ] + uf32[base + UnitWord.VelZ] * extrapDt;
      const centerY = y + (kind === UnitKind.Tank ? 0.78 : kind === UnitKind.Helicopter ? 0.55 : 0.52);
      sceneRenderer.isoCamera.worldToScreen(x, centerY, z, rect, screenScratch);
      if (
        screenScratch.x >= rect.left &&
        screenScratch.x <= rect.right &&
        screenScratch.y >= rect.top &&
        screenScratch.y <= rect.bottom
      ) {
        units.push({
          entityId: uu32[base + UnitWord.EntityId],
          kind,
          team: (meta >>> 8) & 0xff,
          owner: (meta >>> 16) & 0xff,
          x,
          y,
          z,
          sx: screenScratch.x,
          sy: screenScratch.y,
          flags,
          rockets: (meta >>> 24) & 0xff,
          hpRatio: uf32[base + UnitWord.HpRatio],
        });
      }
    }

    const bCount = sim.getBuildingCount();
    const bf32 = sim.views.buildingsF32;
    const bu32 = sim.views.buildingsU32;
    for (let i = 0; i < bCount && buildings.length < limit; i++) {
      const b = i * BUILDING_STRIDE_WORDS;
      const x = bf32[b + BuildingWord.PosX];
      const y = bf32[b + BuildingWord.PosY];
      const z = bf32[b + BuildingWord.PosZ];
      sceneRenderer.isoCamera.worldToScreen(x, y + 1.2, z, rect, screenScratch);
      if (
        screenScratch.x >= rect.left &&
        screenScratch.x <= rect.right &&
        screenScratch.y >= rect.top &&
        screenScratch.y <= rect.bottom
      ) {
        const meta = bu32[b + BuildingWord.MetaPacked];
        buildings.push({
          entityId: bu32[b + BuildingWord.EntityId],
          kind: meta & 0xff,
          team: (meta >>> 8) & 0xff,
          owner: (meta >>> 16) & 0xff,
          x,
          y,
          z,
          sx: screenScratch.x,
          sy: screenScratch.y,
          hpRatio: bf32[b + BuildingWord.HpRatio],
          buildProgress: bf32[b + BuildingWord.BuildProgress],
          garrison: (meta >>> 24) & 0xff,
          flags: bu32[b + BuildingWord.FlagsSize] & 0xffff,
        });
      }
    }

    return { units, buildings };
  };

  const PERF_RING_LEN = 120;
  const renderMsRing = new Float32Array(PERF_RING_LEN);
  const simStepMsRing = new Float32Array(PERF_RING_LEN);
  let perfWriteIdx = 0;
  let perfSampleCount = 0;
  let lastRenderDurMs = 0;
  let lastSimDurMs = 0;

  const computePercentiles = (ring: Float32Array, count: number, last: number) => {
    if (count === 0) return { p50: 0, p95: 0, p99: 0, last };
    const arr = Array.from(ring.subarray(0, count)).sort((a, b) => a - b);
    const at = (q: number) => Number(arr[Math.min(count - 1, Math.floor(q * (count - 1)))].toFixed(3));
    return { p50: at(0.5), p95: at(0.95), p99: at(0.99), last: Number(last.toFixed(3)) };
  };

  const glCtx = sceneRenderer.renderer.getContext();
  const glAttrs = glCtx.getContextAttributes();
  const msaaSamples = Number(glCtx.getParameter(glCtx.SAMPLES) ?? 0);
  const dbgRendererExt = glCtx.getExtension('WEBGL_debug_renderer_info');
  const webglRendererStr = dbgRendererExt
    ? String(glCtx.getParameter(dbgRendererExt.UNMASKED_RENDERER_WEBGL) ?? '')
    : String(glCtx.getParameter(glCtx.RENDERER) ?? '') || null;
  const webglVendorStr = dbgRendererExt
    ? String(glCtx.getParameter(dbgRendererExt.UNMASKED_VENDOR_WEBGL) ?? '')
    : String(glCtx.getParameter(glCtx.VENDOR) ?? '') || null;

  const getRendererPerfStats = (): RendererPerfStats => {
    const info = sceneRenderer.renderer.info;
    const perfMem = (performance as unknown as { memory?: { usedJSHeapSize?: number } }).memory;
    const jsHeapMB =
      perfMem && typeof perfMem.usedJSHeapSize === 'number'
        ? Number((perfMem.usedJSHeapSize / (1024 * 1024)).toFixed(2))
        : null;
    return {
      calls: info.render.calls,
      triangles: info.render.triangles,
      geometries: info.memory.geometries,
      textures: info.memory.textures,
      renderMs: computePercentiles(renderMsRing, perfSampleCount, lastRenderDurMs),
      gpuMs: sceneRenderer.gpuTimer.getStats(),
      simStepMs: computePercentiles(simStepMsRing, perfSampleCount, lastSimDurMs),
      fps: hud.getDisplayedFps(),
      pixelRatio: sceneRenderer.renderer.getPixelRatio(),
      nativeDevicePixelRatio: window.devicePixelRatio || 1,
      antialias: Boolean(glAttrs?.antialias),
      msaaSamples,
      canvasSize: { width: canvas.width, height: canvas.height },
      viewportSize: { width: window.innerWidth, height: window.innerHeight },
      webglRenderer: webglRendererStr,
      jsHeapMB,
      unitCount: sim.getUnitCount(),
      buildingCount: sim.getBuildingCount(),
      craterCount: sceneRenderer.vfx.getCraterCount(),
      rubbleCount: sceneRenderer.vfx.getRubbleCount(),
      zoomMode: sceneRenderer.isoCamera.getZoomMode(),
      frustumHalfH: Number(sceneRenderer.isoCamera.frustumHalfH.toFixed(2)),
    };
  };

  const downloadPerfStats = (): RendererPerfStats => {
    const stats = getRendererPerfStats();
    const json = JSON.stringify(stats, null, 2);
    const blob = new Blob([json], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = 'perf_stats.json';
    document.body.appendChild(a);
    a.click();
    a.remove();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
    const gpuSummary = stats.gpuMs.supported
      ? `GPU p50: ${stats.gpuMs.p50.toFixed(2)}ms`
      : `CPU render p50: ${stats.renderMs.p50.toFixed(2)}ms`;
    hud.showToast(`Downloaded perf_stats.json (${gpuSummary}, ${stats.fps} FPS)`, 'info');
    return stats;
  };

  const PNG_DATA_URL_PREFIX = 'data:image/png;base64,';

  const captureLiveCanvasScreenshot = (): { dataUrl: string; base64: string } => {
    try {
      sceneRenderer.render(
        0,
        input.formationPreview,
        input.buildGhost,
        input.rallyLine,
        true,
        input.artilleryTarget
      );
      const dataUrl = canvas.toDataURL('image/png');
      if (dataUrl.startsWith(PNG_DATA_URL_PREFIX)) {
        return { dataUrl, base64: dataUrl.slice(PNG_DATA_URL_PREFIX.length) };
      }
      return { dataUrl: '', base64: '' };
    } catch {
      return { dataUrl: '', base64: '' };
    }
  };

  const getBugReportModeLabel = (): string => {
    if (sim.dataSource === 'MULTIPLAYER') return 'Multiplayer';
    if (sim.dataSource === 'SPECTATOR') return 'Spectator';
    if (sim.dataSource === 'REPLAY') return 'Replay';
    if (sim.isDemoMode) return 'Benchmark';
    return 'Skirmish';
  };

  const buildBugReportClientMeta = (): Record<string, unknown> => {
    const selectedSummary = getSelectedSummary();
    const selectedBuildingIds = [...sim.selectedBuildingIds];
    const fps = hud.getDisplayedFps();
    const tickMs = Number(Math.max(0, sim.getLastTickMs()).toFixed(3));
    return {
      capturedAtIso: new Date().toISOString(),
      dataSource: sim.dataSource,
      isPaused: sim.isPaused,
      viewport: { width: window.innerWidth, height: window.innerHeight },
      devicePixelRatio: window.devicePixelRatio || 1,
      fps,
      tickMs,
      webgl: {
        renderer: webglRendererStr,
        vendor: webglVendorStr,
      },
      camera: {
        targetX: Number(sceneRenderer.isoCamera.targetX.toFixed(2)),
        targetZ: Number(sceneRenderer.isoCamera.targetZ.toFixed(2)),
        frustumHalfH: Number(sceneRenderer.isoCamera.frustumHalfH.toFixed(2)),
        zoomMode: sceneRenderer.isoCamera.getZoomMode(),
      },
      selection: {
        unitIds: selectedSummary.entityIds,
        buildingIds: selectedBuildingIds,
        units: selectedSummary,
        buildings: selectedBuildingIds,
      },
      ui: {
        lobbyOpen: lobbyModal.visible,
        helpOpen: hud.isHelpOpen(),
        bugReportOpen: bugReportModal.isOpen,
        fowEnabled: sceneRenderer.fowOverlay.enabled,
        omniscientView: sceneRenderer.omniscientView,
      },
      activeBotProfiles:
        sim.dataSource === 'MULTIPLAYER' || sim.dataSource === 'SPECTATOR'
          ? netClient.getClientBugReportSnapshot().activeBotProfiles
          : sim.getActiveBotProfiles(),
      recent_errors: getRecentClientErrors(),
    };
  };

  const exportBugReportJson = async (
    description = '',
    screenshotPngB64?: string
  ): Promise<string | null> => {
    const clientMeta = buildBugReportClientMeta();
    const shotB64 =
      screenshotPngB64 !== undefined ? screenshotPngB64 : captureLiveCanvasScreenshot().base64;
    const wasmJson = await sim.exportBugReportJson(clientMeta, description, shotB64);
    if (wasmJson) return wasmJson;
    // Multiplayer and replays have no local simulation to export, so describe what the client has.
    const mpSnap =
      sim.dataSource === 'MULTIPLAYER' || sim.dataSource === 'SPECTATOR'
        ? netClient.getClientBugReportSnapshot()
        : null;
    if (mpSnap) {
      clientMeta.clientSnapshot = mpSnap;
    }
    const gitCommit = sim.getGitCommit();
    return JSON.stringify(
      {
        format: 'ochre-alert-bug-report',
        version: 1,
        protocol_version: 1,
        description,
        ...(shotB64 ? { screenshot_png_b64: shotB64 } : {}),
        ...(gitCommit ? { git_commit: gitCommit } : {}),
        mode: sim.dataSource.toLowerCase(),
        tick: sim.getTick(),
        map_seed: mpSnap?.mapSeed ?? 0,
        map_width: sim.getMapWidth(),
        map_height: sim.getMapHeight(),
        local_player_id: sim.localPlayerId,
        local_team_id: sim.localTeamId,
        initial_setup: {
          kind: sim.dataSource.toLowerCase(),
          player_count: mpSnap?.playerCount ?? 0,
          team_count: mpSnap?.teamCount ?? 0,
          bot_profiles: mpSnap?.botProfiles ?? [],
        },
        replay_commands: [],
        replay_sim_commands: [],
        selection_events: [],
        current_state_b64: '',
        client_meta: clientMeta,
      },
      null,
      2
    );
  };

  const saveBugReport = async (
    description = '',
    screenshotPngB64?: string
  ): Promise<string | null> => {
    try {
      const json = await exportBugReportJson(description, screenshotPngB64);
      if (!json) {
        hud.showToast('Unable to export bug report', 'warn');
        return null;
      }
      const tick = sim.getTick();
      const ts = new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19);
      const filename = `ochre-alert-bugreport-tick-${tick}-${ts}.oabug.json`;
      const blob = new Blob([json], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = filename;
      document.body.appendChild(a);
      a.click();
      a.remove();
      window.setTimeout(() => URL.revokeObjectURL(url), 15000);
      hud.showToast(`Saved bug report (tick ${tick})`, 'info');
      return filename;
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Bug report export failed';
      hud.showToast(msg, 'error');
      return null;
    }
  };

  let bugReportOpening = false;
  let bugReportWasPaused = false;
  let bugReportWasReplayPlaying = false;
  let pendingBugScreenshotB64 = '';

  const restorePauseStateAfterBugReport = async (): Promise<void> => {
    pendingBugScreenshotB64 = '';
    const canPauseSim =
      sim.dataSource !== 'MULTIPLAYER' &&
      sim.dataSource !== 'SPECTATOR' &&
      sim.dataSource !== 'REPLAY';
    if (canPauseSim && !bugReportWasPaused && sim.isPaused) {
      lastRenderMs = 0;
      sfx.setPaused(false);
      await setPausedSafe(false);
    }
    if (sim.dataSource === 'REPLAY' && bugReportWasReplayPlaying) {
      replay.playing = true;
    }
  };

  bugReportModal = new BugReportModal(appRoot, {
    onSave: async (description: string) => {
      const filename = await saveBugReport(description, pendingBugScreenshotB64);
      if (!filename) return false;
      await restorePauseStateAfterBugReport();
      return true;
    },
    onCancel: () => {
      void restorePauseStateAfterBugReport();
    },
  });

  const openBugReportDialog = async (): Promise<void> => {
    if (bugReportModal.isOpen || bugReportOpening) return;
    bugReportOpening = true;
    try {
      // 1. Record prior pause state & freeze simulation/animations/audio BEFORE capturing
      //    so the modal header, live screenshot, and exported checkpoint share the exact same tick!
      bugReportWasPaused = sim.isPaused;
      bugReportWasReplayPlaying = replay.playing;
      input.clearHeldKeys();

      const canPauseSim =
        sim.dataSource !== 'MULTIPLAYER' &&
        sim.dataSource !== 'SPECTATOR' &&
        sim.dataSource !== 'REPLAY';
      if (canPauseSim && !bugReportWasPaused) {
        lastRenderMs = 0;
        sfx.setPaused(true);
        await setPausedSafe(true);
      } else if (sim.dataSource === 'REPLAY' && replay.playing) {
        replay.playing = false;
      }

      // 2. Capture live WebGL canvas synchronously BEFORE showing the modal (zero modal occlusion)
      const shot = captureLiveCanvasScreenshot();
      pendingBugScreenshotB64 = shot.base64;

      // 3. Open compact dark-ochre modal with auto-focused description textarea
      bugReportModal.open({
        tick: sim.getTick(),
        modeLabel: getBugReportModeLabel(),
        isMultiplayer: sim.dataSource === 'MULTIPLAYER' || sim.dataSource === 'SPECTATOR',
        screenshotDataUrl: shot.dataUrl,
      });
    } finally {
      bugReportOpening = false;
    }
  };

  let lastUserInteractionMs = -10000;
  const markUserInteraction = (): void => {
    lastUserInteractionMs = performance.now();
  };
  window.addEventListener('pointermove', markUserInteraction, { passive: true });
  window.addEventListener('pointerdown', markUserInteraction, { passive: true });
  window.addEventListener('wheel', markUserInteraction, { passive: true });
  window.addEventListener('keydown', markUserInteraction, { passive: true });

  const isPausedInteractionBoostActive = (): boolean =>
    sim.isPaused && (performance.now() - lastUserInteractionMs < 3000 || input.isCameraInteracting());

  // Expose full playtest, telemetry, & automated verification hooks
  window.__RTS__ = {
    setZoom: (frustumHalfH: number, targetX?: number, targetZ?: number) => {
      sceneRenderer.isoCamera.setZoomImmediate(frustumHalfH, targetX, targetZ);
    },
    jumpHome: () => input.jumpToHomeBase(true),
    openLobby: (tab) => lobbyModal.open(tab),
    closeLobby: () => {
      const wasStartup = lobbyModal.isStartup;
      lobbyModal.close();
      if (wasStartup && sim.isPaused) {
        sfx.setPaused(false);
        void setPausedSafe(false);
      }
    },
    canPlaceBuilding: (gx: number, gz: number, kind: BuildingKind, teamId?: number) =>
      sim.canPlaceBuilding(gx, gz, kind, teamId ?? sim.localTeamId),
    startSkirmish: (
      seed = 1337,
      playerCount = 2,
      teamCount = 2,
      botProfiles?: string[],
      mapWidth?: number,
      mapHeight?: number,
      aiDifficulty = DEFAULT_AI_DIFFICULTY
    ) =>
      launchSkirmishMatch(
        seed,
        playerCount,
        teamCount,
        botProfiles,
        mapWidth,
        mapHeight,
        aiDifficulty
      ),
    startBenchmarkDemo: (seed = 1337, unitCount = 2000) => launchBenchmarkDemo(seed, unitCount),
    getAiCatalog: () => sim.getAiCatalog(),
    getActiveBotProfiles: () => sim.getActiveBotProfiles(),
    getPlayerIncome: (playerId: number) => sim.getPlayerIncome(playerId),
    getAudioTelemetry: () => sfx.getAudioTelemetry(),
    loadScenario: (name: string) => loadScenarioByName(name),
    loadCheckpoint: (bytes: Uint8Array | number[]) =>
      loadCheckpointBytes(bytes instanceof Uint8Array ? bytes : Uint8Array.from(bytes)),
    saveCheckpoint: async () => {
      const b = await sim.saveCheckpoint();
      return b ? Array.from(b) : null;
    },
    loadBugReportJson,
    setPaused: (paused: boolean) => {
      lastRenderMs = 0;
      sfx.setPaused(paused);
      return sim.setPaused(paused);
    },
    isPaused: () => sim.isPaused,
    isSkirmishPaused: () => sim.isPaused,
    getSelectedBuildingIds: () => [...sim.selectedBuildingIds],
    isHelpOpen: () => hud.isHelpOpen(),
    isBugReportModalOpen: () => bugReportModal.isOpen,
    openBugReportModal: () => {
      void openBugReportDialog();
    },
    getControlGroupForEntity: (entityId: number) => input.getControlGroupForEntity(entityId),
    getRenderedFrameCount: () => renderedFrameCount,
    stepTicks: (count: number) => sim.stepTicks(count),
    getPathingTelemetry: () => sim.getPathingTelemetry(),
    getMapFeatures: () => sim.getMapFeatures(),
    previewFormationSlots: async (x0: number, z0: number, x1: number, z1: number) =>
      Array.from(await sim.previewFormationSlots(x0, z0, x1, z1)),
    issueFormationLine: (x0: number, z0: number, x1: number, z1: number, shiftQueue = false) =>
      sim.issueFormationLine(x0, z0, x1, z1, shiftQueue),
    resetMotionMetrics: () => sim.resetMotionMetrics(),
    projectWorldToScreen,
    screenToWorld,
    getHudLayoutAudit,
    getSelectedSummary,
    getVisibleEntitiesSample,
    getActiveOrderLineCount: () => sceneRenderer.activeOrderLineCount,
    getSelectedOrderChains: () => sim.getSelectedOrderChains(),
    getActiveFlyingTracerCount: () => sceneRenderer.vfx.getActiveFlyingTracerCount(),
    getActiveRangeCircleCount: () => sceneRenderer.activeRangeCircleCount,
    getActiveTankShellCount: () => sceneRenderer.activeTankShellCount,
    getActiveArtilleryShellCount: () => sceneRenderer.activeArtilleryShellCount,
    getActiveSmokeShellCount: () => sceneRenderer.activeSmokeShellCount,
    getSmokeCloudCount: () => sim.getSmokeCloudCount(),
    getActiveRocketCount: () => sceneRenderer.activeRocketCount,
    getFowGhostCount: () => sceneRenderer.fowGhosts.count,
    getFowGhosts: () =>
      Array.from(sceneRenderer.fowGhosts.getGhosts().values()).map((g) => ({
        unitId: g.unitId,
        kind: g.kind,
        team: g.team,
        owner: g.owner,
        x: g.x,
        y: g.y,
        z: g.z,
        lastSeenSimTimeSec: g.lastSeenSimTimeSec,
      })),
    getBandwidthKBps: () => netClient.getBandwidthKBps(),
    issueArtilleryCall: (x: number, z: number) => sim.issueArtilleryCall(x, z),
    setArtilleryMode: (enabled: boolean) => input.setArtilleryMode(enabled),
    isArtilleryModeActive: () =>
      input.artilleryTarget.active && input.artilleryTarget.mode === 'artillery',
    getArtilleryStatus: () => ({
      cooldownSec: sim.getArtilleryCooldownSec(),
      cost: sim.getArtilleryCost(),
      active: input.artilleryTarget.active && input.artilleryTarget.mode === 'artillery',
    }),
    issueSmokeCall: (x: number, z: number) => sim.issueSmokeCall(x, z),
    setSmokeMode: (enabled: boolean) => input.setSmokeMode(enabled),
    isSmokeModeActive: () =>
      input.artilleryTarget.active && input.artilleryTarget.mode === 'smoke',
    getSmokeStatus: () => ({
      cooldownSec: sim.getSmokeCooldownSec(),
      cost: sim.getSmokeCost(),
      active: input.artilleryTarget.active && input.artilleryTarget.mode === 'smoke',
      cloudCount: sim.getSmokeCloudCount(),
    }),
    getRenderedProjectiles: () => sceneRenderer.getRenderedProjectiles(),
    isStartupLobbyOpen: () => lobbyModal.visible && lobbyModal.isStartup,
    getFps: () => hud.getDisplayedFps(),
    getRendererPerfStats,
    downloadPerfStats,
    exportBugReportJson,
    saveBugReport,
    getAnimationTimeSec: () => sceneRenderer.getAnimationTimeSec(),
    isPausedInteractionBoostActive,
    isAudioPaused: () => sfx.isPaused(),
    isMuted: () => sfx.isMuted(),
    setMuted: (muted: boolean) => {
      sfx.setMuted(muted);
      hud.setMuteVisual(muted);
    },
    connectMultiplayer: (url, name = 'Commander', team = 0, spectator = false) => {
      netClient.connect(url, name, team, spectator);
    },
    startMultiplayerMatch: (
      seed = 1337,
      teamCount = 2,
      aiBackfill = true,
      aiProfile = DEFAULT_AI_PROFILE_ID,
      aiDifficulty = DEFAULT_AI_DIFFICULTY
    ) => {
      netClient.sendLobbyConfig(
        seed,
        teamCount,
        aiBackfill,
        true,
        32,
        aiProfile,
        undefined,
        undefined,
        aiDifficulty
      );
    },
    simulateDisconnect: () => netClient.simulateNetworkDrop(),
    disconnectMultiplayer: () => {
      netClient.disconnect(true);
      clearSavedMpSession();
      activeMpSeed = -1;
    },
    addPing: (x, z, kind = 'attack') => {
      sceneRenderer.vfx.addPing(x, z, kind);
      input.recordTacticalAlert(x, z);
      if (netClient.phase !== 'IN_MATCH') {
        sim.issueMapPing(pingKindToCode(kind), x, z);
      }
    },
    getActivePingCount: () => sceneRenderer.vfx.pings.length,
    getLastAlertPosition: () => input.getLastAlertPos(),
    toggleFow: () => {
      sceneRenderer.fowOverlay.enabled = !sceneRenderer.fowOverlay.enabled;
    },
    setOmniscient: (enabled: boolean) => {
      sceneRenderer.omniscientView = enabled;
    },
    selectOwnedUnits: () => {
      sim.clearSelection();
      const count = sim.getUnitCount();
      const u32 = sim.views.unitsU32;
      let selected = 0;
      for (let i = 0; i < count; i++) {
        const base = i * UNIT_STRIDE_WORDS;
        const f = u32[base + UnitWord.Flags];
        if ((f & UnitFlags.Alive) === 0 || (f & (UnitFlags.Garrisoned | UnitFlags.Docked)) !== 0) {
          continue;
        }
        const owner = (u32[base + UnitWord.MetaPacked] >>> 16) & 0xff;
        if (owner === sim.localPlayerId) {
          sim.setUnitSelectedLocal(i, true);
          selected++;
        }
      }
      sim.refreshSelectedCache();
      return selected;
    },
    issueMoveSelected: (x: number, z: number) => {
      sim.issueMove(x, z, false);
      sceneRenderer.vfx.spawnOrderRipple(x, z, false);
    },
    issueBuildOrder: (kind: BuildingKind, x: number, z: number) =>
      sim.issueBuildOrder(kind, x, z, false),
    getOwnedUnits,
    getOwnedBuildings,
    getStatus: () => ({
      crossOriginIsolated: globalThis.crossOriginIsolated === true,
      sharedArrayBuffer: sim.isSharedArrayBufferActive,
      linearMemoryShared: sim.isLinearMemoryShared,
      dataSource: sim.dataSource,
      isDemoMode: sim.isDemoMode,
      isPaused: sim.isPaused,
      parallelEnabled: sim.isParallelEnabled,
      localPlayerId: sim.localPlayerId,
      localTeamId: sim.localTeamId,
      mapWidth: sim.getMapWidth(),
      mapHeight: sim.getMapHeight(),
      unitCount: sim.getUnitCount(),
      buildingCount: sim.getBuildingCount(),
      scrapCount: sim.getScrapCount(),
      ownedUnitCount: getOwnedUnits().length,
      ownedBuildingCount: getOwnedBuildings().length,
      zoomMode: sceneRenderer.isoCamera.getZoomMode(),
      frustumHalfH: sceneRenderer.isoCamera.frustumHalfH,
      cameraTargetX: sceneRenderer.isoCamera.targetX,
      cameraTargetZ: sceneRenderer.isoCamera.targetZ,
      tick: sim.getTick(),
      credits: sim.getCredits(),
      incomePerSec: sim.telemetry.incomePerSec,
      netPhase: netClient.phase,
      rttMs: netClient.rttMs,
      baselineCount: netClient.baselineCount,
      deltaCount: netClient.deltaCount,
      reconnectToken: netClient.reconnectToken.toString(),
      fowEnabled: sceneRenderer.fowOverlay.enabled,
    }),
  };

  window.addEventListener('resize', () => {
    sceneRenderer.resize(window.innerWidth, window.innerHeight);
  });

  let prevTime = performance.now();
  let lastKeyframeCapture = prevTime;
  let lastInterestReport = prevTime;

  let prevOwnedUnitCap = sim.telemetry.unitCapUsed;

  // Guard browser tab switches: discard accumulated transient VFX, reset MP interpolation clock,
  // and suppress audio bursts while hidden/resuming
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) {
      sfx.setTabHidden(true);
      sceneRenderer.discardAccumulatedVfx();
      netClient.resetInterpolationAfterPause();
    } else {
      sfx.setTabHidden(false);
      sceneRenderer.discardAccumulatedVfx();
      netClient.resetInterpolationAfterPause();
      prevTime = performance.now();
      lastRenderMs = 0;
      prevOwnedUnitCap = sim.telemetry.unitCapUsed;
    }
  });

  const loop = (now: number) => {
    if (document.hidden) {
      prevTime = now;
      sceneRenderer.discardAccumulatedVfx();
      requestAnimationFrame(loop);
      return;
    }

    // Sync WebAudio pause state with sim pause cleanly
    if (sfx.isPaused() !== sim.isPaused) {
      sfx.setPaused(sim.isPaused);
    }

    // Throttle rendering cleanly to 10 FPS while offline skirmish is paused & idle,
    // lifting immediately to full 60+ FPS for 3 seconds after any user interaction!
    const interactionBoost =
      now - lastUserInteractionMs < 3000 || input.isCameraInteracting();
    if (sim.isPaused && !interactionBoost && now - lastRenderMs < 100) {
      requestAnimationFrame(loop);
      return;
    }

    const rawGapSec = (now - prevTime) * 0.001;
    let dt: number;
    if (rawGapSec > 0.25) {
      // Tab sleep or window freeze > 0.25s: drain accumulated transient VFX, reset MP interpolation clock & silence audio burst
      sceneRenderer.discardAccumulatedVfx();
      netClient.resetInterpolationAfterPause();
      sfx.suppressBriefly(200);
      prevOwnedUnitCap = sim.telemetry.unitCapUsed;
      dt = 0.016;
    } else {
      dt = Math.max(0, Math.min(rawGapSec, 0.05));
    }
    prevTime = now;
    lastRenderMs = now;
    renderedFrameCount++;

    input.update(dt);
    const tSim0 = performance.now();
    sim.step(dt);
    const simWallMs = performance.now() - tSim0;
    const simTickMs = sim.getLastTickMs();
    lastSimDurMs = simTickMs > 0 ? simTickMs : simWallMs;

    // Auto-pause the instant Game Over (Victory or Defeat) is detected so sim stepping,
    // animations, and SFX freeze cleanly while camera/HUD/Lobby controls stay responsive.
    if (sim.telemetry.winnerTeam !== null) {
      if (!gameOverAutoPaused) {
        gameOverAutoPaused = true;
        if (!sim.isPaused) {
          lastRenderMs = 0;
          sfx.setPaused(true);
          void setPausedSafe(true);
        }
      }
    } else {
      gameOverAutoPaused = false;
    }

    // Subtle unit-ready chime when local player completes training a unit (only while unpaused)
    if (!sim.isPaused && sim.telemetry.unitCapUsed > prevOwnedUnitCap && sim.getTick() > 20) {
      sfx.playUi('unitReady');
    }
    prevOwnedUnitCap = sim.telemetry.unitCapUsed;

    const tRen0 = performance.now();
    sceneRenderer.render(
      dt,
      input.formationPreview,
      input.buildGhost,
      input.rallyLine,
      sim.isPaused,
      input.artilleryTarget
    );
    lastRenderDurMs = performance.now() - tRen0;

    renderMsRing[perfWriteIdx] = lastRenderDurMs;
    simStepMsRing[perfWriteIdx] = lastSimDurMs;
    perfWriteIdx = (perfWriteIdx + 1) % PERF_RING_LEN;
    if (perfSampleCount < PERF_RING_LEN) perfSampleCount++;

    hud.netRttMs = netClient.rttMs;
    const bw = netClient.getBandwidthKBps();
    hud.netRxKBps = bw.rxKBps;
    hud.netTxKBps = bw.txKBps;
    hud.update(dt, now);

    if (sim.dataSource !== 'REPLAY' && now - lastKeyframeCapture >= 250) {
      lastKeyframeCapture = now;
      replay.captureKeyframe(sim.views);
    }

    if (netClient.phase === 'IN_MATCH' && now - lastInterestReport >= 200) {
      lastInterestReport = now;
      const c = sceneRenderer.isoCamera;
      const span = c.frustumHalfH * 1.8;
      netClient.sendCameraInterest(
        c.targetX - span,
        c.targetZ - span,
        c.targetX + span,
        c.targetZ + span,
        c.frustumHalfH
      );
    }

    requestAnimationFrame(loop);
  };

  requestAnimationFrame(loop);
}

bootstrap().catch((err) => {
  console.error("Startup failed:", err);
});
