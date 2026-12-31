import { footprintOf } from '../bridge/looks';
import {
  STANDARD_LAYOUT_SEED,
  formatMapCode,
  parseMapCode,
  type LayoutSettings,
  type MapLayoutData,
  type MapLayouts,
} from '../bridge/mapLayouts';
import { SUPPORTED_MAPS } from '../net/netProtocol';

export const TEAM_COLORS = ['#3b9cff', '#ff4d57', '#f0b429', '#2ecc71'] as const;

const MAX_SEED = 999_999_999;
const PICTURE_PX = 320;
/** Wait after a key press in the seed box before a new picture is made. */
const TYPING_DELAY_MS = 300;

const GROUND: Record<string, string> = {
  alpine_village: '#dde4e8',
  urban_desert: '#d6bb8c',
  farmland: '#b3bd8b',
  timberline: '#d2dfe6',
  high_rim_basin: '#9fa67e',
  industrial_canals: '#9da2a8',
  red_rock_mesa: '#c98c63',
  great_lake: '#9db47d',
  pacific_atoll: '#d8cb8d',
};
const ROADS: Record<string, string> = {
  DirtTrack: '#a07c4c',
  BrickStreet: '#8a6b61',
  Highway: '#4a4a4a',
  UrbanStreet: '#77736c',
};
const BUILDINGS: Record<string, [w: number, h: number, color: string]> = {
  CivilianSmall: [3, 3, '#7c5a4a'],
  CivilianLarge: [5, 4, '#6b4a3c'],
  CivilianBlock: [6, 6, '#5d5668'],
  CivilianTower: [8, 8, '#3d3850'],
};
const DERRICK_COLOR = '#d0021b';

export function randomSeed(): number {
  return Math.floor(Math.random() * 999999) + 1;
}

export interface MapPanelOptions {
  /** Prefix of the element IDs: `sk` makes `#sk-layout`, `#sk-seed` and `#sk-map-code`. */
  id: string;
  layouts: MapLayouts;
  /** Leave out for players who only look at the settings. */
  onChange?: () => void;
  /** Applies the settings of a map code. Returns a message if they are not possible here. */
  onCode?: (settings: LayoutSettings) => string | null;
}

/** Layout choice, seed, map code and picture of the selected map. */
export class MapPanel {
  private readonly layoutSelect: HTMLSelectElement;
  private readonly seedInput: HTMLInputElement;
  private readonly codeInput: HTMLInputElement;
  private readonly picture: HTMLCanvasElement;
  private readonly statusEl: HTMLElement;
  private readonly errorEl: HTMLElement;
  private readonly lastBtn: HTMLButtonElement;
  private mapId = SUPPORTED_MAPS[0].id;
  private teams = 2;
  private size = 256;
  private lastCode = '';
  private typingTimer = 0;

