// Draws the civilian building designs as they would look in the game: same models, lights, tone
// mapping and camera angle. Used by the review page and by the image sheets.
import * as THREE from 'three';
import { DESERT_BIOME, SNOW_BIOME, TEMPERATE_BIOME, type BiomePalette } from '../../web/src/renderer/biomes';
import { createLowPolyGeometries } from '../../web/src/renderer/geometries';
import { buildDesign, DESIGNS, type BuildingDesign, type CivilianBiome } from '../../web/src/renderer/civilian';

const LOOKS: Record<CivilianBiome, { palette: BiomePalette; ground: number; road: number; line: number }> = {
  alpine: { palette: SNOW_BIOME, ground: 0xc3cfdf, road: 0x8d8f98, line: 0x3b5674 },
  farmland: { palette: TEMPERATE_BIOME, ground: 0x6f9448, road: 0x9a8260, line: 0x26401a },
  desert: { palette: DESERT_BIOME, ground: 0xcfaa73, road: 0x77706a, line: 0x6b4a26 },
};
const TEAM_COLOR = new THREE.Color(0x2f7fe0);
/** Towards the sun and towards the camera, as in `lighting.ts` and `camera.ts`. */
const SUN = new THREE.Vector3(-64, 96, -42).normalize();
const VIEW = new THREE.Vector3(1, Math.SQRT2 * 0.82, 1).normalize();

export { DESIGNS };
export const BIOMES = Object.keys(DESIGNS) as CivilianBiome[];

export class Study {
  private readonly renderer: THREE.WebGLRenderer;
  private readonly building = new THREE.MeshPhongMaterial({ vertexColors: true, shininess: 18, specular: 0x3b4450 });
  private readonly models = new Map<string, THREE.BufferGeometry>();
  private readonly tank: THREE.BufferGeometry[];
  private readonly soldier: THREE.BufferGeometry;

  constructor() {
    this.renderer = new THREE.WebGLRenderer({ antialias: true, preserveDrawingBuffer: true });
    this.renderer.outputColorSpace = THREE.SRGBColorSpace;
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 1.08;
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFShadowMap;
    const set = createLowPolyGeometries();
    this.tank = [set.tankHull, set.tankTurret].map((geo) => paint(geo.clone()));
    this.soldier = paint(set.infantry.clone());
  }

  public model(biome: CivilianBiome, design: BuildingDesign): THREE.BufferGeometry {
    let geo = this.models.get(design.id);
    if (!geo) this.models.set(design.id, (geo = buildDesign(design, LOOKS[biome].palette)));
    return geo;
  }

  /** One building on its footprint grid, with a tank and a soldier beside it. `span` is the width in tiles. */
  public card(target: HTMLCanvasElement, biome: CivilianBiome, design: BuildingDesign, span: number, turn = 0): void {
    const { scene, spin } = this.scene(biome);
    const [w, d] = design.footprint;
    spin.add(this.mesh(this.model(biome, design)));
    spin.add(tiles(w, d, LOOKS[biome].line));
    const tank = this.unit(this.tank);
    tank.position.set(-w * 0.5 + 1.2, 0, d * 0.5 + 1.7);
    const soldier = this.unit([this.soldier]);
    soldier.position.set(w * 0.5 + 0.9, 0, 0.6);
    spin.add(tank, soldier);
    spin.rotation.y = turn;
    const top = this.model(biome, design).boundingBox?.max.y ?? 3;
    this.draw(target, scene, span, new THREE.Vector3(0.4, top * 0.36, 0.4));
  }

  /** All designs of a biome along streets. */
  public lineup(target: HTMLCanvasElement, biome: CivilianBiome, turn = 0): void {
    const { scene, spin } = this.scene(biome);
    const designs = DESIGNS[biome];
    const rows: BuildingDesign[][] = [];
    for (const size of ['tower', 'block', 'large', 'small'] as const) {
      const all = designs.filter((x) => x.size === size);
      if (all.length === 0) continue;
      if (size === 'small') rows.push(all);
      else rows.push(all.slice(0, 4), all.slice(4));
    }
    // Rows run across the screen. Screen right is (1, 0, -1), and down is (1, 0, 1).
    const place = new THREE.Group();
    place.rotation.y = Math.PI / 4;
    spin.add(place);
    const depths = rows.map((row) => Math.max(...row.map((x) => (x.footprint[0] + x.footprint[1]) * 0.72)) + 1.1);
    const total = depths.reduce((a, b) => a + b, 0);
    let z = -total / 2;
    rows.forEach((row, i) => {
      const widths = row.map((x) => (x.footprint[0] + x.footprint[1]) * 0.72 + 0.5);
      let x = -widths.reduce((a, b) => a + b, 0) / 2;
      row.forEach((design, k) => {
        const mesh = this.mesh(this.model(biome, design));
        mesh.position.set(x + widths[k] / 2, 0, z + depths[i] / 2);
        mesh.rotation.y = -Math.PI / 4;
        x += widths[k];
        place.add(mesh);
      });
      z += depths[i];
    });
    spin.rotation.y = turn;
    // Fits everything into the picture
    scene.updateMatrixWorld(true);
    const right = new THREE.Vector3(1, 0, -1).normalize();
    const up = new THREE.Vector3().crossVectors(VIEW, right);
    const seen = new THREE.Box2();
    for (const mesh of place.children as THREE.Mesh[]) {
      const { min, max } = mesh.geometry.boundingBox!;
      for (let i = 0; i < 8; i++) {
        const p = new THREE.Vector3(i & 1 ? max.x : min.x, i & 2 ? max.y : min.y, i & 4 ? max.z : min.z);
        mesh.localToWorld(p);
        seen.expandByPoint(new THREE.Vector2(p.dot(right), p.dot(up)));
      }
    }
    const size = seen.getSize(new THREE.Vector2());
    const middle = seen.getCenter(new THREE.Vector2());
    const span = Math.max(size.x, (size.y * target.width) / target.height) * 1.04;
    this.draw(target, scene, span, right.multiplyScalar(middle.x).addScaledVector(up, middle.y));
  }

