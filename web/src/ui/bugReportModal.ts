export interface BugReportActionResult {
  ok: boolean;
  error?: string;
}

export interface BugReportModalOpenOptions {
  tick: number;
  modeLabel: string;
  isMultiplayer: boolean;
  screenshotDataUrl: string;
  uploadTargetLabel: string;
}

export interface BugReportModalCallbacks {
  onUpload: (description: string, signal: AbortSignal) => Promise<BugReportActionResult>;
  onDownload: (description: string) => Promise<BugReportActionResult>;
  onCancel: () => void;
}

const DEFAULT_UPLOAD_LABEL = 'Upload Bug Report (Ctrl+Enter)';
const DEFAULT_DOWNLOAD_LABEL = 'Download Locally';

/**
 * Compact dark-ochre Bug Report dialog opened by `F9`:
 * - Displays frozen tick, mode badge, and upload destination
 * - Auto-focused description textarea with strict keyboard isolation
 * - Compact bundle summary + live captured screenshot thumbnail
 * - Default Upload (`Ctrl+Enter`), secondary Download Locally, and Cancel (`Esc`)
 */
export class BugReportModal {
  private readonly root: HTMLDivElement;
  private readonly titleEl: HTMLElement;
  private readonly modeBadgeEl: HTMLElement;
  private readonly textareaEl: HTMLTextAreaElement;
  private readonly thumbEl: HTMLImageElement;
  private readonly metaTextEl: HTMLElement;
  private readonly destinationEl: HTMLElement;
  private readonly errorEl: HTMLElement;
  private readonly downloadBtn: HTMLButtonElement;
  private readonly cancelBtn: HTMLButtonElement;
  private readonly saveBtn: HTMLButtonElement;
  private readonly callbacks: BugReportModalCallbacks;

  private openState = false;
  private busyMode: 'idle' | 'uploading' | 'downloading' = 'idle';
  private uploadAbort: AbortController | null = null;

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
            <div class="modal-title" id="bug-report-title">Report Bug · Tick 0</div>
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
            <div class="bug-report-meta-col">
              <div id="bug-report-meta-text" class="bug-report-meta-text">
                Includes: live screenshot, state snapshot, replay log, camera &amp; diagnostics
              </div>
              <div id="bug-report-destination" class="bug-report-destination"></div>
            </div>
          </div>

          <div id="bug-report-error" class="lobby-inline-error bug-report-error hidden" role="alert"></div>
        </div>