  constructor(
    private readonly root: HTMLElement,
    private readonly options: MapPanelOptions
  ) {
    const { id } = options;
    root.className = 'map-panel';
    root.innerHTML = `
      <canvas class="map-panel-picture" width="${PICTURE_PX}" height="${PICTURE_PX}" role="img" aria-label="Map picture"></canvas>
      <div class="map-panel-fields">
        <div class="map-panel-row">
          <label class="form-field" data-field="layout">
            <span>Layout</span>
            <select id="${id}-layout">
              <option value="random" selected>Random</option>
              <option value="standard">Standard</option>
            </select>
          </label>
          <label class="form-field" data-field="seed">
            <span>Map Seed</span>
            <div class="mp-seed-wrap">
              <input type="number" id="${id}-seed" value="${randomSeed()}" min="1" max="${MAX_SEED}" />
              <button type="button" class="cmd-btn mp-seed-rand" id="${id}-seed-rand" title="New random seed" aria-label="New random seed">↻</button>
            </div>
          </label>
        </div>
        <label class="form-field" data-field="code">
          <span>Map Code</span>
          <div class="mp-seed-wrap">
            <input type="text" id="${id}-map-code" autocomplete="off" spellcheck="false" />
            <button type="button" class="cmd-btn mp-seed-rand" id="${id}-map-code-copy">Copy</button>
          </div>
        </label>
        <button type="button" class="map-panel-last hidden" id="${id}-last-map"></button>
        <div class="map-panel-status" role="status"></div>
        <div class="lobby-inline-error hidden" role="alert"></div>
      </div>`;
    this.layoutSelect = root.querySelector(`#${id}-layout`)!;
    this.seedInput = root.querySelector(`#${id}-seed`)!;
    this.codeInput = root.querySelector(`#${id}-map-code`)!;
    this.picture = root.querySelector('canvas')!;
    this.statusEl = root.querySelector('.map-panel-status')!;
    this.errorEl = root.querySelector('.lobby-inline-error')!;
    this.lastBtn = root.querySelector(`#${id}-last-map`)!;
    this.codeInput.readOnly = !options.onCode;

    this.layoutSelect.addEventListener('change', () => {
      if (this.layoutSelect.value === 'random') this.seedInput.value = String(randomSeed());
      this.changed();
    });
    this.seedInput.addEventListener('input', () => {
      window.clearTimeout(this.typingTimer);
      this.typingTimer = window.setTimeout(() => this.render(), TYPING_DELAY_MS);
    });
    this.seedInput.addEventListener('change', () => {
      this.seedInput.value = String(this.typedSeed() ?? randomSeed());
      this.changed();
    });
    root.querySelector(`#${id}-seed-rand`)!.addEventListener('click', () => {
      this.seedInput.value = String(randomSeed());
      this.changed();
    });
    this.codeInput.addEventListener('focus', () => this.codeInput.select());
    this.codeInput.addEventListener('change', () => this.applyCode(this.codeInput.value));
    this.codeInput.addEventListener('paste', () => {
      window.setTimeout(() => this.applyCode(this.codeInput.value));
    });
    const copyBtn = root.querySelector<HTMLButtonElement>(`#${id}-map-code-copy`)!;
    copyBtn.addEventListener('click', () => void this.copyCode(copyBtn));
    this.lastBtn.addEventListener('click', () => this.applyCode(this.lastCode));
    this.render();
  }

  private async copyCode(button: HTMLButtonElement): Promise<void> {
    try {
      await navigator.clipboard.writeText(this.codeInput.value);
      button.textContent = 'Copied';
      window.setTimeout(() => (button.textContent = 'Copy'), 1500);
    } catch {
      this.codeInput.select(); // no clipboard access: leave the code ready to copy by hand
    }
  }

  /** Shows another map, and the seed if the caller has one. */
  public show(map: { mapId: string; teams: number; size: number; seed?: number }): void {
    this.mapId = map.mapId;
    this.teams = map.teams;
    this.size = map.size;
    if (map.seed === STANDARD_LAYOUT_SEED) {
      this.layoutSelect.value = 'standard';
    } else if (map.seed !== undefined) {
      this.layoutSelect.value = 'random';
      if (document.activeElement !== this.seedInput) this.seedInput.value = String(map.seed);
    }
    this.render();
  }

  /** Seed to play: 0 for the standard layout. */
  public get seed(): number {
    const standard = this.layoutSelect.value === 'standard';
    return standard ? STANDARD_LAYOUT_SEED : (this.typedSeed() ?? 1);
  }

  /** The map on display. */
  public get settings(): LayoutSettings {
    return { mapId: this.mapId, teams: this.teams, size: this.size, seed: this.seed };
  }

  /** Brings the picture and code up to date when the menu opens. */
  public refresh(): void {
    this.render();
  }

  /**
   * After a match has started: offers its map again and picks a new one for the next match. That one
   * is only made when the menu opens again.
   */
  public matchStarted(): void {
    const { settings } = this;
    this.lastCode = formatMapCode(settings);
    this.lastBtn.textContent = `Last played: ${this.lastCode}`;
    if (settings.seed !== STANDARD_LAYOUT_SEED) this.seedInput.value = String(randomSeed());
  }

  private typedSeed(): number | null {
    const seed = Math.round(Number(this.seedInput.value));
    return seed >= 1 ? Math.min(seed, MAX_SEED) : null;
  }

  private changed(): void {
    window.clearTimeout(this.typingTimer);
    this.render();
    this.options.onChange?.();
  }