  private scene(biome: CivilianBiome) {
    const { palette, ground } = LOOKS[biome];
    const { light } = palette;
    const scene = new THREE.Scene();
    scene.background = new THREE.Color(ground);
    scene.add(new THREE.HemisphereLight(light.skyColor, light.groundBounce, light.skyIntensity));
    const sun = new THREE.DirectionalLight(light.sunColor, light.sunIntensity);
    sun.name = 'sun';
    sun.castShadow = true;
    sun.shadow.bias = -0.00005;
    sun.shadow.normalBias = 0.03;
    const fill = new THREE.DirectionalLight(light.fillColor, light.fillIntensity);
    fill.position.set(110, 82, 105);
    const floor = new THREE.Mesh(new THREE.PlaneGeometry(400, 400), new THREE.MeshLambertMaterial({ color: ground }));
    floor.rotation.x = -Math.PI / 2;
    floor.receiveShadow = true;
    const spin = new THREE.Group();
    scene.add(sun, sun.target, fill, floor, spin);
    return { scene, spin };
  }

  private mesh(geo: THREE.BufferGeometry): THREE.Mesh {
    if (!geo.boundingBox) geo.computeBoundingBox();
    const mesh = new THREE.Mesh(geo, this.building);
    mesh.castShadow = mesh.receiveShadow = true;
    return mesh;
  }

  private unit(geos: THREE.BufferGeometry[]): THREE.Group {
    const group = new THREE.Group();
    group.add(...geos.map((geo) => this.mesh(geo)));
    return group;
  }

  private draw(target: HTMLCanvasElement, scene: THREE.Scene, span: number, look: THREE.Vector3): void {
    const { width, height } = target;
    const [hw, hh] = [span / 2, (span / 2) * (height / width)];
    const camera = new THREE.OrthographicCamera(-hw, hw, hh, -hh, 1, 400);
    camera.position.copy(look).addScaledVector(VIEW, 150);
    camera.lookAt(look);
    const sun = scene.getObjectByName('sun') as THREE.DirectionalLight;
    const reach = Math.max(hw, hh) * 1.5 + 3;
    sun.position.copy(look).addScaledVector(SUN, 150);
    sun.target.position.copy(look);
    sun.shadow.mapSize.setScalar(span > 20 ? 4096 : 2048);
    Object.assign(sun.shadow.camera, { left: -reach, right: reach, top: reach, bottom: -reach, near: 1, far: 400 });
    this.renderer.setSize(width, height, false);
    this.renderer.render(scene, camera);
    target.getContext('2d')!.drawImage(this.renderer.domElement, 0, 0);
    sun.shadow.map?.dispose();
    scene.traverse((o) => {
      if (o instanceof THREE.LineSegments || (o instanceof THREE.Mesh && o.geometry instanceof THREE.PlaneGeometry)) {
        o.geometry.dispose();
        (o.material as THREE.Material).dispose();
      }
    });
  }
}

/** Bakes the team colour into a unit, so that it can use the material of the buildings. */
function paint(geo: THREE.BufferGeometry): THREE.BufferGeometry {
  const { color, aTeamMask } = geo.attributes;
  for (let i = 0; i < color.count; i++) {
    const c = new THREE.Color().fromBufferAttribute(color as THREE.BufferAttribute, i);
    c.lerp(c.clone().multiply(TEAM_COLOR), aTeamMask.getX(i));
    (color as THREE.BufferAttribute).setXYZ(i, c.r, c.g, c.b);
  }
  return geo;
}

function tiles(w: number, d: number, color: number): THREE.LineSegments {
  const points: number[] = [];
  for (let i = 0; i <= w; i++) points.push(i - w / 2, 0.02, -d / 2, i - w / 2, 0.02, d / 2);
  for (let i = 0; i <= d; i++) points.push(-w / 2, 0.02, i - d / 2, w / 2, 0.02, i - d / 2);
  const geo = new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute(points, 3));
  return new THREE.LineSegments(geo, new THREE.LineBasicMaterial({ color }));
}
