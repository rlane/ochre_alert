import { getRecentClientErrors } from '../bridge/clientDiagnostics';
import { NET_PROTOCOL_VERSION } from '../net/netProtocol';
import {
  getDefaultGameServerHost,
  isSameOriginServerPage,
  resolveBugReportUploadTarget,
  type BugReportUploadTarget,
} from '../net/serverUrl';
import { BugReportModal } from '../ui/bugReportModal';
import { downloadJson } from './files';
import type { Game } from './game';
import { getSelectedSummary } from './selectedSummary';

const PNG_DATA_URL_PREFIX = 'data:image/png;base64,';
const UPLOAD_TIMEOUT_MS = 25_000;

export interface BugReportUploadResult {
  ok: boolean;
  id?: string;
  filename?: string;
  enriched?: boolean;
  error?: string;
}

/** Makes, uploads, downloads and loads bug reports (`.oabug.json`), and runs the dialog for them. */
export class BugReports {
  private readonly modal: BugReportModal;
  private opening = false;
  // How things were before the dialog opened.
  private wasPaused = false;
  private wasReplayPlaying = false;
  private screenshotB64 = '';

  constructor(private readonly game: Game) {
    this.modal = new BugReportModal(game.dom.appRoot, {
      onUpload: async (description, signal) => {
        const res = await this.upload(description, this.screenshotB64, signal);
        if (!res.ok) return { ok: false, error: res.error };
        await this.resumeAfterDialog();
        return { ok: true };
      },
      onDownload: async (description) => {
        const filename = await this.download(description, this.screenshotB64);
        if (!filename) return { ok: false, error: 'Failed to export bug report locally.' };
        await this.resumeAfterDialog();
        return { ok: true };
      },
      onCancel: () => void this.resumeAfterDialog(),
    });
  }

  public get isOpen(): boolean {
    return this.modal.isOpen;
  }

  public getUploadTarget(): BugReportUploadTarget {
    return resolveBugReportUploadTarget({
      envUrl: import.meta.env.VITE_BUG_REPORT_URL,
      isDev: Boolean(import.meta.env.DEV),
      locationOrigin: window.location.origin,
      locationHostname: window.location.hostname,
      isOnMatchServer: this.isOnServer(),
      activeServerUrl: this.game.netClient.serverUrl,
      configuredServerHost: this.game.lobby.getServerHost(),
      defaultServerHost: getDefaultGameServerHost(),
      isSameOriginServer: isSameOriginServerPage(),
    });
  }

  public async openDialog(): Promise<void> {
    if (this.modal.isOpen || this.opening) return;
    this.opening = true;
    const { sim, replay, input, pause } = this.game;
    try {
      // Pause first, so that the dialog, the screenshot and the saved state show the same tick.
      this.wasPaused = sim.isPaused;
      this.wasReplayPlaying = replay.playing;
      input.clearHeldKeys();
      if (sim.dataSource === 'REPLAY') {
        replay.playing = false;
      } else if (!this.isOnServer() && !this.wasPaused) {
        await pause.setSafely(true);
      }

      // The dialog would be in the way of a later screenshot.
      const shot = this.takeScreenshot();
      this.screenshotB64 = shot.base64;
      const target = this.getUploadTarget();
      this.modal.open({
        tick: sim.getTick(),
        modeLabel: this.modeLabel(),
        isMultiplayer: this.isOnServer(),
        screenshotDataUrl: shot.dataUrl,
        uploadTargetLabel: target.label,
      });
    } finally {
      this.opening = false;
    }
  }

  private async resumeAfterDialog(): Promise<void> {
    const { sim, replay, pause } = this.game;
    this.screenshotB64 = '';
    if (sim.dataSource === 'REPLAY') {
      if (this.wasReplayPlaying) replay.playing = true;
    } else if (!this.isOnServer() && !this.wasPaused && sim.isPaused) {
      await pause.setSafely(false);
    }
  }

