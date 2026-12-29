import type { Game } from './game';

const KEYFRAME_INTERVAL_MS = 250;
const CAMERA_REPORT_INTERVAL_MS = 200;
/** While paused, draw only this often unless the user does something. */
const IDLE_FRAME_INTERVAL_MS = 100;
const USER_ACTIVE_MS = 3000;
/** After a longer gap, the tab was asleep. */
const MAX_FRAME_GAP_SEC = 0.25;

/** Advances and draws the match every frame. */
export class FrameLoop {
  public renderedCount = 0;

  private prevFrameMs = 0;
  private lastDrawMs = 0;
  private lastUserActionMs = -10000;
  private lastKeyframeMs = 0;
  private lastCameraReportMs = 0;
  private prevUnitCapUsed = 0;

  constructor(private readonly game: Game) {}

  public start(): void {
    const { sceneRenderer, sim } = this.game;
    window.addEventListener('resize', () => {
      sceneRenderer.resize(window.innerWidth, window.innerHeight);
    });
    for (const type of ['pointermove', 'pointerdown', 'wheel', 'keydown']) {
      window.addEventListener(
        type,
        () => {
          this.lastUserActionMs = performance.now();
        },
        { passive: true }
      );
    }
    document.addEventListener('visibilitychange', this.onVisibilityChange);

    this.prevFrameMs = this.lastKeyframeMs = this.lastCameraReportMs = performance.now();
    this.prevUnitCapUsed = sim.telemetry.unitCapUsed;
    requestAnimationFrame(this.onFrame);
  }

  /** Draws the next frame even if the match is paused and the user idle. */
  public drawSoon(): void {
    this.lastDrawMs = 0;
  }

  public syncAfterRestore(): void {
    this.prevUnitCapUsed = this.game.sim.telemetry.unitCapUsed;
    this.drawSoon();
  }

  /** Whether to draw at the full rate although the match is paused. */
  public isUserActive(now = performance.now()): boolean {
    return now - this.lastUserActionMs < USER_ACTIVE_MS || this.game.input.isCameraInteracting();
  }

  public drawNow(dt: number, paused: boolean): void {
    const { sceneRenderer, input } = this.game;
    sceneRenderer.render(dt, input, paused);
  }

  private readonly onFrame = (now: number): void => {
    requestAnimationFrame(this.onFrame);
    const { sim, sfx, sceneRenderer, session } = this.game;
    if (document.hidden) {
      this.prevFrameMs = now;
      sceneRenderer.discardAccumulatedVfx();
      return;
    }
    if (sfx.isPaused() !== sim.isPaused) sfx.setPaused(sim.isPaused);
    if (
      sim.isPaused &&
      !this.isUserActive(now) &&
      now - this.lastDrawMs < IDLE_FRAME_INTERVAL_MS
    ) {
      return;
    }

    const dt = this.frameTime(now);
    this.lastDrawMs = now;
    this.renderedCount++;
    this.advance(dt);
    session.pauseIfGameOver();
    session.recordClientRewindPoint();
    this.playUnitReady();
    this.draw(dt);
    this.updateHud(dt, now);
    this.recordReplay(now);
    this.reportCamera(now);
  };

  private readonly onVisibilityChange = (): void => {
    this.game.sfx.setTabHidden(document.hidden);
    this.skipMissedTime();
    if (!document.hidden) {
      this.prevFrameMs = performance.now();
      this.drawSoon();
    }
  };

  /** Drops effects and sounds that piled up while no frames were drawn. */
  private skipMissedTime(): void {
    this.game.sceneRenderer.discardAccumulatedVfx();
    this.game.netClient.resetInterpolationAfterPause();
    this.prevUnitCapUsed = this.game.sim.telemetry.unitCapUsed;
  }

  private frameTime(now: number): number {
    const gapSec = (now - this.prevFrameMs) * 0.001;
    this.prevFrameMs = now;
    if (gapSec > MAX_FRAME_GAP_SEC) {
      this.skipMissedTime();
      this.game.sfx.suppressBriefly(200);
      return 0.016;
    }
    return Math.max(0, Math.min(gapSec, 0.05));
  }

  private advance(dt: number): void {
    const { input, sim, perf } = this.game;
    input.update(dt);
    const start = performance.now();
    sim.step(dt);
    const wallMs = performance.now() - start;
    const tickMs = sim.getLastTickMs();
    perf.simStepMs.push(tickMs > 0 ? tickMs : wallMs);
  }

  private playUnitReady(): void {
    const { sim, sfx } = this.game;
    const used = sim.telemetry.unitCapUsed;
    if (!sim.isPaused && used > this.prevUnitCapUsed && sim.getTick() > 20) {
      sfx.playUi('unitReady');
    }
    this.prevUnitCapUsed = used;
  }

  private draw(dt: number): void {
    const start = performance.now();
    this.drawNow(dt, this.game.sim.isPaused);
    this.game.perf.renderMs.push(performance.now() - start);
  }

  private updateHud(dt: number, now: number): void {
    const { hud, netClient } = this.game;
    const bandwidth = netClient.getBandwidthKBps();
    hud.netRttMs = netClient.rttMs;
    hud.netRxKBps = bandwidth.rxKBps;
    hud.netTxKBps = bandwidth.txKBps;
    hud.update(dt, now);
  }

  private recordReplay(now: number): void {
    const { sim, replay } = this.game;
    if (sim.dataSource === 'REPLAY' || now - this.lastKeyframeMs < KEYFRAME_INTERVAL_MS) return;
    this.lastKeyframeMs = now;
    replay.captureKeyframe(sim.views);
  }

  /** Tells the server which part of the map the user looks at. */
  private reportCamera(now: number): void {
    const { netClient, sceneRenderer } = this.game;
    if (
      netClient.phase !== 'IN_MATCH' ||
      now - this.lastCameraReportMs < CAMERA_REPORT_INTERVAL_MS
    ) {
      return;
    }
    this.lastCameraReportMs = now;
    const c = sceneRenderer.isoCamera;
    const span = c.frustumHalfH * 1.8;
    netClient.sendCameraInterest(
      c.targetX - span,
      c.targetZ - span,
      c.targetX + span,
      c.targetZ + span,
      c.frustumHalfH
    );
  }
}
