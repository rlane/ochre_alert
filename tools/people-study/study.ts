// Draws the candidate infantry and engineers as they would look in the game: same materials, lights,
// tone mapping, camera angle and speed.
import * as THREE from 'three';
import { DESERT_BIOME, SNOW_BIOME, TEMPERATE_BIOME, type BiomePalette } from '../../web/src/renderer/biomes';
import { createLowPolyGeometries } from '../../web/src/renderer/geometries';
import { getTeamColor } from '../../web/src/renderer/palette';
import { buildPerson, createWalkMaterials, GAIT_ATTRIBUTE, type PersonDesign } from '../../web/src/renderer/people';
import { WorldMaterials } from '../../web/src/renderer/world/materials';
import { buildOldModels } from './before';
import { ENGINEERS } from './engineers';
import { INFANTRY } from './infantry';

export { ENGINEERS, INFANTRY };
export type Kind = 'infantry' | 'engineer';
export type Ground = 'grass' | 'snow' | 'sand';

const GROUNDS: Record<Ground, { palette: BiomePalette; color: string; dark: string; light: string }> = {
  grass: { palette: TEMPERATE_BIOME, color: '#6f9448', dark: '#5d8039', light: '#83a858' },
  snow: { palette: SNOW_BIOME, color: '#c3cfdf', dark: '#aebccf', light: '#d6dfeb' },
  sand: { palette: DESERT_BIOME, color: '#cfaa73', dark: '#ba955f', light: '#dcbb88' },
};
/** Towards the sun and towards the camera, as in `lighting.ts` and `camera.ts`. */
const SUN = new THREE.Vector3(-64, 96, -42).normalize();
const VIEW = new THREE.Vector3(1, Math.SQRT2 * 0.82, 1).normalize();
/** Tiles per second, from `game_vars.toml`. */
export const SPEED: Record<Kind, number> = { infantry: 4.0, engineer: 3.6 };
const TANK_SPEED = 3.6;
/** Height of the ground texture in tiles. */
const PATCH = 4;
const MAX = 512;

/** What the page controls. `seconds` is the time shown, `walk` how much of the walk is shown, 0 to 1. */
export interface Moment {
  seconds: number;
  walk: number;
  ground: Ground;
  team: number;
}

/** Copies of one model. The old models have no walk and slide. */
class Crowd {
  public readonly mesh: THREE.InstancedMesh;
  private readonly gait: THREE.InstancedBufferAttribute | null = null;

  constructor(geometry: THREE.BufferGeometry, team: THREE.MeshPhongMaterial, private readonly design: PersonDesign | null) {
    const walk = design && createWalkMaterials(team, design.rig, design.gait);
    this.mesh = new THREE.InstancedMesh(geometry, walk?.surface ?? team, MAX);
    if (walk) {
      this.gait = new THREE.InstancedBufferAttribute(new Float32Array(MAX * 3), 3);
      geometry.setAttribute(GAIT_ATTRIBUTE, this.gait);
      this.mesh.customDepthMaterial = walk.depth;
    }
    this.mesh.instanceColor = new THREE.InstancedBufferAttribute(new Float32Array(MAX * 3), 3);
    this.mesh.castShadow = true;
    this.mesh.receiveShadow = design === null;
    this.mesh.frustumCulled = false;
    this.mesh.count = 0;
  }

  /** `distance` is how far it has walked. */
  public add(x: number, z: number, heading: number, color: THREE.Color, distance: number, walk: number, seconds: number): void {
    const i = this.mesh.count++;
    if (i >= MAX) throw new Error('too many');
    this.mesh.setMatrixAt(i, new THREE.Matrix4().makeRotationY(-heading).setPosition(x, 0, z));
    this.mesh.setColorAt(i, color);
    if (this.gait && this.design) {
      const breath = 0.007 * Math.sin(seconds * 2.4 + i * 1.7) * (1 - walk);
      this.gait.setXYZ(i, (distance / this.design.gait.cycle) * Math.PI * 2, walk, breath);
      this.gait.needsUpdate = true;
    }
    this.mesh.instanceMatrix.needsUpdate = true;
    this.mesh.instanceColor!.needsUpdate = true;
  }
}

export class Study {
  private readonly renderer = new THREE.WebGLRenderer({ antialias: true });
  private readonly scene = new THREE.Scene();
  private readonly sky = new THREE.HemisphereLight();
  private readonly sun = new THREE.DirectionalLight();
  private readonly fill = new THREE.DirectionalLight();
  private readonly spin = new THREE.Group();
  private readonly floor: THREE.Mesh<THREE.PlaneGeometry, THREE.MeshLambertMaterial>;
  private readonly textures = new Map<Ground, THREE.Texture>();
  private readonly crowds = new Map<string, Crowd>();
  private readonly tank: Crowd[];
  private readonly color = new THREE.Color();
  private ground: Ground | null = null;

