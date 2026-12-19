import type { ConnectionPhase } from '../net/netClient';
import type { LobbyStatePayload } from '../net/netProtocol';

export type SkirmishPresetId = '1v1' | '1v1v1v1' | '2v2' | '4v4' | 'benchmark';

export interface SkirmishLaunchConfig {
  preset: SkirmishPresetId;
  seed: number;
  playerCount: number;
  teamCount: number;
  isBenchmark: boolean;
  benchmarkUnits: number;
}

export interface LobbyModalCallbacks {
  onStartSkirmish: (config: SkirmishLaunchConfig) => void;
  onConnectMultiplayer: (
    url: string,
    playerName: string,
    teamId: number,
    isSpectator: boolean
  ) => void;
  onDisconnectMultiplayer: () => void;
  onStartMultiplayerMatch: (mapSeed: number, teamCount: number, aiBackfill: boolean) => void;
  onStartLocalReplay: () => void;
  onLoadReplayFile: (file: File) => void;
  onLoadScenario: (name: string) => void;
  onLoadCheckpointFile: (file: File) => void;
}

/**
 * Mode Switcher & 32-Player Lobby Modal for Ochre Alert:
 * - Offline Skirmish (1v1 Human vs AI default, 1v1v1v1 FFA, 2v2/4v4 Team, or 2,000-Unit Auto Benchmark)
 * - Multiplayer Match (Connect to rts-server WebSocket, up to 32 slots, AI fill, Spectator)
 * - Replay Viewer (Live captured match replay OR load .replay file)
 */
export class LobbyModal {
  private readonly root: HTMLDivElement;
  private readonly callbacks: LobbyModalCallbacks;

  private activeTab: 'skirmish' | 'multiplayer' | 'replay' = 'skirmish';
  private mpStatusEl!: HTMLElement;
  private mpRosterEl!: HTMLElement;
  private mpConnectBtn!: HTMLButtonElement;
  private mpStartBtn!: HTMLButtonElement;
  private replayInfoEl!: HTMLElement;
  private presetHintEl!: HTMLElement;

  private isOpen = false;

