import * as THREE from 'three';

/**
 * Procedural high-contrast Supreme Commander-style Tactical Icon Atlas.
 *
 * 4x4 grid of 128x128 crisp vector icons drawn in pure white with bold dark
 * outlines so per-instance team colors tint them cleanly at full-map strategic zoom.
 */

export const ATLAS_GRID = 4;

export const enum IconIndex {
  Engineer = 0, // (0,0)
  Infantry = 1, // (1,0)
  InfantryFortified = 2, // (2,0)
  Tank = 3, // (3,0)
  HeliLoaded = 4, // (0,1)
  HeliEmpty = 5, // (1,1)
  Barracks = 6, // (2,1)
  Factory = 7, // (3,1)
  Helipad = 8, // (0,2)
  Civilian = 9, // (1,2)
  Scrap = 10, // (2,2)
  SelectionBracket = 11, // (3,2)
  OilDerrick = 12, // (0,3)
  ArtilleryCrosshair = 13, // (1,3)
}

export function createTacticalIconAtlas(): THREE.CanvasTexture {
  const cell = 128;
  const size = cell * ATLAS_GRID;
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext('2d')!;
  ctx.clearRect(0, 0, size, size);

  const drawCell = (index: IconIndex, fn: (cx: number, cy: number, r: number) => void) => {
    const col = index % ATLAS_GRID;
    const row = Math.floor(index / ATLAS_GRID);
    const cx = col * cell + cell * 0.5;
    const cy = row * cell + cell * 0.5;
    ctx.save();
    ctx.lineJoin = 'round';
    ctx.lineCap = 'round';
    fn(cx, cy, cell * 0.38);
    ctx.restore();
  };

  const fillAndOutline = (strokeWidth = 9) => {
    ctx.lineWidth = strokeWidth;
    ctx.strokeStyle = '#090d14';
    ctx.stroke();
    ctx.fillStyle = '#ffffff';
    ctx.fill();
  };

  // 0: Engineer — crisp diamond with wrench/cross cutout
  drawCell(IconIndex.Engineer, (cx, cy, r) => {
    ctx.beginPath();
    ctx.moveTo(cx, cy - r);
    ctx.lineTo(cx + r, cy);
    ctx.lineTo(cx, cy + r);
    ctx.lineTo(cx - r, cy);
    ctx.closePath();
    fillAndOutline(10);

    // Cross detail
    ctx.fillStyle = '#0e1520';
    ctx.fillRect(cx - r * 0.45, cy - r * 0.14, r * 0.9, r * 0.28);
    ctx.fillRect(cx - r * 0.14, cy - r * 0.45, r * 0.28, r * 0.9);
  });

  // 1: Infantry — bold chevron / upward triangle
  drawCell(IconIndex.Infantry, (cx, cy, r) => {
    ctx.beginPath();
    ctx.moveTo(cx, cy - r * 0.95);
    ctx.lineTo(cx + r * 0.9, cy + r * 0.8);
    ctx.lineTo(cx, cy + r * 0.45);
    ctx.lineTo(cx - r * 0.9, cy + r * 0.8);
    ctx.closePath();
    fillAndOutline(10);
  });

  // 2: Fortified Infantry — armored shield/octagon with inner chevron
  drawCell(IconIndex.InfantryFortified, (cx, cy, r) => {
    const k = r * 0.45;
    ctx.beginPath();
    ctx.moveTo(cx - k, cy - r);
    ctx.lineTo(cx + k, cy - r);
    ctx.lineTo(cx + r, cy - k);
    ctx.lineTo(cx + r, cy + k);
    ctx.lineTo(cx + k, cy + r);
    ctx.lineTo(cx - k, cy + r);
    ctx.lineTo(cx - r, cy + k);
    ctx.lineTo(cx - r, cy - k);
    ctx.closePath();
    fillAndOutline(10);

    // Inner dark chevron indicating fortified stance
    ctx.beginPath();
    ctx.moveTo(cx, cy - r * 0.48);
    ctx.lineTo(cx + r * 0.48, cy + r * 0.32);
    ctx.lineTo(cx - r * 0.48, cy + r * 0.32);
    ctx.closePath();
    ctx.fillStyle = '#0c121b';
    ctx.fill();
  });

  // 3: Tank — heavy armored rounded rectangle + cannon notch
  drawCell(IconIndex.Tank, (cx, cy, r) => {
    const w = r * 1.05;
    const h = r * 0.78;
    ctx.beginPath();
    ctx.rect(cx - w, cy - h, w * 2, h * 2);
    fillAndOutline(11);

    // Inner turret circle + barrel stripe
    ctx.beginPath();
    ctx.arc(cx - r * 0.1, cy, r * 0.32, 0, Math.PI * 2);
    ctx.fillStyle = '#0c121b';
    ctx.fill();
    ctx.fillRect(cx + r * 0.05, cy - r * 0.12, r * 0.82, r * 0.24);
  });

  // 4: Helicopter (Loaded Rockets) — swept wings + bright twin rocket dots
  drawCell(IconIndex.HeliLoaded, (cx, cy, r) => {
    ctx.beginPath();
    ctx.moveTo(cx, cy - r * 1.05);
    ctx.lineTo(cx + r * 1.05, cy + r * 0.15);
    ctx.lineTo(cx + r * 0.35, cy + r * 0.3);
    ctx.lineTo(cx + r * 0.45, cy + r * 0.92);
    ctx.lineTo(cx, cy + r * 0.65);
    ctx.lineTo(cx - r * 0.45, cy + r * 0.92);
    ctx.lineTo(cx - r * 0.35, cy + r * 0.3);
    ctx.lineTo(cx - r * 1.05, cy + r * 0.15);
    ctx.closePath();
    fillAndOutline(10);

    // Bright gold rocket pips on wings (signals loaded!)
    ctx.fillStyle = '#ffd43b';
    ctx.strokeStyle = '#090d14';
    ctx.lineWidth = 4;
    for (const sx of [-1, 1]) {
      ctx.beginPath();
      ctx.arc(cx + sx * r * 0.56, cy - r * 0.04, r * 0.18, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();
    }
  });

  // 5: Helicopter (Empty / Low Ammo) — hollow outline signaling manual Helipad reload needed
  drawCell(IconIndex.HeliEmpty, (cx, cy, r) => {
    ctx.beginPath();
    ctx.moveTo(cx, cy - r * 1.05);
    ctx.lineTo(cx + r * 1.05, cy + r * 0.15);
    ctx.lineTo(cx + r * 0.35, cy + r * 0.3);
    ctx.lineTo(cx + r * 0.45, cy + r * 0.92);
    ctx.lineTo(cx, cy + r * 0.65);
    ctx.lineTo(cx - r * 0.45, cy + r * 0.92);
    ctx.lineTo(cx - r * 0.35, cy + r * 0.3);
    ctx.lineTo(cx - r * 1.05, cy + r * 0.15);
    ctx.closePath();
    fillAndOutline(10);

    // Dark hollow center + vivid crimson reload-warning cross bar so empty ammo reads instantly
    ctx.beginPath();
    ctx.moveTo(cx, cy - r * 0.58);
    ctx.lineTo(cx + r * 0.52, cy + r * 0.12);
    ctx.lineTo(cx, cy + r * 0.45);
    ctx.lineTo(cx - r * 0.52, cy + r * 0.12);
    ctx.closePath();
    ctx.fillStyle = '#0b1018';
    ctx.fill();

    ctx.strokeStyle = '#ff3b3b';
    ctx.lineWidth = 9;
    ctx.beginPath();
    ctx.moveTo(cx - r * 0.46, cy - r * 0.42);
    ctx.lineTo(cx + r * 0.46, cy + r * 0.5);
    ctx.stroke();
  });

  // 6: Barracks — fortified square with crisp dark border and chevron cutout
  drawCell(IconIndex.Barracks, (cx, cy, r) => {
    const s = r * 0.88;
    ctx.beginPath();
    ctx.rect(cx - s, cy - s, s * 2, s * 2);
    fillAndOutline(16);
    ctx.fillStyle = '#0b1018';
    ctx.beginPath();
    ctx.moveTo(cx, cy - s * 0.56);
    ctx.lineTo(cx + s * 0.58, cy + s * 0.46);
    ctx.lineTo(cx - s * 0.58, cy + s * 0.46);
    ctx.closePath();
    ctx.fill();
  });

  // 7: Factory — heavy industrial square with crisp dark border and inner bay
  drawCell(IconIndex.Factory, (cx, cy, r) => {
    const s = r * 0.94;
    ctx.beginPath();
    ctx.rect(cx - s, cy - s, s * 2, s * 2);
    fillAndOutline(16);
    ctx.fillStyle = '#0b1018';
    ctx.fillRect(cx - s * 0.62, cy - s * 0.44, s * 1.24, s * 0.88);
    ctx.fillStyle = '#ffffff';
    ctx.fillRect(cx - s * 0.24, cy - s * 0.2, s * 0.48, s * 0.4);
  });

  // 8: Helipad — bold circle with crisp dark border and 'H'
  drawCell(IconIndex.Helipad, (cx, cy, r) => {
    const s = r * 0.9;
    ctx.beginPath();
    ctx.arc(cx, cy, s, 0, Math.PI * 2);
    fillAndOutline(16);
    ctx.fillStyle = '#0b1018';
    ctx.fillRect(cx - s * 0.5, cy - s * 0.54, s * 0.25, s * 1.08);
    ctx.fillRect(cx + s * 0.25, cy - s * 0.54, s * 0.25, s * 1.08);
    ctx.fillRect(cx - s * 0.34, cy - s * 0.13, s * 0.68, s * 0.26);
  });

  // 9: Civilian Building — house pentagon
  drawCell(IconIndex.Civilian, (cx, cy, r) => {
    ctx.beginPath();
    ctx.moveTo(cx, cy - r * 0.95);
    ctx.lineTo(cx + r * 0.9, cy - r * 0.1);
    ctx.lineTo(cx + r * 0.75, cy - r * 0.1);
    ctx.lineTo(cx + r * 0.75, cy + r * 0.85);
    ctx.lineTo(cx - r * 0.75, cy + r * 0.85);
    ctx.lineTo(cx - r * 0.75, cy - r * 0.1);
    ctx.lineTo(cx - r * 0.9, cy - r * 0.1);
    ctx.closePath();
    fillAndOutline(10);
  });

  // 10: Scrap Pile — bright 6-point salvage star
  drawCell(IconIndex.Scrap, (cx, cy, r) => {
    ctx.beginPath();
    for (let i = 0; i < 12; i++) {
      const a = (i / 12) * Math.PI * 2;
      const rad = i % 2 === 0 ? r * 0.85 : r * 0.38;
      const px = cx + Math.cos(a) * rad;
      const py = cy + Math.sin(a) * rad;
      if (i === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    }
    ctx.closePath();
    fillAndOutline(9);
  });

  // 11: Selection Bracket (4 crisp corners)
  drawCell(IconIndex.SelectionBracket, (cx, cy, r) => {
    const s = r * 1.05;
    const arm = r * 0.45;
    ctx.strokeStyle = '#ffffff';
    ctx.lineWidth = 10;
    ctx.beginPath();
    // TL
    ctx.moveTo(cx - s, cy - s + arm);
    ctx.lineTo(cx - s, cy - s);
    ctx.lineTo(cx - s + arm, cy - s);
    // TR
    ctx.moveTo(cx + s - arm, cy - s);
    ctx.lineTo(cx + s, cy - s);
    ctx.lineTo(cx + s, cy - s + arm);
    // BR
    ctx.moveTo(cx + s, cy + s - arm);
    ctx.lineTo(cx + s, cy + s);
    ctx.lineTo(cx + s - arm, cy + s);
    // BL
    ctx.moveTo(cx - s + arm, cy + s);
    ctx.lineTo(cx - s, cy + s);
    ctx.lineTo(cx - s, cy + s - arm);
    ctx.stroke();
  });

  // 12: Oil Derrick — crisp geometric oil droplet framed in a bold industrial diamond/collar
  drawCell(IconIndex.OilDerrick, (cx, cy, r) => {
    // Outer industrial hexagonal collar
    ctx.beginPath();
    for (let i = 0; i < 6; i++) {
      const a = (i * Math.PI) / 3 - Math.PI / 2;
      const px = cx + Math.cos(a) * r * 1.02;
      const py = cy + Math.sin(a) * r * 1.02;
      if (i === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    }
    ctx.closePath();
    fillAndOutline(11);

    // Bold dark inner oil droplet silhouette (instantly readable at full-map strategic zoom!)
    ctx.beginPath();
    ctx.moveTo(cx, cy - r * 0.66);
    ctx.bezierCurveTo(
      cx + r * 0.56, cy - r * 0.02,
      cx + r * 0.52, cy + r * 0.56,
      cx, cy + r * 0.62
    );
    ctx.bezierCurveTo(
      cx - r * 0.52, cy + r * 0.56,
      cx - r * 0.56, cy - r * 0.02,
      cx, cy - r * 0.66
    );
    ctx.closePath();
    ctx.fillStyle = '#0c121b';
    ctx.fill();

    // Crisp specular droplet glint
    ctx.beginPath();
    ctx.arc(cx - r * 0.16, cy + r * 0.18, r * 0.13, 0, Math.PI * 2);
    ctx.fillStyle = '#ffffff';
    ctx.fill();
  });

  // 13: Artillery / Smoke Strategic Target Crosshairs (crisp high-contrast ring + protruding arms + center pip)
  drawCell(IconIndex.ArtilleryCrosshair, (cx, cy, r) => {
    const ringR = r * 0.72;
    const armIn = r * 0.36;
    const armOut = r * 1.12;

    const strokePaths = () => {
      ctx.beginPath();
      ctx.arc(cx, cy, ringR, 0, Math.PI * 2);
      ctx.stroke();

      ctx.beginPath();
      ctx.moveTo(cx - armOut, cy);
      ctx.lineTo(cx - armIn, cy);
      ctx.moveTo(cx + armIn, cy);
      ctx.lineTo(cx + armOut, cy);
      ctx.moveTo(cx, cy - armOut);
      ctx.lineTo(cx, cy - armIn);
      ctx.moveTo(cx, cy + armIn);
      ctx.lineTo(cx, cy + armOut);
      ctx.stroke();
    };

    // Bold dark outline for instant readability over bright grass/roads/snow
    ctx.strokeStyle = '#090d14';
    ctx.lineWidth = 17;
    strokePaths();

    // Crisp white tactical crosshairs (tinted orange-red for Artillery or cyan-white for Smoke)
    ctx.strokeStyle = '#ffffff';
    ctx.lineWidth = 8.5;
    strokePaths();

    // Central target pip
    ctx.beginPath();
    ctx.arc(cx, cy, r * 0.17, 0, Math.PI * 2);
    ctx.fillStyle = '#090d14';
    ctx.fill();
    ctx.beginPath();
    ctx.arc(cx, cy, r * 0.1, 0, Math.PI * 2);
    ctx.fillStyle = '#ffffff';
    ctx.fill();
  });

  const tex = new THREE.CanvasTexture(canvas);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.generateMipmaps = true;
  tex.minFilter = THREE.LinearMipmapLinearFilter;
  tex.magFilter = THREE.LinearFilter;
  tex.needsUpdate = true;
  return tex;
}
