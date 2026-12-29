import { DEFAULT_AI_DIFFICULTY, DEFAULT_AI_PROFILE_ID } from '../bridge/aiCatalog';
import { tileHash } from '../bridge/mapLayouts';
import type { SimBridge } from '../bridge/simBridge';
import { clearMpSession } from '../net/mpSessionStorage';
import type { NetClientCallbacks } from '../net/netClient';
import { showLoadFailure } from '../ui/loadFailure';
import { MatchLoadingCover } from '../ui/matchLoading';
import type { Game } from './game';
import {
  ClientRewindHistory,
  SAVED_UI_STATE_VERSION,
  type SavedUiState,
} from './savedUiState';

const SIM_TICK_HZ = 20;

function formatMatchClock(tick: number): string {
  const totalSec = Math.max(0, Math.floor(tick / SIM_TICK_HZ));
  const mins = Math.floor(totalSec / 60);
  const secs = totalSec % 60;
  return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
}

type MatchStart = Parameters<NonNullable<NetClientCallbacks['onMatchStart']>>[0];

export interface SkirmishSetup {
  seed: number;
  playerCount: number;
  teamCount: number;
  /** One for each AI player, or the default AI for all. */
  botProfiles?: readonly string[];
  mapWidth?: number;
  mapHeight?: number;
  aiDifficulty?: number;
  mapId?: string;
  /** Encoded map layout of this seed, if it has been made already. */
  layout?: Uint8Array;
  allowCheats?: boolean;
}

/** Starts the match that stands still behind the lobby: a 1v1 skirmish against an AI. */
export function initMenuBackdrop(sim: SimBridge): Promise<void> {
  return sim.init(1337, 0, 2, 2, [DEFAULT_AI_PROFILE_ID]);
}

/** What a bug report file says about how the match looked. */
interface BugReportView {
  local_player_id?: number;
  local_team_id?: number;
  client_meta?: {
    camera?: { targetX?: number; targetZ?: number; frustumHalfH?: number };
    ui?: { fowEnabled?: boolean; omniscientView?: boolean };
  };
}

/**
 * Switches between matches: skirmishes, the benchmark, scenarios, saved states, replays and
 * matches on a server. Whatever has to be reset between two matches is reset here.
 */
export class MatchSession {
  /** The current match is the benchmark's battle. */
  public isBenchmark = false;
  /** What a rematch repeats, on another map. */
  private lastSkirmish: Omit<SkirmishSetup, 'seed' | 'layout'> = { playerCount: 2, teamCount: 2 };
  /** Map seed of the current match on a server, or -1. */
  private serverMapSeed = -1;
  /** Map layout of the current match on a server, or empty. */
  private serverMapId = '';
  /** Hash of the terrain of the current match on a server. */
  private serverTileHash = 0n;
  /** Changes at every start of a match on a server, so that a slow one can tell it is outdated. */
  private serverMatchVersion = 0;
  private pausedForGameOver = false;
  private restoring = false;
  private readonly clientRewindHistory = new ClientRewindHistory();
  private readonly loadingCover: MatchLoadingCover;

  constructor(private readonly game: Game) {
    this.loadingCover = new MatchLoadingCover(game.dom.appRoot);
  }

  // --- Local matches ---

  public startSkirmish(setup: SkirmishSetup): Promise<void> {
    return this.startWhenShown(() => this.loadSkirmish(setup));
  }

  private async loadSkirmish(setup: SkirmishSetup): Promise<void> {
    const { sim, lobby, sceneRenderer, skirmishReplays } = this.game;
    const { seed, layout, ...rest } = setup;
    this.lastSkirmish = rest;
    await this.teardownActiveMatch({ shareReplay: true, closeLobby: true });
    sim.localPlayerId = 0;
    sim.localTeamId = 0;
    this.setOmniscient(false);
    await this.startSim(
      seed,
      0,
      setup.playerCount,
      setup.teamCount,
      setup.botProfiles,
      setup.mapWidth,
      setup.mapHeight,
      setup.aiDifficulty ?? DEFAULT_AI_DIFFICULTY,
      setup.mapId,
      layout,
      setup.allowCheats
    );
    skirmishReplays.expect();
    await this.game.pause.set(true);
    lobby.setAiCatalog(sim.getAiCatalog());
    sceneRenderer.rebuildTerrain();
    this.lookAtHomeBase();
    this.seedClientRewindAnchor();
  }

