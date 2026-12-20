import {
  DEFAULT_AI_CATALOG,
  formatAiOptionLabel,
  type AiProfileInfo,
} from '../bridge/aiCatalog';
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
  /** Ordered 1:1 for AI slots `player_id = 1..playerCount-1` matching `MatchConfig::symmetric`. */
  botProfiles: string[];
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
  onStartMultiplayerMatch: (
    mapSeed: number,
    teamCount: number,
    aiBackfill: boolean,
    aiProfile: string
  ) => void;
  onStartLocalReplay: () => void;
  onLoadReplayFile: (file: File) => void;
  onLoadScenario: (name: string) => void;
  onLoadCheckpointFile: (file: File) => void;
  onLoadBugReportFile: (file: File) => Promise<{ ok: boolean; error?: string }>;
}

const TEAM_COLORS = ['#3b9cff', '#ff4d57', '#f0b429', '#2ecc71'] as const;
const TEAM_NAMES = ['Allied Blue', 'Crimson', 'Ochre Gold', 'Emerald'] as const;

interface AiSlotDescriptor {
  aiSlotIndex: number; // 0..playerCount-2 -> maps to botProfiles[aiSlotIndex] & player_id = aiSlotIndex + 1
  playerId: number;
  teamId: number;
  label: string;
  color: string;
}

/**
 * Mode Switcher & 32-Player Lobby Modal for Ochre Alert:
 * - Offline Skirmish (1v1 Human vs AI default, 1v1v1v1 FFA, 2v2/4v4 Team with per-slot AI Picker,
 *   or 2,000-Unit Auto Benchmark)
 * - Multiplayer Match (Connect to rts-server WebSocket, up to 32 slots, AI backfill bot picker, Spectator)
 * - Replay Viewer (Curated Scenarios, Live Buffered Replay, or .oastate / .replay files)
 */
export class LobbyModal {
  private readonly root: HTMLDivElement;
  private readonly callbacks: LobbyModalCallbacks;

  private activeTab: 'skirmish' | 'multiplayer' | 'replay' = 'skirmish';
  private aiCatalog: AiProfileInfo[] = [...DEFAULT_AI_CATALOG];
  private singleOpponentProfile = 'standard';
  private readonly multiSlotProfiles = new Map<string, string[]>();

  private presetSelect!: HTMLSelectElement;
  private singleAiWrap!: HTMLElement;
  private singleAiSelect!: HTMLSelectElement;
  private rosterWrap!: HTMLElement;
  private rosterTitleEl!: HTMLElement;
  private rosterListEl!: HTMLElement;
  private setAllAiSelect!: HTMLSelectElement;
  private mpAiCheck!: HTMLInputElement;
  private mpAiProfileSelect!: HTMLSelectElement;
  private mpStatusEl!: HTMLElement;
  private mpRosterEl!: HTMLElement;
  private mpConnectBtn!: HTMLButtonElement;
  private mpStartBtn!: HTMLButtonElement;
  private replayInfoEl!: HTMLElement;
  private presetHintEl!: HTMLElement;
  private bugReportErrorEl!: HTMLElement;
  private bugReportInput!: HTMLInputElement;
  private closeBtn!: HTMLButtonElement;

  private isOpen = false;
  private startupMode = false;

