import {
  BuildingFlags,
  BuildingKind,
  UNIT_STRIDE_WORDS,
  UnitFlags,
  UnitKind,
  UnitWord,
} from '../bridge/abi';
import {
  BUILDING_COSTS,
  UNIT_COSTS,
  type SimBridge,
} from '../bridge/simBridge';
import {
  PRODUCTION_SLOT_KEYS,
  getBuildingProductionOptions,
  type InputController,
  type ToastLevel,
} from '../input/inputController';
import type { ConnectionPhase } from '../net/netClient';
import type { ReplayPlayer } from '../net/replayPlayer';
import type { StrategicIsoCamera } from '../renderer/camera';
import type { PingKind } from '../renderer/vfxLayer';

export interface HudCallbacks {
  onOpenLobby: () => void;
  onSpectatorViewChange: (teamView: number | 'omniscient') => void;
  onExitReplay: () => void;
  onRematch: () => void;
}

const UNIT_NAMES: Record<UnitKind, string> = {
  [UnitKind.Engineer]: 'Engineer',
  [UnitKind.Infantry]: 'Infantry',
  [UnitKind.Tank]: 'Tank',
  [UnitKind.Helicopter]: 'Helicopter',
};

const BUILDING_NAMES: Record<BuildingKind, string> = {
  [BuildingKind.Barracks]: 'Barracks',
  [BuildingKind.Factory]: 'War Factory',
  [BuildingKind.Helipad]: 'Helipad',
  [BuildingKind.CivilianSmall]: 'Civilian House',
  [BuildingKind.CivilianLarge]: 'Civilian Block',
};

/**
 * Minimalist Command & Conquer-inspired gameplay HUD:
 * - Zero debug/engineering chrome, zero FoW toggle button, zero lower-right reference box
 * - Top-left: Team cooperation tools (Attack/Defend/Scrap/Repair Pings, Draw, Lobby)
 * - Top-right: Economy (Credits, +10/s, Cap) + fixed-width padded Tick Time & rolling FPS
 * - Bottom-left: Context-sensitive, layout-stable Selection & Command Card
 * - Non-blocking Reconnecting Banner, Replay Scrubber Bar, and Victory/Defeat Overlay
 */
export class HudOverlay {
  private readonly sim: SimBridge;
  private readonly isoCamera: StrategicIsoCamera;
  private readonly input: InputController;
  private readonly replay: ReplayPlayer;
  private readonly callbacks: HudCallbacks;

  private readonly mpRttBadge: HTMLElement;
  private readonly creditsVal: HTMLElement;
  private readonly capVal: HTMLElement;
  private readonly tickVal: HTMLElement;
  private readonly fpsVal: HTMLElement;
  private readonly selHeader: HTMLElement;
  private readonly selTitleVal: HTMLElement;
  private readonly selBody: HTMLElement;
  private readonly cmdBar: HTMLElement;
  private readonly reconnectBanner: HTMLElement;
  private readonly toastBanner: HTMLElement;
  private readonly replayBar: HTMLElement;
  private readonly replaySlider: HTMLInputElement;
  private readonly replayTickLabel: HTMLElement;
  private readonly replayPlayBtn: HTMLButtonElement;
  private readonly spectatorSelect: HTMLSelectElement;
  private readonly victoryOverlay: HTMLElement;
  private readonly victoryTitle: HTMLElement;
  private readonly victorySub: HTMLElement;
  private readonly drawBtn: HTMLButtonElement;
  private readonly pingButtons: NodeListOf<HTMLButtonElement>;