  constructor(parent: HTMLElement, callbacks: LobbyModalCallbacks) {
    this.callbacks = callbacks;

    this.root = document.createElement('div');
    this.root.className = 'modal-backdrop hidden';
    this.root.innerHTML = `
      <div class="modal-card">
        <div class="modal-header">
          <div>
            <div class="modal-title">OCHRE ALERT · COMMAND LOBBY</div>
            <div class="modal-subtitle">Up to 32-Player Isometric Combined-Arms RTS · WebAssembly + SharedArrayBuffer</div>
          </div>
          <button class="cmd-btn" id="lobby-close">Close</button>
        </div>

        <div class="modal-tabs">
          <button class="tab-btn active" data-tab="skirmish">Offline Skirmish</button>
          <button class="tab-btn" data-tab="multiplayer">Multiplayer / Spectate</button>
          <button class="tab-btn" data-tab="replay">Replay Viewer</button>
        </div>

        <div class="tab-pane" id="pane-skirmish">
          <div class="form-grid">
            <label class="form-field">
              <span>Match Preset</span>
              <select id="sk-preset">
                <option value="1v1" selected>1v1 Skirmish — You (Team 1) vs. 1 AI</option>
                <option value="1v1v1v1">1v1v1v1 FFA — You vs. 3 AI Teams</option>
                <option value="2v2">2v2 Team Skirmish — You + 1 AI Ally vs. 2 AI</option>
                <option value="4v4">4v4 Team Skirmish — You + 3 AI Allies vs. 4 AI</option>
                <option value="benchmark">2,000-Unit Engine Benchmark (Auto Demo)</option>
              </select>
            </label>
            <label class="form-field">
              <span>Map Seed</span>
              <input type="number" id="sk-seed" value="1337" min="1" max="999999" />
            </label>
          </div>
          <div class="replay-panel-copy" id="sk-preset-hint">
            You command Team 1 (Allied Blue) with zero AI teammates. Start with 1 Engineer and $1,500 credits — press B to place a Barracks!
          </div>
          <div class="modal-actions">
            <button class="cmd-btn cmd-primary" id="sk-launch">Launch Match</button>
          </div>
        </div>

        <div class="tab-pane hidden" id="pane-multiplayer">
          <div class="form-grid">
            <label class="form-field">
              <span>Server WebSocket URL</span>
              <input type="text" id="mp-url" value="ws://127.0.0.1:9001" />
            </label>
            <label class="form-field">
              <span>Commander Name</span>
              <input type="text" id="mp-name" value="Commander-1" maxlength="24" />
            </label>
            <label class="form-field">
              <span>Team Slot</span>
              <select id="mp-team">
                <option value="0">Team 1 (Allied Blue)</option>
                <option value="1">Team 2 (Crimson Red)</option>
                <option value="2">Team 3 (Ochre Gold)</option>
                <option value="3">Team 4 (Emerald)</option>
              </select>
            </label>
            <label class="form-field">
              <span>Map Seed</span>
              <input type="number" id="mp-seed" value="1337" />
            </label>
            <label class="form-field">
              <span>Teams</span>
              <select id="mp-team-count">
                <option value="2" selected>2 Teams (up to 16v16)</option>
                <option value="4">4 Teams (up to 8v8v8v8)</option>
              </select>
            </label>
            <label class="form-check">
              <input type="checkbox" id="mp-spec" />
              <span>Join as Spectator (Omniscient / Team FoW)</span>
            </label>
            <label class="form-check">
              <input type="checkbox" id="mp-ai" checked />
              <span>Backfill Empty Slots with AI Bots</span>
            </label>
          </div>

          <div class="mp-status-bar">
            <span id="mp-status" class="metric-label">DISCONNECTED</span>
            <div style="display:flex;gap:8px;">
              <button class="cmd-btn cmd-primary" id="mp-connect">Connect</button>
              <button class="cmd-btn" id="mp-start" disabled>Start Match</button>
            </div>
          </div>

          <div class="roster-box" id="mp-roster">
            Connect to an authoritative <code>rts-server</code> instance to view the 32-player lobby roster.
          </div>
        </div>

        <div class="tab-pane hidden" id="pane-replay">
          <div class="replay-panel-copy" id="replay-info">
            Ochre Alert continuously buffers recent match keyframes in memory, or you can load a saved replay / <code>.oastate</code> checkpoint slice or launch a curated playtest scenario.
          </div>
          <div class="form-grid">
            <label class="form-field">
              <span>Curated Playtest Scenario</span>
              <select id="rp-scenario">
                <option value="opening_build">opening_build (Engineer Build)</option>
                <option value="bridge_pathing">bridge_pathing (20 Tanks + 20 Inf Bridge)</option>
                <option value="infantry_bridge">infantry_bridge (18 Infantry Bridge Crossing)</option>
                <option value="forest_garrison_ambush">forest_garrison_ambush (Stealth + Collapse)</option>
                <option value="heli_reload_micro">heli_reload_micro (Heli Rockets + Reload)</option>
                <option value="strategic_zoom_32p">strategic_zoom_32p (32-Player Theater)</option>
                <option value="combat_ui_stress">combat_ui_stress (Mixed Arms + Scrap + Queue)</option>
                <option value="oil_derrick_capture">oil_derrick_capture (Hilltop &amp; Flank Oil Derricks)</option>
              </select>
            </label>
          </div>
          <div class="modal-actions" style="justify-content:flex-start;flex-wrap:wrap;">
            <button class="cmd-btn cmd-primary" id="rp-load-scenario">Load Scenario</button>
            <button class="cmd-btn" id="rp-watch-local">Watch Buffered Replay</button>
            <label class="cmd-btn" style="display:inline-flex;align-items:center;gap:6px;">
              <span>Load .oastate Checkpoint…</span>
              <input type="file" id="rp-checkpoint" accept=".oastate" style="display:none;" />
            </label>
            <label class="cmd-btn" style="display:inline-flex;align-items:center;gap:6px;">
              <span>Load Replay File…</span>
              <input type="file" id="rp-file" accept=".json,.oareplay,.zst" style="display:none;" />
            </label>
          </div>
        </div>
      </div>
    `;

    parent.appendChild(this.root);

    this.mpStatusEl = this.root.querySelector('#mp-status')!;
    this.mpRosterEl = this.root.querySelector('#mp-roster')!;
    this.mpConnectBtn = this.root.querySelector('#mp-connect') as HTMLButtonElement;
    this.mpStartBtn = this.root.querySelector('#mp-start') as HTMLButtonElement;
    this.replayInfoEl = this.root.querySelector('#replay-info')!;
    this.presetHintEl = this.root.querySelector('#sk-preset-hint')!;

    this.bindEvents();
  }