  constructor(parent: HTMLElement, callbacks: LobbyModalCallbacks) {
    this.callbacks = callbacks;
    const initialSeed = Math.floor(Math.random() * 999999) + 1;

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
          <div class="sk-top-grid">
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
              <input type="number" id="sk-seed" value="${initialSeed}" min="1" max="999999" />
            </label>
          </div>

          <div class="sk-single-ai" id="sk-single-ai-wrap">
            <label class="form-field">
              <span>Opponent AI (Team 2 · Crimson)</span>
              <select id="sk-opponent-ai"></select>
            </label>
          </div>

          <div class="ai-roster-card hidden" id="sk-roster-wrap">
            <div class="ai-roster-header">
              <span class="ai-roster-title" id="sk-roster-title">AI Roster</span>
              <label class="ai-set-all">
                <span>Set All AI</span>
                <select id="sk-set-all-ai"></select>
              </label>
            </div>
            <div class="ai-roster-list" id="sk-roster-list"></div>
          </div>

          <div class="replay-panel-copy" id="sk-preset-hint">
            You command Team 1 (Allied Blue) with zero AI teammates. Start with 1 Engineer and $1,500 credits — press B to place a Barracks!
          </div>
          <div id="lobby-bugreport-error" class="lobby-inline-error hidden" role="alert"></div>
          <div class="modal-actions modal-actions-split">
            <label class="cmd-btn lobby-file-btn" id="btn-load-bugreport">
              <span>Load Bug Report (.oabug.json)</span>
              <input type="file" id="lobby-bugreport-file" accept=".oabug.json,.json" style="display:none;" />
            </label>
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
              <input type="number" id="mp-seed" value="${initialSeed}" />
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
          </div>

          <div class="mp-ai-row">
            <label class="form-check">
              <input type="checkbox" id="mp-ai" checked />
              <span>Backfill Empty Slots with AI Bots</span>
            </label>
            <label class="form-field">
              <span>AI Backfill Bot</span>
              <select id="mp-ai-profile"></select>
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

    this.presetSelect = this.root.querySelector('#sk-preset') as HTMLSelectElement;
    this.singleAiWrap = this.root.querySelector('#sk-single-ai-wrap')!;
    this.singleAiSelect = this.root.querySelector('#sk-opponent-ai') as HTMLSelectElement;
    this.rosterWrap = this.root.querySelector('#sk-roster-wrap')!;
    this.rosterTitleEl = this.root.querySelector('#sk-roster-title')!;
    this.rosterListEl = this.root.querySelector('#sk-roster-list')!;
    this.setAllAiSelect = this.root.querySelector('#sk-set-all-ai') as HTMLSelectElement;
    this.mpAiCheck = this.root.querySelector('#mp-ai') as HTMLInputElement;
    this.mpAiProfileSelect = this.root.querySelector('#mp-ai-profile') as HTMLSelectElement;
    this.mpStatusEl = this.root.querySelector('#mp-status')!;
    this.mpRosterEl = this.root.querySelector('#mp-roster')!;
    this.mpConnectBtn = this.root.querySelector('#mp-connect') as HTMLButtonElement;
    this.mpStartBtn = this.root.querySelector('#mp-start') as HTMLButtonElement;
    this.replayInfoEl = this.root.querySelector('#replay-info')!;
    this.presetHintEl = this.root.querySelector('#sk-preset-hint')!;
    this.bugReportErrorEl = this.root.querySelector('#lobby-bugreport-error')!;
    this.bugReportInput = this.root.querySelector('#lobby-bugreport-file') as HTMLInputElement;
    this.closeBtn = this.root.querySelector('#lobby-close') as HTMLButtonElement;

    this.populateAiSelectOptions(this.singleAiSelect, this.singleOpponentProfile);
    this.populateAiSelectOptions(this.mpAiProfileSelect, 'standard');
    this.populateSetAllSelect();
    this.renderSkirmishAiControls('1v1');
    this.bindEvents();
  }

  public setAiCatalog(catalog: readonly AiProfileInfo[]): void {
    if (catalog.length === 0) return;
    this.aiCatalog = catalog.map((p) => ({ ...p }));
    const validIds = new Set(this.aiCatalog.map((p) => p.id));
    const fallbackId = this.aiCatalog[0].id;
    if (!validIds.has(this.singleOpponentProfile)) {
      this.singleOpponentProfile = fallbackId;
    }
    const prevMp = this.mpAiProfileSelect.value;
    this.populateAiSelectOptions(this.singleAiSelect, this.singleOpponentProfile);
    this.populateAiSelectOptions(
      this.mpAiProfileSelect,
      validIds.has(prevMp) ? prevMp : fallbackId
    );
    this.populateSetAllSelect();
    this.renderSkirmishAiControls(this.presetSelect.value as SkirmishPresetId);
  }

