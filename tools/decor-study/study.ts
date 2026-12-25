// Draws the decoration designs as they would look in the game: same models, lights, tone mapping
// and camera angle. Used by the review page and by the image sheets.
import * as THREE from 'three';
import { DESERT_BIOME, SNOW_BIOME, TEMPERATE_BIOME, type BiomePalette } from '../../web/src/renderer/biomes';
import { UNIT_SIZE_SCALE } from '../../web/src/bridge/generated/balance';
import { createLowPolyGeometries } from '../../web/src/renderer/geometries';
import { buildDecor, DECOR, type DecorBiome, type DecorDesign, type DecorModel } from '../../web/src/renderer/decor/designs';
import { flatten, PATCH_MATERIAL, PatchMesh } from '../../web/src/renderer/decor/patchMesh';
import { NOTES } from './notes';

const LOOKS: Record<DecorBiome, { palette: BiomePalette; ground: number }> = {
  alpine: { palette: SNOW_BIOME, ground: 0xc3cfdf },
  farmland: { palette: TEMPERATE_BIOME, ground: 0x6f9448 },
  desert: { palette: DESERT_BIOME, ground: 0xcfaa73 },
};
const TEAM_COLOR = new THREE.Color(0x2f7fe0);
/** Towards the sun and towards the camera, as in `lighting.ts` and `camera.ts`. */
const SUN = new THREE.Vector3(-64, 96, -42).normalize();
const VIEW = new THREE.Vector3(1, Math.SQRT2 * 0.82, 1).normalize();

export { DECOR, NOTES };

export class Study {
  private readonly renderer: THREE.WebGLRenderer;
  private readonly solid = new THREE.MeshLambertMaterial({ vertexColors: true });
  private readonly models = new Map<string, DecorModel>();
  private readonly tank: THREE.BufferGeometry[];

  constructor() {
    this.renderer = new THREE.WebGLRenderer({ antialias: true, preserveDrawingBuffer: true });
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 1.08;
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFShadowMap;
    const set = createLowPolyGeometries();
    this.tank = [set.tankHull, set.tankTurret].map((geo) => paint(geo.clone()));
  }

  public triangles(biome: DecorBiome, design: DecorDesign): number {
    const { solid, patches } = this.model(biome, design);
    return (solid ? solid.attributes.position.count / 3 : 0) + patches.reduce((n, p) => n + p.corners.length / 3, 0);
  }

  /** One design with a tank behind it for scale. `span` is the width in tiles. */
  public card(target: HTMLCanvasElement, biome: DecorBiome, design: DecorDesign, span: number, turn = 0): void {
    const { palette, ground } = LOOKS[biome];
    const { light } = palette;
    const scene = new THREE.Scene();
    scene.background = new THREE.Color(ground);
    scene.add(new THREE.HemisphereLight(light.skyColor, light.groundBounce, light.skyIntensity));
    const sun = new THREE.DirectionalLight(light.sunColor, light.sunIntensity);
    sun.castShadow = true;
    sun.shadow.bias = -0.00005;
    sun.shadow.normalBias = 0.03;
    const fill = new THREE.DirectionalLight(light.fillColor, light.fillIntensity);
    fill.position.set(110, 82, 105);
    const floor = new THREE.Mesh(new THREE.PlaneGeometry(200, 200), new THREE.MeshLambertMaterial({ color: ground }));
    floor.rotation.x = -Math.PI / 2;
    floor.receiveShadow = true;
    const spin = new THREE.Group();
    spin.rotation.y = turn;
    scene.add(sun, sun.target, fill, floor, spin);

    const { solid, patches } = this.model(biome, design);
    if (solid) spin.add(this.mesh(solid));
    const flat = new PatchMesh(() => 0);
    flat.add(flatten(patches), 0, 0, 0, 1);
    const cover = flat.build(new THREE.MeshLambertMaterial(PATCH_MATERIAL));
    if (cover) spin.add(cover);
    // In the upper right corner of the picture, whichever way the design is turned
    const tank = new THREE.Group();
    tank.add(...this.tank.map((geo) => this.mesh(geo)));
    tank.scale.setScalar(UNIT_SIZE_SCALE);
    tank.position.set(span * 0.03, 0, -span * 0.4);
    tank.rotation.y = 0.5;
    scene.add(tank);

    const { width, height } = target;
    const [hw, hh] = [span / 2, (span / 2) * (height / width)];
    const look = new THREE.Vector3(0, Math.min(0.9, (solid?.boundingBox?.max.y ?? 0) * 0.4), 0);
    const camera = new THREE.OrthographicCamera(-hw, hw, hh, -hh, 1, 400);
    camera.position.copy(look).addScaledVector(VIEW, 150);
    camera.lookAt(look);
    const reach = span + 2;
    sun.position.copy(look).addScaledVector(SUN, 150);
    sun.target.position.copy(look);
    sun.shadow.mapSize.setScalar(2048);
    Object.assign(sun.shadow.camera, { left: -reach, right: reach, top: reach, bottom: -reach, near: 1, far: 400 });
    this.renderer.setSize(width, height, false);
    this.renderer.render(scene, camera);
    target.getContext('2d')!.drawImage(this.renderer.domElement, 0, 0);
    sun.shadow.map?.dispose();
    for (const mesh of [floor, ...(cover ? [cover] : [])]) {
      mesh.geometry.dispose();
      (mesh.material as THREE.Material).dispose();
    }
  }

  private model(biome: DecorBiome, design: DecorDesign): DecorModel {
    let model = this.models.get(design.id);
    if (!model) {
      model = buildDecor(design, LOOKS[biome].palette);
      model.solid?.computeBoundingBox();
      this.models.set(design.id, model);
    }
    return model;
  }

  private mesh(geo: THREE.BufferGeometry): THREE.Mesh {
    const mesh = new THREE.Mesh(geo, this.solid);
    mesh.castShadow = mesh.receiveShadow = true;
    return mesh;
  }
}

/** Bakes the team colour into a unit, so that it can use the material of the designs. */
function paint(geo: THREE.BufferGeometry): THREE.BufferGeometry {
  const { color, aTeamMask } = geo.attributes;
  for (let i = 0; i < color.count; i++) {
    const c = new THREE.Color().fromBufferAttribute(color as THREE.BufferAttribute, i);
    c.lerp(c.clone().multiply(TEAM_COLOR), aTeamMask.getX(i));
    (color as THREE.BufferAttribute).setXYZ(i, c.r, c.g, c.b);
  }
  return geo;
}
