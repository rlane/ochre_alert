import { expect, it } from 'vitest';
import { BuildingFlags, BuildingKind } from '../../bridge/abi';
import { BuildingRecord } from '../../bridge/records';
import { BuildingWatch, type WatchedBuilding } from './buildingWatch';

function building(id: number, flags = BuildingFlags.Alive): BuildingRecord {
  return Object.assign(new BuildingRecord(), { id, flags, kind: BuildingKind.Factory, x: id });
}

function takeFallen(watch: BuildingWatch, frame: number): WatchedBuilding[] {
  const fallen: WatchedBuilding[] = [];
  watch.takeFallen(frame, (b) => fallen.push({ ...b }));
  return fallen;
}

it('reports a building once when it is gone', () => {
  const watch = new BuildingWatch();
  watch.see(building(1), true, 1);
  watch.see(building(2), false, 1);
  expect(takeFallen(watch, 1)).toEqual([]);

  watch.see(building(2), false, 2);
  expect(takeFallen(watch, 2)).toMatchObject([{ x: 1, wasVisible: true }]);
  expect(takeFallen(watch, 2)).toEqual([]);
});

it('reports a building that became a ruin, with whether that is in view', () => {
  const watch = new BuildingWatch();
  watch.see(building(1), false, 1);
  watch.see(building(1, BuildingFlags.Ruined), true, 2);
  expect(takeFallen(watch, 2)).toMatchObject([{ x: 1, wasVisible: true }]);
  expect(watch.see(building(1, BuildingFlags.Ruined), true, 3)).toBeUndefined();
});

it('reports nothing for buildings that were forgotten', () => {
  const watch = new BuildingWatch();
  watch.see(building(1), true, 1);
  watch.forget();
  expect(takeFallen(watch, 2)).toEqual([]);
});