  private populateAiSelectOptions(select: HTMLSelectElement, selectedId: string): void {
    select.innerHTML = '';
    for (const p of this.aiCatalog) {
      const opt = document.createElement('option');
      opt.value = p.id;
      opt.textContent = formatAiOptionLabel(p);
      if (p.id === selectedId) opt.selected = true;
      select.appendChild(opt);
    }
  }

  private populateSetAllSelect(): void {
    this.setAllAiSelect.innerHTML = '';
    const ph = document.createElement('option');
    ph.value = '';
    ph.textContent = 'Apply bot to all slots…';
    ph.selected = true;
    this.setAllAiSelect.appendChild(ph);
    for (const p of this.aiCatalog) {
      const opt = document.createElement('option');
      opt.value = p.id;
      opt.textContent = formatAiOptionLabel(p);
      this.setAllAiSelect.appendChild(opt);
    }
  }

  private describeAiSlots(preset: SkirmishPresetId): AiSlotDescriptor[] {
    let playerCount = 2;
    let teamCount = 2;
    if (preset === '1v1v1v1') {
      playerCount = 4;
      teamCount = 4;
    } else if (preset === '2v2') {
      playerCount = 4;
      teamCount = 2;
    } else if (preset === '4v4') {
      playerCount = 8;
      teamCount = 2;
    } else if (preset === 'benchmark') {
      return [];
    }

    // Build exact slot descriptors matching `MatchConfig::symmetric` (`team_id = player_id % team_count`)
    const raw: AiSlotDescriptor[] = [];
    const teamCounters = [0, 0, 0, 0];
    for (let p = 1; p < playerCount; p++) {
      const teamId = p % teamCount;
      teamCounters[teamId]++;
      const idxInTeam = teamCounters[teamId];
      let label: string;
      if (teamCount === 4) {
        label = `Team ${teamId + 1} · ${TEAM_NAMES[teamId]}`;
      } else if (teamId === 0) {
        label = playerCount === 4 ? 'Team 1 · Ally' : `Team 1 · Ally ${idxInTeam}`;
      } else {
        label = playerCount === 2 ? 'Team 2 · Opponent' : `Team 2 · Opponent ${idxInTeam}`;
      }
      raw.push({
        aiSlotIndex: p - 1,
        playerId: p,
        teamId,
        label,
        color: TEAM_COLORS[teamId] ?? '#8f9bb0',
      });
    }

    // Group Team 1 Allies first, then Team 2..4 Opponents for effortless visual scanning
    raw.sort((a, b) => a.teamId - b.teamId || a.playerId - b.playerId);
    return raw;
  }

  private getOrInitMultiProfiles(preset: SkirmishPresetId, aiCount: number): string[] {
    const existing = this.multiSlotProfiles.get(preset);
    if (existing && existing.length === aiCount) {
      return existing;
    }
    const fallback = this.aiCatalog[0]?.id ?? 'standard';
    const next = Array.from({ length: aiCount }, (_, idx) => existing?.[idx] ?? fallback);
    this.multiSlotProfiles.set(preset, next);
    return next;
  }

