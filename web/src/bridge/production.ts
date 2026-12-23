import { BUILDING_PRODUCES, BuildingKind, UnitKind } from './abi';

/** Order of the unit buttons in the command bar. */
const PRODUCTION_BUTTON_ORDER: readonly UnitKind[] = [
  UnitKind.Infantry,
  UnitKind.Engineer,
  UnitKind.Tank,
  UnitKind.Helicopter,
];

/** Order in which the buttons of several selected buildings follow each other. */
const PRODUCTION_BUILDINGS: readonly BuildingKind[] = [
  BuildingKind.Barracks,
  BuildingKind.Factory,
  BuildingKind.Helipad,
];

export interface ProductionQueueItem {
  unitKind: UnitKind;
  progress: number; // 0..1
}

export function isProductionBuilding(kind: BuildingKind): boolean {
  return PRODUCTION_BUILDINGS.includes(kind);
}

export function buildingCanProduceUnit(building: BuildingKind, unit: UnitKind): boolean {
  return BUILDING_PRODUCES[building]?.includes(unit) ?? false;
}

export function getBuildingProductionOptions(kind: BuildingKind): readonly UnitKind[] {
  return PRODUCTION_BUTTON_ORDER.filter((unit) => buildingCanProduceUnit(kind, unit));
}

export function getMultiBuildingProductionOptions(kinds: readonly BuildingKind[]): UnitKind[] {
  const options = PRODUCTION_BUILDINGS.filter((kind) => kinds.includes(kind)).flatMap((kind) =>
    getBuildingProductionOptions(kind)
  );
  return [...new Set(options)];
}
