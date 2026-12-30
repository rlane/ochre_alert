import { STARTING_CREDITS } from '../bridge/abi';
import { getBuildInfo } from '../buildInfo';
import {
  AI_DIFFICULTY_TIERS,
  DEFAULT_AI_CATALOG,
  DEFAULT_AI_DIFFICULTY,
  DEFAULT_AI_PROFILE_ID,
  clampAiDifficulty,
  formatAiDifficultyLabel,
  formatAiOptionLabel,
  type AiProfileInfo,
} from '../bridge/aiCatalog';
import type { SavedMultiplayerSession } from '../net/mpSessionStorage';
import { isSharingReplays, setSharingReplays } from '../net/replayUpload';
import { getDefaultGameServerHost, normalizeServerHost } from '../net/serverUrl';
import type { LobbyServerStatus } from '../net/netClient';
import { openNewestBuild } from '../net/webBuilds';
import {
  SUPPORTED_MAP_SIZES,
  defaultMapSizeForPlayers,
  formatMapSizeBadge,
  getEnabledMaps,
  getMapSpecByLabel,
  getMapSizeSpec,
  type AssignSlotTarget,
  type LobbyDetailMessage,
  type LobbyLeftMessage,
  type LobbyListEntry,
  type LobbyListMessage,
  type MapSizeId,
} from '../net/netProtocol';
import { MapLayouts, STANDARD_LAYOUT_SEED, type LayoutSettings } from '../bridge/mapLayouts';
import { MapPanel, TEAM_COLORS, randomSeed } from './mapPanel';
import { loadCommanderName, saveCommanderName } from './petname';

export type SkirmishPresetId = '1v1' | '1v1v1v1' | '2v2' | '4v4' | 'benchmark';
export type LobbyTabId = 'skirmish' | 'host' | 'join' | 'replay';

export interface SkirmishLaunchConfig {
  preset: SkirmishPresetId;
  seed: number;
  playerCount: number;
  teamCount: number;
  mapSize: MapSizeId;
  mapWidth: number;
  mapHeight: number;
  mapId?: string;
  isBenchmark: boolean;
  benchmarkUnits: number;
  /** Ordered 1:1 for AI slots `player_id = 1..playerCount-1` matching `MatchConfig::symmetric`. */
  botProfiles: string[];
  /** Canonical AI difficulty tier (`0 = Easy 70%`, `1 = Normal 100%`, `2 = Hard 130%`, `3 = Brutal 160%`). */
  aiDifficulty: number;
  /** Encoded map layout, if the menu has made it already. */
  layout?: Uint8Array;
  allowCheats: boolean;
}

export interface LobbyModalCallbacks {
  onStartSkirmish: (config: SkirmishLaunchConfig) => void;
  onEnsureServerConnected: (serverHost: string) => void;
  onStopServerAutoConnect: () => void;
  onCreateMatch: (
    matchName: string,
    maxPlayers: number,
    commanderName: string,
    mapSeed: number
  ) => void;
  onJoinLobby: (matchId: number, commanderName: string) => void;
  onLeaveLobby: () => void;
  /** Leaves the match behind the dialog. */
  onLeaveMatch: () => void;
  onUpdateLobbySettings: (settings: {
    map_seed?: number;
    team_count?: number;
    map_type?: string;
    map_size?: MapSizeId;
    match_name?: string;
    ai_difficulty?: number;
  }) => void;
  onAssignSlot: (slotIndex: number, occupant: AssignSlotTarget) => void;
  onTakeSlot: (slotIndex: number) => void;
  onSpectateLobby: () => void;
  onStartHostedMatch: () => void;
  onRejoinMatch: (session: SavedMultiplayerSession) => void;
  onDismissSavedSession: () => void;
  onStartLocalReplay: () => void;
  onLoadReplayFile: (file: File) => void;
  onLoadScenario: (name: string) => void;
  onLoadCheckpointFile: (file: File) => void;
  onLoadBugReportFile: (file: File) => Promise<{ ok: boolean; error?: string }>;
}

/** Hint for the 1v1 preset. */
const HINT_1V1 = `You command Team 1 (Allied Blue) with zero AI teammates. Start with 1 Engineer and $${STARTING_CREDITS.toLocaleString()} credits — press B to place a Barracks!`;

const TEAM_NAMES = ['Allied Blue', 'Crimson', 'Ochre Gold', 'Emerald'] as const;

interface AiSlotDescriptor {
  aiSlotIndex: number;
  playerId: number;
  teamId: number;
  label: string;
  color: string;
}

