import { DEFAULT_GAME_SERVER_HOST, resolveGameServerUrl } from '../net/serverUrl';
import { isSharingReplays, uploadSkirmishReplay } from '../net/replayUpload';
import type { Game } from './game';

/** Longest that sharing a replay may hold up the next match. */
const EXPORT_TIMEOUT_MS = 2000;

/**
 * Shares each skirmish once, when it is over or the player leaves it, unless the player doesn't
 * want that. The simulation leaves out those with cheats, and those too short to be of use.
 */
export class SkirmishReplays {
  private isPending = false;

  constructor(private readonly game: Game) {}

  /** The current match is a skirmish that has just started. */
  public expect(): void {
    this.isPending = true;
  }

  /**
   * Call when the match is over, and before the simulation is replaced. Returns when it can be:
   * the upload itself goes on in the background. Never rejects.
   */
  public async share(): Promise<void> {
    if (!this.isPending) return;
    this.isPending = false;
    const { sim, lobby } = this.game;
    const host = lobby.getServerHost();
    if (!isSharingReplays() || (navigator.webdriver && host === DEFAULT_GAME_SERVER_HOST)) return;

    let recording: Uint8Array | null = null;
    try {
      recording = await Promise.race([
        sim.request('export_recording', {}),
        new Promise<null>((resolve) => {
          window.setTimeout(() => resolve(null), EXPORT_TIMEOUT_MS);
        }),
      ]);
    } catch {
      // The simulation crashed.
    }
    if (!recording || recording.length === 0) return;
    void uploadSkirmishReplay(resolveGameServerUrl(host), sim.getGitCommit(), recording).then(
      (outcome) => console.info(`Skirmish replay ${outcome}`)
    );
  }
}
