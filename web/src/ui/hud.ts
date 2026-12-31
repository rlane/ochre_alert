import {
  BuildingFlags,
  BuildingKind,
  UNIT_STRIDE_WORDS,
  UnitKind,
  UnitWord,
  isCivilian,
} from '../bridge/abi';
import { derrickIncome, garrisonCapacity, vars } from '../bridge/gameVars';
import { BUILDING_NAMES, UNIT_NAMES } from '../bridge/names';
import { isProductionBuilding } from '../bridge/production';
import { heliPassengers } from '../bridge/records';
import type { SimBridge } from '../bridge/simBridge';
import {
  HELP_SECTIONS,
  describeHelpRow,
  getAction,
  shownActions,
  type Action,
} from '../input/hotkeys';
import type { InputController, ToastLevel } from '../input/inputController';
import type { ConnectionPhase } from '../net/netClient';
import type { ReplayPlayer } from '../net/replayPlayer';
import type { PingKind } from '../renderer/vfx/teamMarks';
import { getBuildInfo } from '../buildInfo';
import { BotThoughtFeed } from './botThoughts';
import { spectatorViewOptions } from './matchInfo';
import { collectSelectionEffects } from './selectionEffects';
import { collectSpottingEffects } from './spottingEffects';

export interface HudCallbacks {
  onOpenLobby: () => void;
  onSpectatorViewChange: (teamView: number | 'omniscient') => void;
  onExitReplay: () => void;
  onRematch: () => void;
  onRewind?: () => void;
  onToggleMute: () => boolean;
  onLeaveReconnectingMatch?: () => void;
}

function escapeHtml(text: string): string {
  return text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;');
}

function renderHelp(): string {
  return HELP_SECTIONS.map(({ title, rows }) => {
    const rowsHtml = rows.map(describeHelpRow).map(
      ({ keys, text }) =>
        `<div class="help-row"><kbd>${escapeHtml(keys)}</kbd><span>${escapeHtml(text)}</span></div>`
    );
    return `<div>
      <div class="help-section-title">${escapeHtml(title)}</div>
      ${rowsHtml.join('')}
    </div>`;
  }).join('');
}

const ARTILLERY_KEY = getAction('artillery').hotkey!.label;
const SMOKE_KEY = getAction('smoke').hotkey!.label;

/**
 * Minimalist Command & Conquer-inspired gameplay HUD:
 * - Zero debug/engineering chrome, zero FoW toggle button, zero lower-right reference box
 * - Top-left: Team cooperation tools (Attack/Defend/Scrap/Repair Pings, Draw, Lobby)
 * - Top-right: Economy (Credits, +10/s, Cap) + fixed-width padded Tick Time & rolling FPS
 * - Bottom-left: Context-sensitive, layout-stable Selection & Command Card (multi-building aware)
 * - Bottom-right: Single compact `?` Help button toggling the clean Keybindings Help Modal
 * - Unobtrusive `PAUSED` badge when offline skirmish is paused
 */
export class HudOverlay {
  private readonly sim: SimBridge;
  private readonly input: InputController;
  private readonly replay: ReplayPlayer;
  private readonly callbacks: HudCallbacks;

  private readonly mpRttBadge: HTMLElement;
  private readonly creditsVal: HTMLElement;
  private readonly incomeVal: HTMLElement;
  private readonly capVal: HTMLElement;
  private readonly tickVal: HTMLElement;
  private readonly fpsVal: HTMLElement;
  private readonly selHeader: HTMLElement;
  private readonly selTitleVal: HTMLElement;
  private readonly selBody: HTMLElement;
  private readonly selEffects: HTMLElement;
  private readonly cmdBar: HTMLElement;
  private readonly pausedBanner: HTMLElement;
  private readonly reconnectBanner: HTMLElement;
  private readonly reconnectBannerText: HTMLElement;
  private readonly toastBanner: HTMLElement;
  private readonly replayBar: HTMLElement;
  private readonly replaySlider: HTMLInputElement;
  private readonly replayTickLabel: HTMLElement;
  private readonly replayPlayBtn: HTMLButtonElement;
  private readonly spectatorSelect: HTMLSelectElement;
  private spectatorOptionsHtml = spectatorViewOptions([0, 1]);
  private readonly victoryOverlay: HTMLElement;
  private readonly victoryTitle: HTMLElement;
  private readonly victorySub: HTMLElement;
  private readonly victoryRewindBtn: HTMLButtonElement;
  private readonly rewindBtn: HTMLButtonElement;
  private readonly helpModal: HTMLElement;
  private readonly muteBtn: HTMLButtonElement;
  private readonly drawBtn: HTMLButtonElement;
  private readonly artilleryBtn: HTMLButtonElement;
  private readonly artilleryLabel: HTMLElement;
  private readonly artilleryCdOverlay: HTMLElement;
  private readonly smokeBtn: HTMLButtonElement;
  private readonly smokeLabel: HTMLElement;
  private readonly smokeCdOverlay: HTMLElement;
  private readonly pingButtons: NodeListOf<HTMLButtonElement>;
  public readonly botThoughts: BotThoughtFeed;

  private lastHudUpdate = 0;
  private fpsWindowStartMs = 0;
  private fpsFrameCount = 0;
  private displayedFps = 60;
  private shownActionIds = '';
  private lastSelBodyHtml = '';
  private lastSelEffectsHtml = '';
  private toastTimer: number | null = null;
  private helpOpen = false;
  public netRttMs = 0;
  public netRxKBps = 0;
  public netTxKBps = 0;

