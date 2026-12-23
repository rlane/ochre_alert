export interface HudLayoutAudit {
  ok: boolean;
  viewport: { width: number; height: number };
  topBarHeight: number;
  overlaps: Array<{ a: string; b: string }>;
  overflows: Array<{ el: string; edge: string; delta: number }>;
  clipped: Array<{ el: string; scrollW: number; clientW: number }>;
}

/** Finds panels and buttons of the HUD that overlap, are cut off or leave the window. */
export function getHudLayoutAudit(hudRoot: HTMLElement): HudLayoutAudit {
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  const panels = Array.from(hudRoot.querySelectorAll<HTMLElement>('.hud-panel')).filter((el) => {
    const style = window.getComputedStyle(el);
    const r = el.getBoundingClientRect();
    return style.display !== 'none' && style.visibility !== 'hidden' && r.width > 0 && r.height > 0;
  });

  const labelOf = (el: HTMLElement) =>
    el.id ||
    Array.from(el.classList)
      .filter((c) => c !== 'hud-panel')
      .join('.') ||
    el.tagName.toLowerCase();

  const overlaps: Array<{ a: string; b: string }> = [];
  const overflows: Array<{ el: string; edge: string; delta: number }> = [];
  const clipped: Array<{ el: string; scrollW: number; clientW: number }> = [];

  for (let i = 0; i < panels.length; i++) {
    const ra = panels[i].getBoundingClientRect();
    const la = labelOf(panels[i]);
    if (ra.left < -1) overflows.push({ el: la, edge: 'left', delta: Math.round(-ra.left) });
    if (ra.top < -1) overflows.push({ el: la, edge: 'top', delta: Math.round(-ra.top) });
    if (ra.right > vw + 1)
      overflows.push({ el: la, edge: 'right', delta: Math.round(ra.right - vw) });
    if (ra.bottom > vh + 1)
      overflows.push({ el: la, edge: 'bottom', delta: Math.round(ra.bottom - vh) });

    for (let j = i + 1; j < panels.length; j++) {
      const rb = panels[j].getBoundingClientRect();
      const interX = Math.min(ra.right, rb.right) - Math.max(ra.left, rb.left);
      const interY = Math.min(ra.bottom, rb.bottom) - Math.max(ra.top, rb.top);
      if (interX > 2 && interY > 2) {
        overlaps.push({ a: la, b: labelOf(panels[j]) });
      }
    }
  }

  const controls = Array.from(hudRoot.querySelectorAll<HTMLElement>('.cmd-btn, .badge')).filter(
    (el) => {
      const style = window.getComputedStyle(el);
      const r = el.getBoundingClientRect();
      return style.display !== 'none' && r.width > 0 && r.height > 0;
    }
  );
  for (const c of controls) {
    if (c.scrollWidth > c.clientWidth + 3) {
      clipped.push({
        el: c.id || c.textContent?.trim().slice(0, 20) || 'btn',
        scrollW: c.scrollWidth,
        clientW: c.clientWidth,
      });
    }
  }

  const topBar = hudRoot.querySelector<HTMLElement>('.hud-top');
  const topBarHeight = topBar ? Math.round(topBar.getBoundingClientRect().height) : 0;

  return {
    ok: overlaps.length === 0 && overflows.length === 0 && clipped.length === 0,
    viewport: { width: vw, height: vh },
    topBarHeight,
    overlaps,
    overflows,
    clipped,
  };
}
