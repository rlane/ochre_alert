declare const __GIT_COMMIT__: string;
declare const __BUILD_TIME__: string;

export interface BuildInfo {
  /** Subtle short label, e.g. `48bb5d9 · 2026-12-29 17:22 UTC`. */
  label: string;
  /** Full commit and ISO timestamp for the hover tooltip. */
  title: string;
}

function shortCommit(raw: string): string {
  const dirty = raw.endsWith('-dirty');
  const base = dirty ? raw.slice(0, -'-dirty'.length) : raw;
  const trimmed = base.length > 7 ? base.slice(0, 7) : base;
  return dirty ? `${trimmed}-dirty` : trimmed;
}

function formatTimestamp(iso: string): string {
  const match = iso.match(/^(\d{4}-\d{2}-\d{2})T(\d{2}:\d{2})/);
  return match ? `${match[1]} ${match[2]} UTC` : iso;
}

/** Returns the runtime environment label injected via `<meta name="ochre-env">`, if any. */
export function getEnvLabel(): string | null {
  if (typeof document === 'undefined') return null;
  const raw = document.querySelector('meta[name="ochre-env"]')?.getAttribute('content')?.trim();
  return raw ? raw : null;
}

/** True when served by a dev server (`<meta name="ochre-env" content="dev">`). */
export function isDevServer(): boolean {
  return getEnvLabel()?.toLowerCase() === 'dev';
}

export function getBuildInfo(): BuildInfo {
  const rawCommit =
    typeof __GIT_COMMIT__ === 'string' && __GIT_COMMIT__.trim().length > 0
      ? __GIT_COMMIT__.trim()
      : 'dev';
  const rawTime =
    typeof __BUILD_TIME__ === 'string' && __BUILD_TIME__.trim().length > 0
      ? __BUILD_TIME__.trim()
      : '';
  const commit = rawCommit === 'dev' ? 'dev' : shortCommit(rawCommit);
  const envLabel = getEnvLabel();
  const baseLabel = rawTime ? `${commit} · ${formatTimestamp(rawTime)}` : commit;
  const baseTitle = rawTime ? `Build ${rawCommit} (${rawTime})` : `Build ${rawCommit}`;
  if (envLabel) {
    const upper = envLabel.toUpperCase();
    return {
      label: `${upper} · ${baseLabel}`,
      title: `[${upper}] ${baseTitle}`,
    };
  }
  return { label: baseLabel, title: baseTitle };
}
