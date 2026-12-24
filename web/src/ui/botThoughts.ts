import type { BotThought } from '../bridge/aiCatalog';
import { getTeamPrimaryHex } from '../renderer/palette';

const MAX_SHOWN = 3;
const SHOWN_MS = 9000;
const FADE_MS = 1000;
const HIDDEN_STORAGE_KEY = 'ochre_alert_hide_bot_thoughts';

interface Line {
  playerId: number;
  element: HTMLElement;
  ageMs: number;
}

/** The latest thoughts of the AI players, at most one line each, with a button that hides them. */
export class BotThoughtFeed {
  private readonly lines: Line[] = [];
  private lastUpdateMs = 0;
  private hidden = loadHidden();

  constructor(
    private readonly list: HTMLElement,
    private readonly toggleButton: HTMLElement
  ) {
    toggleButton.addEventListener('click', () => this.setHidden(!this.hidden));
    this.showState();
  }

  public add({ playerId, teamId, name, text }: BotThought): void {
    const previous = this.lines.findIndex((line) => line.playerId === playerId);
    if (previous >= 0) this.remove(previous);
    while (this.lines.length >= MAX_SHOWN) this.remove(0);

    const element = document.createElement('div');
    element.className = 'bot-thought';
    const color = getTeamPrimaryHex(teamId).toString(16).padStart(6, '0');
    element.style.borderLeftColor = `#${color}`;
    const nameElement = document.createElement('b');
    nameElement.textContent = name;
    // Never as HTML: the text comes from a bot, possibly through a server.
    element.append(nameElement, ` ${text}`);
    this.list.append(element);
    this.lines.push({ playerId, element, ageMs: 0 });
  }

  /** Forgets the thoughts of the last match. */
  public clear(): void {
    while (this.lines.length > 0) this.remove(0);
  }

  /** Call regularly. Lines don't age while the match is paused, so that they can be read. */
  public update(nowMs: number, paused: boolean): void {
    const passedMs = paused ? 0 : Math.max(0, nowMs - this.lastUpdateMs);
    this.lastUpdateMs = nowMs;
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