  private lastHudUpdate = 0;
  private fpsWindowStartMs = 0;
  private fpsFrameCount = 0;
  private displayedFps = 60;
  private lastCmdCardKey = '';
  private toastTimer: number | null = null;
  public netRttMs = 0;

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
      <div class="hud-top">
        <div class="hud-panel hud-team-tools">
          <button class="cmd-btn ping-btn" data-ping="attack" title="Ping Attack location"><svg class="hud-ico" viewBox="0 0 16 16"><circle cx="8" cy="8" r="5.5"/><path d="M8 1v3M8 12v3M1 8h3M12 8h3"/></svg>Atk</button>
          <button class="cmd-btn ping-btn" data-ping="defend" title="Ping Defend location"><svg class="hud-ico" viewBox="0 0 16 16"><path d="M8 1.5L13.5 4v4c0 3.3-2.3 5.5-5.5 6.5C4.8 13.5 2.5 11.3 2.5 8V4L8 1.5z"/></svg>Def</button>
          <button class="cmd-btn ping-btn" data-ping="scrap" title="Ping Scrap salvage location"><svg class="hud-ico" viewBox="0 0 16 16"><polygon points="8,1.5 13.5,5 13.5,11 8,14.5 2.5,11 2.5,5"/><circle cx="8" cy="8" r="2"/></svg>Scrap</button>
          <button class="cmd-btn ping-btn" data-ping="repair" title="Ping Repair needed"><svg class="hud-ico" viewBox="0 0 16 16"><path d="M8 2.5v11M2.5 8h11"/></svg>Rep</button>
          <button class="cmd-btn" id="btn-draw" title="Freehand drawing (or Alt+Drag)"><svg class="hud-ico" viewBox="0 0 16 16"><path d="M2.5 13.5l2.5-.6L13 4.9 11.1 3l-8 8-.6 2.5z"/></svg>Draw</button>
          <select id="spec-view" class="cmd-btn hidden" title="Spectator Vision Mode">
            <option value="omniscient">Spec: All</option>
            <option value="0">Team 1 FoW</option>
            <option value="1">Team 2 FoW</option>
          </select>
          <button class="cmd-btn cmd-primary" id="btn-lobby"><svg class="hud-ico" viewBox="0 0 16 16"><path d="M2 4h12M2 8h12M2 12h12"/></svg>Lobby</button>
        </div>

        <div class="hud-panel hud-economy">
          <span class="badge badge-ok hidden" id="hud-mp-rtt">MP</span>
          <div class="metric">
            <span class="metric-label">Credits</span>
            <div>
              <span class="credits-val" id="hud-credits">$1,500</span>
              <span class="income-rate" id="hud-income">+10/s</span>
            </div>
          </div>
          <div class="metric">
            <span class="metric-label">Cap</span>
            <span class="metric-value" id="hud-cap">0 / 50</span>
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

      <div id="reconnect-banner" class="reconnect-banner hidden">
        Reconnecting to authoritative server…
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

