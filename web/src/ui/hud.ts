import {
  ARTILLERY_COST,
  BUILDING_COSTS,
  BUILDING_GARRISON_CAPACITY,
  BuildingFlags,
  BuildingKind,
  DERRICK_INCOME_PER_PLAYER,
  SMOKE_COOLDOWN_SEC,
  SMOKE_COST,
  UNIT_COSTS,
  UNIT_STRIDE_WORDS,
  UnitFlags,
  UnitKind,
  UnitWord,
} from '../bridge/abi';
import {
  getMultiBuildingProductionOptions,
  type SimBridge,
} from '../bridge/simBridge';
import {
  PRODUCTION_SLOT_KEYS,
  type InputController,
  type ToastLevel,
} from '../input/inputController';
import type { ConnectionPhase } from '../net/netClient';
import type { ReplayPlayer } from '../net/replayPlayer';
import type { StrategicIsoCamera } from '../renderer/camera';
import type { PingKind } from '../renderer/vfxLayer';
import { spectatorViewOptions } from './matchInfo';

export interface HudCallbacks {
  onOpenLobby: () => void;
  onSpectatorViewChange: (teamView: number | 'omniscient') => void;
  onExitReplay: () => void;
  onRematch: () => void;
  onToggleMute: () => boolean;
  onLeaveReconnectingMatch?: () => void;
}

const UNIT_NAMES: Record<UnitKind, string> = {
  [UnitKind.Engineer]: 'Engineer',
  [UnitKind.Infantry]: 'Infantry',
  [UnitKind.Tank]: 'Tank',
  [UnitKind.Helicopter]: 'Helicopter',
};

