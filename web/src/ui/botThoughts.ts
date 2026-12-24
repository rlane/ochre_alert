import type { BotThought } from '../bridge/aiCatalog';
import { getTeamPrimaryHex } from '../renderer/palette';

const MAX_SHOWN = 4;
const SHOWN_MS = 10000;
const FADE_MS = 1000;
const HIDDEN_STORAGE_KEY = 'ochre_alert_hide_bot_thoughts';

const MIN_GAP_MS = 4000;
const STALE_MS = 8000;
/** Bots with the same persona share its lines, so lines shown recently are skipped. */
const REPEAT_MS = 60000;

/**
 * Chooses which thoughts are shown. With a few bots nearly all are; in a crowded match one per
 * `MIN_GAP_MS` is, changes of plan first.
 */
export class ThoughtQueue {
  private waiting: Array<{ thought: BotThought; sinceMs: number }> = [];
  private lastShownMs = -Infinity;
  private readonly shownMs = new Map<string, number>();

  public offer(thought: BotThought, nowMs: number): void {
    this.waiting.push({ thought, sinceMs: nowMs });
  }

  public next(nowMs: number): BotThought | null {
    if (this.waiting.length === 0 || nowMs - this.lastShownMs < MIN_GAP_MS) return null;
    this.waiting = this.waiting.filter(
      ({ thought, sinceMs }) =>
        nowMs - sinceMs <= STALE_MS &&
        nowMs - (this.shownMs.get(thought.text) ?? -Infinity) > REPEAT_MS
    );
    if (this.waiting.length === 0) return null;
    const shift = this.waiting.findIndex(({ thought }) => thought.isShift);
    const [{ thought }] = this.waiting.splice(Math.max(shift, 0), 1);
    this.lastShownMs = nowMs;
    this.shownMs.set(thought.text, nowMs);
    return thought;
  }

  public clear(): void {
    this.waiting = [];
    this.lastShownMs = -Infinity;
    this.shownMs.clear();
  }
}

interface Line {
  playerId: number;
  element: HTMLElement;
  ageMs: number;
}

/** The latest thoughts of the AI players, at most one line each, with a button that hides them. */
export class BotThoughtFeed {
  private readonly lines: Line[] = [];
  private readonly queue = new ThoughtQueue();
  private lastUpdateMs = 0;
  private hidden = loadHidden();

  constructor(
    private readonly list: HTMLElement,
    private readonly toggleButton: HTMLElement
  ) {
    toggleButton.addEventListener('click', () => this.setHidden(!this.hidden));
    this.showState();
  }

  /** Shows the thought soon, unless there is too much to say. */
  public add(thought: BotThought): void {
    this.queue.offer(thought, performance.now());
  }

  private show({ playerId, teamId, name, text }: BotThought): void {
    const previous = this.lines.findIndex((line) => line.playerId === playerId);
    if (previous >= 0) this.remove(previous);
    while (this.lines.length >= MAX_SHOWN) this.remove(0);

    const element = document.createElement('div');
    element.className = 'bot-thought';
    const color = getTeamPrimaryHex(teamId).toString(16).padStart(6, '0');
    element.style.borderLeftColor = `#${color}`;
    const nameElement = document.createElement('b');
    nameElement.style.color = `#${color}`;
    nameElement.textContent = name;
    // Never as HTML: the text comes from a bot, possibly through a server.
    element.append(nameElement, ` ${text}`);
    this.list.append(element);
    this.lines.push({ playerId, element, ageMs: 0 });
  }

  /** Forgets the thoughts of the last match. */
  public clear(): void {
    this.queue.clear();
    while (this.lines.length > 0) this.remove(0);
  }

  /** Call regularly. Lines don't age while the match is paused, so that they can be read. */
  public update(nowMs: number, paused: boolean): void {
    const passedMs = paused ? 0 : Math.max(0, nowMs - this.lastUpdateMs);
    this.lastUpdateMs = nowMs;
    const thought = this.queue.next(nowMs);
    if (thought) this.show(thought);
    for (let i = this.lines.length - 1; i >= 0; i--) {
      const line = this.lines[i];
      line.ageMs += passedMs;
      if (line.ageMs >= SHOWN_MS) this.remove(i);
      else if (line.ageMs >= SHOWN_MS - FADE_MS) line.element.classList.add('bot-thought-old');
    }
  }

  private remove(index: number): void {
    const [line] = this.lines.splice(index, 1);
    line.element.remove();
  }

  private setHidden(hidden: boolean): void {
    this.hidden = hidden;
    try {
      window.localStorage.setItem(HIDDEN_STORAGE_KEY, hidden ? '1' : '0');
    } catch {
      // Then the choice only lasts until the page is reloaded.
    }
    this.showState();
  }

  private showState(): void {
    this.list.classList.toggle('hidden', this.hidden);
    this.toggleButton.classList.toggle('muted', this.hidden);
    this.toggleButton.title = this.hidden ? 'Show AI Thoughts' : 'Hide AI Thoughts';
    this.toggleButton.setAttribute('aria-label', this.toggleButton.title);
    this.toggleButton.setAttribute('aria-pressed', String(!this.hidden));
  }
}

function loadHidden(): boolean {
  try {
    return window.localStorage.getItem(HIDDEN_STORAGE_KEY) === '1';
  } catch {
    return false;
  }
}