  /** Runs `load`, which leaves the new match paused, and resumes it when the player can see it. */
  private async startWhenShown<T>(load: () => Promise<T>): Promise<T> {
    const { pause, frames } = this.game;
    const result = await this.loadingCover.during(async () => {
      const loaded = await load();
      frames.drawSoon();
      return loaded;
    });
    // `false` says that nothing was loaded. If another match is loading, that one resumes.
    if (result !== false && !this.loadingCover.isShown) await pause.set(false);
    return result;
  }

  /** Starts another match with the last skirmish's settings on a new map. */
  public rematch(): Promise<void> {
    return this.startSkirmish({
      ...this.lastSkirmish,
      seed: Math.floor(Math.random() * 99999) + 1,
    });
  }

  /** Two armies with `unitCount` units in all fight each other, without bots or fog. */
  public startBenchmark(seed: number, unitCount: number): Promise<void> {
    return this.startWhenShown(() => this.loadBenchmark(seed, unitCount));
  }

  private async loadBenchmark(seed: number, unitCount: number): Promise<void> {
    const { sim, sceneRenderer } = this.game;
    await this.teardownActiveMatch({ shareReplay: true, closeLobby: true });
    sim.localPlayerId = 0;
    sim.localTeamId = 0;
    this.isBenchmark = true;
    this.setOmniscient(true);
    await this.startSim(seed, unitCount);
    await this.game.pause.set(true);
    sceneRenderer.rebuildTerrain();
    sceneRenderer.isoCamera.setZoomImmediate(
      22,
      sim.getMapWidth() * 0.5,
      sim.getMapHeight() * 0.45
    );
  }

  public loadScenario(name: string): Promise<boolean> {
    return this.startWhenShown(() => this.showScenario(name));
  }

  private async showScenario(name: string): Promise<boolean> {
    const { sim, input, sceneRenderer, hud } = this.game;
    await this.teardownActiveMatch({ shareReplay: true, closeLobby: true });
    if (!(await this.tryLoad(() => sim.loadScenario(name)))) return false;
    await this.game.pause.set(true);
    this.setOmniscient(name === 'strategic_zoom_32p');
    sceneRenderer.rebuildTerrain();
    if (name === 'strategic_zoom_32p') {
      sceneRenderer.isoCamera.setZoomImmediate(142, 128, 128);
    } else if (name === 'bridge_pathing' || name === 'infantry_bridge') {
      sceneRenderer.isoCamera.setZoomImmediate(24, 128, 128);
    } else if (name === 'terrain_mechanics') {
      sceneRenderer.isoCamera.setZoomImmediate(56, 118, 142);
    } else {
      input.jumpToHomeBase(true);
    }
    hud.showToast(`Loaded scenario: ${name}`, 'info');
    return true;
  }

  public loadCheckpoint(bytes: Uint8Array): Promise<boolean> {
    return this.startWhenShown(() => this.showCheckpoint(bytes));
  }

  private async showCheckpoint(bytes: Uint8Array): Promise<boolean> {
    const { sim, input, sceneRenderer, hud } = this.game;
    await this.teardownActiveMatch({ shareReplay: true, closeLobby: true });
    if (!(await this.tryLoad(() => sim.loadCheckpoint(bytes)))) return false;
    await this.game.pause.set(true);
    this.setOmniscient(false);
    sceneRenderer.rebuildTerrain();
    input.jumpToHomeBase(true);
    hud.showToast('Loaded .oastate replay checkpoint', 'info');
    return true;
  }

  /** Restores the match, the player and the camera. Doesn't pause or resume. */
  public loadBugReport(json: string): Promise<boolean> {
    return this.loadingCover.during(() => this.showBugReport(json));
  }