  /** Uploads a report to the resolved server endpoint (game server or local dev middleware). */
  public async upload(
    description = '',
    screenshotPngB64?: string,
    signal?: AbortSignal
  ): Promise<BugReportUploadResult> {
    const { sim, netClient, hud } = this.game;
    const target = this.getUploadTarget();
    let json: string;
    try {
      json = await this.export(description, screenshotPngB64);
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Bug report export failed';
      hud.showToast(msg, 'error');
      return { ok: false, error: msg };
    }

    const tick = sim.getTick();
    const { body, gzip } = await maybeGzipJson(json);
    const headers: Record<string, string> = {
      'Content-Type': 'application/json',
    };
    if (gzip) {
      headers['Content-Encoding'] = 'gzip';
    }
    if (
      target.isConnectedMatchServer &&
      netClient.activeMatchId > 0 &&
      netClient.reconnectToken !== 0n
    ) {
      headers['X-OA-Match-Id'] = String(netClient.activeMatchId);
      headers['X-OA-Reconnect-Token'] = netClient.reconnectToken.toString();
    }

    const controller = new AbortController();
    let timedOut = false;
    const timer = window.setTimeout(() => {
      timedOut = true;
      controller.abort();
    }, UPLOAD_TIMEOUT_MS);
    const onExternalAbort = () => controller.abort();
    if (signal) {
      if (signal.aborted) {
        window.clearTimeout(timer);
        return { ok: false, error: 'Upload cancelled' };
      }
      signal.addEventListener('abort', onExternalAbort, { once: true });
    }

    try {
      const response = await fetch(target.url, {
        method: 'POST',
        credentials: 'omit',
        headers,
        body: body as BodyInit,
        signal: controller.signal,
      });

      const responseText = await response.text();
      let payload: Record<string, unknown> | null = null;
      if (responseText) {
        try {
          const parsed: unknown = JSON.parse(responseText);
          if (parsed && typeof parsed === 'object' && !Array.isArray(parsed)) {
            payload = parsed as Record<string, unknown>;
          }
        } catch {
          payload = null;
        }
      }

      if (!response.ok) {
        const serverMsg =
          payload && typeof payload.error === 'string' && payload.error.trim()
            ? payload.error.trim()
            : `HTTP ${response.status}`;
        return { ok: false, error: `Upload failed (${serverMsg})` };
      }

      const id = typeof payload?.id === 'string' ? payload.id : 'saved';
      const filename = typeof payload?.filename === 'string' ? payload.filename : undefined;
      const enriched = Boolean(payload?.enriched_server_state);
      console.info(
        `[bug-report] Uploaded #${id}${filename ? ` (${filename})` : ''} to ${target.label}${enriched ? ' [server-enriched]' : ''}`
      );
      hud.showToast(`Uploaded bug report #${id} (tick ${tick})`, 'info');
      return { ok: true, id, filename, enriched };
    } catch (err) {
      if (signal?.aborted) {
        return { ok: false, error: 'Upload cancelled' };
      }
      if (timedOut) {
        return { ok: false, error: `Upload timed out connecting to ${target.label}` };
      }
      const detail = err instanceof Error ? err.message : String(err);
      return {
        ok: false,
        error: `Could not reach ${target.label}${detail ? ` (${detail})` : ''}`,
      };
    } finally {
      window.clearTimeout(timer);
      if (signal) {
        signal.removeEventListener('abort', onExternalAbort);
      }
    }
  }