function escapeHtml(raw: string): string {
  return raw
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

/** Longest wait for a map that is still being made when a skirmish is launched. */
const LAYOUT_WAIT_MS = 15_000;

/**
 * Mode Switcher & Multi-Match Lobby Modal for Ochre Alert:
 * - Clean `OCHRE ALERT` header + persistent 2-word petname Commander Name (`localStorage`)
 * - Offline Skirmish (1v1, 1v1v1v1 FFA, 2v2, 4v4 with per-slot AI Picker, Benchmark, Load Bug Report)
 * - Host Multiplayer (auto-connect + 1s retry, Create Match -> full Host Match Lobby with slot swaps & bots)
 * - Join Multiplayer (auto-connect + 1s retry, live Open Lobbies directory -> Joined Lobby with Swap/Spectate)
 * - Replay Viewer (Curated Scenarios, Live Buffered Replay, .oastate / .replay files)
 */
export class LobbyModal {
  private readonly root: HTMLDivElement;
  private readonly callbacks: LobbyModalCallbacks;

  private readonly layouts = new MapLayouts();
  private activeTab: LobbyTabId = 'skirmish';
  private aiCatalog: AiProfileInfo[] = [...DEFAULT_AI_CATALOG];
  private singleOpponentProfile = DEFAULT_AI_PROFILE_ID;
  private readonly multiSlotProfiles = new Map<string, string[]>();

  private commanderName: string;
  private serverHost: string = getDefaultGameServerHost();
  private lastConnectedServerHost = '';
  private serverStatus: LobbyServerStatus = 'offline';
  private serverEditTimer: number | null = null;
  private openLobbies: LobbyListEntry[] = [];
  private lastRenderedLobbyListKey = '';
  private currentLobby: LobbyDetailMessage | null = null;
  private savedSession: SavedMultiplayerSession | null = null;
  private liveRejoinEntry: LobbyListEntry | null = null;

  // Header & Rejoin Banner
  private commanderNameInput!: HTMLInputElement;
  private closeBtn!: HTMLButtonElement;
  private leaveMatchBtn!: HTMLButtonElement;
  /** The next click on "Leave Match" leaves; the first one only asks. */
  private isLeaveMatchArmed = false;
  private rejoinBannerEl!: HTMLElement;
  /** The page to rejoin a match on that another build of the game played. */
  private otherBuildMatch: { name: string; page: string } | null = null;
  private rejoinTextEl!: HTMLElement;
  private rejoinBtn!: HTMLButtonElement;
  private rejoinDismissBtn!: HTMLButtonElement;

  // Offline Skirmish
  private presetSelect!: HTMLSelectElement;
  private skAiDifficultySelect!: HTMLSelectElement;
  private skMapSelect!: HTMLSelectElement;
  private skMapSizeSelect!: HTMLSelectElement;
  private skMapPanel!: MapPanel;
  private skLaunchBtn!: HTMLButtonElement;
  private skAllowCheats!: HTMLInputElement;
  private skMapSizeOverridden = false;
  private skMapSizeManualValue: MapSizeId = 'small';
  private singleAiWrap!: HTMLElement;
  private singleAiSelect!: HTMLSelectElement;
  private rosterWrap!: HTMLElement;
  private rosterTitleEl!: HTMLElement;
  private rosterListEl!: HTMLElement;
  private setAllAiSelect!: HTMLSelectElement;
  private presetHintEl!: HTMLElement;
  private bugReportErrorEl!: HTMLElement;
  private bugReportInput!: HTMLInputElement;

  // Host Multiplayer
  private hostCreateView!: HTMLElement;
  private hostLobbyView!: HTMLElement;
  private hostServerInput!: HTMLInputElement;
  private hostConnStatusEl!: HTMLElement;
  private hostMatchNameInput!: HTMLInputElement;
  private hostMaxPlayersInput!: HTMLInputElement;
  private hostCreateBtn!: HTMLButtonElement;
  private hostErrorEl!: HTMLElement;
  private hostLobbyTitleEl!: HTMLElement;
  private hostLobbyCountEl!: HTMLElement;
  private hostMapPanel!: MapPanel;
  private hostLobbyTeamsSelect!: HTMLSelectElement;
  private hostLobbyAiDifficultySelect!: HTMLSelectElement;
  private hostLobbyMapTypeSelect!: HTMLSelectElement;
  private hostLobbyMapSizeSelect!: HTMLSelectElement;
  private hostSlotListEl!: HTMLElement;
  private hostSpectatorsEl!: HTMLElement;
  private hostLobbyErrorEl!: HTMLElement;
  private hostLeaveBtn!: HTMLButtonElement;
  private hostStartBtn!: HTMLButtonElement;

  // Join Multiplayer
  private joinDirectoryView!: HTMLElement;
  private joinLobbyView!: HTMLElement;
  private joinServerInput!: HTMLInputElement;
  private joinConnStatusEl!: HTMLElement;
  private joinErrorEl!: HTMLElement;
  private joinLobbyListEl!: HTMLElement;
  private joinLobbyTitleEl!: HTMLElement;
  private joinLobbyMetaEl!: HTMLElement;
  private joinMapPanel!: MapPanel;
  private joinSlotListEl!: HTMLElement;
  private joinSpectatorsEl!: HTMLElement;
  private joinLobbyErrorEl!: HTMLElement;
  private joinLeaveBtn!: HTMLButtonElement;
  private joinSpectateBtn!: HTMLButtonElement;

  // Replay Viewer
  private replayInfoEl!: HTMLElement;

  private isOpen = false;
  private startupMode = false;

  constructor(parent: HTMLElement, callbacks: LobbyModalCallbacks) {
    this.callbacks = callbacks;
    this.commanderName = loadCommanderName();
    const enabledMaps = getEnabledMaps();
    const mapTypeOptions = enabledMaps
      .map((m) => `<option value="${escapeHtml(m.label)}">${escapeHtml(m.label)}</option>`)
      .join('');
    const skirmishMapOptions = enabledMaps
      .map((m) => `<option value="${m.id}">${escapeHtml(m.label)}</option>`)
      .join('');
    const mapSizeOptions = (selectedId: MapSizeId) =>
      SUPPORTED_MAP_SIZES.map(
        (s) =>
          `<option value="${s.id}"${s.id === selectedId ? ' selected' : ''}>${escapeHtml(s.label)}</option>`
      ).join('');
    const aiDifficultyOptions = (selectedTier: number) =>
      AI_DIFFICULTY_TIERS.map(
        (tier) =>
          `<option value="${tier.value}"${tier.value === selectedTier ? ' selected' : ''}>${escapeHtml(tier.label)}</option>`
      ).join('');

    const buildInfo = getBuildInfo();
    this.root = document.createElement('div');
    this.root.className = 'modal-backdrop hidden';
    this.root.innerHTML = `
      <div class="modal-card lobby-modal-card">
        <div class="modal-header lobby-header-bar">
          <div class="modal-title">OCHRE ALERT</div>
          <div class="lobby-header-right">
            <label class="commander-name-field">
              <span>Commander</span>
              <input
                type="text"
                id="lobby-commander-name"
                value="${escapeHtml(this.commanderName)}"
                maxlength="24"
                autocomplete="off"
                spellcheck="false"
              />
            </label>
            <button class="cmd-btn cmd-danger" id="lobby-leave-match">Leave Match</button>
            <button class="cmd-btn" id="lobby-close">Close</button>
          </div>
        </div>

        <div class="modal-tabs">
          <button class="tab-btn active" data-tab="skirmish">Offline Skirmish</button>
          <button class="tab-btn" data-tab="host">Host Multiplayer</button>
          <button class="tab-btn" data-tab="join">Join Multiplayer</button>
          <button class="tab-btn" data-tab="replay">Replay Viewer</button>
        </div>

        <div id="lobby-rejoin-banner" class="lobby-rejoin-banner hidden">
          <div class="lobby-rejoin-info">
            <span class="lobby-rejoin-dot"></span>
            <span class="lobby-rejoin-text" id="lobby-rejoin-text">Active match in progress</span>
          </div>
          <div class="lobby-rejoin-actions">
            <button class="cmd-btn cmd-primary" id="lobby-rejoin-btn">Rejoin</button>
            <button class="cmd-btn lobby-rejoin-dismiss" id="lobby-rejoin-dismiss">Dismiss</button>
          </div>
        </div>

        <div id="lobby-update-banner" class="lobby-rejoin-banner hidden">
          <div class="lobby-rejoin-info">
            <span class="lobby-rejoin-dot"></span>
            <span class="lobby-rejoin-text">A new version of the game is out.</span>
          </div>
          <div class="lobby-rejoin-actions">
            <button class="cmd-btn cmd-primary" id="lobby-update-btn">Update</button>
          </div>
        </div>

        <!-- OFFLINE SKIRMISH -->
        <div class="tab-pane" id="pane-skirmish">
          <div class="sk-top-grid">
            <label class="form-field">
              <span>Match Preset</span>
              <select id="sk-preset">
                <option value="1v1" selected>1v1 Skirmish — You (Team 1) vs. 1 AI</option>
                <option value="1v1v1v1">1v1v1v1 FFA — You vs. 3 AI Teams</option>
                <option value="2v2">2v2 Team Skirmish — You + 1 AI Ally vs. 2 AI</option>
                <option value="4v4">4v4 Team Skirmish — You + 3 AI Allies vs. 4 AI</option>
                <option value="benchmark">2,000-Unit Battle (Engine Benchmark)</option>
              </select>
            </label>
            <label class="form-field">
              <span>AI Difficulty</span>
              <select id="skirmish-ai-difficulty">
                ${aiDifficultyOptions(DEFAULT_AI_DIFFICULTY)}
              </select>
            </label>
            <label class="form-field">
              <span>Map</span>
              <select id="sk-map">
                ${skirmishMapOptions}
              </select>
            </label>
            <label class="form-field">
              <span>Map Size</span>
              <select id="sk-map-size">
                ${mapSizeOptions('small')}
              </select>
            </label>
          </div>
          <div id="sk-map-panel"></div>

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
            ${HINT_1V1}
          </div>
          <div id="lobby-bugreport-error" class="lobby-inline-error hidden" role="alert"></div>
          <div class="modal-actions modal-actions-split">
            <label class="cmd-btn lobby-file-btn" id="btn-load-bugreport">
              <span>Load Bug Report (.oabug.json)</span>
              <input type="file" id="lobby-bugreport-file" accept=".oabug.json,.json" style="display:none;" />
            </label>
            <div class="sk-launch-row">
              <label class="sk-cheats" id="sk-share-field" title="Sends your orders to the game server after a skirmish, without your name, to help improve the AI">
                <input type="checkbox" id="sk-share-replays" />
                <span>Share replays</span>
              </label>
              <label class="sk-cheats" id="sk-cheats-field" title="Press / in the match and type help">
                <input type="checkbox" id="sk-allow-cheats" />
                <span>Allow cheats</span>
              </label>
              <button class="cmd-btn cmd-primary" id="sk-launch">Launch Match</button>
            </div>
          </div>
        </div>

        <!-- HOST MULTIPLAYER -->
        <div class="tab-pane hidden" id="pane-host">
          <div id="host-create-view">
            <div class="mp-server-bar">
              <label class="form-field mp-server-field">
                <span>Game Server</span>
                <input
                  type="text"
                  id="host-server-input"
                  value="${escapeHtml(this.serverHost)}"
                  placeholder="${escapeHtml(getDefaultGameServerHost())}"
                  autocomplete="off"
                  spellcheck="false"
                />
              </label>
              <div class="mp-conn-pill mp-conn-offline" id="host-conn-status">
                <span class="mp-conn-dot"></span>
                <span class="mp-conn-text">Offline · retrying</span>
              </div>
            </div>

            <div class="mp-create-grid">
              <label class="form-field">
                <span>Match Name</span>
                <input
                  type="text"
                  id="host-match-name"
                  value="Ochre Skirmish"
                  maxlength="32"
                  autocomplete="off"
                />
              </label>
              <label class="form-field">
                <span>Players (2–32)</span>
                <input
                  type="number"
                  id="host-max-players"
                  value="4"
                  min="2"
                  max="32"
                />
              </label>
            </div>

            <div id="host-error" class="lobby-inline-error hidden" role="alert"></div>

            <div class="modal-actions">
              <button class="cmd-btn cmd-primary" id="host-create-btn" disabled>Create Match</button>
            </div>
          </div>

          <div id="host-lobby-view" class="hidden">
            <div class="mp-lobby-topbar">
              <div class="mp-lobby-heading">
                <span class="mp-lobby-name" id="host-lobby-title">Ochre Skirmish</span>
                <span class="mp-lobby-badge" id="host-lobby-count">1 / 4</span>
              </div>
              <div class="mp-lobby-settings-grid">
                <label class="form-field">
                  <span>Number of Teams</span>
                  <select id="host-lobby-teams">
                    <option value="2">2 Teams</option>
                    <option value="3">3 Teams</option>
                    <option value="4">4 Teams</option>
                  </select>
                </label>
                <label class="form-field">
                  <span>AI Difficulty</span>
                  <select id="mp-lobby-ai-difficulty">
                    ${aiDifficultyOptions(DEFAULT_AI_DIFFICULTY)}
                  </select>
                </label>
                <label class="form-field">
                  <span>Map Type</span>
                  <select id="host-lobby-map-type">
                    ${mapTypeOptions}
                  </select>
                </label>
                <label class="form-field">
                  <span>Map Size</span>
                  <select id="host-lobby-map-size">
                    ${mapSizeOptions('medium')}
                  </select>
                </label>
              </div>
              <div id="host-map-panel"></div>
            </div>

            <div class="mp-slots-card">
              <div class="mp-slots-header">
                <span>Player Slots</span>
                <span class="mp-slots-hint">Select a player to swap slots, pick an AI bot, or leave Unoccupied</span>
              </div>
              <div class="mp-slot-list" id="host-slot-list"></div>
            </div>

            <div class="mp-spectators-strip" id="host-spectators">Spectators: None</div>
            <div id="host-lobby-error" class="lobby-inline-error hidden" role="alert"></div>

            <div class="modal-actions modal-actions-split">
              <button class="cmd-btn" id="host-leave-btn">Leave Lobby</button>
              <button class="cmd-btn cmd-primary" id="host-start-btn">Start Match</button>
            </div>
          </div>
        </div>

        <!-- JOIN MULTIPLAYER -->
        <div class="tab-pane hidden" id="pane-join">
          <div id="join-directory-view">
            <div class="mp-server-bar">
              <label class="form-field mp-server-field">
                <span>Game Server</span>
                <input
                  type="text"
                  id="join-server-input"
                  value="${escapeHtml(this.serverHost)}"
                  placeholder="${escapeHtml(getDefaultGameServerHost())}"
                  autocomplete="off"
                  spellcheck="false"
                />
              </label>
              <div class="mp-conn-pill mp-conn-offline" id="join-conn-status">
                <span class="mp-conn-dot"></span>
                <span class="mp-conn-text">Offline · retrying</span>
              </div>
            </div>

            <div id="join-error" class="lobby-inline-error hidden" role="alert"></div>

            <div class="mp-directory-card">
              <div class="mp-slots-header">
                <span>Open Lobbies</span>
                <span class="mp-slots-hint">Live match list updates automatically</span>
              </div>
              <div class="mp-directory-list" id="join-lobby-list">
                <div class="mp-empty-state">Connecting to game server…</div>
              </div>
            </div>
          </div>

          <div id="join-lobby-view" class="hidden">
            <div class="mp-lobby-topbar">
              <div class="mp-lobby-heading">
                <span class="mp-lobby-name" id="join-lobby-title">Match Lobby</span>
                <div class="mp-readonly-meta" id="join-lobby-meta"></div>
              </div>
              <div id="join-map-panel"></div>
            </div>

            <div class="mp-slots-card">
              <div class="mp-slots-header">
                <span>Player Slots</span>
                <span class="mp-slots-hint">Click Swap on any Unoccupied or AI slot to move there</span>
              </div>
              <div class="mp-slot-list" id="join-slot-list"></div>
            </div>

            <div class="mp-spectators-strip" id="join-spectators">Spectators: None</div>
            <div id="join-lobby-error" class="lobby-inline-error hidden" role="alert"></div>

            <div class="modal-actions modal-actions-split">
              <div class="mp-join-actions-left">
                <button class="cmd-btn" id="join-leave-btn">Leave Lobby</button>
                <button class="cmd-btn" id="join-spectate-btn">Spectate</button>
              </div>
              <span class="mp-waiting-copy">Waiting for host to start match…</span>
            </div>
          </div>
        </div>

        <!-- REPLAY VIEWER -->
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
                <option value="terrain_mechanics">terrain_mechanics (Plateaus, Fords, Footbridge, Destructible Bridges, Air Oil)</option>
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
              <input type="file" id="rp-file" accept=".json" style="display:none;" />
            </label>
          </div>
        </div>
      </div>
      <div class="build-stamp lobby-build-stamp" title="${escapeHtml(buildInfo.title)}">${escapeHtml(buildInfo.label)}</div>
    `;

    parent.appendChild(this.root);

    // Header & Rejoin Banner
    this.commanderNameInput = this.root.querySelector('#lobby-commander-name') as HTMLInputElement;
    this.closeBtn = this.root.querySelector('#lobby-close') as HTMLButtonElement;
    this.leaveMatchBtn = this.root.querySelector('#lobby-leave-match') as HTMLButtonElement;
    this.rejoinBannerEl = this.root.querySelector('#lobby-rejoin-banner')!;
    this.rejoinTextEl = this.root.querySelector('#lobby-rejoin-text')!;
    this.rejoinBtn = this.root.querySelector('#lobby-rejoin-btn') as HTMLButtonElement;
    this.rejoinDismissBtn = this.root.querySelector('#lobby-rejoin-dismiss') as HTMLButtonElement;

    // Skirmish
    this.presetSelect = this.root.querySelector('#sk-preset') as HTMLSelectElement;
    this.skAiDifficultySelect = this.root.querySelector('#skirmish-ai-difficulty') as HTMLSelectElement;
    this.skMapSelect = this.root.querySelector('#sk-map') as HTMLSelectElement;
    this.skMapSizeSelect = this.root.querySelector('#sk-map-size') as HTMLSelectElement;
    this.skLaunchBtn = this.root.querySelector('#sk-launch') as HTMLButtonElement;
    this.skAllowCheats = this.root.querySelector('#sk-allow-cheats') as HTMLInputElement;
    const shareReplays = this.root.querySelector('#sk-share-replays') as HTMLInputElement;
    shareReplays.checked = isSharingReplays();
    shareReplays.addEventListener('change', () => setSharingReplays(shareReplays.checked));
    this.skMapPanel = new MapPanel(this.root.querySelector('#sk-map-panel') as HTMLElement, {
      id: 'sk',
      layouts: this.layouts,
      onChange: () => {},
      onCode: (settings) => this.applySkirmishMapCode(settings),
    });
    this.singleAiWrap = this.root.querySelector('#sk-single-ai-wrap')!;
    this.singleAiSelect = this.root.querySelector('#sk-opponent-ai') as HTMLSelectElement;
    this.rosterWrap = this.root.querySelector('#sk-roster-wrap')!;
    this.rosterTitleEl = this.root.querySelector('#sk-roster-title')!;
    this.rosterListEl = this.root.querySelector('#sk-roster-list')!;
    this.setAllAiSelect = this.root.querySelector('#sk-set-all-ai') as HTMLSelectElement;
    this.presetHintEl = this.root.querySelector('#sk-preset-hint')!;
    this.bugReportErrorEl = this.root.querySelector('#lobby-bugreport-error')!;
    this.bugReportInput = this.root.querySelector('#lobby-bugreport-file') as HTMLInputElement;

    // Host
    this.hostCreateView = this.root.querySelector('#host-create-view')!;
    this.hostLobbyView = this.root.querySelector('#host-lobby-view')!;
    this.hostServerInput = this.root.querySelector('#host-server-input') as HTMLInputElement;
    this.hostConnStatusEl = this.root.querySelector('#host-conn-status')!;
    this.hostMatchNameInput = this.root.querySelector('#host-match-name') as HTMLInputElement;
    this.hostMaxPlayersInput = this.root.querySelector('#host-max-players') as HTMLInputElement;
    this.hostCreateBtn = this.root.querySelector('#host-create-btn') as HTMLButtonElement;
    this.hostErrorEl = this.root.querySelector('#host-error')!;
    this.hostLobbyTitleEl = this.root.querySelector('#host-lobby-title')!;
    this.hostLobbyCountEl = this.root.querySelector('#host-lobby-count')!;
    this.hostMapPanel = new MapPanel(this.root.querySelector('#host-map-panel') as HTMLElement, {
      id: 'host-lobby',
      layouts: this.layouts,
      onChange: () => this.pushHostSettings(),
      onCode: (settings) => this.applyHostMapCode(settings),
    });
    this.joinMapPanel = new MapPanel(this.root.querySelector('#join-map-panel') as HTMLElement, {
      id: 'join-lobby',
      layouts: this.layouts,
    });
    this.hostLobbyTeamsSelect = this.root.querySelector('#host-lobby-teams') as HTMLSelectElement;
    this.hostLobbyAiDifficultySelect = this.root.querySelector(
      '#mp-lobby-ai-difficulty'
    ) as HTMLSelectElement;
    this.hostLobbyMapTypeSelect = this.root.querySelector('#host-lobby-map-type') as HTMLSelectElement;
    this.hostLobbyMapSizeSelect = this.root.querySelector('#host-lobby-map-size') as HTMLSelectElement;
    this.hostSlotListEl = this.root.querySelector('#host-slot-list')!;
    this.hostSpectatorsEl = this.root.querySelector('#host-spectators')!;
    this.hostLobbyErrorEl = this.root.querySelector('#host-lobby-error')!;
    this.hostLeaveBtn = this.root.querySelector('#host-leave-btn') as HTMLButtonElement;
    this.hostStartBtn = this.root.querySelector('#host-start-btn') as HTMLButtonElement;

    // Join
    this.joinDirectoryView = this.root.querySelector('#join-directory-view')!;
    this.joinLobbyView = this.root.querySelector('#join-lobby-view')!;
    this.joinServerInput = this.root.querySelector('#join-server-input') as HTMLInputElement;
    this.joinConnStatusEl = this.root.querySelector('#join-conn-status')!;
    this.joinErrorEl = this.root.querySelector('#join-error')!;
    this.joinLobbyListEl = this.root.querySelector('#join-lobby-list')!;
    this.joinLobbyTitleEl = this.root.querySelector('#join-lobby-title')!;
    this.joinLobbyMetaEl = this.root.querySelector('#join-lobby-meta')!;
    this.joinSlotListEl = this.root.querySelector('#join-slot-list')!;
    this.joinSpectatorsEl = this.root.querySelector('#join-spectators')!;
    this.joinLobbyErrorEl = this.root.querySelector('#join-lobby-error')!;
    this.joinLeaveBtn = this.root.querySelector('#join-leave-btn') as HTMLButtonElement;
    this.joinSpectateBtn = this.root.querySelector('#join-spectate-btn') as HTMLButtonElement;

    // Replay
    this.replayInfoEl = this.root.querySelector('#replay-info')!;

    this.populateAiSelectOptions(this.singleAiSelect, this.singleOpponentProfile);
    this.populateSetAllSelect();
    this.renderSkirmishAiControls('1v1');
    this.renderConnectionStatus();
    this.renderOpenLobbies();
    this.bindEvents();
  }

  public getCommanderName(): string {
    const val = this.commanderNameInput.value.trim();
    return val || this.commanderName;
  }

  public getServerHost(): string {
    return normalizeServerHost(this.serverHost);
  }

  /** Opens the join tab with this server address, as if the player had typed it. */
  public openServer(host: string): void {
    this.syncServerHostInputs(host, false);
    this.open('join');
  }

  public setSavedSession(session: SavedMultiplayerSession | null): void {
    this.savedSession = session;
    if (session) {
      if (
        document.activeElement !== this.hostServerInput &&
        document.activeElement !== this.joinServerInput
      ) {
        this.syncServerHostInputs(session.serverHost, false, false);
      }
      this.syncLiveRejoinEntry();
    } else {
      this.liveRejoinEntry = null;
    }
    this.renderRejoinBanner();
    this.renderOpenLobbies();
  }

  private syncLiveRejoinEntry(): void {
    if (!this.savedSession) {
      this.liveRejoinEntry = null;
      return;
    }
    if (normalizeServerHost(this.serverHost) !== normalizeServerHost(this.savedSession.serverHost)) {
      this.liveRejoinEntry = null;
      return;
    }
    this.liveRejoinEntry =
      this.openLobbies.find(
        (l) => l.match_id === this.savedSession!.matchId && l.in_progress
      ) ?? null;
  }

  public offerUpdate(): void {
    this.root.querySelector('#lobby-update-banner')!.classList.remove('hidden');
  }

  public offerRejoinInOtherBuild(name: string, page: string): void {
    this.otherBuildMatch = { name, page };
    this.renderRejoinBanner();
  }

  private renderRejoinBanner(): void {
    if (this.otherBuildMatch && !this.savedSession && this.currentLobby === null) {
      this.rejoinTextEl.textContent = 'Match in progress · older version';
      this.rejoinBtn.textContent = `Rejoin "${this.otherBuildMatch.name}"`;
      this.rejoinBannerEl.classList.remove('hidden');
      return;
    }
    if (!this.savedSession || !this.liveRejoinEntry || this.currentLobby !== null) {
      this.rejoinBannerEl.classList.add('hidden');
      return;
    }
    const name = this.liveRejoinEntry.match_name || this.savedSession.matchName;
    this.rejoinTextEl.textContent = `Match in progress · ${this.liveRejoinEntry.map_type} (${this.liveRejoinEntry.team_count} Teams)`;
    this.rejoinBtn.textContent = `Rejoin "${name}"`;
    this.rejoinBannerEl.classList.remove('hidden');
  }

  public setAiCatalog(catalog: readonly AiProfileInfo[]): void {
    if (catalog.length === 0) return;
    this.aiCatalog = catalog.map((p) => ({ ...p }));
    const validIds = new Set(this.aiCatalog.map((p) => p.id));
    const fallbackId = validIds.has(DEFAULT_AI_PROFILE_ID)
      ? DEFAULT_AI_PROFILE_ID
      : this.aiCatalog[0].id;
    if (!validIds.has(this.singleOpponentProfile)) {
      this.singleOpponentProfile = fallbackId;
    }
    this.populateAiSelectOptions(this.singleAiSelect, this.singleOpponentProfile);
    this.populateSetAllSelect();
    this.renderSkirmishAiControls(this.presetSelect.value as SkirmishPresetId);
    if (this.currentLobby) {
      this.renderActiveLobbyView();
    }
  }

  private getBotDisplayName(profileId: string): string {
    const found = this.aiCatalog.find((p) => p.id === profileId);
    return found ? formatAiOptionLabel(found) : profileId;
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

    raw.sort((a, b) => a.teamId - b.teamId || a.playerId - b.playerId);
    return raw;
  }

  private getOrInitMultiProfiles(preset: SkirmishPresetId, aiCount: number): string[] {
    const existing = this.multiSlotProfiles.get(preset);
    if (existing && existing.length === aiCount) {
      return existing;
    }
    const fallback = this.aiCatalog.some((p) => p.id === DEFAULT_AI_PROFILE_ID)
      ? DEFAULT_AI_PROFILE_ID
      : (this.aiCatalog[0]?.id ?? DEFAULT_AI_PROFILE_ID);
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
      this.populateAiSelectOptions(sel, profiles[slot.aiSlotIndex] ?? DEFAULT_AI_PROFILE_ID);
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
          HINT_1V1;
        break;
      case '1v1v1v1':
        this.presetHintEl.textContent =
          '4-team Free-for-All: you control Team 1 solo against 3 independent AI teams.';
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
          'Spectator performance test: two armies of 1,000 units each fight a real battle on a 256×256 map.';
        break;
    }
  }

  private resolvePreset(preset: SkirmishPresetId, seed: number): SkirmishLaunchConfig {
    if (preset === 'benchmark') {
      const spec = getMapSizeSpec('medium');
      return {
        preset,
        seed,
        playerCount: 2,
        teamCount: 2,
        mapSize: spec.id,
        mapWidth: spec.width,
        mapHeight: spec.height,
        isBenchmark: true,
        benchmarkUnits: 2000,
        botProfiles: [],
        aiDifficulty: DEFAULT_AI_DIFFICULTY,
        allowCheats: false,
      };
    }
    const spec = getMapSizeSpec(this.skMapSizeSelect.value);
    const aiDifficulty = clampAiDifficulty(Number(this.skAiDifficultySelect.value));
    const allowCheats = this.skAllowCheats.checked;
    if (preset === '1v1') {
      return {
        preset,
        seed,
        playerCount: 2,
        teamCount: 2,
        mapSize: spec.id,
        mapWidth: spec.width,
        mapHeight: spec.height,
        mapId: this.skMapSelect.value,
        isBenchmark: false,
        benchmarkUnits: 0,
        botProfiles: [
          this.singleAiSelect.value || this.singleOpponentProfile || DEFAULT_AI_PROFILE_ID,
        ],
        aiDifficulty,
        allowCheats,
      };
    }

    const playerCount = preset === '4v4' ? 8 : 4;
    const teamCount = preset === '1v1v1v1' ? 4 : 2;
    const aiCount = playerCount - 1;
    const profiles = [...this.getOrInitMultiProfiles(preset, aiCount)];
    this.rosterListEl.querySelectorAll<HTMLSelectElement>('.ai-slot-select').forEach((sel) => {
      const idx = Number(sel.dataset.aiSlot);
      if (!Number.isNaN(idx) && idx >= 0 && idx < aiCount) {
        profiles[idx] = sel.value || DEFAULT_AI_PROFILE_ID;
      }
    });
    return {
      preset,
      seed,
      playerCount,
      teamCount,
      mapSize: spec.id,
      mapWidth: spec.width,
      mapHeight: spec.height,
      mapId: this.skMapSelect.value,
      isBenchmark: false,
      benchmarkUnits: 0,
      botProfiles: profiles,
      aiDifficulty,
      allowCheats,
    };
  }

  /** Keeps the skirmish map, size, and preset selects to combinations the simulation supports. */
  private syncSkirmishMapOptions(): void {
    const preset = this.presetSelect.value as SkirmishPresetId;
    this.skMapSelect.disabled = preset === 'benchmark';
    this.skAiDifficultySelect.disabled = preset === 'benchmark';
    const sizeLocked = preset === 'benchmark';
    this.skMapSizeSelect.disabled = sizeLocked;
    if (sizeLocked) {
      this.skMapSizeSelect.value = 'medium';
    } else if (this.skMapSizeOverridden) {
      this.skMapSizeSelect.value = this.skMapSizeManualValue;
    } else {
      this.skMapSizeSelect.value = preset === '1v1' ? 'small' : 'medium';
    }
    // The benchmark has its own map
    this.root.querySelector('#sk-map-panel')!.classList.toggle('hidden', preset === 'benchmark');
    for (const field of ['#sk-cheats-field', '#sk-share-field']) {
      this.root.querySelector(field)!.classList.toggle('hidden', preset === 'benchmark');
    }
    this.skMapPanel.show({
      mapId: this.skMapSelect.value,
      teams: preset === '1v1v1v1' ? 4 : 2,
      size: getMapSizeSpec(this.skMapSizeSelect.value).width,
    });
  }

  private applySkirmishMapCode(code: LayoutSettings): string | null {
    const problem = this.mapCodeProblem(code);
    if (problem) return problem;
    if (code.teams === 3) {
      return 'Offline matches have two or four teams. Host a multiplayer match to play this map.';
    }
    if (code.teams === 4) {
      this.presetSelect.value = '1v1v1v1';
    } else if (this.presetSelect.value === '1v1v1v1' || this.presetSelect.value === 'benchmark') {
      this.presetSelect.value = '1v1';
    }
    this.skMapSelect.value = code.mapId;
    this.skMapSizeOverridden = true;
    this.skMapSizeManualValue = SUPPORTED_MAP_SIZES.find((s) => s.width === code.size)!.id;
    this.presetSelect.dispatchEvent(new Event('change'));
    return null;
  }

  private applyHostMapCode(code: LayoutSettings): string | null {
    const problem = this.mapCodeProblem(code);
    if (problem) return problem;
    this.hostLobbyMapTypeSelect.value = getEnabledMaps().find((m) => m.id === code.mapId)!.label;
    this.hostLobbyTeamsSelect.value = String(code.teams);
    this.hostLobbyMapSizeSelect.value = SUPPORTED_MAP_SIZES.find((s) => s.width === code.size)!.id;
    this.pushHostSettings(code.seed);
    return null;
  }

  private mapCodeProblem({ mapId, teams, size }: LayoutSettings): string | null {
    const known =
      getEnabledMaps().some((m) => m.id === mapId) &&
      teams >= 2 &&
      teams <= 4 &&
      SUPPORTED_MAP_SIZES.some((s) => s.width === size);
    return known ? null : 'This version of the game does not have the map of this code.';
  }

  private pushHostSettings(seed?: number): void {
    if (!this.currentLobby) return;
    const map = getMapSpecByLabel(this.hostLobbyMapTypeSelect.value);
    const size = getMapSizeSpec(this.hostLobbyMapSizeSelect.value);
    const teams = Math.max(2, Math.min(4, Number(this.hostLobbyTeamsSelect.value) || 2));
    this.hostMapPanel.show({ mapId: map.id, teams, size: size.width, seed });
    this.callbacks.onUpdateLobbySettings({
      map_seed: this.hostMapPanel.seed,
      team_count: teams,
      map_type: map.label,
      map_size: size.id,
      ai_difficulty: clampAiDifficulty(Number(this.hostLobbyAiDifficultySelect.value)),
    });
  }

  /** Launches with the map that the panel shows, waiting for it if it is still being made. */
  private async launchSkirmish(): Promise<void> {
    this.clearAllErrors();
    const preset = this.presetSelect.value as SkirmishPresetId;
    const config = this.resolvePreset(preset, this.skMapPanel.seed);
    if (!config.isBenchmark) {
      const { settings } = this.skMapPanel;
      let layout = this.layouts.ready(settings);
      if (!layout) {
        this.skLaunchBtn.disabled = true;
        this.skLaunchBtn.textContent = 'Making the map…';
        const timeout = new Promise<null>((resolve) => window.setTimeout(resolve, LAYOUT_WAIT_MS, null));
        // Without a layout the match makes its own
        layout = await Promise.race([this.layouts.get(settings), timeout]);
        this.skLaunchBtn.disabled = false;
        this.skLaunchBtn.textContent = 'Launch Match';
        if (!this.isOpen || this.activeTab !== 'skirmish') return;
      }
      config.layout = layout?.bytes;
    }
    this.callbacks.onStartSkirmish(config);
    if (!config.isBenchmark) this.skMapPanel.matchStarted();
    this.close();
  }

  private syncServerHostInputs(nextHost: string, triggerReconnect: boolean, immediate = false): void {
    const normalized = nextHost.trim() || getDefaultGameServerHost();
    this.serverHost = nextHost;
    if (this.hostServerInput.value !== nextHost) {
      this.hostServerInput.value = nextHost;
    }
    if (this.joinServerInput.value !== nextHost) {
      this.joinServerInput.value = nextHost;
    }
    if (!triggerReconnect) return;
    // Skip redundant reconnect on blur/change if we already connected to this exact host
    if (
      immediate &&
      normalized === this.lastConnectedServerHost &&
      (this.serverStatus === 'connected' || this.serverStatus === 'connecting')
    ) {
      return;
    }
    if (this.serverEditTimer !== null) {
      window.clearTimeout(this.serverEditTimer);
      this.serverEditTimer = null;
    }
    const reconnect = () => {
      if (this.isOpen && (this.activeTab === 'host' || this.activeTab === 'join')) {
        this.lastConnectedServerHost = this.serverHost.trim() || getDefaultGameServerHost();
        this.callbacks.onEnsureServerConnected(this.serverHost);
      }
    };
    if (immediate) {
      reconnect();
    } else {
      this.serverEditTimer = window.setTimeout(reconnect, 280);
    }
  }

  private bindEvents(): void {
    this.leaveMatchBtn.addEventListener('click', () => {
      if (!this.isLeaveMatchArmed) {
        this.armLeaveMatch(true);
        return;
      }
      this.armLeaveMatch(false);
      this.callbacks.onLeaveMatch();
    });
    this.leaveMatchBtn.addEventListener('blur', () => this.armLeaveMatch(false));

    this.closeBtn.addEventListener('click', () => {
      if (!this.startupMode) this.close();
    });
    this.root.addEventListener('click', (e) => {
      if (e.target === this.root && !this.startupMode) this.close();
    });

    // Persistent Commander Name (localStorage)
    const persistName = (normalizeInput: boolean) => {
      const raw = this.commanderNameInput.value;
      if (normalizeInput || raw.trim().length > 0) {
        this.commanderName = saveCommanderName(raw);
        if (normalizeInput) {
          this.commanderNameInput.value = this.commanderName;
        }
      }
    };
    this.commanderNameInput.addEventListener('input', () => persistName(false));
    this.commanderNameInput.addEventListener('blur', () => persistName(true));
    this.commanderNameInput.addEventListener('change', () => persistName(true));

    // Rejoin Banner actions
    this.root
      .querySelector('#lobby-update-btn')!
      .addEventListener('click', () => void openNewestBuild());
    this.rejoinBtn.addEventListener('click', () => {
      if (this.otherBuildMatch && !this.savedSession) {
        window.location.assign(this.otherBuildMatch.page);
        return;
      }
      if (!this.savedSession) return;
      this.clearAllErrors();
      this.commanderName = saveCommanderName(this.commanderNameInput.value);
      this.commanderNameInput.value = this.commanderName;
      this.callbacks.onRejoinMatch(this.savedSession);
    });
    this.rejoinDismissBtn.addEventListener('click', () => {
      this.otherBuildMatch = null;
      this.savedSession = null;
      this.liveRejoinEntry = null;
      this.renderRejoinBanner();
      this.renderOpenLobbies();
      this.callbacks.onDismissSavedSession();
      if (this.activeTab !== 'host' && this.activeTab !== 'join' && !this.currentLobby) {
        this.lastConnectedServerHost = '';
        this.callbacks.onStopServerAutoConnect();
      }
    });

    // Tabs
    const tabs = this.root.querySelectorAll<HTMLButtonElement>('.tab-btn');
    tabs.forEach((btn) => {
      btn.addEventListener('click', () => {
        const tab = btn.dataset.tab as LobbyTabId;
        this.switchTab(tab);
      });
    });

    // Offline Skirmish
    this.presetSelect.addEventListener('change', () => {
      const preset = this.presetSelect.value as SkirmishPresetId;
      this.syncSkirmishMapOptions();
      this.updatePresetHint(preset);
      this.renderSkirmishAiControls(preset);
    });

    this.skMapSelect.addEventListener('change', () => this.syncSkirmishMapOptions());

    this.skMapSizeSelect.addEventListener('change', () => {
      this.skMapSizeOverridden = true;
      this.skMapSizeManualValue = getMapSizeSpec(this.skMapSizeSelect.value).id;
      this.syncSkirmishMapOptions();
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

    this.skLaunchBtn.addEventListener('click', () => void this.launchSkirmish());

    this.bugReportInput.addEventListener('change', () => {
      const f = this.bugReportInput.files?.[0];
      // Lets the user pick the same file again, whenever the first load is done.
      this.bugReportInput.value = '';
      if (!f) return;
      this.clearAllErrors();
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
        });
    });

    // Shared Game Server inputs (auto-connect + 1s retry, NO Connect button!)
    const bindServerInput = (inputEl: HTMLInputElement) => {
      inputEl.addEventListener('input', () => {
        this.syncServerHostInputs(inputEl.value, true, false);
      });
      inputEl.addEventListener('change', () => {
        this.syncServerHostInputs(inputEl.value.trim() || getDefaultGameServerHost(), true, true);
      });
      inputEl.addEventListener('keydown', (e) => {
        if (e.key === 'Enter') {
          this.syncServerHostInputs(inputEl.value.trim() || getDefaultGameServerHost(), true, true);
        }
      });
    };
    bindServerInput(this.hostServerInput);
    bindServerInput(this.joinServerInput);

    // Host Multiplayer: Create Match
    this.hostCreateBtn.addEventListener('click', () => {
      if (this.serverStatus !== 'connected') return;
      this.clearAllErrors();
      this.commanderName = saveCommanderName(this.commanderNameInput.value);
      this.commanderNameInput.value = this.commanderName;
      const matchName = this.hostMatchNameInput.value.trim() || 'Ochre Skirmish';
      const rawPlayers = Number(this.hostMaxPlayersInput.value);
      const maxPlayers = Math.max(2, Math.min(32, Math.round(Number.isFinite(rawPlayers) ? rawPlayers : 4)));
      this.hostMaxPlayersInput.value = String(maxPlayers);
      this.callbacks.onCreateMatch(matchName, maxPlayers, this.commanderName, randomSeed());
    });

    // Host Multiplayer: Lobby Settings
    const pushHostSettings = () => this.pushHostSettings();
    this.hostLobbyTeamsSelect.addEventListener('change', pushHostSettings);
    this.hostLobbyAiDifficultySelect.addEventListener('change', pushHostSettings);
    this.hostLobbyMapTypeSelect.addEventListener('change', pushHostSettings);
    this.hostLobbyMapSizeSelect.addEventListener('change', pushHostSettings);

    this.hostLeaveBtn.addEventListener('click', () => {
      this.clearAllErrors();
      this.callbacks.onLeaveLobby();
    });
    this.hostStartBtn.addEventListener('click', () => {
      this.clearAllErrors();
      this.callbacks.onStartHostedMatch();
    });

    // Join Multiplayer: Lobby Actions
    this.joinLeaveBtn.addEventListener('click', () => {
      this.clearAllErrors();
      this.callbacks.onLeaveLobby();
    });
    this.joinSpectateBtn.addEventListener('click', () => {
      this.clearAllErrors();
      this.callbacks.onSpectateLobby();
    });

    // Replay Viewer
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
      cpInput.value = ''; // lets the same file be picked again
      if (f) {
        this.callbacks.onLoadCheckpointFile(f);
        this.close();
      }
    });

    const fileInput = this.root.querySelector('#rp-file') as HTMLInputElement;
    fileInput.addEventListener('change', () => {
      const f = fileInput.files?.[0];
      fileInput.value = '';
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

  private clearAllErrors(): void {
    for (const el of [
      this.bugReportErrorEl,
      this.hostErrorEl,
      this.hostLobbyErrorEl,
      this.joinErrorEl,
      this.joinLobbyErrorEl,
    ]) {
      el.textContent = '';
      el.classList.add('hidden');
    }
  }

  public showLobbyError(message: string): void {
    const target =
      this.activeTab === 'host'
        ? this.currentLobby
          ? this.hostLobbyErrorEl
          : this.hostErrorEl
        : this.currentLobby
          ? this.joinLobbyErrorEl
          : this.joinErrorEl;
    target.textContent = message;
    target.classList.remove('hidden');
  }

  public switchTab(tab: LobbyTabId | 'multiplayer'): void {
    const normalized: LobbyTabId = tab === 'multiplayer' ? 'host' : tab;
    this.clearAllErrors();
    this.activeTab = normalized;
    this.root.querySelectorAll<HTMLButtonElement>('.tab-btn').forEach((b) => {
      b.classList.toggle('active', b.dataset.tab === normalized);
    });
    this.root.querySelector('#pane-skirmish')!.classList.toggle('hidden', normalized !== 'skirmish');
    this.root.querySelector('#pane-host')!.classList.toggle('hidden', normalized !== 'host');
    this.root.querySelector('#pane-join')!.classList.toggle('hidden', normalized !== 'join');
    this.root.querySelector('#pane-replay')!.classList.toggle('hidden', normalized !== 'replay');

    if (normalized === 'host' || normalized === 'join') {
      if (this.isOpen) {
        this.lastConnectedServerHost = this.getServerHost();
        this.callbacks.onEnsureServerConnected(this.serverHost);
      }
      this.renderActiveLobbyView();
    } else if (this.savedSession && this.isOpen) {
      this.lastConnectedServerHost = normalizeServerHost(this.savedSession.serverHost);
      this.callbacks.onEnsureServerConnected(this.savedSession.serverHost);
    } else if (!this.currentLobby) {
      this.lastConnectedServerHost = '';
      this.callbacks.onStopServerAutoConnect();
    }
    this.renderRejoinBanner();
  }

  public open(tab?: LobbyTabId | 'multiplayer'): void {
    this.clearAllErrors();
    this.startupMode = false;
    this.root.classList.remove('lobby-startup-backdrop');
    this.closeBtn.classList.remove('hidden');
    this.leaveMatchBtn.classList.remove('hidden');
    this.armLeaveMatch(false);
    this.isOpen = true;
    this.skMapPanel.refresh();
    this.root.classList.remove('hidden');
    if (tab) {
      this.switchTab(tab);
    } else if (this.activeTab === 'host' || this.activeTab === 'join') {
      this.lastConnectedServerHost = this.getServerHost();
      this.callbacks.onEnsureServerConnected(this.serverHost);
    } else if (this.savedSession) {
      this.lastConnectedServerHost = normalizeServerHost(this.savedSession.serverHost);
      this.callbacks.onEnsureServerConnected(this.savedSession.serverHost);
    }
    this.renderRejoinBanner();
  }

  private armLeaveMatch(armed: boolean): void {
    this.isLeaveMatchArmed = armed;
    this.leaveMatchBtn.textContent = armed ? 'Really leave?' : 'Leave Match';
  }

  public get currentTab(): LobbyTabId {
    return this.activeTab;
  }

  /** Opens without a match to go back to. */
  public openStartup(tab: LobbyTabId = 'skirmish'): void {
    this.clearAllErrors();
    this.startupMode = true;
    this.root.classList.add('lobby-startup-backdrop');
    this.closeBtn.classList.add('hidden');
    this.leaveMatchBtn.classList.add('hidden');
    this.isOpen = true;
    this.root.classList.remove('hidden');
    this.switchTab(tab);
  }

  public close(): void {
    this.clearAllErrors();
    this.startupMode = false;
    this.root.classList.remove('lobby-startup-backdrop');
    this.closeBtn.classList.remove('hidden');
    this.leaveMatchBtn.classList.remove('hidden');
    this.armLeaveMatch(false);
    this.isOpen = false;
    this.root.classList.add('hidden');
    if (this.serverEditTimer !== null) {
      window.clearTimeout(this.serverEditTimer);
      this.serverEditTimer = null;
    }
    this.callbacks.onStopServerAutoConnect();
  }

  public get visible(): boolean {
    return this.isOpen;
  }

  public get isStartup(): boolean {
    return this.startupMode;
  }

  public setServerStatus(status: LobbyServerStatus): void {
    if (this.serverStatus === status) return;
    this.serverStatus = status;
    if (status === 'offline') {
      this.liveRejoinEntry = null;
      if (this.currentLobby) {
        this.currentLobby = null;
        this.renderActiveLobbyView();
      }
      this.renderRejoinBanner();
    }
    this.renderConnectionStatus();
    this.renderOpenLobbies();
  }

  private renderConnectionStatus(): void {
    const label =
      this.serverStatus === 'connected'
        ? 'Connected'
        : this.serverStatus === 'connecting'
          ? 'Connecting…'
          : this.serverStatus === 'incompatible'
            ? 'Different version · retrying'
            : 'Offline · retrying';
    const cls =
      this.serverStatus === 'connected'
        ? 'mp-conn-pill mp-conn-online'
        : this.serverStatus === 'connecting'
          ? 'mp-conn-pill mp-conn-connecting'
          : 'mp-conn-pill mp-conn-offline';

    for (const el of [this.hostConnStatusEl, this.joinConnStatusEl]) {
      el.className = cls;
      const txt = el.querySelector('.mp-conn-text');
      if (txt) txt.textContent = label;
    }
    this.hostCreateBtn.disabled = this.serverStatus !== 'connected';
  }

  public updateLobbyList(msg: LobbyListMessage): void {
    this.openLobbies = Array.isArray(msg.lobbies) ? msg.lobbies : [];
    const hadSessionOnThisHost =
      this.savedSession !== null &&
      normalizeServerHost(this.serverHost) === normalizeServerHost(this.savedSession.serverHost);
    this.syncLiveRejoinEntry();
    if (hadSessionOnThisHost && !this.liveRejoinEntry && this.serverStatus === 'connected') {
      // Authoritative lobby_list confirmed the saved match is no longer active on this server
      this.savedSession = null;
      this.callbacks.onDismissSavedSession();
    }
    this.renderRejoinBanner();
    this.renderOpenLobbies();
  }

  private renderOpenLobbies(): void {
    if (this.serverStatus !== 'connected') {
      const key = `status:${this.serverStatus}`;
      if (key === this.lastRenderedLobbyListKey) return;
      this.lastRenderedLobbyListKey = key;
      const copy =
        this.serverStatus === 'connecting'
          ? 'Connecting to game server…'
          : this.serverStatus === 'incompatible'
            ? 'This server runs a different version of the game. Looking again every 10s…'
            : 'Game server offline — retrying every 1s…';
      this.joinLobbyListEl.innerHTML = `<div class="mp-empty-state">${copy}</div>`;
      return;
    }

    const rejoinEntry = this.savedSession && this.liveRejoinEntry ? this.liveRejoinEntry : null;
    const open = this.openLobbies.filter((l) => !l.in_progress);
    const key = `open:${rejoinEntry ? `${rejoinEntry.match_id}:${rejoinEntry.match_name}:${rejoinEntry.human_count}` : 'none'}:${JSON.stringify(open)}`;
    if (key === this.lastRenderedLobbyListKey) return;
    this.lastRenderedLobbyListKey = key;

    if (!rejoinEntry && open.length === 0) {
      this.joinLobbyListEl.innerHTML = `<div class="mp-empty-state">No open matches found</div>`;
      return;
    }

    this.joinLobbyListEl.innerHTML = '';

    if (rejoinEntry && this.savedSession) {
      const sessionSnapshot = this.savedSession;
      const row = document.createElement('div');
      row.className = 'mp-directory-row mp-directory-row-rejoin';
      row.dataset.matchId = String(rejoinEntry.match_id);

      const info = document.createElement('div');
      info.className = 'mp-directory-info';
      info.innerHTML = `
        <div class="mp-directory-title">
          ${escapeHtml(rejoinEntry.match_name)}
          <span class="mp-inprogress-tag">In Progress</span>
        </div>
        <div class="mp-directory-meta">
          <span>Host: <strong>${escapeHtml(rejoinEntry.host_name)}</strong></span>
          <span>Players: <strong>${rejoinEntry.human_count} / ${rejoinEntry.max_players}</strong></span>
          <span>${rejoinEntry.team_count} Teams</span>
          <span>${escapeHtml(formatMapSizeBadge(rejoinEntry.map_size, rejoinEntry.map_width, rejoinEntry.map_height))}</span>
          <span>${escapeHtml(rejoinEntry.map_type)}</span>
        </div>
      `;

      const rejoinBtn = document.createElement('button');
      rejoinBtn.className = 'cmd-btn cmd-primary mp-rejoin-row-btn';
      rejoinBtn.dataset.rejoinMatchId = String(rejoinEntry.match_id);
      rejoinBtn.textContent = 'Rejoin';
      rejoinBtn.addEventListener('click', () => {
        this.clearAllErrors();
        this.commanderName = saveCommanderName(this.commanderNameInput.value);
        this.commanderNameInput.value = this.commanderName;
        this.callbacks.onRejoinMatch(sessionSnapshot);
      });

      row.appendChild(info);
      row.appendChild(rejoinBtn);
      this.joinLobbyListEl.appendChild(row);
    }

    for (const entry of open) {
      const row = document.createElement('div');
      row.className = 'mp-directory-row';
      row.dataset.matchId = String(entry.match_id);

      const info = document.createElement('div');
      info.className = 'mp-directory-info';
      info.innerHTML = `
        <div class="mp-directory-title">${escapeHtml(entry.match_name)}</div>
        <div class="mp-directory-meta">
          <span>Host: <strong>${escapeHtml(entry.host_name)}</strong></span>
          <span>Players: <strong>${entry.human_count} / ${entry.max_players}</strong></span>
          <span>${entry.team_count} Teams</span>
          <span>${escapeHtml(formatMapSizeBadge(entry.map_size, entry.map_width, entry.map_height))}</span>
          <span>${escapeHtml(entry.map_type)}</span>
        </div>
      `;

      const joinBtn = document.createElement('button');
      joinBtn.className = 'cmd-btn cmd-primary mp-join-row-btn';
      joinBtn.textContent = 'Join';
      joinBtn.addEventListener('click', () => {
        this.clearAllErrors();
        this.commanderName = saveCommanderName(this.commanderNameInput.value);
        this.commanderNameInput.value = this.commanderName;
        this.callbacks.onJoinLobby(entry.match_id, this.commanderName);
      });

      row.appendChild(info);
      row.appendChild(joinBtn);
      this.joinLobbyListEl.appendChild(row);
    }
  }

  public updateLobbyDetail(lobby: LobbyDetailMessage): void {
    this.clearAllErrors();
    this.currentLobby = lobby;
    const isHost = lobby.host_client_id === lobby.your_client_id;
    // Automatically align active tab to Host vs Join lobby view (including host transfer!)
    if (isHost && this.activeTab !== 'host') {
      this.switchTab('host');
      return;
    }
    if (!isHost && this.activeTab !== 'join') {
      this.switchTab('join');
      return;
    }
    this.renderActiveLobbyView();
  }

  public handleLobbyLeft(_msg?: LobbyLeftMessage): void {
    this.currentLobby = null;
    this.renderActiveLobbyView();
  }

  private renderActiveLobbyView(): void {
    const lobby = this.currentLobby;
    const isHost = lobby !== null && lobby.host_client_id === lobby.your_client_id;

    // Host tab views
    const showHostLobby = lobby !== null && isHost;
    this.hostCreateView.classList.toggle('hidden', showHostLobby);
    this.hostLobbyView.classList.toggle('hidden', !showHostLobby);

    // Join tab views
    const showJoinLobby = lobby !== null && !isHost;
    this.joinDirectoryView.classList.toggle('hidden', showJoinLobby);
    this.joinLobbyView.classList.toggle('hidden', !showJoinLobby);
    this.renderRejoinBanner();

    // Keep `#mp-lobby-ai-difficulty` unique and always bound to the active lobby view
    // (editable `<select>` for Host, read-only summary pill for Joiners)
    if (showJoinLobby) {
      this.hostLobbyAiDifficultySelect.id = 'host-lobby-ai-difficulty';
    } else {
      this.joinLobbyMetaEl.innerHTML = '';
      this.hostLobbyAiDifficultySelect.id = 'mp-lobby-ai-difficulty';
    }

    if (!lobby) return;

    const lobbyAiDifficulty = clampAiDifficulty(lobby.ai_difficulty);

    const specText =
      lobby.spectators.length > 0
        ? `Spectators (${lobby.spectators.length}): ${lobby.spectators
            .map((s) => (s.client_id === lobby.your_client_id ? `${s.name} (You)` : s.name))
            .join(', ')}`
        : 'Spectators: None';

    if (showHostLobby) {
      this.hostLobbyTitleEl.textContent = lobby.match_name;
      const occupiedCount = lobby.slots.filter((s) => s.occupant.kind !== 'unoccupied').length;
      this.hostLobbyCountEl.textContent = `${occupiedCount} / ${lobby.max_players} slots · ${lobby.connected_humans.length} human${lobby.connected_humans.length === 1 ? '' : 's'}`;

      this.hostLobbyTeamsSelect.value = String(lobby.team_count);
      this.hostLobbyAiDifficultySelect.value = String(lobbyAiDifficulty);
      if (
        Array.from(this.hostLobbyMapTypeSelect.options).some((o) => o.value === lobby.map_type)
      ) {
        this.hostLobbyMapTypeSelect.value = lobby.map_type;
      }
      this.hostLobbyMapSizeSelect.value =
        lobby.map_size || defaultMapSizeForPlayers(lobby.max_players);
      this.hostMapPanel.show({
        mapId: getMapSpecByLabel(lobby.map_type).id,
        teams: lobby.team_count,
        size: lobby.map_width ?? getMapSizeSpec(lobby.map_size).width,
        seed: lobby.map_seed,
      });

      // Build map of human client_id -> current slot_index for clear swap hints
      const humanSlotMap = new Map<number, number>();
      for (const s of lobby.slots) {
        if (s.occupant.kind === 'human') {
          humanSlotMap.set(s.occupant.client_id, s.slot_index);
        }
      }

      this.hostSlotListEl.innerHTML = '';
      for (const slot of lobby.slots) {
        const row = document.createElement('div');
        row.className = 'mp-slot-row';
        row.dataset.slotIndex = String(slot.slot_index);

        const teamColor = TEAM_COLORS[slot.team_id] ?? '#8f9bb0';
        const badge = document.createElement('div');
        badge.className = 'mp-slot-team';
        badge.innerHTML = `
          <span class="mp-slot-num">#${slot.slot_index + 1}</span>
          <span class="ai-team-dot" style="background:${teamColor};"></span>
          <span>Team ${slot.team_id + 1}</span>
        `;

        const sel = document.createElement('select');
        sel.className = 'mp-slot-select';
        sel.dataset.slotIndex = String(slot.slot_index);
        sel.setAttribute('aria-label', `Slot ${slot.slot_index + 1} occupant`);

        const humanGroup = document.createElement('optgroup');
        humanGroup.label = 'Players';
        for (const h of lobby.connected_humans) {
          const opt = document.createElement('option');
          opt.value = `human:${h.client_id}`;
          const curSlot = humanSlotMap.get(h.client_id);
          const youTag = h.client_id === lobby.your_client_id ? ' (You)' : '';
          const swapTag =
            curSlot !== undefined && curSlot !== slot.slot_index
              ? ` · swap #${curSlot + 1}`
              : curSlot === undefined
                ? ' · spectator'
                : '';
          opt.textContent = `${h.name}${youTag}${swapTag}`;
          if (slot.occupant.kind === 'human' && slot.occupant.client_id === h.client_id) {
            opt.selected = true;
          }
          humanGroup.appendChild(opt);
        }
        sel.appendChild(humanGroup);

        const botGroup = document.createElement('optgroup');
        botGroup.label = 'AI Bots';
        for (const p of this.aiCatalog) {
          const opt = document.createElement('option');
          opt.value = `bot:${p.id}`;
          opt.textContent = `AI: ${formatAiOptionLabel(p)}`;
          if (slot.occupant.kind === 'bot' && slot.occupant.profile === p.id) {
            opt.selected = true;
          }
          botGroup.appendChild(opt);
        }
        sel.appendChild(botGroup);

        const unoccOpt = document.createElement('option');
        unoccOpt.value = 'unoccupied';
        unoccOpt.textContent = 'Unoccupied';
        if (slot.occupant.kind === 'unoccupied') {
          unoccOpt.selected = true;
        }
        sel.appendChild(unoccOpt);

        sel.addEventListener('change', () => {
          const val = sel.value;
          if (val === 'unoccupied') {
            this.callbacks.onAssignSlot(slot.slot_index, { kind: 'unoccupied' });
          } else if (val.startsWith('human:')) {
            const clientId = Number(val.slice(6));
            if (Number.isFinite(clientId)) {
              this.callbacks.onAssignSlot(slot.slot_index, {
                kind: 'human',
                client_id: clientId,
              });
            }
          } else if (val.startsWith('bot:')) {
            this.callbacks.onAssignSlot(slot.slot_index, {
              kind: 'bot',
              profile: val.slice(4),
            });
          }
        });

        row.appendChild(badge);
        row.appendChild(sel);
        this.hostSlotListEl.appendChild(row);
      }

      this.hostSpectatorsEl.textContent = specText;
    }

    if (showJoinLobby) {
      this.joinLobbyTitleEl.textContent = lobby.match_name;
      this.joinLobbyMetaEl.innerHTML = `
        <span class="mp-meta-chip">${lobby.map_seed === STANDARD_LAYOUT_SEED ? 'Standard layout' : `Seed #${lobby.map_seed}`}</span>
        <span class="mp-meta-chip">${lobby.team_count} Teams</span>
        <span class="mp-meta-chip">${escapeHtml(formatMapSizeBadge(lobby.map_size, lobby.map_width, lobby.map_height))}</span>
        <span class="mp-meta-chip">${escapeHtml(lobby.map_type)}</span>
        <span class="mp-meta-chip" id="mp-lobby-ai-difficulty" data-ai-difficulty="${lobbyAiDifficulty}">AI: ${escapeHtml(formatAiDifficultyLabel(lobbyAiDifficulty))}</span>
      `;
      this.joinMapPanel.show({
        mapId: getMapSpecByLabel(lobby.map_type).id,
        teams: lobby.team_count,
        size: lobby.map_width ?? getMapSizeSpec(lobby.map_size).width,
        seed: lobby.map_seed,
      });

      const isLocalSpectating = lobby.spectators.some((s) => s.client_id === lobby.your_client_id);
      this.joinSpectateBtn.disabled = isLocalSpectating;
      this.joinSpectateBtn.textContent = isLocalSpectating ? 'Spectating' : 'Spectate';

      this.joinSlotListEl.innerHTML = '';
      for (const slot of lobby.slots) {
        const row = document.createElement('div');
        row.className = 'mp-slot-row mp-slot-row-readonly';
        row.dataset.slotIndex = String(slot.slot_index);

        const teamColor = TEAM_COLORS[slot.team_id] ?? '#8f9bb0';
        const badge = document.createElement('div');
        badge.className = 'mp-slot-team';
        badge.innerHTML = `
          <span class="mp-slot-num">#${slot.slot_index + 1}</span>
          <span class="ai-team-dot" style="background:${teamColor};"></span>
          <span>Team ${slot.team_id + 1}</span>
        `;

        const occ = document.createElement('div');
        occ.className = 'mp-slot-occupant';
        if (slot.occupant.kind === 'human') {
          const isYou = slot.occupant.client_id === lobby.your_client_id;
          const isSlotHost = slot.occupant.client_id === lobby.host_client_id;
          const tags = [isYou ? 'You' : '', isSlotHost ? 'Host' : '']
            .filter(Boolean)
            .map((t) => `<span class="mp-role-tag">${t}</span>`)
            .join('');
          occ.title = slot.occupant.name;
          occ.innerHTML = `<strong class="mp-occ-name">${escapeHtml(slot.occupant.name)}</strong>${tags}`;
          if (isYou) row.classList.add('mp-slot-row-self');
        } else if (slot.occupant.kind === 'bot') {
          const botLabel = `AI · ${this.getBotDisplayName(slot.occupant.profile)}`;
          occ.title = botLabel;
          occ.innerHTML = `<span class="mp-occ-bot">${escapeHtml(botLabel)}</span>`;
        } else {
          occ.title = 'Unoccupied';
          occ.innerHTML = `<span class="mp-occ-empty">Unoccupied</span>`;
        }

        row.appendChild(badge);
        row.appendChild(occ);

        if (slot.occupant.kind === 'unoccupied' || slot.occupant.kind === 'bot') {
          const swapBtn = document.createElement('button');
          swapBtn.className = 'cmd-btn mp-swap-btn';
          swapBtn.dataset.takeSlot = String(slot.slot_index);
          swapBtn.textContent = isLocalSpectating ? 'Join Slot' : 'Swap';
          swapBtn.addEventListener('click', () => {
            this.clearAllErrors();
            this.callbacks.onTakeSlot(slot.slot_index);
          });
          row.appendChild(swapBtn);
        } else {
          const spacer = document.createElement('span');
          spacer.className = 'mp-swap-spacer';
          row.appendChild(spacer);
        }

        this.joinSlotListEl.appendChild(row);
      }

      this.joinSpectatorsEl.textContent = specText;
    }
  }

  public updateReplayCount(keyframes: number): void {
    this.replayInfoEl.textContent =
      keyframes > 0
        ? `Buffered ${keyframes} live match keyframes in memory (ready for instant scrubbing), or load a saved replay file from disk.`
        : 'Waiting for match keyframes to buffer, or load a saved replay file from disk.';
  }
}
