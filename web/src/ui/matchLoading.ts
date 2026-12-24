/** Covers the last match while the next one loads, so that its map is never seen. */
export class MatchLoadingCover {
  private readonly root = document.createElement('div');
  /** Matches being loaded: a new one can start before the last one is ready. */
  private loading = 0;

  constructor(parent: HTMLElement) {
    this.root.id = 'match-loading';
    this.root.className = 'match-loading hidden';
    this.root.setAttribute('role', 'status');
    this.root.textContent = 'Loading map…';
    parent.appendChild(this.root);
  }

  public get isShown(): boolean {
    return this.loading > 0;
  }

  /** Shows the cover until `load` settles and the new map has been drawn. */
  public async during<T>(load: () => Promise<T>): Promise<T> {
    this.loading++;
    this.root.classList.remove('hidden');
    try {
      const result = await load();
      await nextFrame();
      await nextFrame();
      return result;
    } finally {
      if (--this.loading === 0) this.root.classList.add('hidden');
    }
  }
}

function nextFrame(): Promise<void> {
  return new Promise((resolve) => requestAnimationFrame(() => resolve()));
}