  constructor() {
    const { renderer, scene, sun, fill, spin } = this;
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    renderer.toneMapping = THREE.ACESFilmicToneMapping;
    renderer.toneMappingExposure = 1.08;
    renderer.shadowMap.enabled = true;
    renderer.shadowMap.type = THREE.PCFShadowMap;
    renderer.setScissorTest(true);
    sun.castShadow = true;
    sun.shadow.bias = -0.00005;
    sun.shadow.normalBias = 0.02;
    sun.shadow.mapSize.setScalar(2048);
    fill.position.set(110, 82, 105);
    this.floor = new THREE.Mesh(new THREE.PlaneGeometry(PATCH * 40, PATCH * 40), new THREE.MeshLambertMaterial());
    this.floor.rotation.x = -Math.PI / 2;
    this.floor.receiveShadow = true;
    spin.add(this.floor);
    scene.add(this.sky, sun, sun.target, fill, spin);

    const { team } = new WorldMaterials();
    const today = createLowPolyGeometries();
    const add = (key: string, geometry: THREE.BufferGeometry, design: PersonDesign | null) => {
      const crowd = new Crowd(geometry, team, design);
      this.crowds.set(key, crowd);
      spin.add(crowd.mesh);
      return crowd;
    };
    const old = buildOldModels();
    add('infantry:today', old.infantry, null);
    add('engineer:today', old.engineer, null);
    for (const d of INFANTRY) add(`infantry:${d.id}`, buildPerson(d), d);
    for (const d of ENGINEERS) add(`engineer:${d.id}`, buildPerson(d), d);
    this.tank = [add('tank:hull', today.tankHull, null), add('tank:turret', today.tankTurret, null)];
  }

  /** One person who walks in place while the ground moves. `span` is the width of the picture in tiles. */
  public card(target: HTMLCanvasElement, kind: Kind, id: string, moment: Moment, span: number, turn: number): void {
    this.begin(moment.ground);
    const distance = moment.seconds * SPEED[kind];
    getTeamColor(moment.team, 0, this.color);
    this.crowd(kind, id).add(0, 0, 0, this.color, distance, moment.walk, moment.seconds);
    this.floor.material.map!.offset.x = (distance / PATCH) % 1;
    this.spin.rotation.y = turn;
    this.draw(target, span, new THREE.Vector3(0.05, 0.36, 0));
  }

  /** Squads with tanks crossing the picture, with `scale` pixels to a tile. */
  public field(target: HTMLCanvasElement, infantry: string, engineer: string, moment: Moment, scale: number): void {
    this.begin(moment.ground);
    const { seconds, walk } = moment;
    const span = target.width / scale;
    const depth = (target.height / scale) / VIEW.y;
    // Everything is placed along the screen: `across` to the right, `down` towards the camera
    const place = (across: number, down: number): [number, number] => [
      (across + down) * Math.SQRT1_2, (down - across) * Math.SQRT1_2,
    ];
    const [RIGHT, LEFT] = [-Math.PI / 4, (Math.PI * 3) / 4];
    const loop = Math.max(span + 5, 16);
    const wrap = (v: number) => ((((v + loop / 2) % loop) + loop) % loop) - loop / 2;
    const squad = (team: number, down: number, start: number, dir: 1 | -1) => {
      const heading = dir > 0 ? RIGHT : LEFT;
      const row = (kind: Kind, id: string, count: number, offset: number, owner: number) => {
        for (let i = 0; i < count; i++) {
          const distance = seconds * SPEED.engineer * walk;
          // Uneven, as units in the game are
          const across = wrap(start + dir * (distance - Math.floor(i / 2) * 1.35 - Math.sin(i * 9.7 + down) * 0.16 - offset));
          const lane = down + ((i % 2) - 0.5) * 1.15 + Math.sin(i * 5.3) * 0.12;
          getTeamColor(team, owner, this.color);
          this.crowd(kind, id).add(...place(across, lane), heading, this.color, distance + i * 0.37, walk, seconds);
        }
      };
      row('infantry', infantry, 8, 0, 0);
      row('engineer', engineer, 2, 5.9, 0);
      getTeamColor(team, 0, this.color);
      const [x, z] = place(wrap(start + dir * (seconds * TANK_SPEED * walk + 2.6)), down);
      for (const part of this.tank) part.add(x, z, heading, this.color, 0, 0, seconds);
    };
    const lanes = Math.max(2, Math.floor(depth / 3.1));
    for (let i = 0; i < lanes; i++) {
      const down = (i + 0.5 - lanes / 2) * 3.1;
      const other = moment.team === 1 ? 0 : 1;
      const squads = Math.max(1, Math.floor(loop / 14));
      for (let k = 0; k < squads; k++) {
        squad(i % 2 ? other : moment.team, down, (i % 2 ? -1.5 : 2.5) + (k * loop) / squads + (i > 2 ? Math.sin(i * 2.6) * 6 : 0), i % 2 ? -1 : 1);
      }
    }
    this.floor.material.map!.offset.x = 0;
    this.spin.rotation.y = 0;
    this.draw(target, span, new THREE.Vector3(0, 0.3, 0));
  }

