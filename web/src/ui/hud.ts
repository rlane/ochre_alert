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
import type { InputController, ToastLevel } from '../input/inputController';
import type { ConnectionPhase } from '../net/netClient';
import type { ReplayPlayer } from '../net/replayPlayer';
import type { StrategicIsoCamera } from '../renderer/camera';
import type { PingKind } from '../renderer/vfxLayer';

export interface HudCallbacks {
  onOpenLobby: () => void;
  onToggleFow: () => void;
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
 * Clean Command & Conquer-inspired HUD overlay with Phase 1-3 controls:
 * - Telemetry bar (FPS, Units, Altitude/Mode, SAB, Sim Feed, RTT)
 * - Economy bar (Credits, +10/s, Unit Cap, Sim Tick ms)
 * - Team Cooperation toolbar (Attack/Defend/Scrap/Repair Pings, Freehand Draw, FoW, Lobby)
 * - Context-sensitive Command Card (Engineer Build/Auto, Infantry Fortify, Heli Reload, Production Queue + Cancel + Rally)
 * - Non-blocking Reconnecting Banner, Replay Scrubber Bar, and Victory/Defeat Overlay
 */
export class HudOverlay {
  private readonly sim: SimBridge;
  private readonly isoCamera: StrategicIsoCamera;
  private readonly input: InputController;
  private readonly replay: ReplayPlayer;
  private readonly callbacks: HudCallbacks;

  private readonly fpsVal: HTMLElement;
  private readonly unitsVal: HTMLElement;
  private readonly zoomAltVal: HTMLElement;
  private readonly zoomModeBadge: HTMLElement;
  private readonly sabBadge: HTMLElement;
  private readonly srcBadge: HTMLElement;
  private readonly creditsVal: HTMLElement;
  private readonly capVal: HTMLElement;
  private readonly tickVal: HTMLElement;
  private readonly selTitleVal: HTMLElement;
  private readonly selBody: HTMLElement;
  private readonly cmdBar: HTMLElement;
  private readonly zoomSlider: HTMLInputElement;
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
  private readonly fowBtn: HTMLButtonElement;
  private readonly drawBtn: HTMLButtonElement;
  private readonly pingButtons: NodeListOf<HTMLButtonElement>;

  private lastHudUpdate = 0;
  private fpsSmoothed = 60;
  private lastCmdCardKey = '';
  private toastTimer: number | null = null;
  public fowVisible = true;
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
        <div class="hud-panel hud-telemetry">
          <div class="metric">
            <span class="metric-label">FPS</span>
            <span class="metric-value" id="hud-fps">60</span>
          </div>
          <div class="metric">
            <span class="metric-label">Units</span>
            <span class="metric-value" id="hud-units">2000</span>
          </div>
          <div class="metric">
            <span class="metric-label">Altitude</span>
            <span class="metric-value" id="hud-alt">22m</span>
          </div>
          <div class="metric">
            <span class="metric-label">Camera Mode</span>
            <span class="badge badge-tactical" id="hud-mode">TACTICAL</span>
          </div>
          <div class="metric">
            <span class="metric-label">Shared Memory</span>
            <span class="badge badge-ok" id="hud-sab">SAB</span>
          </div>
          <div class="metric">
            <span class="metric-label">Sim Feed</span>
            <span class="badge badge-warn" id="hud-src">WASM RAYON</span>
          </div>
        </div>

        <div class="hud-panel hud-team-tools">
          <button class="cmd-btn ping-btn" data-ping="attack" title="Ping Attack location"><svg class="hud-ico" viewBox="0 0 16 16"><circle cx="8" cy="8" r="5.5"/><path d="M8 1v3M8 12v3M1 8h3M12 8h3"/></svg>Atk</button>
          <button class="cmd-btn ping-btn" data-ping="defend" title="Ping Defend location"><svg class="hud-ico" viewBox="0 0 16 16"><path d="M8 1.5L13.5 4v4c0 3.3-2.3 5.5-5.5 6.5C4.8 13.5 2.5 11.3 2.5 8V4L8 1.5z"/></svg>Def</button>
          <button class="cmd-btn ping-btn" data-ping="scrap" title="Ping Scrap salvage location"><svg class="hud-ico" viewBox="0 0 16 16"><polygon points="8,1.5 13.5,5 13.5,11 8,14.5 2.5,11 2.5,5"/><circle cx="8" cy="8" r="2"/></svg>Scrap</button>
          <button class="cmd-btn ping-btn" data-ping="repair" title="Ping Repair needed"><svg class="hud-ico" viewBox="0 0 16 16"><path d="M8 2.5v11M2.5 8h11"/></svg>Rep</button>
          <button class="cmd-btn" id="btn-draw" title="Freehand strategic drawing (or Alt+Drag)"><svg class="hud-ico" viewBox="0 0 16 16"><path d="M2.5 13.5l2.5-.6L13 4.9 11.1 3l-8 8-.6 2.5z"/></svg>Draw</button>
          <button class="cmd-btn active" id="btn-fow" title="Toggle Fog of War overlay">FoW</button>
          <select id="spec-view" class="cmd-btn hidden" title="Spectator Vision Mode">
            <option value="omniscient">Spec: All</option>
            <option value="0">Team 1 FoW</option>
            <option value="1">Team 2 FoW</option>
          </select>
          <button class="cmd-btn cmd-primary" id="btn-lobby"><svg class="hud-ico" viewBox="0 0 16 16"><path d="M2 4h12M2 8h12M2 12h12"/></svg>Lobby</button>
        </div>

