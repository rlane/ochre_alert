import type { ServerInfoMessage } from './netProtocol';

/** A build describes itself as a commit hash, with this suffix if it had uncommitted changes. */
const DIRTY = '-dirty';

/** The commit without the suffix, or null if the build doesn't know its commit. */
export function commitOf(build: string | null | undefined): string | null {
  const commit = (build ?? '').trim().replace(DIRTY, '').toLowerCase();
  return /^[0-9a-f]{7,40}$/.test(commit) ? commit : null;
}

/**
 * Why this client can't play on a server, or null if it can: both must be built from the same
 * commit. `server` is null if the server is too old to say what it is.
 */
export function versionProblem(
  server: ServerInfoMessage | null,
  clientBuild: string | null
): string | null {
  if (server?.allow_any_version) return null;
  const serverCommit = commitOf(server?.git_commit);
  const clientCommit = commitOf(clientBuild);
  if (serverCommit && clientCommit) {
    const length = Math.min(serverCommit.length, clientCommit.length);
    if (serverCommit.slice(0, length) === clientCommit.slice(0, length)) return null;
  }
  const name = (commit: string | null) => commit?.slice(0, 7) ?? 'unknown';
  return (
    `This server runs a different version of the game (server ${name(serverCommit)}, ` +
    `you ${name(clientCommit)}). It may be in the middle of an update. ` +
    'Reload the page to get the latest version.'
  );
}

/** Where a host that runs several versions of the server side by side has the one for `commit`. */
export function versionedServerUrl(url: string, commit: string): string {
  return `${url.replace(/\/+$/, '')}/v/${commit}`;
}

/** Whether a build that passed `versionProblem` might still differ from the other one. */
export function hasUncommittedChanges(build: string | null | undefined): boolean {
  return (build ?? '').trim().endsWith(DIRTY);
}
