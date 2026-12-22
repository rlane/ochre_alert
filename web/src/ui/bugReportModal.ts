export interface BugReportModalOpenOptions {
  tick: number;
  modeLabel: string;
  isMultiplayer: boolean;
  screenshotDataUrl: string;
}

export interface BugReportModalCallbacks {
  onSave: (description: string) => Promise<boolean>;
  onCancel: () => void;
}

/**
 * Compact dark-ochre Bug Report dialog opened by `F9`:
 * - Displays frozen tick + mode badge
 * - Auto-focused description textarea with strict keyboard isolation
 * - Compact 1-line bundle summary + live captured screenshot thumbnail
 * - Save (`Ctrl+Enter`) and Cancel (`Esc`) restoring prior pause state cleanly
 */
export class BugReportModal {
  private readonly root: HTMLDivElement;
  private readonly titleEl: HTMLElement;
  private readonly modeBadgeEl: HTMLElement;
  private readonly textareaEl: HTMLTextAreaElement;
  private readonly thumbEl: HTMLImageElement;
  private readonly metaTextEl: HTMLElement;
  private readonly cancelBtn: HTMLButtonElement;
  private readonly saveBtn: HTMLButtonElement;
  private readonly callbacks: BugReportModalCallbacks;

  private openState = false;
  private saving = false;

  constructor(parent: HTMLElement, callbacks: BugReportModalCallbacks) {
    this.callbacks = callbacks;

    this.root = document.createElement('div');
    this.root.id = 'bug-report-modal';
    this.root.className = 'modal-backdrop bug-report-backdrop hidden';
    this.root.setAttribute('role', 'dialog');
    this.root.setAttribute('aria-modal', 'true');
    this.root.setAttribute('aria-labelledby', 'bug-report-title');
    this.root.innerHTML = `
      <div class="modal-card bug-report-card">
        <div class="modal-header bug-report-header">
          <div class="bug-report-title-row">
            <div class="modal-title" id="bug-report-title">Save Bug Report · Tick 0</div>
            <span class="badge badge-warn bug-report-mode" id="bug-report-mode">Skirmish</span>
          </div>
        </div>

        <div class="bug-report-body">
          <label class="bug-report-label" for="bug-report-description">Problem Description</label>
          <textarea
            id="bug-report-description"
            class="bug-report-textarea"
            rows="4"
            spellcheck="true"
            placeholder="Describe the problem (what happened vs. what you expected)..."
          ></textarea>

          <div class="bug-report-meta-strip">
            <img id="bug-report-thumb" class="bug-report-thumb hidden" alt="Captured game frame" />
            <div id="bug-report-meta-text" class="bug-report-meta-text">
              Includes: live screenshot, state snapshot, replay log, camera &amp; diagnostics
            </div>
          </div>
        </div>

        <div class="modal-actions bug-report-actions">
          <button type="button" class="cmd-btn" id="bug-report-cancel">Cancel (Esc)</button>
          <button type="button" class="cmd-btn cmd-primary" id="bug-report-save">Save Bug Report (Ctrl+Enter)</button>
        </div>
      </div>
    `;

    parent.appendChild(this.root);

    this.titleEl = this.root.querySelector('#bug-report-title')!;
    this.modeBadgeEl = this.root.querySelector('#bug-report-mode')!;
    this.textareaEl = this.root.querySelector('#bug-report-description') as HTMLTextAreaElement;
    this.thumbEl = this.root.querySelector('#bug-report-thumb') as HTMLImageElement;
    this.metaTextEl = this.root.querySelector('#bug-report-meta-text')!;
    this.cancelBtn = this.root.querySelector('#bug-report-cancel') as HTMLButtonElement;
    this.saveBtn = this.root.querySelector('#bug-report-save') as HTMLButtonElement;

    this.bindEvents();
  }

  public get isOpen(): boolean {
    return this.openState;
  }

