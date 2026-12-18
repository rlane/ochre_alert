import './styles.css';
import { SimBridge } from './bridge/simBridge';
import { InputController } from './input/inputController';
import { NetClient } from './net/netClient';
import { ReplayPlayer } from './net/replayPlayer';
import { SceneRenderer } from './renderer/sceneRenderer';
import type { PingKind } from './renderer/vfxLayer';
import { HudOverlay } from './ui/hud';
import { LobbyModal } from './ui/lobbyModal';

declare global {
  interface Window {
    __RTS__?: {
      setZoom: (frustumHalfH: number, targetX?: number, targetZ?: number) => void;
      openLobby: (tab?: 'skirmish' | 'multiplayer' | 'replay') => void;
      closeLobby: () => void;
      connectMultiplayer: (url: string, name?: string, team?: number, spectator?: boolean) => void;
      startMultiplayerMatch: (seed?: number, teamCount?: number, aiBackfill?: boolean) => void;
      simulateDisconnect: () => void;
      disconnectMultiplayer: () => void;
      addPing: (x: number, z: number, kind?: PingKind) => void;
      toggleFow: () => void;
      getStatus: () => {
        crossOriginIsolated: boolean;
        sharedArrayBuffer: boolean;
        linearMemoryShared: boolean;
        dataSource: string;
        parallelEnabled: boolean;
        unitCount: number;
        buildingCount: number;
        scrapCount: number;
        zoomMode: string;
        frustumHalfH: number;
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

  const sim = new SimBridge();
  await sim.init(1337, 2000);

  const replay = new ReplayPlayer();
  const sceneRenderer = new SceneRenderer(canvas, sim);

  let hud: HudOverlay;
  let lobbyModal: LobbyModal;

  const netClient = new NetClient({
    onPhaseChange: (phase, detail) => {
      lobbyModal.updateConnectionStatus(phase, detail);
      hud.setConnectionBanner(phase, detail);
    },
    onLobbyState: (lobby) => {
      lobbyModal.updateLobbyRoster(lobby);
    },
    onMatchStart: (start) => {
      // Preserve deterministic terrain heights/types before detaching local WASM sim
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

  const input = new InputController(canvas, boxEl, sceneRenderer.isoCamera, sim, {
    onTeamPing: (x, z, kind) => {
      sceneRenderer.vfx.addPing(x, z, kind);
      netClient.sendTeamPing(x, z, kind);
    },
    onTeamDrawStroke: (coords) => {
      sceneRenderer.vfx.addDrawStroke(coords, sim.localTeamId === 0 ? 0x52c4ff : 0xff6b6b);
      netClient.sendTeamDrawStroke(coords);
    },
  });

  const startSkirmish = async (seed: number, unitCount: number, teamCount = 2) => {
    netClient.disconnect(true);
    sim.telemetry.winnerTeam = null;
    sceneRenderer.omniscientView = false;
    if (unitCount <= 120) {
      await sim.init(seed, 0, teamCount * 2, teamCount);
    } else {
      await sim.init(seed, unitCount);
    }
    sceneRenderer.rebuildTerrain();
  };

  lobbyModal = new LobbyModal(appRoot, {
    onStartSkirmish: (seed, unitCount, teamCount) => {
      void startSkirmish(seed, unitCount, teamCount);
    },
    onConnectMultiplayer: (url, name, team, spectator) => {
      netClient.connect(url, name, team, spectator);
    },
    onDisconnectMultiplayer: () => {
      netClient.disconnect(true);
      void startSkirmish(1337, 2000);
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
      void startSkirmish(1337, 2000);
    },
    onRematch: () => {
      void startSkirmish(Math.floor(Math.random() * 99999) + 1, 2000);
    },
  });

  // Expose diagnostic & automated verification hooks
  window.__RTS__ = {
    setZoom: (frustumHalfH: number, targetX?: number, targetZ?: number) => {
      sceneRenderer.isoCamera.setZoomImmediate(frustumHalfH, targetX, targetZ);
    },
    openLobby: (tab) => lobbyModal.open(tab),
    closeLobby: () => lobbyModal.close(),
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
    getStatus: () => ({
      crossOriginIsolated: globalThis.crossOriginIsolated === true,
      sharedArrayBuffer: sim.isSharedArrayBufferActive,
      linearMemoryShared: sim.isLinearMemoryShared,
      dataSource: sim.dataSource,
      parallelEnabled: sim.isParallelEnabled,
      unitCount: sim.getUnitCount(),
      buildingCount: sim.getBuildingCount(),
      scrapCount: sim.getScrapCount(),
      zoomMode: sceneRenderer.isoCamera.getZoomMode(),
      frustumHalfH: sceneRenderer.isoCamera.frustumHalfH,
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

    // Periodically buffer keyframes for instant local replay scrubbing
    if (sim.dataSource !== 'REPLAY' && now - lastKeyframeCapture >= 250) {
      lastKeyframeCapture = now;
      replay.captureKeyframe(sim.views);
    }

    // Periodically report camera frustum interest in multiplayer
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