      <div class="hud-bottom">
        <div class="hud-panel hud-selection">
          <div class="hud-selection-header hidden" id="hud-sel-header">
            <span class="hud-title" id="hud-sel-title"></span>
          </div>
          <div id="hud-sel-body" class="selection-empty"></div>
          <div class="cmd-bar" id="hud-cmd-bar"></div>
        </div>
      </div>
    `;

    this.mpRttBadge = root.querySelector('#hud-mp-rtt')!;
    this.creditsVal = root.querySelector('#hud-credits')!;
    this.capVal = root.querySelector('#hud-cap')!;
    this.tickVal = root.querySelector('#hud-tick')!;
    this.fpsVal = root.querySelector('#hud-fps')!;
    this.selHeader = root.querySelector('#hud-sel-header')!;
    this.selTitleVal = root.querySelector('#hud-sel-title')!;
    this.selBody = root.querySelector('#hud-sel-body')!;
    this.cmdBar = root.querySelector('#hud-cmd-bar')!;
    this.reconnectBanner = root.querySelector('#reconnect-banner')!;
    this.toastBanner = root.querySelector('#toast-banner')!;
    this.replayBar = root.querySelector('#replay-bar')!;
    this.replaySlider = root.querySelector('#rp-slider') as HTMLInputElement;
    this.replayTickLabel = root.querySelector('#rp-tick')!;
    this.replayPlayBtn = root.querySelector('#rp-play') as HTMLButtonElement;
    this.spectatorSelect = root.querySelector('#spec-view') as HTMLSelectElement;
    this.victoryOverlay = root.querySelector('#victory-overlay')!;
    this.victoryTitle = root.querySelector('#victory-title')!;
    this.victorySub = root.querySelector('#victory-sub')!;
    this.drawBtn = root.querySelector('#btn-draw') as HTMLButtonElement;
    this.pingButtons = root.querySelectorAll<HTMLButtonElement>('.ping-btn');

    this.bindStaticButtons(root);
  }

  private bindStaticButtons(root: HTMLElement): void {
    root.querySelector('#btn-lobby')!.addEventListener('click', () => this.callbacks.onOpenLobby());
    this.drawBtn.addEventListener('click', () => {
      this.input.setDrawMode(!this.input.drawModeActive);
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
    if (phase === 'RECONNECTING' || phase === 'CONNECTING') {
      this.reconnectBanner.classList.remove('hidden');
      this.reconnectBanner.textContent = detail || 'Reconnecting to server…';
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

    if (nowMs - this.lastHudUpdate < 100) return;
    this.lastHudUpdate = nowMs;

    const src = this.sim.dataSource;

    // Live multiplayer RTT pill (hidden in offline skirmish to keep zero transport chrome)
    if (src === 'MULTIPLAYER') {
      this.mpRttBadge.classList.remove('hidden');
      this.mpRttBadge.textContent = this.netRttMs > 0 ? `MP ${this.netRttMs}ms` : 'MP';
      this.mpRttBadge.className = this.netRttMs >= 100 ? 'badge badge-warn' : 'badge badge-ok';
    } else {
      this.mpRttBadge.classList.add('hidden');
    }

    // Spectator & Replay HUD chrome
    this.spectatorSelect.classList.toggle('hidden', src !== 'SPECTATOR' && src !== 'REPLAY');
    this.replayBar.classList.toggle('hidden', src !== 'REPLAY');
    if (src === 'REPLAY') {
      this.replaySlider.max = String(Math.max(0, this.replay.totalKeyframes - 1));
      if (document.activeElement !== this.replaySlider) {
        this.replaySlider.value = String(this.replay.currentIndex);
      }
      this.replayPlayBtn.textContent = this.replay.playing ? 'Pause' : 'Play';
      this.replayTickLabel.textContent = `Tick #${this.replay.currentTick} (${this.replay.currentIndex + 1}/${this.replay.totalKeyframes})`;
    }

    // Active tool highlights
    this.drawBtn.classList.toggle('active', this.input.drawModeActive);
    this.pingButtons.forEach((btn) => {
      btn.classList.toggle('active', this.input.activePingMode === btn.dataset.ping);
    });

    // Economy & fixed-width padded Tick Time + FPS
    const t = this.sim.telemetry;
    this.creditsVal.textContent = `$${t.credits.toLocaleString()}`;
    this.capVal.textContent = `${t.unitCapUsed} / ${t.unitCapMax}`;
    const tickMs = Math.max(0, Math.min(999.9, this.sim.getLastTickMs()));
    this.tickVal.textContent = `${tickMs.toFixed(1).padStart(5, ' ')}ms`;
    this.fpsVal.textContent = String(this.displayedFps).padStart(3, ' ');

    // Victory/Defeat banner
    if (t.winnerTeam !== null) {
      const won = t.winnerTeam === this.sim.localTeamId;
      this.victoryTitle.textContent = won ? 'VICTORY' : 'DEFEAT';
      this.victoryTitle.style.color = won ? '#4ef28e' : '#ff595e';
      this.victorySub.textContent = won
        ? 'All opposing production structures have been destroyed.'
        : `Team ${t.winnerTeam + 1} achieved total theater dominance.`;
      this.victoryOverlay.classList.remove('hidden');
    } else {
      this.victoryOverlay.classList.add('hidden');
    }

    this.updateSelectionAndCommandCard();
  }

  private updateSelectionAndCommandCard(): void {
    // Case 1: Building Selected
    if (this.sim.selectedBuildingId > 0) {
      const b = this.sim.findBuildingById(this.sim.selectedBuildingId);
      if (!b) {
        this.sim.selectedBuildingId = 0;
        return;
      }
      const name = BUILDING_NAMES[b.kind] ?? 'Structure';
      const hpPct = Math.round(b.hpRatio * 100);
      const underConst = (b.flags & BuildingFlags.UnderConstruction) !== 0;
      const isOwned = b.owner === this.sim.localPlayerId;
      const isProduction =
        b.kind === BuildingKind.Barracks ||
        b.kind === BuildingKind.Factory ||
        b.kind === BuildingKind.Helipad;

      this.selHeader.classList.remove('hidden');
      this.selTitleVal.textContent = `${name} (${hpPct}% HP)`;

      const pills: string[] = [];
      pills.push(
        `<span class="unit-pill">${b.team === 255 ? 'Neutral' : `Team ${b.team + 1}${isOwned ? ' (Yours)' : ''}`}</span>`
      );
      if (underConst) {
        pills.push(
          `<span class="unit-pill" style="border-color:#e5a93c;">Constructing ${Math.round(b.buildProgress * 100)}%</span>`
        );
      }
      if (b.kind === BuildingKind.CivilianSmall || b.kind === BuildingKind.CivilianLarge) {
        const cap = b.kind === BuildingKind.CivilianLarge ? 10 : 6;
        pills.push(
          `<span class="unit-pill" style="border-color:#52c4ff;">Garrison: ${b.garrison} / ${cap}</span>`
        );
      }

      const queue = this.sim.buildingQueues.get(this.sim.selectedBuildingId) ?? [];
      if (isProduction && isOwned && !underConst) {
        if (queue.length > 0) {
          const lead = UNIT_NAMES[queue[0].unitKind];
          const extra = queue.length > 1 ? ` +${queue.length - 1}` : '';
          pills.push(
            `<span class="unit-pill" style="border-color:#4ef28e;">Queue (${queue.length}): ${lead}${extra}</span>`
          );
        } else {
          pills.push(`<span class="unit-pill unit-pill-muted">Queue: Empty</span>`);
        }
      }

      this.selBody.className = 'selection-counts';
      this.selBody.innerHTML = pills.join('');

      const cardKey = `b:${this.sim.selectedBuildingId}:${b.kind}:${isOwned}:${underConst}:${queue.length}`;
      if (cardKey !== this.lastCmdCardKey) {
        this.lastCmdCardKey = cardKey;
        this.renderBuildingCommandBar(
          this.sim.selectedBuildingId,
          b.kind,
          isOwned && !underConst,
          queue.length
        );
      }
      return;
    }

    // Case 2: Units Selected (or Empty) — no redundant header banner
    this.selHeader.classList.add('hidden');
    const selCount = this.sim.selectedCount;

    if (selCount === 0) {
      this.selBody.className = 'selection-empty hidden';
      this.selBody.textContent = '';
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
      const fortNote = nFortified > 0 ? ` (${nFortified} Fortified)` : '';
      pills.push(
        `<span class="unit-pill"><span class="unit-dot" style="background:#4dabf7"></span>Infantry ×${nInf}${fortNote}</span>`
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
    this.selBody.innerHTML = pills.join('');

    const cardKey = `u:${nEng > 0}:${nInf > 0}:${nHeli > 0}:${this.input.buildGhost.active ? this.input.buildGhost.kind : -1}:${this.sim.engineerAutoRepair}:${this.sim.engineerAutoReclaim}`;
    if (cardKey !== this.lastCmdCardKey) {
      this.lastCmdCardKey = cardKey;
      this.renderUnitCommandBar(nEng > 0, nInf > 0, nHeli > 0);
    }
  }

  private renderBuildingCommandBar(
    buildingId: number,
    kind: BuildingKind,
    canProduce: boolean,
    queueLen: number
  ): void {
    const btns: string[] = [];
    const options = canProduce ? getBuildingProductionOptions(kind) : [];
    for (let slot = 0; slot < options.length; slot++) {
      const unitKind = options[slot];
      const key = PRODUCTION_SLOT_KEYS[slot] ?? '';
      const badge = key ? `[${key}] ` : '';
      btns.push(
        `<button class="cmd-btn" data-q="${unitKind}">${badge}${UNIT_NAMES[unitKind]} ($${UNIT_COSTS[unitKind]})</button>`
      );
    }

    if (canProduce && options.length > 0) {
      btns.push(
        `<button class="cmd-btn" id="cb-cancel-q"${queueLen === 0 ? ' disabled' : ''}>Cancel Last</button>`
      );
    } else if (kind === BuildingKind.CivilianSmall || kind === BuildingKind.CivilianLarge) {
      btns.push(`<button class="cmd-btn" id="cb-ungarrison">[U] Ungarrison</button>`);
    }

    this.cmdBar.innerHTML = btns.join('');
    this.cmdBar.querySelectorAll<HTMLButtonElement>('[data-q]').forEach((b) => {
      b.addEventListener('click', () => {
        this.sim.issueQueueUnit(buildingId, Number(b.dataset.q) as UnitKind);
      });
    });
    this.cmdBar.querySelector('#cb-cancel-q')?.addEventListener('click', () => {
      if (queueLen > 0) {
        this.sim.issueCancelQueue(buildingId, queueLen - 1);
      }
    });
    this.cmdBar.querySelector('#cb-ungarrison')?.addEventListener('click', () => {
      this.sim.issueUngarrison(buildingId);
    });
  }

  private renderUnitCommandBar(hasEng: boolean, hasInf: boolean, hasHeli: boolean): void {
    const btns: string[] = [];
    if (hasEng) {
      const bAct = this.input.buildGhost.active && this.input.buildGhost.kind === BuildingKind.Barracks ? ' active' : '';
      const fAct = this.input.buildGhost.active && this.input.buildGhost.kind === BuildingKind.Factory ? ' active' : '';
      const hAct = this.input.buildGhost.active && this.input.buildGhost.kind === BuildingKind.Helipad ? ' active' : '';
      btns.push(`<button class="cmd-btn${bAct}" id="cb-b-bar">[B] Barracks $${BUILDING_COSTS[BuildingKind.Barracks]}</button>`);
      btns.push(`<button class="cmd-btn${fAct}" id="cb-b-fac">[V] Factory $${BUILDING_COSTS[BuildingKind.Factory]}</button>`);
      btns.push(`<button class="cmd-btn${hAct}" id="cb-b-pad">[N] Helipad $${BUILDING_COSTS[BuildingKind.Helipad]}</button>`);
      btns.push(`<button class="cmd-btn${this.sim.engineerAutoRepair ? ' active' : ''}" id="cb-auto-rep">[Q] Auto-Repair</button>`);
      btns.push(`<button class="cmd-btn${this.sim.engineerAutoReclaim ? ' active' : ''}" id="cb-auto-rec">[G] Area-Scrap</button>`);
    }
    if (hasInf) {
      btns.push(`<button class="cmd-btn" id="cb-fort">[F] Fortify</button>`);
      btns.push(`<button class="cmd-btn" id="cb-unfort">[U] Unfortify</button>`);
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
    this.cmdBar.querySelector('#cb-reload')?.addEventListener('click', () => this.sim.issueReturnToHelipad(0));
    this.cmdBar.querySelector('#cb-stop')?.addEventListener('click', () => this.sim.issueStop());
  }
}
