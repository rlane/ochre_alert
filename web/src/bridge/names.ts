import { BuildingKind, UnitKind } from './abi';

export const UNIT_NAMES: Record<UnitKind, string> = {
  [UnitKind.Engineer]: 'Engineer',
  [UnitKind.Infantry]: 'Infantry',
  [UnitKind.Tank]: 'Tank',
  [UnitKind.Helicopter]: 'Helicopter',
};

export const BUILDING_NAMES: Record<BuildingKind, string> = {
  [BuildingKind.Barracks]: 'Barracks',
  [BuildingKind.Factory]: 'Factory',
  [BuildingKind.Helipad]: 'Helipad',
  [BuildingKind.CivilianSmall]: 'Civilian House',
  [BuildingKind.CivilianLarge]: 'Civilian Block',
  [BuildingKind.OilDerrick]: 'Oil Derrick',
  [BuildingKind.CivilianBlock]: 'Apartment Block',
  [BuildingKind.CivilianTower]: 'Office Tower',
  [BuildingKind.Bridge]: 'Bridge',
};
