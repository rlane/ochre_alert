import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { BugReportModal } from './bugReportModal';

class FakeClassList {
  private readonly set = new Set<string>();
  constructor(initial = '') {
    for (const cls of initial.split(/\s+/).filter(Boolean)) this.set.add(cls);
  }
  add(...tokens: string[]): void {
    for (const t of tokens) this.set.add(t);
  }
  remove(...tokens: string[]): void {
    for (const t of tokens) this.set.delete(t);
  }
  contains(token: string): boolean {
    return this.set.has(token);
  }
}

class FakeElement extends EventTarget {
  public id = '';
  public className = '';
  public classList = new FakeClassList();
  public textContent = '';
  public value = '';
  public disabled = false;
  public src = '';
  public children: FakeElement[] = [];
  public readonly attrs = new Map<string, string>();
  public readonly byId = new Map<string, FakeElement>();
  public focused = false;

  setAttribute(name: string, val: string): void {
    this.attrs.set(name, val);
  }

  removeAttribute(name: string): void {
    this.attrs.delete(name);
    if (name === 'src') this.src = '';
  }

  appendChild(child: FakeElement): FakeElement {
    this.children.push(child);
    return child;
  }

  contains(target: unknown): boolean {
    if (target === this) return true;
    return this.byId.has((target as FakeElement)?.id);
  }

  focus(): void {
    this.focused = true;
  }

  blur(): void {
    this.focused = false;
  }

  click(): void {
    this.dispatchEvent(new Event('click'));
  }

  set innerHTML(_html: string) {
    this.byId.clear();
    const ids = [
      'bug-report-title',
      'bug-report-mode',
      'bug-report-description',
      'bug-report-thumb',
      'bug-report-meta-text',
      'bug-report-destination',
      'bug-report-error',
      'bug-report-download',
      'bug-report-cancel',
      'bug-report-save',
    ];
    for (const id of ids) {
      const el = new FakeElement();
      el.id = id;
      if (id === 'bug-report-thumb' || id === 'bug-report-error') {
        el.classList.add('hidden');
      }
      this.byId.set(id, el);
    }
  }

  querySelector(selector: string): FakeElement | null {
    if (selector.startsWith('#')) {
      return this.byId.get(selector.slice(1)) ?? null;
    }
    return null;
  }
}

class FakeKeyEvent extends Event {
  public readonly code: string;
  public readonly key: string;
  public readonly ctrlKey: boolean;
  public readonly metaKey: boolean;
  constructor(
    code: string,
    opts: { key?: string; ctrlKey?: boolean; metaKey?: boolean } = {}
  ) {
    super('keydown', { cancelable: true });
    this.code = code;
    this.key = opts.key ?? code;
    this.ctrlKey = Boolean(opts.ctrlKey);
    this.metaKey = Boolean(opts.metaKey);
  }
}

function flush(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

describe('BugReportModal', () => {
  let win: EventTarget;
  let parent: FakeElement;

  beforeEach(() => {
    win = new EventTarget();
    parent = new FakeElement();
    vi.stubGlobal('window', win);
    vi.stubGlobal('document', {
      createElement: () => new FakeElement(),
      activeElement: null,
    });
    vi.stubGlobal('requestAnimationFrame', (cb: () => void) => {
      cb();
      return 1;
    });
    vi.stubGlobal('HTMLElement', FakeElement);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  function setup(overrides: Partial<ConstructorParameters<typeof BugReportModal>[1]> = {}) {
    const onUpload =
      overrides.onUpload ??
      vi.fn((_d: string, _s: AbortSignal) => Promise.resolve({ ok: true }));
    const onDownload = overrides.onDownload ?? vi.fn((_d: string) => Promise.resolve({ ok: true }));
    const onCancel = overrides.onCancel ?? vi.fn();
    const callbacks = { onUpload, onDownload, onCancel };
    const modal = new BugReportModal(parent as unknown as HTMLElement, callbacks);
    const root = parent.children[0];
    const el = (id: string) => root.querySelector(`#${id}`)!;
    modal.open({
      tick: 142,
      modeLabel: 'Skirmish',
      isMultiplayer: false,
      screenshotDataUrl: 'data:image/png;base64,AAAA',
      uploadTargetLabel: 'Local dev server (bug-reports/)',
    });
    return { modal, callbacks, root, el };
  }

  test('uploads by default and closes on success', async () => {
    const { modal, callbacks, el } = setup();
    expect(el('bug-report-title').textContent).toBe('Report Bug · Tick 142');
    expect(el('bug-report-destination').textContent).toBe(
      'Uploads to: Local dev server (bug-reports/)'
    );

    el('bug-report-description').value = '  Units stuck near bridge  ';
    win.dispatchEvent(new FakeKeyEvent('Enter', { ctrlKey: true, key: 'Enter' }));
    await flush();

    expect(callbacks.onUpload).toHaveBeenCalledTimes(1);
    expect(callbacks.onUpload).toHaveBeenCalledWith('Units stuck near bridge', expect.any(AbortSignal));
    expect(modal.isOpen).toBe(false);
  });

  test('keeps modal open with description and error banner when upload fails', async () => {
    const { modal, callbacks, el } = setup({
      onUpload: vi.fn(() => Promise.resolve({ ok: false, error: 'Upload failed (HTTP 503)' })),
    });

    el('bug-report-description').value = 'Keep this text';
    el('bug-report-save').click();
    await flush();

    expect(callbacks.onUpload).toHaveBeenCalledTimes(1);
    expect(modal.isOpen).toBe(true);
    expect(el('bug-report-description').value).toBe('Keep this text');
    expect(el('bug-report-description').disabled).toBe(false);
    expect(el('bug-report-download').disabled).toBe(false);
    expect(el('bug-report-error').classList.contains('hidden')).toBe(false);
    expect(el('bug-report-error').textContent).toContain('HTTP 503');
    expect(el('bug-report-error').textContent).toContain('Download Locally');
  });

  test('Escape during in-flight upload aborts without discarding description', async () => {
    let capturedSignal: AbortSignal | undefined;
    let rejectUpload: ((err: Error) => void) | undefined;

    const { modal, callbacks, el } = setup({
      onUpload: vi.fn((_desc: string, signal: AbortSignal) => {
        capturedSignal = signal;
        return new Promise<{ ok: boolean; error?: string }>((_resolve, reject) => {
          rejectUpload = reject;
          signal.addEventListener('abort', () => reject(new Error('aborted')));
        });
      }),
    });

    el('bug-report-description').value = 'In-flight report';
    el('bug-report-save').click();
    expect(el('bug-report-save').textContent).toBe('Uploading…');
    expect(el('bug-report-download').disabled).toBe(true);
    expect(el('bug-report-cancel').disabled).toBe(false);

    win.dispatchEvent(new FakeKeyEvent('Escape'));
    await flush();

    expect(capturedSignal?.aborted).toBe(true);
    expect(rejectUpload).toBeDefined();
    expect(callbacks.onCancel).not.toHaveBeenCalled();
    expect(modal.isOpen).toBe(true);
    expect(el('bug-report-description').value).toBe('In-flight report');
    expect(el('bug-report-error').textContent).toContain('Upload cancelled');
  });

  test('Download Locally button downloads and closes modal', async () => {
    const { modal, callbacks, el } = setup();
    el('bug-report-description').value = 'Local copy please';
    el('bug-report-download').click();
    await flush();

    expect(callbacks.onDownload).toHaveBeenCalledWith('Local copy please');
    expect(callbacks.onUpload).not.toHaveBeenCalled();
    expect(modal.isOpen).toBe(false);
  });
});