        <div class="hud-panel hud-economy">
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
            <span class="metric-value" id="hud-tick">#0</span>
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
          <div class="hud-selection-header">
            <span class="hud-title" id="hud-sel-title">Tactical Selection (0)</span>
            <span class="metric-label">OCHRE ALERT</span>
          </div>
          <div id="hud-sel-body" class="selection-empty">
            Left-drag to box-select units or click a production building. Right-drag for formations.
          </div>
          <div class="cmd-bar" id="hud-cmd-bar"></div>
        </div>

        <div class="hud-panel hud-controls">
          <div class="hud-selection-header">
            <span class="hud-title">Strategic Zoom</span>
            <div style="display:flex;gap:5px;">
              <button class="cmd-btn" id="btn-zoom-tactical">Tactical</button>
              <button class="cmd-btn" id="btn-zoom-strategic">Full Map</button>
            </div>
          </div>
          <div class="zoom-bar-wrap">
            <span class="metric-label">3D</span>
            <input type="range" id="hud-zoom-slider" class="zoom-slider" min="0" max="1000" value="300" />
            <span class="metric-label">ICONS</span>
          </div>
          <div class="controls-hint">
            <kbd>WASD</kbd>/<kbd>MMB</kbd> Pan · <kbd>Wheel</kbd> Zoom · <kbd>Tab</kbd> Full Map · <kbd>B/V/N</kbd> Build · <kbd>F</kbd> Fortify · <kbd>R</kbd> Reload Heli · <kbd>Alt+Drag</kbd> Draw
          </div>
        </div>
      </div>
    `;

    this.fpsVal = root.querySelector('#hud-fps')!;
    this.unitsVal = root.querySelector('#hud-units')!;
    this.zoomAltVal = root.querySelector('#hud-alt')!;
    this.zoomModeBadge = root.querySelector('#hud-mode')!;
    this.sabBadge = root.querySelector('#hud-sab')!;
    this.srcBadge = root.querySelector('#hud-src')!;
    this.creditsVal = root.querySelector('#hud-credits')!;
    this.capVal = root.querySelector('#hud-cap')!;
    this.tickVal = root.querySelector('#hud-tick')!;
    this.selTitleVal = root.querySelector('#hud-sel-title')!;
    this.selBody = root.querySelector('#hud-sel-body')!;
    this.cmdBar = root.querySelector('#hud-cmd-bar')!;
    this.zoomSlider = root.querySelector('#hud-zoom-slider') as HTMLInputElement;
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
    this.fowBtn = root.querySelector('#btn-fow') as HTMLButtonElement;
    this.drawBtn = root.querySelector('#btn-draw') as HTMLButtonElement;
    this.pingButtons = root.querySelectorAll<HTMLButtonElement>('.ping-btn');

    this.bindStaticButtons(root);
  }

  private bindStaticButtons(root: HTMLElement): void {
    root.querySelector('#btn-lobby')!.addEventListener('click', () => this.callbacks.onOpenLobby());
    this.fowBtn.addEventListener('click', () => {
      this.fowVisible = !this.fowVisible;
      this.fowBtn.classList.toggle('active', this.fowVisible);
      this.callbacks.onToggleFow();
    });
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

    root.querySelector('#btn-zoom-tactical')!.addEventListener('click', () => {
      this.isoCamera.desiredFrustumHalfH = 20;
    });
    root.querySelector('#btn-zoom-strategic')!.addEventListener('click', () => {
      this.isoCamera.desiredFrustumHalfH = 145;
      this.isoCamera.desiredTargetX = this.isoCamera.mapWidth * 0.5;
      this.isoCamera.desiredTargetZ = this.isoCamera.mapHeight * 0.5;
    });
    this.zoomSlider.addEventListener('input', () => {
      const norm = Number(this.zoomSlider.value) / 1000;
      this.isoCamera.setNormalizedZoom(norm);
    });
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

  public update(dt: number, nowMs: number): void {
    if (dt > 0) {
      const instFps = 1 / dt;
      this.fpsSmoothed += (instFps - this.fpsSmoothed) * 0.12;
    }

    if (nowMs - this.lastHudUpdate < 100) return;
    this.lastHudUpdate = nowMs;

    this.fpsVal.textContent = `${Math.round(this.fpsSmoothed)}`;
    this.unitsVal.textContent = this.sim.getUnitCount().toLocaleString();
    this.zoomAltVal.textContent = `${Math.round(this.isoCamera.frustumHalfH * 3.5)}m`;

    const mode = this.isoCamera.getZoomMode();
    this.zoomModeBadge.textContent = mode;
    this.zoomModeBadge.className =
      mode === 'TACTICAL'
        ? 'badge badge-tactical'
        : mode === 'MID'
          ? 'badge badge-mid'
          : 'badge badge-strategic';

    const sabOk = this.sim.isSharedArrayBufferActive && globalThis.crossOriginIsolated === true;
    this.sabBadge.textContent = sabOk ? 'SAB READY' : 'NO COOP/COEP';
    this.sabBadge.className = sabOk ? 'badge badge-ok' : 'badge badge-warn';

    const src = this.sim.dataSource;
    if (src === 'WASM_RAYON') {
      this.srcBadge.textContent = 'WASM RAYON';
      this.srcBadge.className = 'badge badge-ok';
    } else if (src === 'WASM_LIVE') {
      this.srcBadge.textContent = 'WASM LIVE';
      this.srcBadge.className = 'badge badge-ok';
    } else if (src === 'MULTIPLAYER') {
      this.srcBadge.textContent = this.netRttMs > 0 ? `MP ${this.netRttMs}ms` : 'MP LIVE';
      this.srcBadge.className = this.netRttMs >= 100 ? 'badge badge-warn' : 'badge badge-ok';
    } else if (src === 'SPECTATOR') {
      this.srcBadge.textContent = 'SPECTATOR';
      this.srcBadge.className = 'badge badge-tactical';
    } else if (src === 'REPLAY') {
      this.srcBadge.textContent = 'REPLAY';
      this.srcBadge.className = 'badge badge-mid';
    } else {
      this.srcBadge.textContent = 'MOCK ABI v1';
      this.srcBadge.className = 'badge badge-warn';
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

    // Economy & tick metrics
    const t = this.sim.telemetry;
    this.creditsVal.textContent = `$${t.credits.toLocaleString()}`;
    this.capVal.textContent = `${t.unitCapUsed} / ${t.unitCapMax}`;
    this.tickVal.textContent = `#${this.sim.getTick()} (${this.sim.getLastTickMs().toFixed(1)}ms)`;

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