  constructor(
    root: HTMLElement,
    sim: SimBridge,
    input: InputController,
    replay: ReplayPlayer,
    callbacks: HudCallbacks
  ) {
    this.sim = sim;
    this.input = input;
    this.replay = replay;
    this.callbacks = callbacks;

    const buildInfo = getBuildInfo();
    root.innerHTML = `
      <div class="hud-top-region">
        <div class="hud-top">
          <div class="hud-panel hud-team-tools">
            <button class="cmd-btn ping-btn" data-ping="attack" title="Ping Attack location"><svg class="hud-ico" viewBox="0 0 16 16"><circle cx="8" cy="8" r="5.5"/><path d="M8 1v3M8 12v3M1 8h3M12 8h3"/></svg>Atk</button>
            <button class="cmd-btn ping-btn" data-ping="defend" title="Ping Defend location"><svg class="hud-ico" viewBox="0 0 16 16"><path d="M8 1.5L13.5 4v4c0 3.3-2.3 5.5-5.5 6.5C4.8 13.5 2.5 11.3 2.5 8V4L8 1.5z"/></svg>Def</button>
            <button class="cmd-btn ping-btn" data-ping="scrap" title="Ping Scrap salvage location"><svg class="hud-ico" viewBox="0 0 16 16"><polygon points="8,1.5 13.5,5 13.5,11 8,14.5 2.5,11 2.5,5"/><circle cx="8" cy="8" r="2"/></svg>Scrap</button>
            <button class="cmd-btn ping-btn" data-ping="repair" title="Ping Repair needed"><svg class="hud-ico" viewBox="0 0 16 16"><path d="M8 2.5v11M2.5 8h11"/></svg>Rep</button>
            <button class="cmd-btn" id="btn-draw" title="Freehand drawing (or Alt+Drag)"><svg class="hud-ico" viewBox="0 0 16 16"><path d="M2.5 13.5l2.5-.6L13 4.9 11.1 3l-8 8-.6 2.5z"/></svg>Draw</button>
            <select id="spec-view" class="cmd-btn hidden" title="Spectator Vision Mode">
              ${this.spectatorOptionsHtml}
            </select>
          </div>

          <div class="hud-panel hud-economy">
            <span class="badge badge-ok badge-mp-net hidden" id="hud-mp-rtt">MP   0MS  ↓ 0.0 ↑ 0.0 KB/S</span>
            <div class="metric">
              <span class="metric-label">Credits</span>
              <div>
                <span class="credits-val" id="hud-credits">$1,500</span>
                <span class="income-rate" id="hud-income">+10/s</span>
              </div>
            </div>
            <div class="metric" title="Weighted Supply (Eng: 1, Inf: 1, Tank: 3, Heli: 4)">
              <span class="metric-label">Cap</span>
              <span class="metric-value" id="hud-cap">0 / 120</span>
            </div>
            <div class="metric">
              <span class="metric-label">Tick</span>
              <span class="metric-value metric-fixed-tick" id="hud-tick">  0.0ms</span>
            </div>
            <div class="metric">
              <span class="metric-label">FPS</span>
              <span class="metric-value metric-fixed-fps" id="hud-fps"> 60</span>
            </div>
          </div>
        </div>

        <div class="hud-second-row">
        <div class="bot-thoughts" id="bot-thoughts"></div>
        <div class="hud-abilities" id="hud-abilities">
          <button class="ability-btn ability-artillery" id="btn-artillery">
            <div class="ability-content">
              <svg class="ability-ico" viewBox="0 0 32 32" aria-hidden="true">
                <circle cx="16" cy="16" r="10.5" stroke-width="1.8" opacity="0.72"/>
                <path d="M16 2.5v5.5M16 24v5.5M2.5 16H8M24 16h5.5" stroke-width="2"/>
                <path d="M12.5 19.5l7.2-7.2c1.2-1.2 2.9-1.7 3.8-1.4.3.9-.2 2.6-1.4 3.8l-7.2 7.2-3.4 1 1-3.4z" fill="currentColor" stroke="currentColor" stroke-width="1"/>
              </svg>
              <span class="ability-label" id="btn-artillery-label"></span>
            </div>
            <div class="ability-cd-overlay hidden" id="btn-artillery-cd"></div>
          </button>
          <button class="ability-btn ability-smoke" id="btn-smoke">
            <div class="ability-content">
              <svg class="ability-ico" viewBox="0 0 32 32" aria-hidden="true">
                <path d="M9.5 21.5h13a4.5 4.5 0 0 0 .6-8.95A6.2 6.2 0 0 0 11.2 10a4.8 4.8 0 0 0-1.7 9.3" fill="currentColor" fill-opacity="0.24" stroke-width="1.9"/>
                <circle cx="12.5" cy="16.5" r="2.2" fill="currentColor" fill-opacity="0.45" stroke="none"/>
                <circle cx="18.2" cy="15.2" r="2.8" fill="currentColor" fill-opacity="0.45" stroke="none"/>
                <rect x="13" y="23" width="6" height="5.5" rx="1.2" fill="currentColor" fill-opacity="0.72" stroke-width="1.4"/>
                <path d="M16 21.5v1.5" stroke-width="1.6"/>
              </svg>
              <span class="ability-label" id="btn-smoke-label"></span>
            </div>
            <div class="ability-cd-overlay hidden" id="btn-smoke-cd"></div>
          </button>
        </div>
        </div>
      </div>

      <div id="paused-banner" class="paused-banner hidden">PAUSED</div>

      <div id="reconnect-banner" class="reconnect-banner hidden">
        <span class="reconnect-banner-dot"></span>
        <span id="reconnect-banner-text">Reconnecting to match…</span>
        <button class="cmd-btn reconnect-leave-btn" id="btn-reconnect-leave">Leave</button>
      </div>

      <div id="toast-banner" class="toast-banner hidden"></div>

      <div id="replay-bar" class="hud-panel replay-bar hidden">
        <span class="hud-title">REPLAY</span>
        <button class="cmd-btn" id="rp-play">Play</button>
        <button class="cmd-btn" id="rp-speed">1x</button>
        <input type="range" id="rp-slider" class="zoom-slider" min="0" max="1" value="0" />
        <span class="metric-value" id="rp-tick">Tick #0</span>
        <button class="cmd-btn" id="rp-exit">Exit Replay</button>
      </div>

      <div id="victory-overlay" class="victory-overlay hidden">
        <div class="victory-card">
          <div id="victory-title" class="victory-title">VICTORY</div>
          <div id="victory-sub" class="victory-sub">All enemy production structures neutralized.</div>
          <div style="display:flex;gap:10px;justify-content:center;margin-top:16px;">
            <button class="cmd-btn hidden" id="btn-victory-rewind" title="Rewind 30 seconds">Rewind 30s</button>
            <button class="cmd-btn cmd-primary" id="btn-rematch">Play Again</button>
            <button class="cmd-btn" id="btn-victory-lobby">Open Lobby</button>
          </div>
        </div>
      </div>

      <div id="help-modal" class="modal-backdrop hidden">
        <div class="modal-card">
          <div class="modal-header">
            <div>
              <div class="modal-title">CONTROLS &amp; KEYBINDINGS</div>
            </div>
            <button class="cmd-btn" id="help-close">Close</button>
          </div>
          <div class="help-grid"></div>
          <div class="build-stamp help-build-stamp" title="${escapeHtml(buildInfo.title)}">${escapeHtml(buildInfo.label)}</div>
        </div>
      </div>

      <div class="hud-bottom">
        <div class="hud-panel hud-selection">
          <div class="hud-selection-header hidden" id="hud-sel-header">
            <span class="hud-title" id="hud-sel-title"></span>
          </div>
          <div id="hud-sel-body" class="selection-empty"></div>
          <div id="hud-sel-effects" class="selection-effects hidden"></div>
          <div class="cmd-bar" id="hud-cmd-bar"></div>
        </div>

        <div class="hud-corner-tools">
          <button class="hud-help-btn hud-rewind-btn hidden" id="btn-rewind" title="Rewind 30 seconds" aria-label="Rewind 30 seconds"><svg class="hud-ico" viewBox="0 0 16 16"><path d="M2.5 4.5v3.5h3.5"/><path d="M3.2 8a5 5 0 1 0 1.4-3.5L2.5 8"/><path d="M8 5.2v3l2 1.2"/></svg><span>-30s</span></button>
          <button class="hud-help-btn hud-lobby-btn" id="btn-lobby" title="Open Lobby &amp; Match Menu"><svg class="hud-ico" viewBox="0 0 16 16"><path d="M2 4h12M2 8h12M2 12h12"/></svg>Lobby</button>
          <button class="hud-help-btn" id="btn-thoughts"><svg class="hud-ico" viewBox="0 0 16 16"><path d="M2.5 3h11v7.5H8L4.8 13.5v-3H2.5z"/><path d="M5.2 6.8h.1M8 6.8h.1M10.8 6.8h.1"/></svg></button>
          <button class="hud-help-btn" id="btn-mute" title="Toggle Audio Mute" aria-label="Toggle Audio Mute"><svg class="hud-ico" viewBox="0 0 16 16"><polygon points="2.5,6 5.8,6 9.5,3 9.5,13 5.8,10 2.5,10"/><path d="M11.8 5.2a3.8 3.8 0 0 1 0 5.6"/><path d="M13.6 3.5a6.2 6.2 0 0 1 0 9"/></svg></button>
          <button class="hud-help-btn" id="btn-help" title="Controls & Keybindings (?)" aria-label="Controls Help">?</button>
        </div>
      </div>
    `;

    this.mpRttBadge = root.querySelector('#hud-mp-rtt')!;
    this.creditsVal = root.querySelector('#hud-credits')!;
    this.incomeVal = root.querySelector('#hud-income')!;
    this.capVal = root.querySelector('#hud-cap')!;
    this.tickVal = root.querySelector('#hud-tick')!;
    this.fpsVal = root.querySelector('#hud-fps')!;
    this.selHeader = root.querySelector('#hud-sel-header')!;
    this.selTitleVal = root.querySelector('#hud-sel-title')!;
    this.selBody = root.querySelector('#hud-sel-body')!;
    this.selEffects = root.querySelector('#hud-sel-effects')!;
    this.cmdBar = root.querySelector('#hud-cmd-bar')!;
    this.pausedBanner = root.querySelector('#paused-banner')!;
    this.reconnectBanner = root.querySelector('#reconnect-banner')!;
    this.reconnectBannerText = root.querySelector('#reconnect-banner-text')!;
    this.toastBanner = root.querySelector('#toast-banner')!;
    this.replayBar = root.querySelector('#replay-bar')!;
    this.replaySlider = root.querySelector('#rp-slider') as HTMLInputElement;
    this.replayTickLabel = root.querySelector('#rp-tick')!;
    this.replayPlayBtn = root.querySelector('#rp-play') as HTMLButtonElement;
    this.spectatorSelect = root.querySelector('#spec-view') as HTMLSelectElement;
    this.victoryOverlay = root.querySelector('#victory-overlay')!;
    this.victoryTitle = root.querySelector('#victory-title')!;
    this.victorySub = root.querySelector('#victory-sub')!;
    this.victoryRewindBtn = root.querySelector('#btn-victory-rewind') as HTMLButtonElement;
    this.rewindBtn = root.querySelector('#btn-rewind') as HTMLButtonElement;
    this.helpModal = root.querySelector('#help-modal')!;
    this.muteBtn = root.querySelector('#btn-mute') as HTMLButtonElement;
    this.drawBtn = root.querySelector('#btn-draw') as HTMLButtonElement;
    this.artilleryBtn = root.querySelector('#btn-artillery') as HTMLButtonElement;
    this.artilleryLabel = root.querySelector('#btn-artillery-label')!;
    this.artilleryCdOverlay = root.querySelector('#btn-artillery-cd')!;
    this.smokeBtn = root.querySelector('#btn-smoke') as HTMLButtonElement;
    this.smokeLabel = root.querySelector('#btn-smoke-label')!;
    this.smokeCdOverlay = root.querySelector('#btn-smoke-cd')!;
    this.pingButtons = root.querySelectorAll<HTMLButtonElement>('.ping-btn');
    this.botThoughts = new BotThoughtFeed(
      root.querySelector('#bot-thoughts')!,
      root.querySelector('#btn-thoughts')!
    );

    this.bindStaticButtons(root);
  }