  private applyCode(code: string): void {
    const { settings, options } = this;
    if (!options.onCode || code === formatMapCode(settings)) return;
    const parsed = parseMapCode(code);
    const error = typeof parsed === 'string' ? parsed : options.onCode(parsed);
    if (error === null && typeof parsed !== 'string') this.show(parsed);
    this.showError(error);
  }

  private showError(message: string | null): void {
    this.errorEl.textContent = message;
    this.errorEl.classList.toggle('hidden', message === null);
  }

  private render(): void {
    const { settings, options } = this;
    const standard = settings.seed === STANDARD_LAYOUT_SEED;
    const field = (name: string, visible: boolean) =>
      this.root.querySelector(`[data-field="${name}"]`)!.classList.toggle('hidden', !visible);
    field('layout', options.onChange !== undefined);
    field('seed', !standard && options.onChange !== undefined);
    this.lastBtn.classList.toggle('hidden', this.lastCode === '');
    this.showError(null);
    this.codeInput.value = formatMapCode(settings);
    this.codeInput.placeholder = 'Paste a code to play that map';
    void this.renderPicture(settings);
  }

  private async renderPicture(settings: LayoutSettings): Promise<void> {
    const code = formatMapCode(settings);
    const isCurrent = () => formatMapCode(this.settings) === code;
    let layout = this.options.layouts.ready(settings);
    if (!layout) {
      this.picture.classList.add('map-panel-stale');
      this.statusEl.textContent = 'Making the map…';
      layout = await this.options.layouts.get(settings);
      if (!isCurrent()) return;
    }
    this.picture.dataset.code = layout ? code : '';
    this.picture.classList.toggle('map-panel-stale', !layout);
    if (!layout) {
      this.statusEl.textContent = 'No picture available.';
      return;
    }
    drawLayout(this.picture, layout.data, settings.mapId);
    const fellBack = layout.data.generator_version === 0 && settings.seed !== STANDARD_LAYOUT_SEED;
    this.statusEl.textContent = fellBack
      ? 'This seed has no map of its own, so it uses the standard layout.'
      : '';
  }
}