  public exportUiState(): SavedUiState {
    const { sceneRenderer, input, sim, hud } = this.game;
    const cam = sceneRenderer.isoCamera;
    return {
      version: SAVED_UI_STATE_VERSION,
      camera: {
        targetX: cam.targetX,
        targetZ: cam.targetZ,
        frustumHalfH: cam.frustumHalfH,
      },
      controlGroups: input.exportControlGroups(),
      lastAlertPos: input.getLastAlertPos(),
      formationMemory: sim.commands.formationMemory.exportState(),
      botThoughts: hud.botThoughts.exportState(),
      visuals: sceneRenderer.exportVisualState(),
    };
  }

  public async saveGame(): Promise<Uint8Array | null> {
    const { sim } = this.game;
    if (!sim.hasLocalSim) return null;
    return sim.saveGame(JSON.stringify(this.exportUiState()));
  }

  public get isRestoring(): boolean {
    return this.restoring;
  }

  public async loadGame(bytes: Uint8Array): Promise<boolean> {
    if (this.restoring) return false;
    this.restoring = true;
    try {
      const { sim, input, sceneRenderer, hud, sfx, frames } = this.game;
      const hadLocalSim = sim.hasLocalSim;
      if (!hadLocalSim) {
        await sim.init(1337, 0, 2, 2);
      }
      let loaded: { uiStateJson: string; simUiSync: import('../bridge/simBridge').SimUiSync } | null;
      try {
        loaded = await sim.loadGame(bytes);
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        hud.showToast(`Failed to load save: ${msg}`, 'warn');
        return false;
      }
      if (!loaded) {
        hud.showToast('Failed to load save: simulation unavailable', 'warn');
        return false;
      }

      await this.teardownActiveMatch({ shareReplay: true, closeLobby: true });
      sfx.stopWorldVoices();
      input.resetTransientState();

      let ui: Partial<SavedUiState> | null = null;
      if (loaded.uiStateJson) {
        try {
          ui = JSON.parse(loaded.uiStateJson) as Partial<SavedUiState>;
        } catch {
          ui = null;
        }
      }

      const targetPaused = loaded.simUiSync.paused;
      if (!targetPaused) {
        await sim.setPaused(true);
      }

      this.isBenchmark = false;
      this.pausedForGameOver = false;
      sceneRenderer.rebuildTerrain();
      if (
        ui?.camera &&
        typeof ui.camera.frustumHalfH === 'number' &&
        typeof ui.camera.targetX === 'number' &&
        typeof ui.camera.targetZ === 'number'
      ) {
        sceneRenderer.isoCamera.setZoomImmediate(
          ui.camera.frustumHalfH,
          ui.camera.targetX,
          ui.camera.targetZ
        );
      } else {
        input.jumpToHomeBase(true);
      }

      input.restoreControlGroups(ui?.controlGroups);
      input.setLastAlertPos(ui?.lastAlertPos);
      sim.commands.formationMemory.restoreState(ui?.formationMemory);
      hud.botThoughts.restoreState(ui?.botThoughts);
      this.game.replay.truncateAfterTick(loaded.simUiSync.tick);
      sceneRenderer.syncAfterRestore(loaded.simUiSync, ui?.visuals, {
        isRewind: false,
        targetTick: loaded.simUiSync.tick,
      });
      this.seedClientRewindAnchor();
      if (!targetPaused) {
        await sim.setPaused(false);
      }
      sfx.setPaused(targetPaused);
      frames.syncAfterRestore();
      hud.forceRefresh();
      return true;
    } finally {
      this.restoring = false;
    }
  }