  private bindStaticButtons(root: HTMLElement): void {
    root.querySelector('#btn-lobby')!.addEventListener('click', () => this.callbacks.onOpenLobby());
    this.rewindBtn.addEventListener('click', () => this.callbacks.onRewind?.());
    this.victoryRewindBtn.addEventListener('click', () => {
      this.victoryOverlay.classList.add('hidden');
      this.callbacks.onRewind?.();
    });
    this.muteBtn.addEventListener('click', () => {
      const muted = this.callbacks.onToggleMute();
      this.setMuteVisual(muted);
    });
    root.querySelector('#btn-help')!.addEventListener('click', () => this.toggleHelp());
    root.querySelector('#help-close')!.addEventListener('click', () => this.closeHelp());
    this.helpModal.addEventListener('click', (e) => {
      if (e.target === this.helpModal) this.closeHelp();
    });

    this.drawBtn.addEventListener('click', () => {
      this.input.setDrawMode(!this.input.drawModeActive);
    });
    this.artilleryBtn.addEventListener('click', () => {
      this.input.toggleArtilleryMode();
    });
    this.smokeBtn.addEventListener('click', () => {
      this.input.toggleSmokeMode();
    });
    this.pingButtons.forEach((btn) => {
      btn.addEventListener('click', () => {
        const kind = btn.dataset.ping as PingKind;
        this.input.setPingMode(kind);
      });
    });

    this.spectatorSelect.addEventListener('change', () => {
      const val = this.spectatorSelect.value;
      this.callbacks.onSpectatorViewChange(val === 'omniscient' ? 'omniscient' : Number(val));
    });

    this.replayPlayBtn.addEventListener('click', () => {
      this.replay.playing = !this.replay.playing;
    });
    const speedBtn = root.querySelector('#rp-speed') as HTMLButtonElement;
    const speeds = [0.5, 1, 2, 4];
    speedBtn.addEventListener('click', () => {
      const idx = speeds.indexOf(this.replay.speed);
      this.replay.speed = speeds[(idx + 1) % speeds.length];
      speedBtn.textContent = `${this.replay.speed}x`;
    });
    this.replaySlider.addEventListener('input', () => {
      this.replay.playing = false;
      this.replay.scrubTo(Number(this.replaySlider.value));
    });
    root.querySelector('#rp-exit')!.addEventListener('click', () => this.callbacks.onExitReplay());

    root.querySelector('#btn-rematch')!.addEventListener('click', () => {
      this.victoryOverlay.classList.add('hidden');
      this.callbacks.onRematch();
    });
    root.querySelector('#btn-victory-lobby')!.addEventListener('click', () => {
      this.victoryOverlay.classList.add('hidden');
      this.callbacks.onOpenLobby();
    });
    root.querySelector('#btn-reconnect-leave')!.addEventListener('click', () => {
      this.callbacks.onLeaveReconnectingMatch?.();
    });

    this.selBody.addEventListener('click', (e) => {
      const pill = (e.target as HTMLElement | null)?.closest<HTMLElement>('[data-unit-kind]');
      if (!pill) return;
      const kind = Number(pill.dataset.unitKind) as UnitKind;
      this.sim.selection.filterByKind(kind, e.shiftKey);
      this.updateSelectionCard();
      this.updateCommandBar();
    });
  }

