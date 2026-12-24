import { downloadFile, pickFile } from '../app/files';
import type { SimBridge } from '../bridge/simBridge';

const EXPORT_FILE_NAME = 'game_vars.toml';

const HELP = `credits <amount>          Set your credits.
fow explored              Explore the whole map once.
fow visible               See the whole map, except hidden infantry.
fow normal                See only what is near your units and buildings.
list [part of a name]     Show the game variables, such as speeds and costs.
get <variable>            Show one variable.
set <variable> <value>    Change a variable, for all units at once. Example:
                          set units.tank.speed 8
export                    Download all variables as a TOML file.
import                    Load variables from a TOML file.
help                      Show this list.

All but help need a skirmish that was started with "Allow cheats" on. Changes last until the end of the match. AI players pay the changed prices, but plan with the normal ones.`;

const CHEATS_OFF =
  'Cheats are off. They only work in a skirmish that was started with "Allow cheats" on.';

const MAX_ENTRIES = 200;

/** The text box for commands that `/` opens. The match goes on behind it. */
export class GameConsole {
  private readonly root = document.createElement('div');
  private readonly log: HTMLElement;
  private readonly input: HTMLInputElement;
  private readonly history: string[] = [];
  /** Index into `history` of what the box shows; its length for a new command. */
  private historyIndex = 0;

  constructor(
    parent: HTMLElement,
    private readonly sim: SimBridge,
    /** Called when a command may have changed something. */
    private readonly onChanged: () => void
  ) {
    this.root.id = 'game-console';
    this.root.className = 'game-console hidden';
    this.root.innerHTML = `
      <div class="game-console-log" role="log"></div>
      <label class="game-console-line">
        <span aria-hidden="true">/</span>
        <input type="text" aria-label="Console command" autocomplete="off" spellcheck="false"
          placeholder="Type help for a list of commands" />
      </label>`;
    parent.appendChild(this.root);
    this.log = this.root.querySelector('.game-console-log')!;
    this.input = this.root.querySelector('input')!;
    this.input.addEventListener('keydown', (e) => this.onKeyDown(e));
    document.addEventListener(
      'pointerdown',
      (e) => {
        if (!this.root.contains(e.target as Node)) this.close();
      },
      true
    );
  }

  public get isOpen(): boolean {
    return !this.root.classList.contains('hidden');
  }

  public open(): void {
    this.root.classList.remove('hidden');
    this.input.value = '';
    this.historyIndex = this.history.length;
    this.input.focus();
  }

  public close(): void {
    this.root.classList.add('hidden');
    this.input.blur();
  }

  private onKeyDown(e: KeyboardEvent): void {
    // Otherwise the game would take Escape as well, once the box is hidden.
    e.stopPropagation();
    if (e.isComposing) return;
    if (e.key === 'Escape') {
      this.close();
    } else if (e.key === 'Enter') {
      const command = this.input.value.trim().replace(/^\//, '');
      this.input.value = '';
      if (command) void this.run(command);
    } else if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
      e.preventDefault();
      const step = e.key === 'ArrowUp' ? -1 : 1;
      this.historyIndex = Math.max(0, Math.min(this.history.length, this.historyIndex + step));
      this.input.value = this.history[this.historyIndex] ?? '';
    }
  }

  private async run(command: string): Promise<void> {
    if (this.history[this.history.length - 1] !== command) this.history.push(command);
    this.historyIndex = this.history.length;
    this.print(`/${command}`, 'command');
    try {
      const reply = await this.execute(command);
      if (reply) this.print(reply);
    } catch (err) {
      this.print(err instanceof Error ? err.message : String(err), 'error');
    }
  }

  private async execute(command: string): Promise<string> {
    const name = command.toLowerCase();
    if (name === 'help') return HELP;
    if (!this.sim.cheatsAllowed) throw new Error(CHEATS_OFF);
    if (name === 'export') {
      downloadFile(EXPORT_FILE_NAME, await this.sim.runConsoleCommand('export'), 'application/toml');
      return `Downloaded ${EXPORT_FILE_NAME}.`;
    }
    if (name === 'import') {
      const file = await pickFile('.toml');
      return file ? this.change(`import ${await file.text()}`) : '';
    }
    if (name.startsWith('import ')) throw new Error('Type only import, then choose the file.');
    return this.change(command);
  }

  private async change(command: string): Promise<string> {
    const reply = await this.sim.runConsoleCommand(command);
    this.onChanged();
    return reply;
  }

  private print(text: string, kind: 'command' | 'reply' | 'error' = 'reply'): void {
    const entry = document.createElement('div');
    entry.className = `game-console-${kind}`;
    entry.textContent = text;
    this.log.appendChild(entry);
    while (this.log.childElementCount > MAX_ENTRIES) this.log.firstElementChild!.remove();
    this.log.scrollTop = this.log.scrollHeight;
  }
}