const BUILDING_NAMES: Record<BuildingKind, string> = {
  [BuildingKind.Barracks]: 'Barracks',
  [BuildingKind.Factory]: 'Factory',
  [BuildingKind.Helipad]: 'Helipad',
  [BuildingKind.CivilianSmall]: 'Civilian House',
  [BuildingKind.CivilianLarge]: 'Civilian Block',
  [BuildingKind.OilDerrick]: 'Oil Derrick',
};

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
  private readonly isoCamera: StrategicIsoCamera;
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

  private lastHudUpdate = 0;
  private fpsWindowStartMs = 0;
  private fpsFrameCount = 0;
  private displayedFps = 60;
  private lastCmdCardKey = '';
  private lastSelBodyHtml = '';
  private toastTimer: number | null = null;
  private helpOpen = false;
  public netRttMs = 0;
  public netRxKBps = 0;
  public netTxKBps = 0;

  constructor(
    root: HTMLElement,
    sim: SimBridge,
    isoCamera: StrategicIsoCamera,
    input: InputController,
    replay: ReplayPlayer,
    callbacks: HudCallbacks
  ) {
    this.sim = sim;
    this.isoCamera = isoCamera;
    this.input = input;
    this.replay = replay;
    this.callbacks = callbacks;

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

        <div class="hud-abilities" id="hud-abilities">
          <button class="ability-btn ability-artillery" id="btn-artillery" title="Artillery Barrage ($1,000 · 60s cooldown) [K]">
            <div class="ability-content">
              <svg class="ability-ico" viewBox="0 0 32 32" aria-hidden="true">
                <circle cx="16" cy="16" r="10.5" stroke-width="1.8" opacity="0.72"/>
                <path d="M16 2.5v5.5M16 24v5.5M2.5 16H8M24 16h5.5" stroke-width="2"/>
                <path d="M12.5 19.5l7.2-7.2c1.2-1.2 2.9-1.7 3.8-1.4.3.9-.2 2.6-1.4 3.8l-7.2 7.2-3.4 1 1-3.4z" fill="currentColor" stroke="currentColor" stroke-width="1"/>
              </svg>
              <span class="ability-label" id="btn-artillery-label">(K) ARTILLERY - $${ARTILLERY_COST}</span>
            </div>
            <div class="ability-cd-overlay hidden" id="btn-artillery-cd"></div>
          </button>
          <button class="ability-btn ability-smoke" id="btn-smoke" title="Smoke Barrage ($${SMOKE_COST} · ${SMOKE_COOLDOWN_SEC}s cooldown) [M]">
            <div class="ability-content">
              <svg class="ability-ico" viewBox="0 0 32 32" aria-hidden="true">
                <path d="M9.5 21.5h13a4.5 4.5 0 0 0 .6-8.95A6.2 6.2 0 0 0 11.2 10a4.8 4.8 0 0 0-1.7 9.3" fill="currentColor" fill-opacity="0.24" stroke-width="1.9"/>
                <circle cx="12.5" cy="16.5" r="2.2" fill="currentColor" fill-opacity="0.45" stroke="none"/>
                <circle cx="18.2" cy="15.2" r="2.8" fill="currentColor" fill-opacity="0.45" stroke="none"/>
                <rect x="13" y="23" width="6" height="5.5" rx="1.2" fill="currentColor" fill-opacity="0.72" stroke-width="1.4"/>
                <path d="M16 21.5v1.5" stroke-width="1.6"/>
              </svg>
              <span class="ability-label" id="btn-smoke-label">(M) SMOKE - $${SMOKE_COST}</span>
            </div>
            <div class="ability-cd-overlay hidden" id="btn-smoke-cd"></div>
          </button>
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
          <div class="help-grid">
            <div>
              <div class="help-section-title">Camera</div>
              <div class="help-row"><kbd>WASD / Arrows / MMB</kbd><span>Pan camera</span></div>
              <div class="help-row"><kbd>Mouse Wheel</kbd><span>Zoom toward cursor</span></div>
              <div class="help-row"><kbd>Tab</kbd><span>Toggle tactical / full map</span></div>
              <div class="help-row"><kbd>H</kbd><span>Jump to base</span></div>
              <div class="help-row"><kbd>Space</kbd><span>Jump to last alert / ping</span></div>
            </div>
            <div>
              <div class="help-section-title">Selection &amp; Control Groups</div>
              <div class="help-row"><kbd>LMB / Drag</kbd><span>Select unit(s) or building</span></div>
              <div class="help-row"><kbd>Double-Click</kbd><span>All visible of same type</span></div>
              <div class="help-row"><kbd>Shift + Click</kbd><span>Add / remove unit or building</span></div>
              <div class="help-row"><kbd>Ctrl + 1..9</kbd><span>Bind units or buildings</span></div>
              <div class="help-row"><kbd>1..9</kbd><span>Recall control group</span></div>
              <div class="help-row"><kbd>Double-Tap 1..9</kbd><span>Recall &amp; center camera</span></div>
            </div>
            <div>
              <div class="help-section-title">Unit Orders</div>
              <div class="help-row"><kbd>RMB</kbd><span>Move (fires while moving) / Context</span></div>
              <div class="help-row"><kbd>RMB Drag</kbd><span>Formation line move</span></div>
              <div class="help-row"><kbd>Shift + RMB</kbd><span>Queue order</span></div>
              <div class="help-row"><kbd>F</kbd><span>Fortify Infantry (armor cover &amp; instant Bazooka)</span></div>
              <div class="help-row"><kbd>C</kbd><span>Toggle Infantry Hold-Fire</span></div>
              <div class="help-row"><kbd>U</kbd><span>Unfortify / Ungarrison / Eject</span></div>
              <div class="help-row"><kbd>R</kbd><span>Return Heli to Helipad / Tank to Factory</span></div>
              <div class="help-row"><kbd>X</kbd><span>Stop selected units</span></div>
              <div class="help-row"><kbd>E</kbd><span>Cycle friendly Engineer</span></div>
              <div class="help-row"><kbd>K</kbd><span>Artillery Barrage ($${ARTILLERY_COST})</span></div>
              <div class="help-row"><kbd>M</kbd><span>Smoke Barrage ($${SMOKE_COST})</span></div>
            </div>
            <div>
              <div class="help-section-title">Engineer</div>
              <div class="help-row"><kbd>B</kbd><span>Build Barracks</span></div>
              <div class="help-row"><kbd>V</kbd><span>Build Factory</span></div>
              <div class="help-row"><kbd>N</kbd><span>Build Helipad</span></div>
              <div class="help-row"><kbd>Q</kbd><span>Toggle Auto-Repair</span></div>
              <div class="help-row"><kbd>G</kbd><span>Toggle Area-Scrap</span></div>
            </div>
            <div>
              <div class="help-section-title">Production Buildings</div>
              <div class="help-row"><kbd>Z / X / C / V</kbd><span>Queue unit (Barracks: Z=Inf, X=Eng)</span></div>
              <div class="help-row"><kbd>RMB Ground</kbd><span>Set rally point on selected</span></div>
            </div>
            <div>
              <div class="help-section-title">Team &amp; System</div>
              <div class="help-row"><kbd>Alt + Drag</kbd><span>Freehand map drawing</span></div>
              <div class="help-row"><kbd>P</kbd><span>Pause offline skirmish</span></div>
              <div class="help-row"><kbd>F9</kbd><span>Pause &amp; open Bug Report dialog</span></div>
              <div class="help-row"><kbd>Shift + F9</kbd><span>Download GPU/perf stats JSON</span></div>
              <div class="help-row"><kbd>?</kbd><span>Toggle this help screen</span></div>
              <div class="help-row"><kbd>Esc</kbd><span>Cancel mode / Close</span></div>
            </div>
          </div>
        </div>
      </div>

      <div class="hud-bottom">
        <div class="hud-panel hud-selection">
          <div class="hud-selection-header hidden" id="hud-sel-header">
            <span class="hud-title" id="hud-sel-title"></span>
          </div>
          <div id="hud-sel-body" class="selection-empty"></div>
          <div class="cmd-bar" id="hud-cmd-bar"></div>
        </div>

        <div class="hud-corner-tools">
          <button class="hud-help-btn hud-lobby-btn" id="btn-lobby" title="Open Lobby &amp; Match Menu"><svg class="hud-ico" viewBox="0 0 16 16"><path d="M2 4h12M2 8h12M2 12h12"/></svg>Lobby</button>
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

    this.bindStaticButtons(root);
  }

  private bindStaticButtons(root: HTMLElement): void {
    root.querySelector('#btn-lobby')!.addEventListener('click', () => this.callbacks.onOpenLobby());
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
    this.helpModal.classList.toggle('hidden', !this.helpOpen);
  }

  public closeHelp(): void {
    this.helpOpen = false;
    this.helpModal.classList.add('hidden');
  }

  public getDisplayedFps(): number {
    return this.displayedFps;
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

    // Always sync pause badge & Victory/Defeat overlay immediately (even on 10 FPS paused frame cadence)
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
    const artyCost = t.artilleryCost || ARTILLERY_COST;
    const artyReady = !isUnavailableMode && artyCd <= 0 && t.credits >= artyCost;
    const artyActive =
      this.input.artilleryTarget.active &&
      this.input.artilleryTarget.mode === 'artillery' &&
      artyReady;
    const artyLabelText = `(K) ARTILLERY - $${artyCost}`;
    if (this.artilleryLabel.textContent !== artyLabelText) {
      this.artilleryLabel.textContent = artyLabelText;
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
    const smokeCost = t.smokeCost || SMOKE_COST;
    const smokeReady = !isUnavailableMode && smokeCd <= 0 && t.credits >= smokeCost;
    const smokeActive =
      this.input.artilleryTarget.active &&
      this.input.artilleryTarget.mode === 'smoke' &&
      smokeReady;
    const smokeLabelText = `(M) SMOKE - $${smokeCost}`;
    if (this.smokeLabel.textContent !== smokeLabelText) {
      this.smokeLabel.textContent = smokeLabelText;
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

    this.updateSelectionAndCommandCard();
  }

  private updateSelectionAndCommandCard(): void {
    // Case 1: One or More Buildings Selected
    if (this.sim.selectedBuildingIds.length > 0) {
      const selectedBldgs = this.sim.selectedBuildingIds
        .map((id) => {
          const info = this.sim.findBuildingById(id);
          return info ? { id, ...info } : null;
        })
        .filter((x): x is NonNullable<typeof x> => x !== null);

      if (selectedBldgs.length === 0) {
        this.sim.clearSelection();
        return;
      }

      const first = selectedBldgs[0];
      const allSameKind = selectedBldgs.every((b) => b.kind === first.kind);
      const isOwned = first.owner === this.sim.localPlayerId;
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

      const readyProds = selectedBldgs.filter(
        (b) =>
          b.owner === this.sim.localPlayerId &&
          (b.flags & BuildingFlags.UnderConstruction) === 0 &&
          (b.kind === BuildingKind.Barracks ||
            b.kind === BuildingKind.Factory ||
            b.kind === BuildingKind.Helipad)
      );

      let totalQueueLen = 0;
      let leadUnitKind: UnitKind | null = null;
      let leadQueueProg = 0;
      let producingBldg: (typeof readyProds)[number] | undefined;
      for (const b of readyProds) {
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
      if (isOilDerrickSingle) {
        if (first.team === 255) {
          pills.push(`<span class="unit-pill">Neutral — Capturable by Engineer</span>`);
        } else {
          const teamTag = first.team === this.sim.localTeamId ? ' (Allied)' : '';
          pills.push(
            `<span class="unit-pill" style="border-color:#4ef28e;">Team ${first.team + 1}${teamTag} (+${DERRICK_INCOME_PER_PLAYER[this.sim.getTeamSizes().get(first.team) ?? 1]}/s per player)</span>`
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
      if (
        selectedBldgs.length === 1 &&
        (first.kind === BuildingKind.CivilianSmall || first.kind === BuildingKind.CivilianLarge)
      ) {
        const cap = BUILDING_GARRISON_CAPACITY[first.kind];
        pills.push(
          `<span class="unit-pill" style="border-color:#52c4ff;">Garrison: ${first.garrison} / ${cap}</span>`
        );
      }

      const dockCapableBldg = readyProds.find(
        (b) => b.kind === BuildingKind.Factory || b.kind === BuildingKind.Helipad
      );
      const servicingBldg = readyProds.find(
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

      if (readyProds.length > 0) {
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

      const options = getMultiBuildingProductionOptions(readyProds.map((b) => b.kind));
      const optSig = options.join(',');
      const isCivilianSingle =
        selectedBldgs.length === 1 &&
        (first.kind === BuildingKind.CivilianSmall || first.kind === BuildingKind.CivilianLarge);
      const ejectTargetId = servicingBldg?.id ?? dockCapableBldg?.id ?? 0;
      const hasDockedUnit = servicingBldg !== undefined;
      const showEjectBtn = dockCapableBldg !== undefined;
      const cardKey = `b:${selectedBldgs.map((b) => b.id).join(',')}:${optSig}:${isCivilianSingle}:${totalQueueLen > 0}:${showEjectBtn}:${hasDockedUnit}:${ejectTargetId}`;
      if (cardKey !== this.lastCmdCardKey) {
        this.lastCmdCardKey = cardKey;
        this.renderBuildingCommandBar(
          options,
          totalQueueLen > 0,
          isCivilianSingle ? first.id : 0,
          showEjectBtn ? ejectTargetId : 0,
          hasDockedUnit
        );
      }
      this.syncProductionButtonAffordability();
      return;
    }

    // Case 2: Units Selected (or Empty) — no redundant header banner
    this.selHeader.classList.add('hidden');
    const selCount = this.sim.selectedCount;

    if (selCount === 0) {
      this.selBody.className = 'selection-empty hidden';
      if (this.lastSelBodyHtml !== '') {
        this.lastSelBodyHtml = '';
        this.selBody.textContent = '';
      }
      const cardKey = 'empty';
      if (cardKey !== this.lastCmdCardKey) {
        this.lastCmdCardKey = cardKey;
        this.cmdBar.innerHTML = `
          <button class="cmd-btn" id="cb-home">[H] Jump Base</button>
          <button class="cmd-btn" id="cb-eng">[E] Cycle Engineer</button>
        `;
        this.cmdBar.querySelector('#cb-home')!.addEventListener('click', () => this.input.jumpToHomeBase());
        this.cmdBar.querySelector('#cb-eng')!.addEventListener('click', () => {
          window.dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyE' }));
        });
      }
      return;
    }

    const u32 = this.sim.views.unitsU32;
    let nEng = 0;
    let nInf = 0;
    let nFortified = 0;
    let nHoldFire = 0;
    let nTank = 0;
    let nHeli = 0;
    let nHeliEmpty = 0;

    for (let i = 0; i < selCount; i++) {
      const idx = this.sim.selectedIndices[i];
      const base = idx * UNIT_STRIDE_WORDS;
      const meta = u32[base + UnitWord.MetaPacked];
      const flags = u32[base + UnitWord.Flags];
      const kind = (meta & 0xff) as UnitKind;
      const rockets = (meta >>> 24) & 0xff;
      if (kind === UnitKind.Engineer) nEng++;
      else if (kind === UnitKind.Infantry) {
        nInf++;
        if (flags & UnitFlags.Fortified) nFortified++;
        if (flags & UnitFlags.HoldFire) nHoldFire++;
      } else if (kind === UnitKind.Tank) nTank++;
      else if (kind === UnitKind.Helicopter) {
        nHeli++;
        if (rockets === 0) nHeliEmpty++;
      }
    }

    const pills: string[] = [];
    if (nEng > 0) {
      pills.push(
        `<span class="unit-pill"><span class="unit-dot" style="background:#ffd43b"></span>Engineer ×${nEng}</span>`
      );
    }
    if (nInf > 0) {
      const notes: string[] = [];
      if (nFortified > 0) notes.push(`${nFortified} Fortified`);
      if (nHoldFire > 0) notes.push(nHoldFire === nInf ? 'Hold Fire' : `${nHoldFire} Hold Fire`);
      const infNote = notes.length > 0 ? ` (${notes.join(', ')})` : '';
      pills.push(
        `<span class="unit-pill"><span class="unit-dot" style="background:#4dabf7"></span>Infantry ×${nInf}${infNote}</span>`
      );
    }
    if (nTank > 0) {
      pills.push(
        `<span class="unit-pill"><span class="unit-dot" style="background:#ff922b"></span>Tank ×${nTank}</span>`
      );
    }
    if (nHeli > 0) {
      const ammoNote = nHeliEmpty > 0 ? ` (${nHeliEmpty} Reload!)` : '';
      pills.push(
        `<span class="unit-pill"><span class="unit-dot" style="background:#63e6be"></span>Heli ×${nHeli}${ammoNote}</span>`
      );
    }

    this.selBody.className = 'selection-counts';
    const uHtml = pills.join('');
    if (uHtml !== this.lastSelBodyHtml) {
      this.lastSelBodyHtml = uHtml;
      this.selBody.innerHTML = uHtml;
    }

    const engAuto = this.sim.getSelectedEngineerAutoState();
    const infHoldFire = this.sim.getSelectedInfantryHoldFireState();
    const cardKey = `u:${nEng > 0}:${nInf > 0}:${nTank > 0}:${nHeli > 0}:${this.input.buildGhost.active ? this.input.buildGhost.kind : -1}:${engAuto.allAutoRepair}:${engAuto.allAutoScrap}:${infHoldFire.allHoldFire}`;
    if (cardKey !== this.lastCmdCardKey) {
      this.lastCmdCardKey = cardKey;
      this.renderUnitCommandBar(
        nEng > 0,
        nInf > 0,
        nTank > 0,
        nHeli > 0,
        engAuto.allAutoRepair,
        engAuto.allAutoScrap,
        infHoldFire.allHoldFire
      );
    }
  }

  private syncProductionButtonAffordability(): void {
    const credits = this.sim.getCredits();
    this.cmdBar.querySelectorAll<HTMLButtonElement>('[data-q]').forEach((btn) => {
      const uk = Number(btn.dataset.q) as UnitKind;
      const cost = UNIT_COSTS[uk] ?? 0;
      const unaffordable = credits < cost;
      btn.disabled = unaffordable;
      btn.classList.toggle('cmd-unaffordable', unaffordable);
    });
  }

  private renderBuildingCommandBar(
    options: readonly UnitKind[],
    hasQueuedItems: boolean,
    civilianBuildingId: number,
    ejectBuildingId = 0,
    hasDockedUnit = false
  ): void {
    const credits = this.sim.getCredits();
    const btns: string[] = [];
    for (let slot = 0; slot < options.length; slot++) {
      const unitKind = options[slot];
      const key = PRODUCTION_SLOT_KEYS[slot] ?? '';
      const badge = key ? `[${key}] ` : '';
      const cost = UNIT_COSTS[unitKind];
      const unaffordable = credits < cost;
      btns.push(
        `<button class="cmd-btn${unaffordable ? ' cmd-unaffordable' : ''}" data-q="${unitKind}"${unaffordable ? ' disabled' : ''}>${badge}${UNIT_NAMES[unitKind]} ($${cost})</button>`
      );
    }

    if (options.length > 0) {
      btns.push(
        `<button class="cmd-btn" id="cb-cancel-q"${hasQueuedItems ? '' : ' disabled'}>Cancel Last</button>`
      );
      if (ejectBuildingId > 0) {
        btns.push(
          `<button class="cmd-btn${hasDockedUnit ? ' active' : ''}" id="cb-eject"${hasDockedUnit ? '' : ' disabled'}>[U] Eject</button>`
        );
      }
    } else if (civilianBuildingId > 0) {
      btns.push(`<button class="cmd-btn" id="cb-ungarrison">[U] Ungarrison</button>`);
    }

    this.cmdBar.innerHTML = btns.join('');
    this.cmdBar.querySelectorAll<HTMLButtonElement>('[data-q]').forEach((b) => {
      b.addEventListener('click', () => {
        const uk = Number(b.dataset.q) as UnitKind;
        if (this.sim.getCredits() < UNIT_COSTS[uk]) return;
        this.sim.issueQueueUnitDistributed(uk);
        this.syncProductionButtonAffordability();
      });
    });
    this.cmdBar.querySelector('#cb-cancel-q')?.addEventListener('click', () => {
      if (hasQueuedItems) {
        this.sim.issueCancelQueueDistributed();
      }
    });
    this.cmdBar.querySelector('#cb-eject')?.addEventListener('click', () => {
      if (ejectBuildingId > 0 && hasDockedUnit) {
        this.sim.issueEjectDocked(ejectBuildingId);
      }
    });
    this.cmdBar.querySelector('#cb-ungarrison')?.addEventListener('click', () => {
      if (civilianBuildingId > 0) {
        this.sim.issueUngarrison(civilianBuildingId);
      }
    });
  }

  private renderUnitCommandBar(
    hasEng: boolean,
    hasInf: boolean,
    hasTank: boolean,
    hasHeli: boolean,
    autoRepairActive: boolean,
    autoScrapActive: boolean,
    holdFireActive: boolean
  ): void {
    const btns: string[] = [];
    if (hasEng) {
      const bAct = this.input.buildGhost.active && this.input.buildGhost.kind === BuildingKind.Barracks ? ' active' : '';
      const fAct = this.input.buildGhost.active && this.input.buildGhost.kind === BuildingKind.Factory ? ' active' : '';
      const hAct = this.input.buildGhost.active && this.input.buildGhost.kind === BuildingKind.Helipad ? ' active' : '';
      btns.push(`<button class="cmd-btn${bAct}" id="cb-b-bar">[B] Barracks $${BUILDING_COSTS[BuildingKind.Barracks]}</button>`);
      btns.push(`<button class="cmd-btn${fAct}" id="cb-b-fac">[V] Factory $${BUILDING_COSTS[BuildingKind.Factory]}</button>`);
      btns.push(`<button class="cmd-btn${hAct}" id="cb-b-pad">[N] Helipad $${BUILDING_COSTS[BuildingKind.Helipad]}</button>`);
      btns.push(`<button class="cmd-btn${autoRepairActive ? ' active' : ''}" id="cb-auto-rep">[Q] Auto-Repair</button>`);
      btns.push(`<button class="cmd-btn${autoScrapActive ? ' active' : ''}" id="cb-auto-rec">[G] Area-Scrap</button>`);
    }
    if (hasInf) {
      btns.push(`<button class="cmd-btn" id="cb-fort" title="Dig in sandbags — armor cover &amp; instant Bazookas vs tanks, buildings &amp; helicopters">[F] Fortify</button>`);
      btns.push(`<button class="cmd-btn" id="cb-unfort" title="Pack up sandbags to move (unfortified Infantry fire Bazookas after 3s stationary)">[U] Unfortify</button>`);
      btns.push(`<button class="cmd-btn${holdFireActive ? ' active' : ''}" id="cb-hold-fire">[C] Hold Fire</button>`);
    }
    if (hasTank) {
      btns.push(`<button class="cmd-btn" id="cb-tank-repair">[R] Factory Repair</button>`);
    }
    if (hasHeli) {
      btns.push(`<button class="cmd-btn" id="cb-reload">[R] Helipad Reload</button>`);
    }
    btns.push(`<button class="cmd-btn" id="cb-stop">[X] Stop</button>`);

    this.cmdBar.innerHTML = btns.join('');

    this.cmdBar.querySelector('#cb-b-bar')?.addEventListener('click', () => this.input.startBuildPlacement(BuildingKind.Barracks));
    this.cmdBar.querySelector('#cb-b-fac')?.addEventListener('click', () => this.input.startBuildPlacement(BuildingKind.Factory));
    this.cmdBar.querySelector('#cb-b-pad')?.addEventListener('click', () => this.input.startBuildPlacement(BuildingKind.Helipad));
    this.cmdBar.querySelector('#cb-auto-rep')?.addEventListener('click', () => {
      this.sim.issueToggleEngineerAuto('repair', this.isoCamera.targetX, this.isoCamera.targetZ);
    });
    this.cmdBar.querySelector('#cb-auto-rec')?.addEventListener('click', () => {
      this.sim.issueToggleEngineerAuto('reclaim', this.isoCamera.targetX, this.isoCamera.targetZ);
    });
    this.cmdBar.querySelector('#cb-fort')?.addEventListener('click', () => this.sim.issueFortify('fortify'));
    this.cmdBar.querySelector('#cb-unfort')?.addEventListener('click', () => this.sim.issueFortify('unfortify'));
    this.cmdBar.querySelector('#cb-hold-fire')?.addEventListener('click', () => this.sim.issueHoldFire('toggle'));
    this.cmdBar.querySelector('#cb-tank-repair')?.addEventListener('click', () => this.sim.issueRepairAtBuilding(0, 0, 0, false));
    this.cmdBar.querySelector('#cb-reload')?.addEventListener('click', () => this.sim.issueRepairAtBuilding(0, 0, 0, false));
    this.cmdBar.querySelector('#cb-stop')?.addEventListener('click', () => this.sim.issueStop());
  }
}