  private updatePresetHint(preset: SkirmishPresetId): void {
    switch (preset) {
      case '1v1':
        this.presetHintEl.textContent =
          'You command Team 1 (Allied Blue) with zero AI teammates. Start with 1 Engineer and $1,500 credits — press B to place a Barracks!';
        break;
      case '1v1v1v1':
        this.presetHintEl.textContent =
          '4-team Free-for-All: you control Team 1 solo against 3 independent AI teams across a 4-corner map.';
        break;
      case '2v2':
        this.presetHintEl.textContent =
          'Team skirmish: you + 1 AI teammate (shared vision & cooperative engineering) vs. 2 AI opponents.';
        break;
      case '4v4':
        this.presetHintEl.textContent =
          'Large team battle: you + 3 AI allies vs. 4 AI opponents with shared vision and Engineer respawn fallback.';
        break;
      case 'benchmark':
        this.presetHintEl.textContent =
          'Spectator performance showcase: 2,000 autonomous moving units colliding across a 256×256 battlefield at 60 FPS.';
        break;
    }
  }

  private resolvePreset(preset: SkirmishPresetId, seed: number): SkirmishLaunchConfig {
    switch (preset) {
      case '1v1':
        return { preset, seed, playerCount: 2, teamCount: 2, isBenchmark: false, benchmarkUnits: 0 };
      case '1v1v1v1':
        return { preset, seed, playerCount: 4, teamCount: 4, isBenchmark: false, benchmarkUnits: 0 };
      case '2v2':
        return { preset, seed, playerCount: 4, teamCount: 2, isBenchmark: false, benchmarkUnits: 0 };
      case '4v4':
        return { preset, seed, playerCount: 8, teamCount: 2, isBenchmark: false, benchmarkUnits: 0 };
      case 'benchmark':
        return { preset, seed, playerCount: 2, teamCount: 2, isBenchmark: true, benchmarkUnits: 2000 };
    }
  }

  private bindEvents(): void {
    this.root.querySelector('#lobby-close')!.addEventListener('click', () => this.close());
    this.root.addEventListener('click', (e) => {
      if (e.target === this.root) this.close();
    });

    const tabs = this.root.querySelectorAll<HTMLButtonElement>('.tab-btn');
    tabs.forEach((btn) => {
      btn.addEventListener('click', () => {
        const tab = btn.dataset.tab as 'skirmish' | 'multiplayer' | 'replay';
        this.switchTab(tab);
      });
    });

    const presetSelect = this.root.querySelector('#sk-preset') as HTMLSelectElement;
    presetSelect.addEventListener('change', () => {
      this.updatePresetHint(presetSelect.value as SkirmishPresetId);
    });

    this.root.querySelector('#sk-launch')!.addEventListener('click', () => {
      const seed = Number((this.root.querySelector('#sk-seed') as HTMLInputElement).value) || 1337;
      const preset = presetSelect.value as SkirmishPresetId;
      this.callbacks.onStartSkirmish(this.resolvePreset(preset, seed));
      this.close();
    });

    this.mpConnectBtn.addEventListener('click', () => {
      if (this.mpConnectBtn.dataset.connected === '1') {
        this.callbacks.onDisconnectMultiplayer();
        return;
      }
      const url = (this.root.querySelector('#mp-url') as HTMLInputElement).value.trim();
      const name = (this.root.querySelector('#mp-name') as HTMLInputElement).value.trim() || 'Commander';
      const team = Number((this.root.querySelector('#mp-team') as HTMLSelectElement).value) || 0;
      const isSpec = (this.root.querySelector('#mp-spec') as HTMLInputElement).checked;
      this.callbacks.onConnectMultiplayer(url, name, team, isSpec);
    });

    this.mpStartBtn.addEventListener('click', () => {
      const seed = Number((this.root.querySelector('#mp-seed') as HTMLInputElement).value) || 1337;
      const teams = Number((this.root.querySelector('#mp-team-count') as HTMLSelectElement).value) || 2;
      const ai = (this.root.querySelector('#mp-ai') as HTMLInputElement).checked;
      this.callbacks.onStartMultiplayerMatch(seed, teams, ai);
    });

    this.root.querySelector('#rp-load-scenario')!.addEventListener('click', () => {
      const name = (this.root.querySelector('#rp-scenario') as HTMLSelectElement).value;
      this.callbacks.onLoadScenario(name);
      this.close();
    });

    this.root.querySelector('#rp-watch-local')!.addEventListener('click', () => {
      this.callbacks.onStartLocalReplay();
      this.close();
    });

    const cpInput = this.root.querySelector('#rp-checkpoint') as HTMLInputElement;
    cpInput.addEventListener('change', () => {
      const f = cpInput.files?.[0];
      if (f) {
        this.callbacks.onLoadCheckpointFile(f);
        this.close();
      }
    });

    const fileInput = this.root.querySelector('#rp-file') as HTMLInputElement;
    fileInput.addEventListener('change', () => {
      const f = fileInput.files?.[0];
      if (f) {
        this.callbacks.onLoadReplayFile(f);
        this.close();
      }
    });
  }

