import './styles.css';
import {
  BUILDING_STRIDE_WORDS,
  BuildingKind,
  BuildingWord,
  UNIT_STRIDE_WORDS,
  UnitFlags,
  UnitWord,
} from './bridge/abi';
import { SimBridge } from './bridge/simBridge';
import { InputController } from './input/inputController';
import { NetClient } from './net/netClient';
import { ReplayPlayer } from './net/replayPlayer';
import { SceneRenderer } from './renderer/sceneRenderer';
import type { PingKind } from './renderer/vfxLayer';
import { HudOverlay } from './ui/hud';
import { LobbyModal, type SkirmishLaunchConfig } from './ui/lobbyModal';

declare global {
  interface Window {
    __RTS__?: {
      setZoom: (frustumHalfH: number, targetX?: number, targetZ?: number) => void;
      jumpHome: () => void;
      openLobby: (tab?: 'skirmish' | 'multiplayer' | 'replay') => void;
      closeLobby: () => void;
      startSkirmish: (seed?: number, playerCount?: number, teamCount?: number) => Promise<void>;
      startBenchmarkDemo: (seed?: number, unitCount?: number) => Promise<void>;
      connectMultiplayer: (url: string, name?: string, team?: number, spectator?: boolean) => void;
      startMultiplayerMatch: (seed?: number, teamCount?: number, aiBackfill?: boolean) => void;
      simulateDisconnect: () => void;
      disconnectMultiplayer: () => void;
      addPing: (x: number, z: number, kind?: PingKind) => void;
      toggleFow: () => void;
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
        parallelEnabled: boolean;
        localPlayerId: number;
        localTeamId: number;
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
  await sim.init(1337, 0, 2, 2);

  const replay = new ReplayPlayer();
  const sceneRenderer = new SceneRenderer(canvas, sim);
  sceneRenderer.omniscientView = false;
  sceneRenderer.fowOverlay.enabled = true;

  let hud: HudOverlay;
  let lobbyModal: LobbyModal;
  let input: InputController;

  const netClient = new NetClient({
    onPhaseChange: (phase, detail) => {
      lobbyModal.updateConnectionStatus(phase, detail);
      hud.setConnectionBanner(phase, detail);
    },
    onLobbyState: (lobby) => {
      lobbyModal.updateLobbyRoster(lobby);
    },
    onMatchStart: (start) => {
      if (sim.views !== netClient.views) {
        netClient.views.terrainHeights.set(sim.views.terrainHeights);
        netClient.views.terrainTypes.set(sim.views.terrainTypes);
      }
      sim.localPlayerId = start.localPlayerId;
      sim.localTeamId = start.localTeamId;
      sceneRenderer.omniscientView = start.isSpectator;
      sim.attachExternalMode(
        start.isSpectator ? 'SPECTATOR' : 'MULTIPLAYER',
        netClient.views,
        start.isSpectator ? null : netClient,
        (dt) => netClient.stepInterpolation(dt),
        start.isSpectator ? 'Spectating live server' : 'Connected to authoritative server'
      );
      sceneRenderer.rebuildTerrain();
      lobbyModal.close();
      if (!start.isSpectator) {
        window.setTimeout(() => input.jumpToHomeBase(true), 200);
      }
    },
    onImpact: (imp) => {
      sceneRenderer.vfx.spawnExplosion(imp.x, imp.y, imp.z, imp.radius, 0xff922b);
    },
    onTeamPing: (p) => {
      sceneRenderer.vfx.addPing(p.x, p.z, p.kind);
    },
    onTeamDraw: (d) => {
      sceneRenderer.vfx.addDrawStroke(d.coords, d.teamId === 0 ? 0x52c4ff : 0xff6b6b);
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
    },
  });

  input = new InputController(canvas, boxEl, sceneRenderer.isoCamera, sim, {
    onTeamPing: (x, z, kind) => {
      sceneRenderer.vfx.addPing(x, z, kind);
      netClient.sendTeamPing(x, z, kind);
    },
    onTeamDrawStroke: (coords) => {
      sceneRenderer.vfx.addDrawStroke(coords, sim.localTeamId === 0 ? 0x52c4ff : 0xff6b6b);
      netClient.sendTeamDrawStroke(coords);
    },
  });

  // Immediately center camera on Player 0's starting Engineer on boot!
  input.jumpToHomeBase(true);

  const launchSkirmishMatch = async (seed: number, playerCount: number, teamCount: number) => {
    netClient.disconnect(true);
    sim.telemetry.winnerTeam = null;
    sim.localPlayerId = 0;
    sim.localTeamId = 0;
    sceneRenderer.omniscientView = false;
    sceneRenderer.fowOverlay.enabled = true;
    await sim.init(seed, 0, playerCount, teamCount);
    sceneRenderer.rebuildTerrain();
    input.jumpToHomeBase(true);
  };

  const launchBenchmarkDemo = async (seed: number, unitCount: number) => {
    netClient.disconnect(true);
    sim.telemetry.winnerTeam = null;
    sim.localPlayerId = 0;
    sim.localTeamId = 0;
    sceneRenderer.omniscientView = true;
    sceneRenderer.fowOverlay.enabled = false;
    await sim.init(seed, unitCount);
    sceneRenderer.rebuildTerrain();
    sceneRenderer.isoCamera.setZoomImmediate(22, 128, 115);
  };

  lobbyModal = new LobbyModal(appRoot, {
    onStartSkirmish: (cfg: SkirmishLaunchConfig) => {
      if (cfg.isBenchmark) {
        void launchBenchmarkDemo(cfg.seed, cfg.benchmarkUnits);
      } else {
        void launchSkirmishMatch(cfg.seed, cfg.playerCount, cfg.teamCount);
      }
    },
    onConnectMultiplayer: (url, name, team, spectator) => {
      netClient.connect(url, name, team, spectator);
    },
    onDisconnectMultiplayer: () => {
      netClient.disconnect(true);
      void launchSkirmishMatch(1337, 2, 2);
    },
    onStartMultiplayerMatch: (seed, teamCount, aiBackfill) => {
      netClient.sendLobbyConfig(seed, teamCount, aiBackfill, true);
    },
    onStartLocalReplay: () => {
      if (replay.totalKeyframes === 0) {
        replay.captureKeyframe(sim.views);
      }
      replay.scrubTo(0);
      replay.playing = true;
      sceneRenderer.omniscientView = true;
      sim.attachExternalMode(
        'REPLAY',
        replay.views,
        null,
        (dt) => replay.step(dt),
        'Playing recorded match replay'
      );
      sceneRenderer.rebuildTerrain();
    },
    onLoadReplayFile: (file) => {
      void replay.loadFile(file).then((ok) => {
        if (ok) {
          replay.playing = true;
          sceneRenderer.omniscientView = true;
          sim.attachExternalMode(
            'REPLAY',
            replay.views,
            null,
            (dt) => replay.step(dt),
            `Replay: ${file.name}`
          );
          sceneRenderer.rebuildTerrain();
        }
      });
    },
  });

  hud = new HudOverlay(hudRoot, sim, sceneRenderer.isoCamera, input, replay, {
    onOpenLobby: () => {
      lobbyModal.updateReplayCount(replay.totalKeyframes);
      lobbyModal.open();
    },
    onToggleFow: () => {
      sceneRenderer.fowOverlay.enabled = hud.fowVisible;
    },
    onSpectatorViewChange: (view) => {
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
      void launchSkirmishMatch(Math.floor(Math.random() * 99999) + 1, 2, 2);
    },
  });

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

  // Expose diagnostic & automated verification hooks
  window.__RTS__ = {
    setZoom: (frustumHalfH: number, targetX?: number, targetZ?: number) => {
      sceneRenderer.isoCamera.setZoomImmediate(frustumHalfH, targetX, targetZ);
    },
    jumpHome: () => input.jumpToHomeBase(true),
    openLobby: (tab) => lobbyModal.open(tab),
    closeLobby: () => lobbyModal.close(),
    startSkirmish: (seed = 1337, playerCount = 2, teamCount = 2) =>
      launchSkirmishMatch(seed, playerCount, teamCount),
    startBenchmarkDemo: (seed = 1337, unitCount = 2000) => launchBenchmarkDemo(seed, unitCount),
    connectMultiplayer: (url, name = 'Commander', team = 0, spectator = false) => {
      netClient.connect(url, name, team, spectator);
    },
    startMultiplayerMatch: (seed = 1337, teamCount = 2, aiBackfill = true) => {
      netClient.sendLobbyConfig(seed, teamCount, aiBackfill, true);
    },
    simulateDisconnect: () => netClient.simulateNetworkDrop(),
    disconnectMultiplayer: () => netClient.disconnect(true),
    addPing: (x, z, kind = 'attack') => sceneRenderer.vfx.addPing(x, z, kind),
    toggleFow: () => {
      sceneRenderer.fowOverlay.enabled = !sceneRenderer.fowOverlay.enabled;
    },
    selectOwnedUnits: () => {
      sim.clearSelection();
      const count = sim.getUnitCount();
      const u32 = sim.views.unitsU32;
      let selected = 0;
      for (let i = 0; i < count; i++) {
        const base = i * UNIT_STRIDE_WORDS;
        if ((u32[base + UnitWord.Flags] & UnitFlags.Alive) === 0) continue;
        const owner = (u32[base + UnitWord.MetaPacked] >>> 16) & 0xff;
        if (owner === sim.localPlayerId) {
          sim.setUnitSelectedLocal(i, true);
          selected++;
        }
      }
      sim.refreshSelectedCache();
      return selected;
    },
    issueMoveSelected: (x: number, z: number) => sim.issueMove(x, z, false, false),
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
      parallelEnabled: sim.isParallelEnabled,
      localPlayerId: sim.localPlayerId,
      localTeamId: sim.localTeamId,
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

  const loop = (now: number) => {
    const dt = Math.min((now - prevTime) * 0.001, 0.1);
    prevTime = now;

    input.update(dt);
    sim.step(dt);
    sceneRenderer.render(dt, input.formationPreview, input.buildGhost, input.rallyLine);
    hud.netRttMs = netClient.rttMs;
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

void bootstrap();