  /** Downloads a report locally and returns its filename, or null if that failed. */
  public async download(description = '', screenshotPngB64?: string): Promise<string | null> {
    const { sim, hud } = this.game;
    try {
      const json = await this.export(description, screenshotPngB64);
      const tick = sim.getTick();
      const time = new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19);
      const filename = `ochre-alert-bugreport-tick-${tick}-${time}.oabug.json`;
      downloadJson(filename, json);
      hud.showToast(`Downloaded bug report (tick ${tick})`, 'info');
      return filename;
    } catch (err) {
      hud.showToast(err instanceof Error ? err.message : 'Bug report export failed', 'error');
      return null;
    }
  }

  /** Backwards-compatible alias for local download (`window.__RTS__.saveBugReport`). */
  public async save(description = '', screenshotPngB64?: string): Promise<string | null> {
    return this.download(description, screenshotPngB64);
  }

  /** Takes a screenshot unless given one. */
  public async export(description = '', screenshotPngB64?: string): Promise<string> {
    const { sim } = this.game;
    const clientMeta = this.clientMeta();
    const screenshot = screenshotPngB64 ?? this.takeScreenshot().base64;
    return (
      (await sim.exportBugReportJson(clientMeta, description, screenshot)) ??
      this.exportWithoutSim(clientMeta, description, screenshot)
    );
  }

  /** Multiplayer and replays have no local simulation to export, so describe what the client has. */
  private exportWithoutSim(
    clientMeta: Record<string, unknown>,
    description: string,
    screenshot: string
  ): string {
    const { sim, netClient } = this.game;
    const server = this.isOnServer() ? netClient.getClientBugReportSnapshot() : null;
    if (server) clientMeta.clientSnapshot = server;
    const gitCommit = sim.getGitCommit();
    return JSON.stringify(
      {
        format: 'ochre-alert-bug-report',
        version: 1,
        protocol_version: NET_PROTOCOL_VERSION,
        description,
        ...(screenshot ? { screenshot_png_b64: screenshot } : {}),
        ...(gitCommit ? { git_commit: gitCommit } : {}),
        mode: sim.dataSource.toLowerCase(),
        tick: sim.getTick(),
        map_seed: server?.mapSeed ?? 0,
        map_width: sim.getMapWidth(),
        map_height: sim.getMapHeight(),
        local_player_id: sim.localPlayerId,
        local_team_id: sim.localTeamId,
        initial_setup: {
          kind: sim.dataSource.toLowerCase(),
          player_count: server?.playerCount ?? 0,
          team_count: server?.teamCount ?? 0,
          bot_profiles: server?.botProfiles ?? [],
          map: server?.mapId || 'alpine_village',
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
  }

  private clientMeta(): Record<string, unknown> {
    const { sim, netClient, sceneRenderer, hud, lobby, perf } = this.game;
    const camera = sceneRenderer.isoCamera;
    const units = getSelectedSummary(sim);
    const buildingIds = [...sim.selection.buildingIds];
    return {
      capturedAtIso: new Date().toISOString(),
      dataSource: sim.dataSource,
      isPaused: sim.isPaused,
      viewport: { width: window.innerWidth, height: window.innerHeight },
      devicePixelRatio: window.devicePixelRatio || 1,
      fps: hud.getDisplayedFps(),
      tickMs: Number(Math.max(0, sim.getLastTickMs()).toFixed(3)),
      webgl: { renderer: perf.webglRenderer, vendor: perf.webglVendor },
      camera: {
        targetX: Number(camera.targetX.toFixed(2)),
        targetZ: Number(camera.targetZ.toFixed(2)),
        frustumHalfH: Number(camera.frustumHalfH.toFixed(2)),
        zoomMode: camera.getZoomMode(),
      },
      selection: { unitIds: units.entityIds, buildingIds, units, buildings: buildingIds },
      ui: {
        lobbyOpen: lobby.visible,
        helpOpen: hud.isHelpOpen(),
        bugReportOpen: this.modal.isOpen,
        fowEnabled: sceneRenderer.fowOverlay.enabled,
        omniscientView: sceneRenderer.omniscientView,
      },
      activeBotProfiles: this.isOnServer()
        ? netClient.getClientBugReportSnapshot().activeBotProfiles
        : sim.getActiveBotProfiles(),
      recent_errors: getRecentClientErrors(),
    };
  }

  /** Both strings are empty if it fails. */
  private takeScreenshot(): { dataUrl: string; base64: string } {
    try {
      // The canvas can only be read right after drawing.
      this.game.frames.drawNow(0, true);
      const dataUrl = this.game.dom.canvas.toDataURL('image/png');
      if (dataUrl.startsWith(PNG_DATA_URL_PREFIX)) {
        return { dataUrl, base64: dataUrl.slice(PNG_DATA_URL_PREFIX.length) };
      }
    } catch {
      // A report without a screenshot is still useful.
    }
    return { dataUrl: '', base64: '' };
  }

  /** Loads the state in a report and leaves it paused at that tick. */
  public async loadFile(file: File): Promise<{ ok: boolean; error?: string }> {
    let text: string;
    try {
      text = await file.text();
    } catch {
      return { ok: false, error: 'Unable to read selected file.' };
    }
    const report = parseReport(text);
    if (typeof report === 'string') return { ok: false, error: report };

    const { sim, pause, session, hud } = this.game;
    const wasPaused = sim.isPaused;
    try {
      if (!sim.hasLocalSim) await sim.init(1337, 0, 2, 2);
      // Before loading too, so that no tick runs in between.
      await pause.set(true);
      if (!(await session.loadBugReport(text))) {
        if (!wasPaused) await pause.set(false);
        return { ok: false, error: 'Failed to load bug report state into simulation.' };
      }
      await pause.set(true);

      const { description } = report;
      const desc = typeof description === 'string' ? description.trim() : '';
      const shortDesc = desc.length > 48 ? `${desc.slice(0, 47).trimEnd()}…` : desc;
      hud.showToast(
        `Loaded bug report (tick ${sim.getTick()}) — paused${shortDesc ? ` · "${shortDesc}"` : ''}`,
        'info'
      );
      return { ok: true };
    } catch (err) {
      if (!wasPaused) void pause.set(false);
      const detail = err instanceof Error ? err.message : String(err);
      return { ok: false, error: `Invalid or corrupted bug report: ${detail}` };
    }
  }

  private isOnServer(): boolean {
    const source = this.game.sim.dataSource;
    return source === 'MULTIPLAYER' || source === 'SPECTATOR';
  }

  private modeLabel(): string {
    const { sim } = this.game;
    if (sim.dataSource === 'MULTIPLAYER') return 'Multiplayer';
    if (sim.dataSource === 'SPECTATOR') return 'Spectator';
    if (sim.dataSource === 'REPLAY') return 'Replay';
    return this.game.session.isBenchmark ? 'Benchmark' : 'Skirmish';
  }
}

/** Returns what is wrong with the file if it is not a bug report that can be loaded. */
function parseReport(text: string): Record<string, unknown> | string {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    return 'Invalid bug report: file is not valid JSON.';
  }
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) {
    return 'Invalid bug report: expected a JSON object.';
  }
  const report = raw as Record<string, unknown>;
  if (report.format !== undefined && report.format !== 'ochre-alert-bug-report') {
    return `Unsupported file format ${JSON.stringify(report.format)}. Expected an Ochre Alert .oabug.json file.`;
  }
  const state = report.current_state_b64;
  if (typeof state !== 'string' || state.trim().length === 0) {
    return 'Invalid bug report: missing current_state_b64 snapshot.';
  }
  const setup = report.initial_setup as { map?: unknown } | undefined;
  if (setup?.map === undefined || setup.map === 'classic') {
    return 'This bug report is from a map that is no longer in the game.';
  }
  return report;
}

/** Compresses JSON with gzip via `CompressionStream` when available, falling back to plain UTF-8. */
async function maybeGzipJson(json: string): Promise<{ body: Uint8Array | string; gzip: boolean }> {
  if (typeof CompressionStream === 'undefined') {
    return { body: json, gzip: false };
  }
  try {
    const stream = new Blob([json]).stream().pipeThrough(new CompressionStream('gzip'));
    const buf = await new Response(stream).arrayBuffer();
    return { body: new Uint8Array(buf), gzip: true };
  } catch {
    return { body: json, gzip: false };
  }
}