  public async rewindTicks(ticksBack = 600): Promise<boolean> {
    if (this.restoring) return false;
    const { sim, input, sceneRenderer, hud, sfx, frames, replay } = this.game;
    if (!sim.isSkirmish || !sim.hasLocalSim || !sim.isPlaying) return false;
    this.restoring = true;
    try {
      const beforeTick = sim.getTick();
      sfx.stopWorldVoices();
      input.resetTransientState();
      const sync = await sim.rewindTicks(ticksBack, true);
      if (!sync) return false;

      const targetTick = sync.tick;
      const clientSnap = this.clientRewindHistory.bestAtOrBefore(targetTick);
      if (clientSnap) {
        input.restoreControlGroups(clientSnap.controlGroups);
        input.setLastAlertPos(clientSnap.lastAlertPos);
        sim.commands.formationMemory.restoreState(clientSnap.formationMemory);
        hud.botThoughts.restoreState(clientSnap.botThoughts);
      } else {
        input.clearControlGroups();
        sim.commands.formationMemory.clear();
        hud.botThoughts.truncateAfterTick(targetTick);
      }
      this.clientRewindHistory.truncateAfter(targetTick);
      replay.truncateAfterTick(targetTick);
      this.pausedForGameOver = false;

      sceneRenderer.syncAfterRestore(sync, undefined, { isRewind: true, targetTick });
      sfx.setPaused(true);
      sfx.playUi('rewind');

      const clock = formatMatchClock(targetTick);
      const jumpedSec = Math.round(Math.max(0, beforeTick - targetTick) / SIM_TICK_HZ);
      const label =
        targetTick === 0
          ? `Rewound to start → ${clock} (Paused · press P to resume)`
          : `Rewound ${jumpedSec}s → ${clock} (Paused · press P to resume)`;
      hud.showToast(label, 'info');
      frames.syncAfterRestore();
      hud.forceRefresh();
      return true;
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      hud.showToast(`Rewind failed: ${msg}`, 'warn');
      return false;
    } finally {
      this.restoring = false;
    }
  }

  public recordClientRewindPoint(): void {
    const { sim } = this.game;
    if (!sim.isSkirmish || !sim.hasLocalSim || sim.isPaused) return;
    const bucketTick = this.clientRewindHistory.nextCaptureTick(sim.getTick());
    if (bucketTick === null) return;
    this.clientRewindHistory.push(this.captureClientRewindEntry(bucketTick));
  }

  private captureClientRewindEntry(tick: number) {
    const { input, sim, hud } = this.game;
    return {
      tick,
      controlGroups: input.exportControlGroups(),
      lastAlertPos: input.getLastAlertPos(),
      formationMemory: sim.commands.formationMemory.exportState(),
      botThoughts: hud.botThoughts.exportState(),
    };
  }

  private seedClientRewindAnchor(): void {
    const { sim } = this.game;
    if (sim.isSkirmish && sim.hasLocalSim) {
      this.clientRewindHistory.seedAnchor(this.captureClientRewindEntry(sim.getTick()));
    } else {
      this.clientRewindHistory.clear();
    }
  }

  private async showBugReport(json: string): Promise<boolean> {
    const { sim, input, sceneRenderer } = this.game;
    await this.teardownActiveMatch({ shareReplay: true, closeLobby: true });
    if (!(await sim.loadBugReportState(json))) return false;

    let view: BugReportView | null;
    try {
      view = JSON.parse(json) as BugReportView | null;
    } catch {
      view = null;
    }
    if (typeof view?.local_player_id === 'number') sim.localPlayerId = view.local_player_id;
    if (typeof view?.local_team_id === 'number') sim.localTeamId = view.local_team_id;
    sceneRenderer.omniscientView = Boolean(view?.client_meta?.ui?.omniscientView ?? false);
    sceneRenderer.fowOverlay.enabled = view?.client_meta?.ui?.fowEnabled ?? true;
    sceneRenderer.rebuildTerrain();
    const cam = view?.client_meta?.camera;
    if (
      typeof cam?.frustumHalfH === 'number' &&
      typeof cam.targetX === 'number' &&
      typeof cam.targetZ === 'number'
    ) {
      sceneRenderer.isoCamera.setZoomImmediate(cam.frustumHalfH, cam.targetX, cam.targetZ);
    } else {
      input.jumpToHomeBase(true);
    }
    this.seedClientRewindAnchor();
    this.game.frames.drawSoon();
    return true;
  }

  public async playReplay(): Promise<void> {
    const { sim, replay, sceneRenderer } = this.game;
    await this.teardownActiveMatch({ shareReplay: true, closeLobby: true });
    replay.playing = true;
    sceneRenderer.omniscientView = true;
    sim.attachExternalMode('REPLAY', replay.views, null, (dt) => replay.step(dt));
    void this.game.pause.setSafely(false);
    sceneRenderer.rebuildTerrain();
  }