  public switchTab(tab: 'skirmish' | 'multiplayer' | 'replay'): void {
    this.activeTab = tab;
    this.root.querySelectorAll<HTMLButtonElement>('.tab-btn').forEach((b) => {
      b.classList.toggle('active', b.dataset.tab === tab);
    });
    this.root.querySelector('#pane-skirmish')!.classList.toggle('hidden', tab !== 'skirmish');
    this.root.querySelector('#pane-multiplayer')!.classList.toggle('hidden', tab !== 'multiplayer');
    this.root.querySelector('#pane-replay')!.classList.toggle('hidden', tab !== 'replay');
  }

  public open(tab?: 'skirmish' | 'multiplayer' | 'replay'): void {
    if (tab) this.switchTab(tab);
    this.isOpen = true;
    this.root.classList.remove('hidden');
  }

  public close(): void {
    this.isOpen = false;
    this.root.classList.add('hidden');
  }

  public get visible(): boolean {
    return this.isOpen;
  }

  public updateConnectionStatus(phase: ConnectionPhase, detail?: string): void {
    this.mpStatusEl.textContent = detail ? `${phase}: ${detail}` : phase;
    const connected =
      phase === 'LOBBY' ||
      phase === 'IN_MATCH' ||
      phase === 'CONNECTING' ||
      phase === 'RECONNECTING';
    this.mpConnectBtn.dataset.connected = connected ? '1' : '0';
    this.mpConnectBtn.textContent = connected ? 'Disconnect' : 'Connect';
    this.mpStartBtn.disabled = phase !== 'LOBBY';
  }

  public updateLobbyRoster(lobby: LobbyStatePayload): void {
    if (lobby.players.length === 0) {
      this.mpRosterEl.textContent = 'Lobby connected — waiting for players...';
      return;
    }
    const rows = lobby.players
      .map(
        (p) =>
          `<div class="roster-row">
            <span><strong>${p.name}</strong> ${p.isAi ? '[AI]' : p.isSpectator ? '[SPEC]' : ''}</span>
            <span>Team ${p.teamId + 1} · ${p.isConnected ? 'ONLINE' : 'OFFLINE'}</span>
          </div>`
      )
      .join('');
    this.mpRosterEl.innerHTML = `<div class="roster-head">Slots: ${lobby.players.length}/${lobby.maxPlayers} · Seed #${lobby.mapSeed.toString()}</div>${rows}`;
  }

  public updateReplayCount(keyframes: number): void {
    this.replayInfoEl.textContent =
      keyframes > 0
        ? `Buffered ${keyframes} live match keyframes in memory (ready for instant scrubbing), or load a saved replay file from disk.`
        : 'Waiting for match keyframes to buffer, or load a saved replay file from disk.';
  }

  public getCurrentTab(): string {
    return this.activeTab;
  }
}
