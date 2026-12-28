/**
 * Sends finished skirmishes to the game server, which simulates them again and keeps those that are
 * real. Uses a connection of its own, because the player may be in a lobby or match by then.
 */

import {
  BinaryReader,
  ServerOpcode,
  decodeServerLobbyJson,
  encodeSkirmishReplay,
} from './netProtocol';
import { commitOf, versionedServerUrl, versionProblem } from './serverVersion';

const DISABLED_STORAGE_KEY = 'ochre_alert_keep_replays_private';

/** Checking takes seconds, but other uploads may be waiting too. */
const ANSWER_TIMEOUT_MS = 5 * 60_000;

export function isSharingReplays(): boolean {
  try {
    return window.localStorage.getItem(DISABLED_STORAGE_KEY) !== '1';
  } catch {
    // A choice against it couldn't have been stored.
    return false;
  }
}

export function setSharingReplays(sharing: boolean): void {
  try {
    if (sharing) window.localStorage.removeItem(DISABLED_STORAGE_KEY);
    else window.localStorage.setItem(DISABLED_STORAGE_KEY, '1');
  } catch {
    // Then nothing is shared.
  }
}

/** `url` as for `NetClient`. Returns what came of it, for the log. Never rejects. */
export async function uploadSkirmishReplay(
  url: string,
  clientBuild: string | null,
  recording: Uint8Array
): Promise<string> {
  const first = await tryUpload(url, clientBuild, recording);
  const commit = commitOf(clientBuild);
  if (!first.isOtherVersion || commit === null) return first.outcome;
  return (await tryUpload(versionedServerUrl(url, commit), clientBuild, recording)).outcome;
}

interface Attempt {
  outcome: string;
  /** Nothing was sent, because the server runs another version of the game. */
  isOtherVersion?: boolean;
}

function tryUpload(
  url: string,
  clientBuild: string | null,
  recording: Uint8Array
): Promise<Attempt> {
  return new Promise((resolve) => {
    let ws: WebSocket;
    try {
      ws = new WebSocket(url);
    } catch (err) {
      resolve({ outcome: `not sent: ${String(err)}` });
      return;
    }
    ws.binaryType = 'arraybuffer';
    let isSent = false;
    const finish = (attempt: Attempt) => {
      globalThis.clearTimeout(timeout);
      ws.onclose = null;
      ws.onmessage = null;
      ws.close();
      resolve(attempt);
    };
    const timeout = globalThis.setTimeout(
      () => finish({ outcome: isSent ? 'sent, but not answered' : 'not sent: no connection' }),
      ANSWER_TIMEOUT_MS
    );
    ws.onclose = () =>
      finish({ outcome: isSent ? 'sent, but not answered' : 'not sent: no connection' });
    ws.onmessage = ({ data }: MessageEvent) => {
      if (!(data instanceof ArrayBuffer)) return;
      const reader = new BinaryReader(data);
      const isJson = reader.readU8() === (ServerOpcode.LobbyJson as number);
      const msg = isJson ? decodeServerLobbyJson(reader) : null;
      if (!isSent) {
        // The first message says which version the server has.
        const problem = versionProblem(msg?.type === 'server_info' ? msg : null, clientBuild);
        if (problem) {
          finish({ outcome: `not sent: ${problem}`, isOtherVersion: true });
          return;
        }
        ws.send(encodeSkirmishReplay(recording));
        isSent = true;
      } else if (msg?.type === 'skirmish_replay_result') {
        finish({ outcome: msg.accepted ? 'saved' : `refused: ${msg.reason}` });
      }
    };
  });
}