        <div class="modal-actions bug-report-actions">
          <button type="button" class="cmd-btn" id="bug-report-download">${DEFAULT_DOWNLOAD_LABEL}</button>
          <div class="bug-report-actions-right">
            <button type="button" class="cmd-btn" id="bug-report-cancel">Cancel (Esc)</button>
            <button type="button" class="cmd-btn cmd-primary" id="bug-report-save">${DEFAULT_UPLOAD_LABEL}</button>
          </div>
        </div>
      </div>
    `;

    parent.appendChild(this.root);

    this.titleEl = this.root.querySelector('#bug-report-title')!;
    this.modeBadgeEl = this.root.querySelector('#bug-report-mode')!;
    this.textareaEl = this.root.querySelector('#bug-report-description') as HTMLTextAreaElement;
    this.thumbEl = this.root.querySelector('#bug-report-thumb') as HTMLImageElement;
    this.metaTextEl = this.root.querySelector('#bug-report-meta-text')!;
    this.destinationEl = this.root.querySelector('#bug-report-destination')!;
    this.errorEl = this.root.querySelector('#bug-report-error')!;
    this.downloadBtn = this.root.querySelector('#bug-report-download') as HTMLButtonElement;
    this.cancelBtn = this.root.querySelector('#bug-report-cancel') as HTMLButtonElement;
    this.saveBtn = this.root.querySelector('#bug-report-save') as HTMLButtonElement;

    this.bindEvents();
  }

  public get isOpen(): boolean {
    return this.openState;
  }

  public open(opts: BugReportModalOpenOptions): void {
    this.abortInFlightUpload();
    this.busyMode = 'idle';
    this.openState = true;
    this.titleEl.textContent = `Report Bug · Tick ${opts.tick}`;
    this.modeBadgeEl.textContent = opts.modeLabel;
    this.textareaEl.value = '';
    this.clearError();
    this.setControlsIdle();

    if (opts.screenshotDataUrl) {
      this.thumbEl.src = opts.screenshotDataUrl;
      this.thumbEl.classList.remove('hidden');
    } else {
      this.thumbEl.removeAttribute('src');
      this.thumbEl.classList.add('hidden');
    }

    this.metaTextEl.textContent = opts.isMultiplayer
      ? 'Includes: live screenshot, client snapshot, server world state, camera & diagnostics'
      : 'Includes: live screenshot, state snapshot, replay log, camera & diagnostics';
    this.destinationEl.textContent = `Uploads to: ${opts.uploadTargetLabel}`;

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
    this.abortInFlightUpload();
    this.openState = false;
    this.busyMode = 'idle';
    window.removeEventListener('keydown', this.onKeyDownCapture, true);
    this.clearError();
    this.setControlsIdle();
    this.textareaEl.blur();
    if (document.activeElement instanceof HTMLElement && this.root.contains(document.activeElement)) {
      document.activeElement.blur();
    }
    this.root.classList.add('hidden');
  }

  private setControlsIdle(): void {
    this.textareaEl.disabled = false;
    this.saveBtn.disabled = false;
    this.downloadBtn.disabled = false;
    this.cancelBtn.disabled = false;
    this.saveBtn.textContent = DEFAULT_UPLOAD_LABEL;
    this.downloadBtn.textContent = DEFAULT_DOWNLOAD_LABEL;
  }

  private showError(message: string): void {
    this.errorEl.textContent = message;
    this.errorEl.classList.remove('hidden');
  }

  private clearError(): void {
    this.errorEl.textContent = '';
    this.errorEl.classList.add('hidden');
  }

  private abortInFlightUpload(): void {
    if (this.uploadAbort) {
      this.uploadAbort.abort();
      this.uploadAbort = null;
    }
  }

  private bindEvents(): void {
    this.cancelBtn.addEventListener('click', () => {
      this.handleCancelOrAbort();
    });

    this.saveBtn.addEventListener('click', () => {
      void this.triggerUpload();
    });

    this.downloadBtn.addEventListener('click', () => {
      void this.triggerDownload();
    });

    this.root.addEventListener('keydown', (e) => {
      // Stop bubble-phase propagation from modal inputs/buttons to window listeners
      e.stopPropagation();
    });

    this.root.addEventListener('click', (e) => {
      if (e.target !== this.root || this.busyMode !== 'idle') return;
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
      this.handleCancelOrAbort();
      return;
    }

    if ((e.ctrlKey || e.metaKey) && (e.code === 'Enter' || e.key === 'Enter')) {
      e.preventDefault();
      e.stopPropagation();
      void this.triggerUpload();
      return;
    }

    if (e.code === 'F9') {
      e.preventDefault();
      e.stopPropagation();
    }
  };

  private handleCancelOrAbort(): void {
    if (this.busyMode === 'uploading' && this.uploadAbort) {
      this.abortInFlightUpload();
      this.busyMode = 'idle';
      this.setControlsIdle();
      this.showError('Upload cancelled — you can retry or click Download Locally.');
      this.textareaEl.focus();
      return;
    }
    if (this.busyMode !== 'idle') return;
    this.triggerCancel();
  }

  private triggerCancel(): void {
    this.close();
    this.callbacks.onCancel();
  }

  private async triggerUpload(): Promise<void> {
    if (!this.openState || this.busyMode !== 'idle') return;
    this.clearError();
    this.busyMode = 'uploading';
    const abort = new AbortController();
    this.uploadAbort = abort;

    this.saveBtn.disabled = true;
    this.downloadBtn.disabled = true;
    this.textareaEl.disabled = true;
    this.cancelBtn.disabled = false;
    this.saveBtn.textContent = 'Uploading…';

    const description = this.textareaEl.value.trim();
    try {
      const res = await this.callbacks.onUpload(description, abort.signal);
      if (this.uploadAbort !== abort) return;
      this.uploadAbort = null;
      if (res.ok) {
        this.close();
      } else {
        this.busyMode = 'idle';
        this.setControlsIdle();
        this.showError(
          res.error
            ? `${res.error} — retry or click Download Locally.`
            : 'Upload failed — retry or click Download Locally.'
        );
        this.textareaEl.focus();
      }
    } catch (err) {
      if (this.uploadAbort !== abort) return;
      this.uploadAbort = null;
      this.busyMode = 'idle';
      this.setControlsIdle();
      if (abort.signal.aborted) {
        this.showError('Upload cancelled — you can retry or click Download Locally.');
      } else {
        const msg = err instanceof Error ? err.message : 'Upload failed';
        this.showError(`${msg} — retry or click Download Locally.`);
      }
      this.textareaEl.focus();
    }
  }

  private async triggerDownload(): Promise<void> {
    if (!this.openState || this.busyMode !== 'idle') return;
    this.clearError();
    this.busyMode = 'downloading';
    this.saveBtn.disabled = true;
    this.downloadBtn.disabled = true;
    this.cancelBtn.disabled = true;
    this.textareaEl.disabled = true;
    this.downloadBtn.textContent = 'Downloading…';

    const description = this.textareaEl.value.trim();
    try {
      const res = await this.callbacks.onDownload(description);
      if (res.ok) {
        this.close();
      } else {
        this.busyMode = 'idle';
        this.setControlsIdle();
        this.showError(res.error || 'Failed to download bug report locally.');
        this.textareaEl.focus();
      }
    } catch (err) {
      this.busyMode = 'idle';
      this.setControlsIdle();
      this.showError(err instanceof Error ? err.message : 'Failed to download bug report locally.');
      this.textareaEl.focus();
    }
  }
}