  private crowd(kind: Kind, id: string): Crowd {
    return this.crowds.get(`${kind}:${id}`)!;
  }

  private begin(ground: Ground): void {
    for (const { mesh } of this.crowds.values()) mesh.count = 0;
    if (ground === this.ground) return;
    this.ground = ground;
    const { light } = GROUNDS[ground].palette;
    this.sky.color.setHex(light.skyColor);
    this.sky.groundColor.setHex(light.groundBounce);
    this.sky.intensity = light.skyIntensity;
    this.sun.color.setHex(light.sunColor);
    this.sun.intensity = light.sunIntensity;
    this.fill.color.setHex(light.fillColor);
    this.fill.intensity = light.fillIntensity;
    let texture = this.textures.get(ground);
    if (!texture) this.textures.set(ground, (texture = groundTexture(ground, this.renderer.capabilities.getMaxAnisotropy())));
    const { material } = this.floor;
    material.map = texture;
    material.needsUpdate = true;
  }

  private draw(target: HTMLCanvasElement, span: number, look: THREE.Vector3): void {
    const { renderer, sun } = this;
    const { width, height } = target;
    for (const { mesh } of this.crowds.values()) mesh.visible = mesh.count > 0;
    const [hw, hh] = [span / 2, (span / 2) * (height / width)];
    const camera = new THREE.OrthographicCamera(-hw, hw, hh, -hh, 1, 400);
    camera.position.copy(look).addScaledVector(VIEW, 150);
    camera.lookAt(look);
    const reach = Math.max(hw, hh / VIEW.y) * 1.2 + 1;
    sun.position.copy(look).addScaledVector(SUN, 150);
    sun.target.position.copy(look);
    Object.assign(sun.shadow.camera, { left: -reach, right: reach, top: reach, bottom: -reach, near: 1, far: 400 });
    sun.shadow.camera.updateProjectionMatrix();
    // Only ever grows, because resizing is slow
    const canvas = renderer.domElement;
    if (canvas.width < width || canvas.height < height) {
      renderer.setSize(Math.max(canvas.width, width), Math.max(canvas.height, height), false);
    }
    renderer.setViewport(0, 0, width, height);
    renderer.setScissor(0, 0, width, height);
    renderer.render(this.scene, camera);
    target.getContext('2d')!.drawImage(canvas, 0, canvas.height - height, width, height, 0, 0, width, height);
  }
}

/** Blotches and pebbles, with the borders of the map tiles, so that one sees whether feet slide. */
function groundTexture(ground: Ground, anisotropy: number): THREE.Texture {
  const { color, dark, light } = GROUNDS[ground];
  const size = 1024;
  const canvas = Object.assign(document.createElement('canvas'), { width: size, height: size });
  const g = canvas.getContext('2d')!;
  g.fillStyle = color;
  g.fillRect(0, 0, size, size);
  let seed = 7;
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const blot = (radius: number, paint: string, alpha: number) => {
    const [x, y, flat, angle] = [random() * size, random() * size, 0.5 + random() * 0.5, random() * 3];
    g.globalAlpha = alpha;
    g.fillStyle = paint;
    for (const dx of [-size, 0, size]) {
      for (const dy of [-size, 0, size]) {
        g.beginPath();
        g.ellipse(x + dx, y + dy, radius, radius * flat, angle, 0, Math.PI * 2);
        g.fill();
      }
    }
  };
  for (let i = 0; i < 26; i++) blot(40 + random() * 70, i % 2 ? dark : light, 0.16);
  for (let i = 0; i < 260; i++) blot(3 + random() * 7, i % 3 ? dark : light, 0.6);
  g.globalAlpha = 0.45;
  g.strokeStyle = dark;
  g.lineWidth = 4;
  for (let i = 0; i < PATCH; i++) {
    const at = (i * size) / PATCH;
    g.strokeRect(at, -10, size, size + 20);
    g.strokeRect(-10, at, size + 20, size);
  }
  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.wrapS = texture.wrapT = THREE.RepeatWrapping;
  texture.repeat.setScalar(40);
  texture.anisotropy = anisotropy;
  return texture;
}