  private renderSkirmishAiControls(preset: SkirmishPresetId): void {
    if (preset === 'benchmark') {
      this.singleAiWrap.classList.add('hidden');
      this.rosterWrap.classList.add('hidden');
      return;
    }
    if (preset === '1v1') {
      this.singleAiWrap.classList.remove('hidden');
      this.rosterWrap.classList.add('hidden');
      this.singleAiSelect.value = this.singleOpponentProfile;
      return;
    }

    this.singleAiWrap.classList.add('hidden');
    this.rosterWrap.classList.remove('hidden');

    const slots = this.describeAiSlots(preset);
    const profiles = this.getOrInitMultiProfiles(preset, slots.length);
    this.rosterTitleEl.textContent = `AI Roster (${slots.length} Bots)`;
    this.setAllAiSelect.value = '';
    this.rosterListEl.innerHTML = '';

    for (const slot of slots) {
      const row = document.createElement('div');
      row.className = 'ai-roster-row';

      const badge = document.createElement('span');
      badge.className = 'ai-slot-badge';
      badge.innerHTML = `<span class="ai-team-dot" style="background:${slot.color};"></span><span>${slot.label}</span>`;

      const sel = document.createElement('select');
      sel.className = 'ai-slot-select';
      sel.dataset.aiSlot = String(slot.aiSlotIndex);
      sel.dataset.playerId = String(slot.playerId);
      sel.dataset.teamId = String(slot.teamId);
      sel.setAttribute('aria-label', `${slot.label} AI`);
      this.populateAiSelectOptions(sel, profiles[slot.aiSlotIndex] ?? 'standard');
      sel.addEventListener('change', () => {
        profiles[slot.aiSlotIndex] = sel.value;
      });

      row.appendChild(badge);
      row.appendChild(sel);
      this.rosterListEl.appendChild(row);
    }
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
    if (preset === 'benchmark') {
      return {
        preset,
        seed,
        playerCount: 2,
        teamCount: 2,
        isBenchmark: true,
        benchmarkUnits: 2000,
        botProfiles: [],
      };
    }
    if (preset === '1v1') {
      return {
        preset,
        seed,
        playerCount: 2,
        teamCount: 2,
        isBenchmark: false,
        benchmarkUnits: 0,
        botProfiles: [this.singleAiSelect.value || this.singleOpponentProfile || 'standard'],
      };
    }

    const playerCount = preset === '4v4' ? 8 : 4;
    const teamCount = preset === '1v1v1v1' ? 4 : 2;
    const aiCount = playerCount - 1;
    const profiles = [...this.getOrInitMultiProfiles(preset, aiCount)];
    // Read live DOM selects directly so any programmatic or user select change is guaranteed fresh
    this.rosterListEl.querySelectorAll<HTMLSelectElement>('.ai-slot-select').forEach((sel) => {
      const idx = Number(sel.dataset.aiSlot);
      if (!Number.isNaN(idx) && idx >= 0 && idx < aiCount) {
        profiles[idx] = sel.value || 'standard';
      }
    });
    return {
      preset,
      seed,
      playerCount,
      teamCount,
      isBenchmark: false,
      benchmarkUnits: 0,
      botProfiles: profiles,
    };
  }