  /** Starts a local simulation. Nothing is playable without it, so a failure covers the page. */
  private async startSim(...args: Parameters<SimBridge['init']>): Promise<void> {
    await this.orShowLoadFailure(this.game.sim.init(...args));
  }

  public lookAtHomeBase(): void {
    this.game.input.jumpToHomeBase(true);
    this.game.input.selectStartingEngineer();
  }

  // --- Matches on a server ---

  /** The server started a match, or the connection to the current one is back. */
  public joinServerMatch(start: MatchStart): void {
    const { sim, netClient, lobby, sceneRenderer, hud } = this.game;
    const version = ++this.serverMatchVersion;
    // The local simulation answers in order, so this comes before it makes the map.
    void this.game.skirmishReplays.share();
    const isReconnect =
      sim.dataSource === (start.isSpectator ? 'SPECTATOR' : 'MULTIPLAYER') &&
      sim.views === netClient.views &&
      this.serverMapSeed === Number(start.mapSeed) &&
      this.serverMapId === start.mapId &&
      this.serverTileHash === start.tileHash &&
      sim.getMapWidth() === start.mapWidth &&
      sim.getMapHeight() === start.mapHeight &&
      !lobby.visible;

    sim.localPlayerId = start.localPlayerId;
    sim.localTeamId = start.localTeamId;
    sim.telemetry.winnerTeam = null;
    this.pausedForGameOver = false;
    sceneRenderer.omniscientView = start.isSpectator;
    void this.game.pause.setSafely(false);
    this.serverMapSeed = Number(start.mapSeed);
    this.serverMapId = start.mapId;
    this.serverTileHash = start.tileHash;
    lobby.handleLobbyLeft();
    if (lobby.visible) lobby.close();

    if (isReconnect) {
      // The terrain and the camera are still right.
      sceneRenderer.discardAccumulatedVfx();
      hud.showToast('Reconnected to match', 'info');
      return;
    }
    hud.botThoughts.clear();
    void this.loadingCover.during(() =>
      this.showServerMatch(
        start,
        () => version === this.serverMatchVersion && netClient.phase === 'IN_MATCH'
      )
    );
  }

  private async showServerMatch(start: MatchStart, isCurrent: () => boolean): Promise<void> {
    const { sim, netClient, sceneRenderer, hud } = this.game;
    const terrainReady = await this.orShowLoadFailure(
      sim.prepareMultiplayerTerrain(
        netClient.views,
        Number(start.mapSeed),
        start.mapWidth,
        start.mapHeight,
        start.teamCount,
        start.mapId,
        start.layout
      )
    );
    if (!isCurrent()) return;
    if (!terrainReady || tileHash(netClient.views.terrainTypes) !== start.tileHash) {
      console.error('Terrain differs from the server', start.mapId, start.mapSeed);
      hud.showToast('This map differs from the server’s map. Reload the page to update.', 'error');
    }

    // The first snapshot may have arrived before the terrain.
    netClient.showFlattenedCrops();

    sim.multiplayerTeams = start.players.filter((p) => !p.isSpectator).map((p) => p.teamId);
    sim.attachExternalMode(
      start.isSpectator ? 'SPECTATOR' : 'MULTIPLAYER',
      netClient.views,
      start.isSpectator ? null : netClient,
      (dt) => netClient.stepInterpolation(dt)
    );
    // The local simulation set these to its own player while it generated the terrain.
    sim.localPlayerId = start.localPlayerId;
    sim.localTeamId = start.localTeamId;
    netClient.stepInterpolation(0);
    sceneRenderer.rebuildTerrain();
    if (start.isSpectator) return;
    this.lookAtHomeBase();
    // Again, in case the first snapshot had not arrived yet.
    window.setTimeout(() => {
      if (isCurrent()) this.lookAtHomeBase();
    }, 220);
  }

  /** The user gave up on the match, or starts another one. */
  public leaveServerMatch(): void {
    this.game.netClient.disconnect(true);
    this.forgetServerMatch();
  }