  public setMuteVisual(muted: boolean): void {
    this.muteBtn.classList.toggle('muted', muted);
    this.muteBtn.innerHTML = muted
      ? `<svg class="hud-ico" viewBox="0 0 16 16"><polygon points="2.5,6 5.8,6 9.5,3 9.5,13 5.8,10 2.5,10"/><path d="M11.5 5.5l3 5M14.5 5.5l-3 5"/></svg>`
      : `<svg class="hud-ico" viewBox="0 0 16 16"><polygon points="2.5,6 5.8,6 9.5,3 9.5,13 5.8,10 2.5,10"/><path d="M11.8 5.2a3.8 3.8 0 0 1 0 5.6"/><path d="M13.6 3.5a6.2 6.2 0 0 1 0 9"/></svg>`;
  }

  public isHelpOpen(): boolean {
    return this.helpOpen;
  }

  public toggleHelp(): void {
    this.helpOpen = !this.helpOpen;
    if (this.helpOpen) this.helpModal.querySelector('.help-grid')!.innerHTML = renderHelp();
    this.helpModal.classList.toggle('hidden', !this.helpOpen);
  }

  public closeHelp(): void {
    this.helpOpen = false;
    this.helpModal.classList.add('hidden');
  }

  public getDisplayedFps(): number {
    return this.displayedFps;
  }