  private bindEvents(): void {
    this.closeBtn.addEventListener('click', () => {
      if (!this.startupMode) this.close();
    });
    this.root.addEventListener('click', (e) => {
      if (e.target === this.root && !this.startupMode) this.close();
    });

    const tabs = this.root.querySelectorAll<HTMLButtonElement>('.tab-btn');
    tabs.forEach((btn) => {
      btn.addEventListener('click', () => {
        const tab = btn.dataset.tab as 'skirmish' | 'multiplayer' | 'replay';
        this.switchTab(tab);
      });
    });

    this.presetSelect.addEventListener('change', () => {
      const preset = this.presetSelect.value as SkirmishPresetId;
      this.updatePresetHint(preset);
      this.renderSkirmishAiControls(preset);
    });

    this.singleAiSelect.addEventListener('change', () => {
      this.singleOpponentProfile = this.singleAiSelect.value;
    });

    this.setAllAiSelect.addEventListener('change', () => {
      const chosen = this.setAllAiSelect.value;
      if (!chosen) return;
      const preset = this.presetSelect.value as SkirmishPresetId;
      const selects = this.rosterListEl.querySelectorAll<HTMLSelectElement>('.ai-slot-select');
      const profiles = this.getOrInitMultiProfiles(preset, selects.length);
      selects.forEach((sel) => {
        sel.value = chosen;
        const idx = Number(sel.dataset.aiSlot);
        if (!Number.isNaN(idx) && idx >= 0 && idx < profiles.length) {
          profiles[idx] = chosen;
        }
      });
    });

    this.root.querySelector('#sk-launch')!.addEventListener('click', () => {
      this.clearBugReportError();
      const seed = Number((this.root.querySelector('#sk-seed') as HTMLInputElement).value) || 1337;
      const preset = this.presetSelect.value as SkirmishPresetId;
      this.callbacks.onStartSkirmish(this.resolvePreset(preset, seed));
      this.close();
    });

    this.bugReportInput.addEventListener('change', () => {
      const f = this.bugReportInput.files?.[0];
      if (!f) {
        this.bugReportInput.value = '';
        return;
      }
      this.clearBugReportError();
      void this.callbacks
        .onLoadBugReportFile(f)
        .then((res) => {
          if (res.ok) {
            this.close();
          } else {
            this.showBugReportError(res.error || 'Failed to load bug report.');
          }
        })
        .catch((err) => {
          this.showBugReportError(
            err instanceof Error ? err.message : 'Failed to load bug report.'
          );
        })
        .finally(() => {
          // Reset after handling so selecting the exact same file twice always fires `change`
          this.bugReportInput.value = '';
        });
    });

    this.mpAiCheck.addEventListener('change', () => {
      this.mpAiProfileSelect.disabled = !this.mpAiCheck.checked;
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
      const ai = this.mpAiCheck.checked;
      const aiProfile = this.mpAiProfileSelect.value || 'standard';
      this.callbacks.onStartMultiplayerMatch(seed, teams, ai, aiProfile);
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

  private showBugReportError(message: string): void {
    this.bugReportErrorEl.textContent = message;
    this.bugReportErrorEl.classList.remove('hidden');
  }

  private clearBugReportError(): void {
    this.bugReportErrorEl.textContent = '';
    this.bugReportErrorEl.classList.add('hidden');
  }

  public switchTab(tab: 'skirmish' | 'multiplayer' | 'replay'): void {
    this.clearBugReportError();
    this.activeTab = tab;
    this.root.querySelectorAll<HTMLButtonElement>('.tab-btn').forEach((b) => {
      b.classList.toggle('active', b.dataset.tab === tab);
    });
    this.root.querySelector('#pane-skirmish')!.classList.toggle('hidden', tab !== 'skirmish');
    this.root.querySelector('#pane-multiplayer')!.classList.toggle('hidden', tab !== 'multiplayer');
    this.root.querySelector('#pane-replay')!.classList.toggle('hidden', tab !== 'replay');
  }

  public open(tab?: 'skirmish' | 'multiplayer' | 'replay'): void {
    this.clearBugReportError();
    this.startupMode = false;
    this.root.classList.remove('lobby-startup-backdrop');
    this.closeBtn.classList.remove('hidden');
    if (tab) this.switchTab(tab);
    this.isOpen = true;
    this.root.classList.remove('hidden');
  }

  /**
   * Opens the initial startup Lobby over a solid opaque `#000000` background covering the canvas
   * until the user launches a match, loads a bug report / replay / scenario, or joins multiplayer.
   */
  public openStartup(): void {
    this.clearBugReportError();
    this.startupMode = true;
    this.root.classList.add('lobby-startup-backdrop');
    this.closeBtn.classList.add('hidden');
    this.switchTab('skirmish');
    this.isOpen = true;
    this.root.classList.remove('hidden');
  }

  public close(): void {
    this.clearBugReportError();
    this.startupMode = false;
    this.root.classList.remove('lobby-startup-backdrop');
    this.closeBtn.classList.remove('hidden');
    this.isOpen = false;
    this.root.classList.add('hidden');
  }

  public get visible(): boolean {
    return this.isOpen;
  }

  public get isStartup(): boolean {
    return this.startupMode;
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
    const aiInfo = lobby.aiProfile
      ? this.aiCatalog.find((p) => p.id === lobby.aiProfile)?.display_name ?? lobby.aiProfile
      : '';
    const aiTag = lobby.aiBackfill && aiInfo ? ` · AI: ${aiInfo}` : '';
    const rows = lobby.players
      .map(
        (p) =>
          `<div class="roster-row">
            <span><strong>${p.name}</strong> ${p.isAi ? '[AI]' : p.isSpectator ? '[SPEC]' : ''}</span>
            <span>Team ${p.teamId + 1} · ${p.isConnected ? 'ONLINE' : 'OFFLINE'}</span>
          </div>`
      )
      .join('');
    this.mpRosterEl.innerHTML = `<div class="roster-head">Slots: ${lobby.players.length}/${lobby.maxPlayers} · Seed #${lobby.mapSeed.toString()}${aiTag}</div>${rows}`;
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