    if (document.activeElement !== this.zoomSlider) {
      this.zoomSlider.value = String(Math.round(this.isoCamera.getNormalizedZoom() * 1000));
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
        const cap = b.kind === BuildingKind.CivilianLarge ? 10 : 5;
        pills.push(
          `<span class="unit-pill" style="border-color:#52c4ff;">Garrison: ${b.garrison} / ${cap}</span>`
        );
      }

      const queue = this.sim.buildingQueues.get(this.sim.selectedBuildingId) ?? [];
      if (queue.length > 0) {
        pills.push(
          `<span class="unit-pill" style="border-color:#4ef28e;">Queue: ${queue.map((q) => UNIT_NAMES[q.unitKind]).join(', ')}</span>`
        );
      }

      this.selBody.className = 'selection-counts';
      this.selBody.innerHTML = pills.join('');

      const cardKey = `b:${this.sim.selectedBuildingId}:${b.kind}:${isOwned}:${underConst}:${queue.length}`;
      if (cardKey !== this.lastCmdCardKey) {
        this.lastCmdCardKey = cardKey;
        this.renderBuildingCommandBar(this.sim.selectedBuildingId, b.kind, isOwned && !underConst, queue.length);
      }
      return;
    }

    // Case 2: Units Selected
    const selCount = this.sim.selectedCount;
    this.selTitleVal.textContent = `Tactical Selection (${selCount})`;