/** Draws a plan view, turned so that up on the picture is up on the screen in a match. */
function drawLayout(canvas: HTMLCanvasElement, map: MapLayoutData, mapId: string): void {
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  const n = map.size;
  const scale = canvas.width / (n * Math.SQRT2);
  const line = (points: number[][], width: number, color: string) => {
    ctx.lineWidth = width;
    ctx.strokeStyle = color;
    ctx.beginPath();
    for (const [x, z] of points) ctx.lineTo(x, z);
    ctx.stroke();
  };
  const runs = (rows: number[][], color: string) => {
    ctx.fillStyle = color;
    for (const [z, x, length] of rows) ctx.fillRect(x, z, length, 1.1);
  };

  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  ctx.translate(canvas.width / 2, canvas.height / 2);
  ctx.rotate(-Math.PI / 4);
  ctx.scale(scale, scale);
  ctx.translate(-n / 2, -n / 2);
  ctx.beginPath();
  ctx.rect(0, 0, n, n);
  ctx.save();
  ctx.clip();
  const groundColor = GROUND[mapId] ?? '#b3bd8b';
  const waterColor = mapId === 'pacific_atoll' ? '#1c6b96' : '#3a86c0';
  ctx.fillStyle = map.ocean_base ? waterColor : groundColor;
  ctx.fillRect(0, 0, n, n);
  for (const body of map.water_bodies ?? []) {
    ctx.fillStyle = body.is_island ? groundColor : waterColor;
    ctx.beginPath();
    if (body.polygon && body.polygon.length >= 3) {
      for (const [px, pz] of body.polygon) ctx.lineTo(px, pz);
      ctx.closePath();
    } else {
      ctx.ellipse(body.c[0], body.c[1], body.rx, body.rz, body.angle_rad, 0, Math.PI * 2);
    }
    ctx.fill();
  }
  runs(map.crop_runs.grain, '#e0c458');
  runs(map.crop_runs.corn, '#8fae45');
  runs(map.forest_runs, '#2f6340');
  ctx.lineCap = ctx.lineJoin = 'round';
  for (const river of map.rivers) {
    for (let i = 1; i < river.length; i++) {
      line([river[i - 1], river[i]], river[i - 1][2] + river[i][2], waterColor);
    }
  }
  for (const [x, z, angle = 0] of map.squares) {
    ctx.save();
    ctx.translate(x, z);
    ctx.rotate(angle);
    ctx.fillStyle = '#e9e0c8';
    ctx.fillRect(-11, -11, 22, 22);
    ctx.restore();
  }
  for (const road of map.roads) line(road.points, road.width, ROADS[road.kind] ?? '#777');
  ctx.lineCap = 'butt';
  for (const f of map.fords ?? []) line([f.a, f.b], f.width, '#9ad4d6');
  for (const b of map.bridges) {
    line([b.a, b.b], b.width + 1, b.infantry_only ? '#b8895a' : '#f4f1e6');
  }
  for (const hill of map.cliffs) {
    ctx.fillStyle = '#8a6242';
    ctx.beginPath();
    if (hill.polygon && hill.polygon.length >= 3) {
      for (const [px, pz] of hill.polygon) ctx.lineTo(px, pz);
      ctx.closePath();
    } else {
      ctx.ellipse(hill.c[0], hill.c[1], hill.rx, hill.rz, hill.angle_rad, 0, Math.PI * 2);
    }
    ctx.fill();
    const reach = Math.max(hill.rx, hill.rz) * 1.3;
    const angles = [
      ...(hill.ramp_angle_rad != null ? [hill.ramp_angle_rad] : []),
      ...(hill.extra_ramps ?? []),
    ];
    for (const ang of angles) {
      const ramp = [Math.cos(ang), Math.sin(ang)];
      line([hill.c, [hill.c[0] + ramp[0] * reach, hill.c[1] + ramp[1] * reach]], 7, '#c9a67e');
    }
    for (const [rx, rz, hw] of hill.ramp_portals ?? []) {
      const dx = rx - hill.c[0];
      const dz = rz - hill.c[1];
      const len = Math.hypot(dx, dz) || 1;
      const ux = dx / len;
      const uz = dz / len;
      line(
        [
          [rx - ux * hw, rz - uz * hw],
          [rx + ux * hw, rz + uz * hw],
        ],
        Math.max(5, hw * 1.2),
        '#c9a67e'
      );
    }
  }
  const reachByIdx = new Map<number, 'tank' | 'infantry' | 'air'>(map.building_reach ?? []);
  map.buildings.forEach(([kind, x, z, look = 0], idx) => {
    const [plainW, plainH, color] = BUILDINGS[kind] ?? [6, 6, DERRICK_COLOR];
    const [w, h] =
      (kind === 'OilDerrick' || kind === 'Bridge' ? undefined : footprintOf(look)) ?? [
        plainW,
        plainH,
      ];
    const reach = reachByIdx.get(idx);
    if (reach === 'air' || reach === 'infantry') {
      ctx.beginPath();
      ctx.arc(x, z, Math.max(w, h) * 0.85, 0, Math.PI * 2);
      ctx.lineWidth = 1.6;
      ctx.strokeStyle = reach === 'air' ? '#38bdf8' : '#f59e0b';
      ctx.stroke();
    }
    ctx.fillStyle = color;
    ctx.fillRect(x - w / 2, z - h / 2, w, h);
  });
  ctx.restore();

  // Bases go on top, with their numbers upright
  const toScreen = ctx.getTransform();
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.font = 'bold 18px sans-serif';
  map.bases.forEach(([x, z], team) => {
    const p = toScreen.transformPoint({ x, y: z });
    ctx.beginPath();
    ctx.arc(p.x, p.y, 14, 0, Math.PI * 2);
    ctx.fillStyle = TEAM_COLORS[team] ?? '#ffffff';
    ctx.fill();
    ctx.lineWidth = 3;
    ctx.strokeStyle = '#0b1018';
    ctx.stroke();
    ctx.fillStyle = '#0b1018';
    ctx.fillText(String(team + 1), p.x, p.y + 1);
  });
}