  /** The server says that the match is over, or that the user can't return to it. */
  public forgetServerMatch(): void {
    this.forgetSavedSession();
    this.serverMapSeed = -1;
    this.serverMapId = '';
  }

  /** Stops offering to rejoin the last match. */
  public forgetSavedSession(): void {
    clearMpSession();
    this.game.lobby.setSavedSession(null);
  }

  public endServerMatch(winnerTeam: number): void {
    this.game.sim.telemetry.winnerTeam = winnerTeam;
    this.forgetServerMatch();
    this.pausedForGameOver = true;
    void this.game.pause.setSafely(true);
  }

  // --- Shared ---

  /**
   * Gives up the current match and goes back to the lobby. A match on a server goes on without the
   * user, who can rejoin it from there.
   */
  public async leaveToLobby(): Promise<void> {
    const { sim, netClient, sceneRenderer, lobby, input } = this.game;
    const isOnServer =
      sim.dataSource === 'MULTIPLAYER' ||
      sim.dataSource === 'SPECTATOR' ||
      netClient.phase === 'IN_MATCH';
    if (isOnServer) {
      netClient.disconnect(true);
      this.serverMatchVersion++;
      this.serverMapSeed = -1;
      this.serverMapId = '';
    }
    await this.teardownActiveMatch({ shareReplay: true, closeLobby: false });
    sim.localPlayerId = 0;
    sim.localTeamId = 0;
    this.setOmniscient(false);
    await this.loadingCover.during(async () => {
      await this.orShowLoadFailure(initMenuBackdrop(sim));
      await this.game.pause.set(true);
      sceneRenderer.rebuildTerrain();
      input.jumpToHomeBase(true);
    });
    lobby.openStartup(isOnServer ? 'join' : lobby.currentTab);
  }

  /** Pauses once when the match is won or lost; the user can resume. Call every frame. */
  public pauseIfGameOver(): void {
    const { sim, pause } = this.game;
    if (sim.telemetry.winnerTeam === null) {
      this.pausedForGameOver = false;
    } else if (!this.pausedForGameOver) {
      this.pausedForGameOver = true;
      void this.game.skirmishReplays.share();
      if (!sim.isPaused) void pause.setSafely(true);
    }
  }

  /** Single owner of match teardown so every transition clears lobby, server, replay, and UI state. */
  private async teardownActiveMatch(opts: {
    shareReplay?: boolean;
    closeLobby?: boolean;
  } = {}): Promise<void> {
    if (opts.shareReplay) {
      await this.game.skirmishReplays.share();
    }
    if (opts.closeLobby) {
      this.game.lobby.close();
    }
    this.leaveServerMatch();
    this.resetMatchState();
  }

  private resetMatchState(): void {
    this.isBenchmark = false;
    this.game.replay.playing = false;
    this.game.sim.telemetry.winnerTeam = null;
    this.pausedForGameOver = false;
    this.clientRewindHistory.clear();
    this.game.input.clearControlGroups();
    this.game.hud.botThoughts.clear();
  }

  private setOmniscient(omniscient: boolean): void {
    this.game.sceneRenderer.omniscientView = omniscient;
    this.game.sceneRenderer.fowOverlay.enabled = !omniscient;
  }

  private async orShowLoadFailure<T>(loading: Promise<T>): Promise<T> {
    try {
      return await loading;
    } catch (err) {
      showLoadFailure(this.game.dom.appRoot, err);
      throw err;
    }
  }

  /** Loads a scenario or checkpoint; on failure tells the player and reopens the lobby. */
  private async tryLoad(load: () => Promise<boolean>): Promise<boolean> {
    const { sim, hud, lobby } = this.game;
    let reason = 'the WebAssembly simulation is not available';
    try {
      // Multiplayer and replays shut the local simulation down.
      if (!sim.hasLocalSim) await sim.init(1337, 0, 2, 2);
      if (await load()) return true;
    } catch (err) {
      reason = err instanceof Error ? err.message : String(err);
    }
    hud.showToast(`Could not load: ${reason}`, 'warn');
    lobby.open('replay');
    return false;
  }
}