  public forceRefresh(): void {
    this.lastHudUpdate = 0;
  }

  public showToast(message: string, level: ToastLevel = 'info'): void {
    this.toastBanner.textContent = message;
    this.toastBanner.className = `toast-banner toast-${level}`;
    if (this.toastTimer !== null) {
      window.clearTimeout(this.toastTimer);
    }
    this.toastTimer = window.setTimeout(() => {
      this.toastBanner.classList.add('hidden');
      this.toastTimer = null;
    }, 2400);
  }

  public setConnectionBanner(phase: ConnectionPhase, detail?: string): void {
    if (phase === 'RECONNECTING') {
      this.reconnectBanner.classList.remove('hidden');
      this.reconnectBannerText.textContent = detail || 'Reconnecting to match…';
    } else {
      this.reconnectBanner.classList.add('hidden');
    }
  }

  public update(_dt: number, nowMs: number): void {
    // Accurate rolling 500ms frame-count FPS measurement (immune to sub-ms dt spikes & tab-resume gaps)
    if (this.fpsWindowStartMs === 0) {
      this.fpsWindowStartMs = nowMs;
      this.fpsFrameCount = 0;
    } else {
      const elapsedMs = nowMs - this.fpsWindowStartMs;
      if (elapsedMs < 0 || elapsedMs > 2000) {
        this.fpsWindowStartMs = nowMs;
        this.fpsFrameCount = 0;
      } else {
        this.fpsFrameCount++;
        if (elapsedMs >= 500) {
          const measured = Math.round((this.fpsFrameCount * 1000) / elapsedMs);
          this.displayedFps = Math.max(1, Math.min(240, measured));
          this.fpsWindowStartMs = nowMs;
          this.fpsFrameCount = 0;
        }
      }
    }

    // Always sync pause badge, rewind availability & Victory/Defeat overlay immediately
    const showRewind = this.sim.isSkirmish && this.sim.hasLocalSim && this.sim.isPlaying;
    this.rewindBtn.classList.toggle('hidden', !showRewind);
    this.rewindBtn.disabled = !this.sim.canRewind;
    this.victoryRewindBtn.classList.toggle('hidden', !showRewind || !this.sim.canRewind);
    this.victoryRewindBtn.disabled = !this.sim.canRewind;

    const winnerTeam = this.sim.telemetry.winnerTeam;
    const showPaused =
      this.sim.isPaused &&
      winnerTeam === null &&
      this.sim.dataSource !== 'MULTIPLAYER' &&
      this.sim.dataSource !== 'SPECTATOR' &&
      this.sim.dataSource !== 'REPLAY';
    this.pausedBanner.classList.toggle('hidden', !showPaused);

    if (winnerTeam !== null) {
      const won = winnerTeam === this.sim.localTeamId;
      this.victoryTitle.textContent = won ? 'VICTORY' : 'DEFEAT';
      this.victoryTitle.style.color = won ? '#4ef28e' : '#ff595e';
      this.victorySub.textContent = won
        ? 'All opposing production structures have been destroyed.'
        : `Team ${winnerTeam + 1} achieved total theater dominance.`;
      this.victoryOverlay.classList.remove('hidden');
    } else {
      this.victoryOverlay.classList.add('hidden');
    }

    if (nowMs - this.lastHudUpdate < 95) return;
    this.lastHudUpdate = nowMs;
    this.botThoughts.update(nowMs, this.sim.isPaused);

    const src = this.sim.dataSource;

    // Live multiplayer RTT + rolling 1.0s RX/TX bandwidth pill (strictly fixed-width tabular-nums, zero reflow!)
    if (src === 'MULTIPLAYER' || src === 'SPECTATOR') {
      this.mpRttBadge.classList.remove('hidden');
      const rttStr = Math.max(0, Math.min(999, Math.round(this.netRttMs)))
        .toString()
        .padStart(3, ' ');
      const formatKBps = (val: number): string => {
        const v = Math.max(0, Number.isFinite(val) ? val : 0);
        if (v < 99.95) {
          return v.toFixed(1).padStart(4, ' ');
        }
        return Math.min(9999, Math.round(v)).toString().padStart(4, ' ');
      };
      const rxStr = formatKBps(this.netRxKBps);
      const txStr = formatKBps(this.netTxKBps);
      this.mpRttBadge.textContent = `MP ${rttStr}MS  ↓${rxStr} ↑${txStr} KB/S`;
      this.mpRttBadge.className =
        this.netRttMs >= 100
          ? 'badge badge-warn badge-mp-net'
          : 'badge badge-ok badge-mp-net';
    } else {
      this.mpRttBadge.classList.add('hidden');
    }

    // Spectator & Replay HUD chrome
    this.spectatorSelect.classList.toggle('hidden', src !== 'SPECTATOR' && src !== 'REPLAY');
    this.replayBar.classList.toggle('hidden', src !== 'REPLAY');
    const viewOptions = spectatorViewOptions(this.sim.getTeamSizes().keys());
    if (viewOptions !== this.spectatorOptionsHtml) {
      const chosen = this.spectatorSelect.value;
      this.spectatorOptionsHtml = viewOptions;
      this.spectatorSelect.innerHTML = viewOptions;
      this.spectatorSelect.value = chosen;
      if (this.spectatorSelect.selectedIndex < 0) this.spectatorSelect.value = 'omniscient';
    }
    if (src === 'REPLAY') {
      this.replaySlider.max = String(Math.max(0, this.replay.totalKeyframes - 1));
      if (document.activeElement !== this.replaySlider) {
        this.replaySlider.value = String(this.replay.currentIndex);
      }
      this.replayPlayBtn.textContent = this.replay.playing ? 'Pause' : 'Play';
      this.replayTickLabel.textContent = `Tick #${this.replay.currentTick} (${this.replay.currentIndex + 1}/${this.replay.totalKeyframes})`;
    }

    // Active tool highlights & persistent fixed-width Artillery Call button
    this.drawBtn.classList.toggle('active', this.input.drawModeActive);
    this.pingButtons.forEach((btn) => {
      btn.classList.toggle('active', this.input.activePingMode === btn.dataset.ping);
    });

    const t = this.sim.telemetry;
    const isUnavailableMode =
      src === 'SPECTATOR' ||
      src === 'REPLAY' ||
      this.sim.localPlayerId === 255 ||
      t.winnerTeam !== null;

    const artyCd = Math.max(0, t.artilleryCooldownSec);
    const artyCost = vars.artillery.cost;
    const artyReady = !isUnavailableMode && artyCd <= 0 && t.credits >= artyCost;
    const artyActive =
      this.input.artilleryTarget.active &&
      this.input.artilleryTarget.mode === 'artillery' &&
      artyReady;
    const artyLabelText = `(${ARTILLERY_KEY}) ARTILLERY - $${artyCost}`;
    if (this.artilleryLabel.textContent !== artyLabelText) {
      this.artilleryLabel.textContent = artyLabelText;
      this.artilleryBtn.title = `Artillery Barrage [${ARTILLERY_KEY}]`;
    }
    this.artilleryBtn.disabled = !artyReady;
    this.artilleryBtn.classList.toggle('active', artyActive);
    this.artilleryBtn.classList.toggle('ability-unavailable', !artyReady);
    if (artyCd > 0) {
      const cdText = `${Math.ceil(artyCd)}s`;
      if (this.artilleryCdOverlay.textContent !== cdText) {
        this.artilleryCdOverlay.textContent = cdText;
      }
      this.artilleryCdOverlay.classList.remove('hidden');
    } else {
      this.artilleryCdOverlay.classList.add('hidden');
    }

    const smokeCd = Math.max(0, t.smokeCooldownSec);
    const smokeCost = vars.smoke.cost;
    const smokeReady = !isUnavailableMode && smokeCd <= 0 && t.credits >= smokeCost;
    const smokeActive =
      this.input.artilleryTarget.active &&
      this.input.artilleryTarget.mode === 'smoke' &&
      smokeReady;
    const smokeLabelText = `(${SMOKE_KEY}) SMOKE - $${smokeCost}`;
    if (this.smokeLabel.textContent !== smokeLabelText) {
      this.smokeLabel.textContent = smokeLabelText;
      this.smokeBtn.title = `Smoke Barrage [${SMOKE_KEY}]`;
    }
    this.smokeBtn.disabled = !smokeReady;
    this.smokeBtn.classList.toggle('active', smokeActive);
    this.smokeBtn.classList.toggle('ability-unavailable', !smokeReady);
    if (smokeCd > 0) {
      const cdText = `${Math.ceil(smokeCd)}s`;
      if (this.smokeCdOverlay.textContent !== cdText) {
        this.smokeCdOverlay.textContent = cdText;
      }
      this.smokeCdOverlay.classList.remove('hidden');
    } else {
      this.smokeCdOverlay.classList.add('hidden');
    }

    // Economy & fixed-width padded Tick Time + FPS
    this.creditsVal.textContent = `$${t.credits.toLocaleString()}`;
    const inc = Math.max(0, Math.round(t.incomePerSec));
    this.incomeVal.textContent = `+${inc}/s`;
    this.capVal.textContent = `${t.unitCapUsed} / ${t.unitCapMax}`;
    const tickMs = Math.max(0, Math.min(999.9, this.sim.getLastTickMs()));
    this.tickVal.textContent = `${tickMs.toFixed(1).padStart(5, ' ')}ms`;
    this.fpsVal.textContent = String(this.displayedFps).padStart(3, ' ');

    this.updateSelectionCard();
    this.updateCommandBar();
  }

