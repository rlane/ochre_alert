/** Covers the page when the simulation can't be loaded; nothing is playable without it. */
export function showLoadFailure(parent: HTMLElement, err: unknown): void {
  if (parent.querySelector('#load-failure')) return;
  const root = document.createElement('div');
  root.id = 'load-failure';
  root.className = 'modal-backdrop load-failure-backdrop';
  root.setAttribute('role', 'alertdialog');
  root.setAttribute('aria-labelledby', 'load-failure-title');
  root.innerHTML = `
    <div class="modal-card">
      <div class="modal-header">
        <div class="modal-title" id="load-failure-title">Ochre Alert could not start</div>
      </div>
      <p>The game simulation did not load. Check your connection, then reload the page. The browser must support WebAssembly.</p>
      <p class="load-failure-reason" id="load-failure-reason"></p>
      <div class="modal-actions">
        <button class="cmd-btn cmd-primary" id="load-failure-reload">Reload</button>
      </div>
    </div>`;
  root.querySelector('#load-failure-reason')!.textContent =
    err instanceof Error ? err.message : String(err);
  const reload = root.querySelector<HTMLButtonElement>('#load-failure-reload')!;
  reload.addEventListener('click', () => window.location.reload());
  parent.appendChild(root);
  reload.focus();
}
