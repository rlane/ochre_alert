import { SfxEngine } from '../audio/sfxEngine';
import type { BotThought } from '../bridge/aiCatalog';
import type { SimBridge } from '../bridge/simBridge';
import { InputController } from '../input/inputController';
import { loadSavedMpSession } from '../net/mpSessionStorage';
import { NetClient } from '../net/netClient';
import { ReplayPlayer } from '../net/replayPlayer';
import { SceneRenderer } from '../renderer/sceneRenderer';
import { GameConsole } from '../ui/console';
import { HudOverlay } from '../ui/hud';
import { LobbyModal } from '../ui/lobbyModal';
import { BugReports } from './bugReports';
import { FrameLoop } from './frameLoop';
import { MatchSession } from './matchSession';
import { PauseControl } from './pause';
import { PerfStats } from './perfStats';
import { serverEventHandlers } from './serverEvents';
import { hudHandlers, inputHandlers, lobbyHandlers } from './uiEvents';

export interface GameDom {
  canvas: HTMLCanvasElement;
  selectionBox: HTMLDivElement;
  hudRoot: HTMLDivElement;
  appRoot: HTMLDivElement;
}

/**
 * All parts of the client. They reach each other through this object, because most of them refer
 * to each other in a circle. So while one is constructed, it can only use those above it; its
 * event handlers can use all.
 */
export class Game {
  public readonly replay = new ReplayPlayer();
  public readonly sfx = new SfxEngine();
  public readonly sceneRenderer: SceneRenderer;
  public readonly session: MatchSession;
  public readonly frames: FrameLoop;
  public readonly pause: PauseControl;
  public readonly netClient: NetClient;
  public readonly input: InputController;
  public readonly lobby: LobbyModal;
  public readonly hud: HudOverlay;
  public readonly console: GameConsole;
  public readonly perf: PerfStats;
  public readonly bugReports: BugReports;

  /** `sim` must be initialized. */
  constructor(
    public readonly dom: GameDom,
    public readonly sim: SimBridge
  ) {
    this.sceneRenderer = new SceneRenderer(dom.canvas, sim, this.sfx);

    this.session = new MatchSession(this);
    this.frames = new FrameLoop(this);
    this.pause = new PauseControl(sim, this.sfx, () => this.frames.drawSoon());
    this.netClient = new NetClient(serverEventHandlers(this), () => sim.getGitCommit());
    this.input = new InputController(
      dom.canvas,
      dom.selectionBox,
      this.sceneRenderer.isoCamera,
      sim,
      inputHandlers(this)
    );
    this.lobby = new LobbyModal(dom.appRoot, lobbyHandlers(this));
    this.hud = new HudOverlay(dom.hudRoot, sim, this.input, this.replay, hudHandlers(this));
    this.console = new GameConsole(dom.appRoot, sim, () => this.frames.drawSoon());
    this.perf = new PerfStats(this);
    this.bugReports = new BugReports(this);

    this.sceneRenderer.getControlGroupForEntity = (id) => this.input.getControlGroupForEntity(id);
    this.sceneRenderer.effects.onAlert = (x, z) => this.input.recordTacticalAlert(x, z);
    this.replay.onSeek = () => {
      this.sceneRenderer.forgetTrackedBuildings();
      this.hud.botThoughts.clear();
    };
    this.replay.onThought = (thought) => this.hud.botThoughts.add(thought);
    sim.onBotThought = (thought) => this.showLiveThought(thought);
    sim.onWorkerCrash = () => {
      this.hud.showToast('The simulation crashed. Start a new match to continue.', 'warn');
      this.lobby.open();
    };
  }

  /** Shows a thought of a match in progress, and keeps it for the replay. */
  public showLiveThought(thought: BotThought): void {
    this.replay.recordThought(thought);
    this.hud.botThoughts.add(thought);
  }

  /** Opens the lobby. The match behind it stays paused until the user starts one. */
  public async start(): Promise<void> {
    this.session.lookAtHomeBase();
    this.lobby.setAiCatalog(this.sim.getAiCatalog());
    const savedSession = loadSavedMpSession();
    if (savedSession) this.lobby.setSavedSession(savedSession);
    await this.pause.set(true);
    this.lobby.openStartup();
    this.frames.start();
  }
}