  private updateSelectionCard(): void {
    // Case 1: One or More Buildings Selected
    if (this.sim.selection.buildingIds.length > 0) {
      const selectedBldgs = this.sim.selection.buildingIds
        .map((id) => {
          const info = this.sim.findBuildingById(id);
          return info ? { id, ...info } : null;
        })
        .filter((x): x is NonNullable<typeof x> => x !== null);

      if (selectedBldgs.length === 0) {
        this.sim.selection.clear();
        return;
      }

      const first = selectedBldgs[0];
      const allSameKind = selectedBldgs.every((b) => b.kind === first.kind);
      const isOwned = this.sim.isPlaying && first.owner === this.sim.localPlayerId;
      const underConstSingle =
        selectedBldgs.length === 1 && (first.flags & BuildingFlags.UnderConstruction) !== 0;

      this.selHeader.classList.remove('hidden');
      const isOilDerrickSingle =
        selectedBldgs.length === 1 && first.kind === BuildingKind.OilDerrick;
      if (isOilDerrickSingle) {
        this.selTitleVal.textContent = 'OIL DERRICK';
      } else if (selectedBldgs.length === 1) {
        const name = BUILDING_NAMES[first.kind] ?? 'Structure';
        const hpPct = Math.round(first.hpRatio * 100);
        this.selTitleVal.textContent = `${name} (${hpPct}% HP)`;
      } else if (allSameKind) {
        const name = BUILDING_NAMES[first.kind] ?? 'Structure';
        this.selTitleVal.textContent = `${name} ×${selectedBldgs.length}`;
      } else {
        this.selTitleVal.textContent = `Production ×${selectedBldgs.length}`;
      }

      const producers = selectedBldgs.filter(
        (b) => this.sim.canSelect(b.owner) && isProductionBuilding(b.kind)
      );

      let totalQueueLen = 0;
      let leadUnitKind: UnitKind | null = null;
      let leadQueueProg = 0;
      let producingBldg: (typeof producers)[number] | undefined;
      for (const b of producers) {
        if (!producingBldg && (b.flags & BuildingFlags.Producing) !== 0) {
          producingBldg = b;
        }
        const q = this.sim.buildingQueues.get(b.id) ?? [];
        totalQueueLen += q.length;
        if (leadUnitKind === null && q.length > 0) {
          leadUnitKind = q[0].unitKind;
          leadQueueProg = q[0].progress;
        }
      }

      const pills: string[] = [];
      if (selectedBldgs.length === 1 && first.kind === BuildingKind.Bridge) {
        const isRuined = (first.flags & BuildingFlags.Ruined) !== 0;
        if (isRuined) {
          pills.push(`<span class="unit-pill" style="border-color:#e5a93c;">Destroyed — send Engineer to repair (free)</span>`);
        } else {
          pills.push(`<span class="unit-pill">Bridge — Ctrl+click with armed units to demolish</span>`);
        }
      } else if (isOilDerrickSingle) {
        if (first.team === 255) {
          pills.push(`<span class="unit-pill">Neutral — Capturable by Engineer</span>`);
        } else {
          const teamTag =
            this.sim.isPlaying && first.team === this.sim.localTeamId ? ' (Allied)' : '';
          pills.push(
            `<span class="unit-pill" style="border-color:#4ef28e;">Team ${first.team + 1}${teamTag} (+${derrickIncome(this.sim.getTeamSizes().get(first.team) ?? 1)}/s per player)</span>`
          );
        }
        if ((first.flags & BuildingFlags.Capturing) !== 0) {
          const pct = Math.round(Math.max(0, Math.min(1, first.buildProgress)) * 100);
          const capLabel =
            first.garrison !== 255 ? `Capturing: Team ${first.garrison + 1} (${pct}%)` : `Capturing (${pct}%)`;
          pills.push(`<span class="unit-pill" style="border-color:#52c4ff;">${capLabel}</span>`);
        }
      } else {
        pills.push(
          `<span class="unit-pill">${first.team === 255 ? 'Neutral' : `Team ${first.team + 1}${isOwned ? ' (Yours)' : ''}`}</span>`
        );
      }
      if (underConstSingle) {
        pills.push(
          `<span class="unit-pill" style="border-color:#e5a93c;">Constructing ${Math.round(first.buildProgress * 100)}%</span>`
        );
      }
      if (selectedBldgs.length === 1 && isCivilian(first.kind)) {
        const cap = garrisonCapacity(first.kind);
        pills.push(
          `<span class="unit-pill" style="border-color:#52c4ff;">Garrison: ${first.garrison} / ${cap}</span>`
        );
        const engineers = this.sim.countInside(first, UnitKind.Engineer);
        if (engineers > 0) {
          const repairing = first.hpRatio < vars.repair.garrison_max - 1e-3 ? ' (repairing)' : '';
          pills.push(
            `<span class="unit-pill" style="border-color:#ffd23f;">Engineers inside: ${engineers}${repairing}</span>`
          );
        }
      }

      const servicingBldg = producers.find(
        (b) =>
          (b.kind === BuildingKind.Factory || b.kind === BuildingKind.Helipad) &&
          (b.flags & (BuildingFlags.RepairingUnit | BuildingFlags.ReloadingHeli)) !== 0
      );
      if (servicingBldg) {
        const repPct = Math.round(Math.max(0, Math.min(1, servicingBldg.buildProgress)) * 100);
        const tag =
          servicingBldg.kind === BuildingKind.Factory
            ? `Repairing Tank (${repPct}%)`
            : `Servicing Heli (${repPct}%)`;
        pills.push(`<span class="unit-pill" style="border-color:#34d399;">${tag}</span>`);
      }

      if (producers.length > 0) {
        if (totalQueueLen > 0 && leadUnitKind !== null) {
          const extra = totalQueueLen > 1 ? ` +${totalQueueLen - 1}` : '';
          const rawProg =
            producingBldg !== undefined
              ? Math.max(0, Math.min(1, producingBldg.garrison / 255))
              : Math.max(0, Math.min(1, leadQueueProg));
          const pct = Math.round(rawProg * 100);
          pills.push(
            `<span class="unit-pill" style="border-color:#4ef28e;">Queue (${totalQueueLen}): ${UNIT_NAMES[leadUnitKind]} (${pct}%)${extra}</span>`
          );
        } else if (producingBldg !== undefined) {
          const pct = Math.round(Math.max(0, Math.min(1, producingBldg.garrison / 255)) * 100);
          pills.push(
            `<span class="unit-pill" style="border-color:#4ef28e;">Producing (${pct}%)</span>`
          );
        } else {
          pills.push(`<span class="unit-pill unit-pill-muted">Queue: Empty</span>`);
        }
      }

      this.selBody.className = 'selection-counts';
      const bHtml = pills.join('');
      if (bHtml !== this.lastSelBodyHtml) {
        this.lastSelBodyHtml = bHtml;
        this.selBody.innerHTML = bHtml;
      }
      const bSpotting = collectSpottingEffects(this.sim, this.sim.spotting.getSelected());
      const bEffectsHtml = bSpotting
        .map((eff) => {
          const prefix = selectedBldgs.length > 1 ? `${eff.count}x ` : '';
          return `<div class="selection-effect effect-${eff.tone}"><span class="effect-label">${escapeHtml(prefix + eff.name)}:</span> ${escapeHtml(eff.detail)}</div>`;
        })
        .join('');
      this.setSelectionEffectsHtml(bEffectsHtml);

      return;
    }

    // Case 2: Units Selected (or Empty) — no redundant header banner
    this.selHeader.classList.add('hidden');
    const selCount = this.sim.selection.count;

    if (selCount === 0) {
      this.selBody.className = 'selection-empty hidden';
      if (this.lastSelBodyHtml !== '') {
        this.lastSelBodyHtml = '';
        this.selBody.textContent = '';
      }
      this.setSelectionEffectsHtml('');
      return;
    }

    const u32 = this.sim.views.unitsU32;
    let nEng = 0;
    let nInf = 0;
    let nTank = 0;
    let nHeli = 0;
    const teams = new Set<number>();
    let nPassengers = 0;

    for (let i = 0; i < selCount; i++) {
      const idx = this.sim.selection.indices[i];
      const base = idx * UNIT_STRIDE_WORDS;
      const meta = u32[base + UnitWord.MetaPacked];
      const kind = (meta & 0xff) as UnitKind;
      teams.add((meta >>> 8) & 0xff);
      if (kind === UnitKind.Engineer) nEng++;
      else if (kind === UnitKind.Infantry) nInf++;
      else if (kind === UnitKind.Tank) nTank++;
      else if (kind === UnitKind.Helicopter) {
        nHeli++;
        nPassengers += heliPassengers(meta >>> 24);
      }
    }

    const unitPill = (kind: UnitKind, label: string, color: string, count: number): string =>
      `<button type="button" class="unit-pill unit-pill-filter" data-unit-kind="${kind}" title="Click: select only ${label} · Shift+Click: remove ${label}"><span class="unit-dot" style="background:${color}"></span>${label} ×${count}</button>`;

    const pills: string[] = [];
    if (!this.sim.isPlaying) {
      const names = [...teams].sort().map((team) => `Team ${team + 1}`);
      pills.push(`<span class="unit-pill">${names.join(', ')}</span>`);
    }
    if (nEng > 0) pills.push(unitPill(UnitKind.Engineer, 'Engineer', '#ffd43b', nEng));
    if (nInf > 0) pills.push(unitPill(UnitKind.Infantry, 'Infantry', '#4dabf7', nInf));
    if (nTank > 0) pills.push(unitPill(UnitKind.Tank, 'Tank', '#ff922b', nTank));
    if (nHeli > 0) {
      pills.push(unitPill(UnitKind.Helicopter, 'Heli', '#63e6be', nHeli));
      if (nPassengers > 0) {
        const seats = nHeli * vars.helicopter.passengers;
        pills.push(`<span class="unit-pill">Passengers: ${nPassengers} / ${seats}</span>`);
      }
    }

    this.selBody.className = 'selection-counts';
    const uHtml = pills.join('');
    if (uHtml !== this.lastSelBodyHtml) {
      this.lastSelBodyHtml = uHtml;
      this.selBody.innerHTML = uHtml;
    }

    const effects = [
      ...collectSelectionEffects(this.sim),
      ...collectSpottingEffects(this.sim, this.sim.spotting.getSelected()),
    ];
    const eHtml = effects
      .map((eff) => {
        const prefix = selCount > 1 ? `${eff.count}x ` : '';
        return `<div class="selection-effect effect-${eff.tone}"><span class="effect-label">${escapeHtml(prefix + eff.name)}:</span> ${escapeHtml(eff.detail)}</div>`;
      })
      .join('');
    this.setSelectionEffectsHtml(eHtml);
  }

