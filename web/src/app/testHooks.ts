import * as THREE from 'three';
import { HudWord, UNIT_STRIDE_WORDS, UnitFlags, UnitWord, type BuildingKind } from '../bridge/abi';
import { DEFAULT_AI_DIFFICULTY, type BotThought } from '../bridge/aiCatalog';
import { tileHash } from '../bridge/mapLayouts';
import { pingKindToCode } from '../net/netProtocol';
import type { PingKind } from '../renderer/vfx/teamMarks';
import type { LobbyTabId } from '../ui/lobbyModal';
import { getOwnedBuildings, getOwnedUnits, getVisibleEntitiesSample } from './entitySamples';
import type { Game } from './game';
import { getHudLayoutAudit } from './hudAudit';
import { getSelectedSummary } from './selectedSummary';

declare global {
  interface Window {
    /** What the browser tests in `tools/` use to control and inspect the game. */
    __RTS__?: ReturnType<typeof createTestHooks>;
  }
}

export function createTestHooks(game: Game) {
  const {
    sim,
    netClient,
    sfx,
    sceneRenderer,
    input,
    lobby,
    hud,
    session,
    bugReports,
    perf,
    frames,
  } = game;
  const groundScratch = new THREE.Vector3();
  const screenScratch = { x: 0, y: 0 };

  const projectWorldToScreen = (x: number, y: number, z: number) => {
    const rect = game.dom.canvas.getBoundingClientRect();
    sceneRenderer.isoCamera.worldToScreen(x, y, z, rect, screenScratch);
    const visible =
      screenScratch.x >= rect.left &&
      screenScratch.x <= rect.right &&
      screenScratch.y >= rect.top &&
      screenScratch.y <= rect.bottom;
    return { x: screenScratch.x, y: screenScratch.y, visible };
  };

  const screenToWorld = (px: number, py: number) => {
    const rect = game.dom.canvas.getBoundingClientRect();
    const hit = sceneRenderer.isoCamera.screenToGround(px, py, rect, groundScratch);
    return hit ? { x: groundScratch.x, z: groundScratch.z } : null;
  };

  return {
    setZoom: (frustumHalfH: number, targetX?: number, targetZ?: number) => {
      sceneRenderer.isoCamera.setZoomImmediate(frustumHalfH, targetX, targetZ);
    },
    jumpHome: () => input.jumpToHomeBase(true),
    openLobby: (tab?: LobbyTabId | 'multiplayer') => lobby.open(tab),
    closeLobby: () => {
      const wasStartup = lobby.isStartup;
      lobby.close();
      if (wasStartup && sim.isPaused) void game.pause.setSafely(false);
    },
    canPlaceBuilding: async (gx: number, gz: number, kind: BuildingKind, teamId?: number) =>
      (await sim.placement.ask(gx, gz, kind, teamId)).valid,
    startSkirmish: (
      seed = 1337,
      playerCount = 2,
      teamCount = 2,
      botProfiles?: string[],
      mapWidth?: number,
      mapHeight?: number,
      aiDifficulty = DEFAULT_AI_DIFFICULTY,
      mapId?: string,
      allowCheats = false
    ) =>
      session.startSkirmish({
        seed,
        playerCount,
        teamCount,
        botProfiles,
        mapWidth,
        mapHeight,
        aiDifficulty,
        mapId,
        allowCheats,
      }),
    startBenchmark: (seed = 1337, unitCount = 2000) => session.startBenchmark(seed, unitCount),
    // FNV-1a over the tile grid, comparable with `crates/rts-sim/maps/cell-hashes.json`
    getTerrainHash: () => tileHash(sim.views.terrainTypes).toString(16).padStart(16, '0'),
    getAiCatalog: () => sim.getAiCatalog(),
    getActiveBotProfiles: () => sim.getActiveBotProfiles(),
    getPlayerIncome: (playerId: number) => sim.getPlayerIncome(playerId),
    getAudioTelemetry: () => sfx.getAudioTelemetry(),
    loadScenario: (name: string) => session.loadScenario(name),
    loadCheckpoint: (bytes: Uint8Array | number[]) =>
      session.loadCheckpoint(bytes instanceof Uint8Array ? bytes : Uint8Array.from(bytes)),
    saveCheckpoint: async () => {
      const b = await sim.saveCheckpoint();
      return b ? Array.from(b) : null;
    },
    saveGame: async () => {
      const b = await session.saveGame();
      return b ? Array.from(b) : null;
    },
    loadGame: (bytes: Uint8Array | number[]) =>
      session.loadGame(bytes instanceof Uint8Array ? bytes : Uint8Array.from(bytes)),
    rewind30s: () => session.rewindTicks(600),
    rewindTicks: (ticks: number) => session.rewindTicks(ticks),
    exportUiState: () => session.exportUiState(),
    isSkirmish: () => sim.isSkirmish,
    canRewind: () => sim.canRewind,
    getDecalCounts: () => ({
      craters: sceneRenderer.vfx.decals.craterCount,
      rubble: sceneRenderer.vfx.decals.rubbleCount,
    }),
    getFlareCount: () => sceneRenderer.vfx.flares.all.filter((f) => f.active).length,
    getBuildingQueues: () =>
      Array.from(sim.buildingQueues.entries(), ([buildingId, items]) => ({
        buildingId,
        items: items.map((it) => ({ ...it })),
      })),
    getBuildingRallyPoints: () =>
      Array.from(sim.buildingRallyPoints.entries(), ([buildingId, pos]) => ({
        buildingId,
        x: pos.x,
        z: pos.z,
      })),
    setBuildingRally: (buildingId: number, x: number, z: number) =>
      sim.commands.setRally(buildingId, x, z),
    queueUnit: (buildingId: number, kind: number) => sim.commands.queueUnit(buildingId, kind),
    runConsoleCommand: (input: string) => sim.runConsoleCommand(input),
    selectBuilding: (buildingId: number, additive = false) =>
      sim.selection.selectBuilding(buildingId, additive),
    setPingMode: (kind: PingKind | null) => input.setPingMode(kind),
    getActiveToolMode: () => {
      if (input.artilleryTarget.active) return input.artilleryTarget.mode;
      if (input.buildGhost.active) return 'build';
      if (input.activePingMode) return 'ping';
      if (input.drawModeActive) return 'draw';
      return 'none';
    },
    addDrawing: (coords: number[], color = 0x38bdf8) =>
      sceneRenderer.vfx.marks.addDrawing(coords, color),
    getDrawingCount: () => sceneRenderer.vfx.marks.drawings.length,
    getBotThoughtTexts: () =>
      Array.from(document.querySelectorAll('.bot-thought')).map((el) => el.textContent ?? ''),
    getHudSummary: () => ({
      credits: document.querySelector('#hud-credits')?.textContent?.trim() ?? '',
      pausedBannerVisible: !document
        .querySelector('#paused-banner')
        ?.classList.contains('hidden'),
      toastText: document.querySelector('#toast-banner')?.textContent?.trim() ?? '',
      rewindHidden:
        document.querySelector('#btn-rewind')?.classList.contains('hidden') ?? true,
      rewindDisabled:
        document.querySelector('#btn-rewind')?.hasAttribute('disabled') ?? true,
    }),
    startLocalReplay: () => {
      if (game.replay.totalKeyframes === 0) {
        game.replay.captureKeyframe(sim.views);
      }
      return session.playReplay();
    },
    bindControlGroup: (digit: number) => {
      const unitIds = sim.selection.unitIds();
      const buildingIds = [...sim.selection.buildingIds];
      const existing = input.exportControlGroups().filter((g) => g.group !== digit);
      if (unitIds.length > 0 || buildingIds.length > 0) {
        existing.push({ group: digit, unitIds, buildingIds });
      }
      input.restoreControlGroups(existing);
    },
    loadBugReportJson: (json: string) => session.loadBugReport(json),
    setPaused: (paused: boolean) => game.pause.set(paused),
    isPaused: () => sim.isPaused,
    isSkirmishPaused: () => sim.isPaused,
    getSelectedBuildingIds: () => [...sim.selection.buildingIds],
    isHelpOpen: () => hud.isHelpOpen(),
    isBugReportModalOpen: () => bugReports.isOpen,
    openBugReportModal: () => {
      void bugReports.openDialog();
    },
    getControlGroupForEntity: (entityId: number) => input.getControlGroupForEntity(entityId),
    getRenderedFrameCount: () => frames.renderedCount,
    stepTicks: (count: number) => sim.stepTicks(count),
    getPathingTelemetry: () => sim.getPathingTelemetry(),
    getMapFeatures: () => sim.getMapFeatures(),
    previewFormationSlots: async (x0: number, z0: number, x1: number, z1: number) =>
      Array.from(await sim.formationPreview.ask(x0, z0, x1, z1)),
    issueFormationLine: (x0: number, z0: number, x1: number, z1: number, shiftQueue = false) =>
      sim.commands.formationLine(x0, z0, x1, z1, shiftQueue),
    resetMotionMetrics: () => sim.resetMotionMetrics(),
    projectWorldToScreen,
    screenToWorld,
    getHudLayoutAudit: () => getHudLayoutAudit(game.dom.hudRoot),
    getSelectedSummary: () => getSelectedSummary(sim),
    getVisibleEntitiesSample: (limit?: number) => getVisibleEntitiesSample(game, limit),
    getActiveOrderLineCount: () => sceneRenderer.orderPaths.legCount,
    getSelectedOrderChains: () => sim.orders.getSelected(),
    getActiveFlyingTracerCount: () => sceneRenderer.vfx.tracers.count,
    getActiveRangeCircleCount: () => sceneRenderer.rings.weaponRangeCount,
    getActiveTankShellCount: () => sceneRenderer.projectiles.counts.tankShells,
    getActiveArtilleryShellCount: () => sceneRenderer.projectiles.counts.artilleryShells,
    getActiveSmokeShellCount: () => sceneRenderer.projectiles.counts.smokeShells,
    /** Number of tiles that are unexplored, in the shroud and visible. */
    getFowCounts: () => {
      const counts = [0, 0, 0];
      for (const state of sim.views.fowGrid) counts[state]++;
      return counts;
    },
    /** Shows the game over screen. The simulation goes on when it is resumed. */
    showGameOver: (winnerTeam: number) => {
      sim.views.hudU32[HudWord.WinningTeam] = winnerTeam;
    },
    getSmokeCloudCount: () => sim.getSmokeCloudCount(),
    getNoisePulseCount: () => sceneRenderer.vfx.noises.count,
    showNoise: (x: number, z: number, kind: number) => sceneRenderer.effects.playNoise(x, z, kind),
    showBotThought: (thought: BotThought) => hud.botThoughts.add(thought),
    getActiveRocketCount: () => sceneRenderer.projectiles.counts.rockets,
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
    issueArtilleryCall: (x: number, z: number) => {
      const ok = sim.commands.callArtillery(x, z);
      if (ok) sceneRenderer.effects.playArtilleryFlare(x, sim.sampleHeight(x, z), z, false);
      return ok;
    },
    setArtilleryMode: (enabled: boolean) => input.setArtilleryMode(enabled),
    isArtilleryModeActive: () =>
      input.artilleryTarget.active && input.artilleryTarget.mode === 'artillery',
    getArtilleryStatus: () => ({
      cooldownSec: sim.getArtilleryCooldownSec(),
      cost: sim.getArtilleryCost(),
      active: input.artilleryTarget.active && input.artilleryTarget.mode === 'artillery',
    }),
    issueSmokeCall: (x: number, z: number) => {
      const ok = sim.commands.callSmoke(x, z);
      if (ok) sceneRenderer.effects.playArtilleryFlare(x, sim.sampleHeight(x, z), z, true);
      return ok;
    },
    setSmokeMode: (enabled: boolean) => input.setSmokeMode(enabled),
    isSmokeModeActive: () =>
      input.artilleryTarget.active && input.artilleryTarget.mode === 'smoke',
    getSmokeStatus: () => ({
      cooldownSec: sim.getSmokeCooldownSec(),
      cost: sim.getSmokeCost(),
      active: input.artilleryTarget.active && input.artilleryTarget.mode === 'smoke',
      cloudCount: sim.getSmokeCloudCount(),
    }),
    getRenderedProjectiles: () => sceneRenderer.projectiles.getPositions(),
    isStartupLobbyOpen: () => lobby.visible && lobby.isStartup,
    getFps: () => hud.getDisplayedFps(),
    getRendererPerfStats: () => perf.get(),
    getDecorations: () => sceneRenderer.decorations.map(({ design, x, z }) => ({ id: design.id, x, z })),
    downloadPerfStats: () => perf.download(),
    exportBugReportJson: (description?: string, screenshotPngB64?: string) =>
      bugReports.export(description, screenshotPngB64),
    saveBugReport: (description?: string, screenshotPngB64?: string) =>
      bugReports.save(description, screenshotPngB64),
    downloadBugReport: (description?: string, screenshotPngB64?: string) =>
      bugReports.download(description, screenshotPngB64),
    uploadBugReport: (description?: string, screenshotPngB64?: string) =>
      bugReports.upload(description, screenshotPngB64),
    getAnimationTimeSec: () => sceneRenderer.getAnimationTimeSec(),
    isPausedInteractionBoostActive: () => sim.isPaused && frames.isUserActive(),
    isAudioPaused: () => sfx.isPaused(),
    isMuted: () => sfx.isMuted(),
    setMuted: (muted: boolean) => {
      sfx.setMuted(muted);
      hud.setMuteVisual(muted);
    },
    connectMultiplayer: (url: string) => lobby.openServer(url),
    /** Hosts a match against bots on the connected server and starts it at once. */
    startMultiplayerMatch: (seed = 1337, teamCount = 2, maxPlayers = 32, spectate = false) => {
      netClient.sendLobbyJson({
        type: 'create_match',
        match_name: 'Test Match',
        max_players: maxPlayers,
        commander_name: 'Commander',
        map_seed: seed,
        team_count: teamCount,
        map_size: 'medium',
      });
      if (spectate) netClient.sendLobbyJson({ type: 'spectate' });
      netClient.sendLobbyJson({ type: 'start_match' });
    },
    simulateDisconnect: () => netClient.simulateNetworkDrop(),
    disconnectMultiplayer: () => session.leaveServerMatch(),
    addPing: (x: number, z: number, kind: PingKind = 'attack') => {
      sceneRenderer.vfx.marks.addPing(x, z, kind);
      input.recordTacticalAlert(x, z);
      if (netClient.phase !== 'IN_MATCH') {
        sim.commands.mapPing(pingKindToCode(kind), x, z);
      }
    },
    getActivePingCount: () => sceneRenderer.vfx.marks.pings.length,
    getLastAlertPosition: () => input.getLastAlertPos(),
    toggleFow: () => {
      sceneRenderer.fowOverlay.enabled = !sceneRenderer.fowOverlay.enabled;
    },
    setOmniscient: (enabled: boolean) => {
      sceneRenderer.omniscientView = enabled;
    },
    selectOwnedUnits: () => {
      sim.selection.clear();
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
          sim.selection.setUnit(i, true);
          selected++;
        }
      }
      sim.selection.refresh();
      return selected;
    },
    issueMoveSelected: (x: number, z: number) => {
      sim.commands.move(x, z, false);
      sceneRenderer.vfx.ripples.spawn(x, z, false);
    },
    issueBuildOrder: (kind: BuildingKind, x: number, z: number) =>
      sim.commands.build(kind, x, z, false),
    getOwnedUnits: () => getOwnedUnits(sim),
    getOwnedBuildings: () => getOwnedBuildings(sim),
    getStatus: () => ({
      crossOriginIsolated: globalThis.crossOriginIsolated === true,
      sharedArrayBuffer: sim.isSharedArrayBufferActive,
      linearMemoryShared: sim.isLinearMemoryShared,
      dataSource: sim.dataSource,
      isBenchmark: session.isBenchmark,
      isPaused: sim.isPaused,
      parallelEnabled: sim.isParallelEnabled,
      localPlayerId: sim.localPlayerId,
      localTeamId: sim.localTeamId,
      mapWidth: sim.getMapWidth(),
      mapHeight: sim.getMapHeight(),
      unitCount: sim.getUnitCount(),
      buildingCount: sim.getBuildingCount(),
      scrapCount: sim.getScrapCount(),
      ownedUnitCount: getOwnedUnits(sim).length,
      ownedBuildingCount: getOwnedBuildings(sim).length,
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
}
