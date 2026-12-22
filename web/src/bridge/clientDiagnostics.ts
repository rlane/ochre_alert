export type ClientDiagnosticLevel = 'warn' | 'error' | 'onerror' | 'unhandledrejection';

export interface ClientDiagnosticEntry {
  level: ClientDiagnosticLevel;
  message: string;
  count: number;
  atIso: string;
}

const MAX_DIAGNOSTIC_ENTRIES = 50;
const MAX_MESSAGE_CHARS = 360;

const entries: ClientDiagnosticEntry[] = [];
let installed = false;

function formatArg(arg: unknown): string {
  if (typeof arg === 'string') return arg;
  if (arg instanceof Error) {
    return arg.message ? `${arg.name}: ${arg.message}` : arg.name;
  }
  if (
    typeof arg === 'number' ||
    typeof arg === 'boolean' ||
    arg === null ||
    arg === undefined
  ) {
    return String(arg);
  }
  try {
    return JSON.stringify(arg);
  } catch {
    // Circular or otherwise not JSON: "[object Foo]" is the best available.
    return Object.prototype.toString.call(arg);
  }
}

function truncateMessage(raw: string): string {
  const collapsed = raw.replace(/\s+/g, ' ').trim();
  if (collapsed.length <= MAX_MESSAGE_CHARS) return collapsed;
  return `${collapsed.slice(0, MAX_MESSAGE_CHARS - 1)}…`;
}

function recordEntry(level: ClientDiagnosticLevel, rawMessage: string): void {
  const message = truncateMessage(rawMessage);
  if (!message) return;
  const nowIso = new Date().toISOString();
  const last = entries[entries.length - 1];
  if (last && last.level === level && last.message === message) {
    last.count += 1;
    last.atIso = nowIso;
    return;
  }
  entries.push({ level, message, count: 1, atIso: nowIso });
  if (entries.length > MAX_DIAGNOSTIC_ENTRIES) {
    entries.splice(0, entries.length - MAX_DIAGNOSTIC_ENTRIES);
  }
}

/**
 * Installs a lightweight ring buffer capturing the last 50 console warnings/errors,
 * uncaught `window.onerror` events, and `unhandledrejection` events without
 * suppressing or altering normal console output.
 */
export function installClientDiagnostics(): void {
  if (installed) return;
  installed = true;

  const origWarn = console.warn.bind(console);
  console.warn = (...args: unknown[]) => {
    try {
      recordEntry('warn', args.map(formatArg).join(' '));
    } catch {
      // Never throw inside console wrapper
    }
    origWarn(...args);
  };

  const origError = console.error.bind(console);
  console.error = (...args: unknown[]) => {
    try {
      recordEntry('error', args.map(formatArg).join(' '));
    } catch {
      // Never throw inside console wrapper
    }
    origError(...args);
  };

  window.addEventListener('error', (ev: ErrorEvent) => {
    const loc = ev.filename ? ` (${ev.filename}:${ev.lineno ?? 0}:${ev.colno ?? 0})` : '';
    const detail = ev.error instanceof Error ? formatArg(ev.error) : ev.message || 'Uncaught error';
    recordEntry('onerror', `${detail}${loc}`);
  });

  window.addEventListener('unhandledrejection', (ev: PromiseRejectionEvent) => {
    recordEntry('unhandledrejection', formatArg(ev.reason));
  });
}

export function getRecentClientErrors(): ClientDiagnosticEntry[] {
  return entries.map((e) => ({ ...e }));
}