    if (selCount === 0) {
      this.selBody.className = 'selection-empty';
      this.selBody.textContent =
        'Left-drag to box-select units or click a production building. Right-drag for formations.';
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

    const cardKey = `u:${nEng > 0}:${nInf > 0}:${nHeli > 0}:${this.input.attackMoveArmed}:${this.input.buildGhost.active ? this.input.buildGhost.kind : -1}:${this.sim.engineerAutoRepair}:${this.sim.engineerAutoReclaim}`;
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
    if (canProduce && kind === BuildingKind.Barracks) {
      btns.push(`<button class="cmd-btn" data-q="${UnitKind.Engineer}">+ Engineer ($${UNIT_COSTS[UnitKind.Engineer]})</button>`);
      btns.push(`<button class="cmd-btn" data-q="${UnitKind.Infantry}">+ Infantry ($${UNIT_COSTS[UnitKind.Infantry]})</button>`);
    } else if (canProduce && kind === BuildingKind.Factory) {
      btns.push(`<button class="cmd-btn" data-q="${UnitKind.Tank}">+ Tank ($${UNIT_COSTS[UnitKind.Tank]})</button>`);
    } else if (canProduce && kind === BuildingKind.Helipad) {
      btns.push(`<button class="cmd-btn" data-q="${UnitKind.Helicopter}">+ Helicopter ($${UNIT_COSTS[UnitKind.Helicopter]})</button>`);
    } else if (kind === BuildingKind.CivilianSmall || kind === BuildingKind.CivilianLarge) {
      btns.push(`<button class="cmd-btn" id="cb-ungarrison">[U] Ungarrison</button>`);
    }
    if (queueLen > 0) {
      btns.push(`<button class="cmd-btn" id="cb-cancel-q">Cancel Last (100%)</button>`);
    }
    if (canProduce) {
      btns.push(`<span class="metric-label" style="align-self:center;margin-left:4px;">RMB ground = Rally</span>`);
    }

    this.cmdBar.innerHTML = btns.join('');
    this.cmdBar.querySelectorAll<HTMLButtonElement>('[data-q]').forEach((b) => {
      b.addEventListener('click', () => {
        this.sim.issueQueueUnit(buildingId, Number(b.dataset.q) as UnitKind);
      });
    });
    this.cmdBar.querySelector('#cb-cancel-q')?.addEventListener('click', () => {
      this.sim.issueCancelQueue(buildingId, queueLen - 1);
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
      btns.push(`<button class="cmd-btn${bAct}" id="cb-b-bar" title="Site claimed & paid on Engineer arrival">[B] Barracks $${BUILDING_COSTS[BuildingKind.Barracks]}</button>`);
      btns.push(`<button class="cmd-btn${fAct}" id="cb-b-fac" title="Site claimed & paid on Engineer arrival">[V] Factory $${BUILDING_COSTS[BuildingKind.Factory]}</button>`);
      btns.push(`<button class="cmd-btn${hAct}" id="cb-b-pad" title="Site claimed & paid on Engineer arrival">[N] Helipad $${BUILDING_COSTS[BuildingKind.Helipad]}</button>`);
      btns.push(`<button class="cmd-btn${this.sim.engineerAutoRepair ? ' active' : ''}" id="cb-auto-rep">Auto-Repair</button>`);
      btns.push(`<button class="cmd-btn${this.sim.engineerAutoReclaim ? ' active' : ''}" id="cb-auto-rec">Area-Scrap</button>`);
    }
    if (hasInf) {
      btns.push(`<button class="cmd-btn" id="cb-fort">[F] Fortify</button>`);
    }
    if (hasHeli) {
      btns.push(`<button class="cmd-btn" id="cb-reload">[R] Helipad Reload</button>`);
    }
    btns.push(`<button class="cmd-btn${this.input.attackMoveArmed ? ' active' : ''}" id="cb-amove">[Shift+A] Atk-Move</button>`);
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
    this.cmdBar.querySelector('#cb-fort')?.addEventListener('click', () => this.sim.issueFortifyToggle());
    this.cmdBar.querySelector('#cb-reload')?.addEventListener('click', () => this.sim.issueReturnToHelipad(0));
    this.cmdBar.querySelector('#cb-amove')?.addEventListener('click', () => {
      this.input.attackMoveArmed = !this.input.attackMoveArmed;
    });
    this.cmdBar.querySelector('#cb-stop')?.addEventListener('click', () => this.sim.issueStop());
  }
}
