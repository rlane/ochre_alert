// What the review page says about each design.
export interface DecorNote {
  /** Real-life size of its main parts, as drawn. */
  size: string;
  note: string;
  /** Where it is put. */
  where: string;
  /** What happens when a tank drives over it. */
  crushed: string;
}

export const NOTES: Record<string, DecorNote> = {
  // alpine
  'frozen-pond': {
    size: 'Pond 130 ft across, boulders 7 ft',
    note: 'Pale blue ice in a rim of snow, with cracks and skate marks',
    where: 'Open snow',
    crushed: 'Nothing changes',
  },
  'frozen-pond-b': {
    size: 'Tarn 170 ft long, boulders 8 ft',
    note: 'Elongated kidney-shaped ice tarn with a drifting snow tongue and curved fissures',
    where: 'Open snow',
    crushed: 'Nothing changes',
  },
  'frozen-pond-c': {
    size: 'Pool 115 ft across, reeds 3 ft',
    note: 'Compact round alpine ice pool with a deep center, radial star cracks, and shore reeds',
    where: 'Open snow',
    crushed: 'Reeds go flat',
  },
  'thawed-meadow': {
    size: 'Patch 270 ft long, grass 3 ft high',
    note: 'The wind has blown the snow off: brown turf, straw-coloured grass and a few stones',
    where: 'Any open snow, also below the first trees of a forest',
    crushed: 'Grass goes flat',
  },
  'thawed-meadow-b': {
    size: 'Strip 280 ft long, grass 3 ft high',
    note: 'Narrow wind-scoured strip of exposed brown turf, golden straw, and scattered alpine scree',
    where: 'Any open snow, also below the first trees of a forest',
    crushed: 'Grass goes flat',
  },
  'thawed-meadow-c': {
    size: 'Two clearings 240 ft across',
    note: 'Twin mossy-brown thawed lobes separated by a tongue of snow, with boulders and tufts',
    where: 'Any open snow, also below the first trees of a forest',
    crushed: 'Grass goes flat',
  },
  'log-pile': {
    size: 'Logs 18 ft long and 2 ft thick, stacks 8 ft high',
    note: 'Two stacks of felled trunks beside a loading place, capped with snow',
    where: 'Beside forests',
    crushed: 'Goes flat',
  },
  'stumps': {
    size: 'Stumps 3 ft across and 2 ft high',
    note: 'A dozen fresh stumps with pale cuts, wood chips and a few trunks still lying there',
    where: 'Beside forests, so that lanes look cut',
    crushed: 'Pressed into the snow',
  },
  'fallen-pine': {
    size: 'Tree 80 ft long, trunk 3 ft thick',
    note: 'Uprooted by a storm: snowy crown and an upturned plate of roots',
    where: 'Beside forests',
    crushed: 'Goes flat',
  },
  'rail-fence': {
    size: '5 ft high, a post every 9 ft, 100 ft long',
    note: 'Pasture rails that sink into drifts, with a gap where the rails fell',
    where: 'Along dirt roads in runs of one to four, and around houses',
    crushed: 'Goes flat where the tank drove',
  },
  'sledge': {
    size: 'Sledge 11 ft long',
    note: 'Horse-drawn sledge with red runners and a load of logs, and its tracks behind it',
    where: 'Beside farms, cabins and chalets, and along brick streets',
    crushed: 'Goes flat',
  },
  'skis': {
    size: 'Skis 7 ft long, racks 22 ft long',
    note: 'Two wooden racks with twenty pairs of skis in bright colours',
    where: 'Beside ski hire huts, cable car stations and ski hotels, and at round squares',
    crushed: 'Goes flat',
  },
  'trail-sign': {
    size: '11 ft high',
    note: 'Yellow Swiss hiking arrows on a pole, one with a red tip',
    where: 'Where dirt roads fork, one at each fork',
    crushed: 'Goes flat',
  },
  'lantern': {
    size: '15 ft high',
    note: 'Cast-iron street lamp with a wreath and warm light that pools on the snow',
    where: 'Along brick streets, one about every 5 tiles, on alternate sides',
    crushed: 'Goes flat',
  },
  'snow-fort': {
    size: 'Forts 20 ft wide with walls 5 ft high',
    note: 'Two forts of snow blocks that face each other, with flags and heaps of snowballs between trampled paths',
    where: 'Village yards, five on a map at most',
    crushed: 'Pressed flat',
  },
  // farmland
  'wildflowers': {
    size: 'Meadow 270 ft long; each fleck is a clump of flowers 2 to 3 ft wide',
    note: 'Drifts of poppies, daisies, cornflowers and buttercups in longer, darker grass',
    where: 'Open grass, in loose groups with wide gaps between them',
    crushed: 'Goes flat',
  },
  'wildflowers-b': {
    size: 'Swale 275 ft long, 145 ft wide',
    note: 'Elongated curving swale dominated by golden buttercups and white daisies',
    where: 'Open grass, in loose groups with wide gaps between them',
    crushed: 'Goes flat',
  },
  'wildflowers-c': {
    size: 'Glade 230 ft across',
    note: 'Twin-lobed emerald glade dotted with vivid poppies, cornflowers, and daisies',
    where: 'Open grass, in loose groups with wide gaps between them',
    crushed: 'Goes flat',
  },
  'long-grass': {
    size: 'Grass 4 to 5 ft high',
    note: 'Unmown tussocks from olive to straw',
    where: 'Any open grass, much denser near fields and ponds',
    crushed: 'Goes flat',
  },
  'mud-puddle': {
    size: 'Puddles 10 to 25 ft long',
    note: 'Churned brown earth with shallow puddles and wheel marks',
    where: 'Beside dirt roads and barns',
    crushed: 'Nothing changes',
  },
  'tractor-ruts': {
    size: 'Wheels 7 ft apart, tracks 220 ft long',
    note: 'A pair of worn wheel tracks with a grassy middle, and a fainter second pair',
    where: 'From a dirt road to the field beside it',
    crushed: 'Nothing changes',
  },
  'round-bales': {
    size: 'Bales 6 ft across',
    note: 'A mown strip with a dozen rolled bales left where the baler dropped them',
    where: 'Beside grain fields, in line with their rows',
    crushed: 'Goes flat',
  },
  'bale-stack': {
    size: 'Bales 8×4×4 ft, stack 45 ft long and 12 ft high',
    note: 'Big square bales stacked three high, half under an olive tarpaulin',
    where: 'Beside barns, stables and dairies, and at the corners of fields',
    crushed: 'Goes flat',
  },
  'split-fence': {
    size: '5 ft high, rails 10 ft long, 110 ft in all',
    note: 'Zigzag of grey rails with one broken panel and grass at its foot',
    where: 'Along dirt roads and the edges of fields, in runs of one to four',
    crushed: 'Goes flat where the tank drove',
  },
  'sprinkler': {
    size: 'Wheels 6 ft across, pipe 135 ft long',
    note: 'Irrigation pipe carried on spoked steel wheels, with damp green grass below it',
    where: 'Open meadows and beside fields, in line with their rows',
    crushed: 'Goes flat where the tank drove',
  },
  'pumpkins': {
    size: 'Field 90 ft long, pumpkins 4 to 6 ft across, larger than life so that they can be seen',
    note: 'Tilled strip with rows of bright pumpkins between their vines',
    where: 'Beside farmhouses and farm stands',
    crushed: 'Goes flat',
  },
  'beehives': {
    size: 'Hives 2½ ft wide and 5 ft high',
    note: 'Fourteen wooden hives in faded pastels, set out in two rows',
    where: 'Beside woods',
    crushed: 'Goes flat',
  },
  'scarecrow': {
    size: '10 ft high on its pole, about as tall as the game’s soldiers',
    note: 'Straw hat, patched brown coat, and a crow that is not scared',
    where: 'Beside fields; the snowman of this map',
    crushed: 'Goes flat',
  },
  'swing-oak': {
    size: 'Tree 75 ft high with a trunk 5 ft thick, tyre 3 ft',
    note: 'Broad old tree in a ring of worn earth, with a tyre swing',
    where: 'Open meadows and farmyards, seven on a map at most',
    crushed: 'Falls over in the direction of the tank',
  },
  // desert
  'sand-drift': {
    size: 'Dunes 60 to 130 ft long, 3 ft high',
    note: 'Low crescents of blown sand, a little lighter than the ground, shaded behind',
    where: 'Open sand, roadsides and beside houses; all point about the same way',
    crushed: 'Nothing changes',
  },
  'sand-drift-b': {
    size: 'Ridge 145 ft long',
    note: 'Sweeping S-curved sand ridge flanked by smaller parallel wind-ripple ribs',
    where: 'Open sand, roadsides and beside houses; all aligned with the wind',
    crushed: 'Nothing changes',
  },
  'sand-drift-c': {
    size: 'Two dunes 135 ft across',
    note: 'Staggered twin barchan crescents over a pale wind-blown sand apron with lee scrub',
    where: 'Open sand, roadsides and beside houses; all point about the same way',
    crushed: 'Scrub goes flat',
  },
  'clay-pan': {
    size: 'Pan 115 ft long, plates 7 ft wide',
    note: 'Dried-up pool: pale clay split into plates by dark cracks',
    where: 'Any open sand',
    crushed: 'Nothing changes',
  },
  'clay-pan-b': {
    size: 'Flat 165 ft long, plates 9 ft wide',
    note: 'Long sun-bleached alkali strip with coarse polygonal mud plates and rim pebbles',
    where: 'Any open sand',
    crushed: 'Nothing changes',
  },
  'clay-pan-c': {
    size: 'Two pools 125 ft across',
    note: 'Twin overlapping baked mud pools with fine dense crack networks',
    where: 'Any open sand',
    crushed: 'Nothing changes',
  },
  'gravel': {
    size: 'Stones 1 to 5 ft',
    note: 'Darker gravel pan with scattered stones and dry tufts',
    where: 'Open sand, roadsides and beside houses',
    crushed: 'Nothing changes',
  },
  'gravel-b': {
    size: 'Strip 155 ft long, boulders up to 12 ft',
    note: 'Elongated desert pavement anchored by low limestone boulders and dry tufts',
    where: 'Open sand, roadsides and beside houses',
    crushed: 'Tufts go flat',
  },
  'gravel-c': {
    size: 'Patch 110 ft across, boulders up to 14 ft',
    note: 'Twin-lobed rocky scree with angular boulder clusters and sparse desert scrub',
    where: 'Open sand, roadsides and beside houses',
    crushed: 'Scrub goes flat',
  },
  'prickly-pear': {
    size: 'Up to 13 ft high',
    note: 'Thicket of green pads with red and yellow fruit, common around the Mediterranean',
    where: 'Yards, roadsides and open sand',
    crushed: 'Goes flat',
  },
  'sandstone': {
    size: 'Outcrop 45 ft wide and 20 ft high',
    note: 'Wind-carved slabs in bands of orange and cream',
    where: 'Open sand and the foot of hills',
    crushed: 'Goes flat',
  },
  'clay-jars': {
    size: 'Jars 2 to 4 ft high',
    note: 'Thirty clay jars set out to dry in rows on woven mats',
    where: 'Beside old town houses and the souk',
    crushed: 'Goes flat',
  },
  'dry-wash': {
    size: 'Bed 10 to 15 ft wide and 200 ft long',
    note: 'Pale gravel where water runs once a year, with darker banks and a few green bushes',
    where: 'Open sand and beside roads',
    crushed: 'Nothing changes',
  },
  'rubble': {
    size: 'Heap 35 ft across, wall 13 ft high',
    note: 'What is left of a small house: broken concrete, bent steel bars and a piece of tiled wall',
    where: 'Beside unfinished houses and derricks, and on empty lots',
    crushed: 'Pressed lower',
  },
  'acacia': {
    size: '40 ft high, crown 50 ft wide',
    note: 'Leaning forked trunk under thin layers of leaves; a second shape beside the palms',
    where: 'Open sand, roadsides and yards',
    crushed: 'Falls over in the direction of the tank',
  },
  'melon-cart': {
    size: 'Carts 8 ft long, parasols 11 ft high',
    note: 'Six barrows heaped with melons under striped parasols; the snowmen of this map',
    where: 'Beside souks and shops, at squares and at street corners, twelve on a map at most',
    crushed: 'Goes flat',
  },
  'ruins': {
    size: 'Columns 32 ft high and 3½ ft thick',
    note: 'Roman street: paving, a row of columns with part of the lintel, and fallen drums',
    where: 'Large empty lots, two on a map at most',
    crushed: 'Columns that the tank hits go flat',
  },
};