  private setSelectionEffectsHtml(html: string): void {
    if (html === this.lastSelEffectsHtml) return;
    this.lastSelEffectsHtml = html;
    this.selEffects.innerHTML = html;
    this.selEffects.classList.toggle('hidden', html === '');
  }

  /** Shows the buttons in `hotkeys.ts` that fit the selection. */
  private updateCommandBar(): void {
    const ctx = this.input.actionContext;
    const actions = shownActions(ctx);
    const shownIds = actions.map((a) => a.id).join();
    if (shownIds !== this.shownActionIds) {
      this.shownActionIds = shownIds;
      this.cmdBar.replaceChildren(...actions.map((a) => this.createActionButton(a)));
    }
    // Changed in place, so that a click that has begun still counts.
    actions.forEach(({ hotkey, button }, i) => {
      const el = this.cmdBar.children[i] as HTMLButtonElement;
      const label = typeof button!.label === 'string' ? button!.label : button!.label(ctx);
      const text = hotkey ? `[${hotkey.label}] ${label}` : label;
      if (el.textContent !== text) el.textContent = text;
      el.disabled = !(button!.isEnabled?.(ctx) ?? true);
      el.classList.toggle('active', button!.isActive?.(ctx) ?? false);
    });
  }

  private createActionButton(action: Action): HTMLButtonElement {
    const el = document.createElement('button');
    el.className = 'cmd-btn';
    el.dataset.action = action.id;
    el.title = action.button?.title ?? '';
    el.addEventListener('click', (e) => {
      this.input.runAction(action, e.shiftKey);
      this.updateCommandBar();
    });
    return el;
  }
}