  public open(opts: BugReportModalOpenOptions): void {
    this.saving = false;
    this.openState = true;
    this.titleEl.textContent = `Save Bug Report · Tick ${opts.tick}`;
    this.modeBadgeEl.textContent = opts.modeLabel;
    this.textareaEl.value = '';
    this.textareaEl.disabled = false;
    this.saveBtn.disabled = false;
    this.saveBtn.textContent = 'Save Bug Report (Ctrl+Enter)';
    this.cancelBtn.disabled = false;

    if (opts.screenshotDataUrl) {
      this.thumbEl.src = opts.screenshotDataUrl;
      this.thumbEl.classList.remove('hidden');
    } else {
      this.thumbEl.removeAttribute('src');
      this.thumbEl.classList.add('hidden');
    }

    this.metaTextEl.textContent = opts.isMultiplayer
      ? 'Includes: live screenshot, client snapshot, commands, camera & diagnostics'
      : 'Includes: live screenshot, state snapshot, replay log, camera & diagnostics';

    this.root.classList.remove('hidden');
    window.removeEventListener('keydown', this.onKeyDownCapture, true);
    window.addEventListener('keydown', this.onKeyDownCapture, true);

    this.textareaEl.focus();
    requestAnimationFrame(() => {
      if (this.openState) {
        this.textareaEl.focus();
      }
    });
  }

  public close(): void {
    this.openState = false;
    this.saving = false;
    window.removeEventListener('keydown', this.onKeyDownCapture, true);
    this.textareaEl.disabled = false;
    this.saveBtn.disabled = false;
    this.cancelBtn.disabled = false;
    this.saveBtn.textContent = 'Save Bug Report (Ctrl+Enter)';
    this.textareaEl.blur();
    if (document.activeElement instanceof HTMLElement && this.root.contains(document.activeElement)) {
      document.activeElement.blur();
    }
    this.root.classList.add('hidden');
  }

  private bindEvents(): void {
    this.cancelBtn.addEventListener('click', () => {
      if (this.saving) return;
      this.triggerCancel();
    });

    this.saveBtn.addEventListener('click', () => {
      void this.triggerSave();
    });

    this.root.addEventListener('keydown', (e) => {
      // Stop bubble-phase propagation from modal inputs/buttons to window listeners
      e.stopPropagation();
    });

    this.root.addEventListener('click', (e) => {
      if (e.target !== this.root || this.saving) return;
      if (this.textareaEl.value.trim().length === 0) {
        this.triggerCancel();
      } else {
        this.textareaEl.focus();
      }
    });
  }

  private readonly onKeyDownCapture = (e: KeyboardEvent): void => {
    if (!this.openState) return;

    if (e.code === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      if (!this.saving) {
        this.triggerCancel();
      }
      return;
    }

    if ((e.ctrlKey || e.metaKey) && (e.code === 'Enter' || e.key === 'Enter')) {
      e.preventDefault();
      e.stopPropagation();
      void this.triggerSave();
      return;
    }

    if (e.code === 'F9') {
      e.preventDefault();
      e.stopPropagation();
    }
  };

  private triggerCancel(): void {
    this.close();
    this.callbacks.onCancel();
  }

  private async triggerSave(): Promise<void> {
    if (!this.openState || this.saving) return;
    this.saving = true;
    this.saveBtn.disabled = true;
    this.cancelBtn.disabled = true;
    this.textareaEl.disabled = true;
    this.saveBtn.textContent = 'Saving…';

    const description = this.textareaEl.value.trim();
    try {
      const ok = await this.callbacks.onSave(description);
      if (ok) {
        this.close();
      } else {
        this.saving = false;
        this.saveBtn.disabled = false;
        this.cancelBtn.disabled = false;
        this.textareaEl.disabled = false;
        this.saveBtn.textContent = 'Save Bug Report (Ctrl+Enter)';
        this.textareaEl.focus();
      }
    } catch {
      this.saving = false;
      this.saveBtn.disabled = false;
      this.cancelBtn.disabled = false;
      this.textareaEl.disabled = false;
      this.saveBtn.textContent = 'Save Bug Report (Ctrl+Enter)';
      this.textareaEl.focus();
    }
  }
}
