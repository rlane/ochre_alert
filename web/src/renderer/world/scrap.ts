import type * as THREE from 'three';
import { MAX_SCRAP } from '../../bridge/abi';
import { ScrapRecord } from '../../bridge/records';
import type { LowPolyGeometrySet } from '../geometries';
import { IconIndex } from '../iconAtlas';
import { InstancedPool } from '../instancing';
import { SCRAP_COLOR } from '../palette';
import { placed } from '../transforms';
import type { WorldContext } from './frame';
import type { WorldMaterials } from './materials';

const ICON_SIZE = 0.72;

export class ScrapRenderer {
  private readonly piles: InstancedPool;
  private readonly scrap = new ScrapRecord();

  constructor(
    private readonly context: WorldContext,
    geometries: LowPolyGeometrySet,
    { neutral }: WorldMaterials
  ) {
    this.piles = new InstancedPool(geometries.scrap, neutral, MAX_SCRAP, { castShadow: true });
  }

  public get mesh(): THREE.Object3D {
    return this.piles.mesh;
  }

  public update(): void {
    const { sim, frame, icons } = this.context;
    this.piles.begin();
    const count = sim.getScrapCount();
    for (let i = 0; i < count; i++) {
      const { x, y, z, rotation, credits } = this.scrap.read(sim.views, i);
      if (!frame.isVisible(x, z) || !frame.isOnScreen(x, z)) continue;
      if (frame.showWorld) {
        const size = credits >= 250 ? 1.35 : credits >= 150 ? 1.05 : 0.72;
        this.piles.add(placed(x, y, z, rotation, size, size, size));
      }
      if (frame.showIcons) {
        icons.add(IconIndex.Scrap, x, y + 1.5, z, frame.iconScale * ICON_SIZE, SCRAP_COLOR);
      }
    }
    this.piles.mesh.visible = frame.showWorld;
    this.piles.flush();
  }
}
