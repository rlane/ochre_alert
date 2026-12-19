import fs from 'node:fs';
import path from 'node:path';

/**
 * Stitches an array of `{ label, subtitle, buffer }` PNG frames into a crisp
 * multi-panel filmstrip PNG using an offscreen Playwright page Canvas.
 * Zero native image dependencies required.
 */
export async function renderFilmstrip(browser, frames, outPath, options = {}) {
  if (!frames || frames.length === 0) return null;

  const {
    title = 'Ochre Alert Playtest Filmstrip',
    columns = frames.length <= 3 ? frames.length : 2,
    tileWidth = 640,
    tileHeight = 360,
    headerHeight = 44,
    labelBarHeight = 28,
    padding = 12,
  } = options;

  const rows = Math.ceil(frames.length / columns);
  const canvasWidth = padding * (columns + 1) + tileWidth * columns;
  const canvasHeight =
    headerHeight + padding * (rows + 1) + (tileHeight + labelBarHeight) * rows;

  const dataUrls = frames.map((f) => ({
    label: f.label ?? '',
    subtitle: f.subtitle ?? '',
    dataUrl: `data:image/png;base64,${f.buffer.toString('base64')}`,
  }));

  const ctx = await browser.newContext({
    viewport: { width: Math.min(canvasWidth, 2560), height: Math.min(canvasHeight, 1600) },
  });
  const page = await ctx.newPage();

  try {
    const outDataUrl = await page.evaluate(
      async ({
        dataUrls,
        title,
        columns,
        tileWidth,
        tileHeight,
        headerHeight,
        labelBarHeight,
        padding,
        canvasWidth,
        canvasHeight,
      }) => {
        const canvas = document.createElement('canvas');
        canvas.width = canvasWidth;
        canvas.height = canvasHeight;
        const g = canvas.getContext('2d');
        if (!g) throw new Error('Failed to create 2D context for filmstrip');

        // Background
        g.fillStyle = '#0c1118';
        g.fillRect(0, 0, canvasWidth, canvasHeight);

        // Top header bar
        g.fillStyle = '#151e2b';
        g.fillRect(0, 0, canvasWidth, headerHeight);
        g.fillStyle = '#e5a93c';
        g.fillRect(0, headerHeight - 2, canvasWidth, 2);

        g.fillStyle = '#f3f6fb';
        g.font = 'bold 17px monospace';
        g.fillText(title, padding, 28);

        // Load images
        const loaded = await Promise.all(
          dataUrls.map(
            (item) =>
              new Promise((resolve, reject) => {
                const img = new Image();
                img.onload = () => resolve({ ...item, img });
                img.onerror = (e) => reject(e);
                img.src = item.dataUrl;
              })
          )
        );

        for (let idx = 0; idx < loaded.length; idx++) {
          const col = idx % columns;
          const row = Math.floor(idx / columns);
          const x = padding + col * (tileWidth + padding);
          const y = headerHeight + padding + row * (tileHeight + labelBarHeight + padding);

          // Tile border
          g.fillStyle = '#1b2636';
          g.fillRect(x - 1, y - 1, tileWidth + 2, tileHeight + labelBarHeight + 2);

          // Label bar
          g.fillStyle = '#141d29';
          g.fillRect(x, y, tileWidth, labelBarHeight);
          g.fillStyle = '#f0b84c';
          g.font = 'bold 13px monospace';
          g.fillText(loaded[idx].label, x + 8, y + 18);

          if (loaded[idx].subtitle) {
            g.fillStyle = '#b9c7da';
            g.font = '12px monospace';
            const labelW = g.measureText(loaded[idx].label).width;
            g.fillText(loaded[idx].subtitle, x + Math.max(110, labelW + 22), y + 18);
          }

          // Frame image
          g.drawImage(loaded[idx].img, x, y + labelBarHeight, tileWidth, tileHeight);
        }

        return canvas.toDataURL('image/png');
      },
      {
        dataUrls,
        title,
        columns,
        tileWidth,
        tileHeight,
        headerHeight,
        labelBarHeight,
        padding,
        canvasWidth,
        canvasHeight,
      }
    );

    const base64 = outDataUrl.replace(/^data:image\/png;base64,/, '');
    fs.mkdirSync(path.dirname(outPath), { recursive: true });
    fs.writeFileSync(outPath, Buffer.from(base64, 'base64'));
    return outPath;
  } finally {
    await ctx.close();
  }
}

export function saveScreenshot(buffer, outPath) {
  fs.mkdirSync(path.dirname(outPath), { recursive: true });
  fs.writeFileSync(outPath, buffer);
  return outPath;
}

/**
 * Renders a 6-frame 0.15s burst contact sheet (3x2 grid).
 * When `blind: true`, strips all telemetry/metrics so it can be sent raw to @blind-critic.
 */
export async function renderBurstStrip(browser, frames, outPath, options = {}) {
  const { title = '0.15s Motion Burst Strip', blind = false } = options;
  const cleanFrames = frames.map((f, idx) => ({
    label: blind ? `Frame ${idx + 1} (+${(idx * 0.15).toFixed(2)}s)` : f.label,
    subtitle: blind ? '' : f.subtitle ?? '',
    buffer: f.buffer,
  }));
  return renderFilmstrip(browser, cleanFrames, outPath, {
    title: blind ? 'Visual Motion Burst (0.15s intervals)' : title,
    columns: 3,
    tileWidth: 512,
    tileHeight: 288,
  });
}
