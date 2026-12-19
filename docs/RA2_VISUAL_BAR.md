# Ochre Alert — Red Alert 2 Visual Bar & Reference Catalog

> **Purpose:** Establish a concrete, screenshot-backed visual quality bar from *Command & Conquer: Red Alert 2* (2000) and *Yuri's Revenge* (2001) to guide **Ochre Alert**'s upcoming major graphics pass inside our existing Three.js Instanced WebGL2 renderer (`docs/RENDERER_BENCHMARK.md`: 29 draw calls, `1.73 ms` median CPU render submit at 2,000 units — ample GPU and shader headroom for a generational visual upgrade).

---

## 1. Visual Pillar Coverage Matrix

All **10 reference screenshots** below are verified, authentic in-game *Red Alert 2* / *Yuri's Revenge* captures (visually inspected; zero menus, cutscenes, or box art) stored locally outside git at:
`/home/rlane/.gemini/antigravity-cli/brain/8669d5c3-1681-4077-951c-f981bdfde353/ra2_refs/`

| # | Reference File | Resolution | Source | Pillars Covered |
| :-: | :--- | :---: | :--- | :--- |
| **01** | `01_allied_desert_base.png` | 1366×768 *(1:1 native)* | C&C Wiki | Base & Production, Terrain/Roads |
| **02** | `02_coastal_base_dreadnought_barrage.jpg` | 1920×1080 | Steam / EA | Base & Production, Terrain/Cliffs/Water, VFX |
| **03** | `03_white_house_apocalypse_skirmish.jpg` | 1920×1080 | Steam / EA | Combined-Arms Skirmish, Temperate Forests, VFX |
| **04** | `04_urban_street_garrison_battle.jpg` | 1920×1080 | Steam / EA | Urban Streets & Garrisons, Combined-Arms Skirmish |
| **05** | `05_urban_city_blocks_allied_compound.jpg` | 1920×1080 *(1:1 native)* | CnCNet | Urban Towns/Roads/Buildings, Base Compound |
| **06** | `06_arctic_river_bridge_battle.jpg` | 1920×1080 | Steam / EA | Bridges & Water Transitions, Cliffs, Base |
| **07** | `07_kirov_airships_liberty_island.jpg` | 1920×1080 | Steam / EA | Air Combat & Shadows, Seawalls, Infantry |
| **08** | `08_carrier_hornets_soviet_refinery.jpg` | 1920×1080 | Steam / EA | Air Combat & Scale, Industrial Base, Water/Cliffs |
| **09** | `09_live_tank_push_craters_tracks.jpg` | 1000×750 *(4:3 native)* | C&C Wiki | Live Combat Readability, Tread Tracks, Craters, HUD |
| **10** | `10_late_game_scale_kirov_armada.jpg` | 1000×750 *(4:3 native)* | C&C Wiki | Late-Game Scale, Swarm Silhouettes, Damaged Buildings |

---

## 2. Curated Reference Catalog

### 01. Complete Allied Base & Desert Highway (`01_allied_desert_base.png`)
- **Local Path:** `/home/rlane/.gemini/antigravity-cli/brain/8669d5c3-1681-4077-951c-f981bdfde353/ra2_refs/01_allied_desert_base.png`
- **Source URL:** `https://static.wikia.nocookie.net/cnc_gamepedia_en/images/d/dc/CNCRA2YR_Sidebar.png/revision/latest?cb=20180801165035&format=original`
- **Depicts:** Native 1:1 unstretched *Yuri's Revenge* Allied base built along an angled two-lane asphalt highway — Construction Yard, War Factory (corrugated vaulted roof, exit ramp, side crane), Barracks, Ore Refinery with Chrono Miners harvesting gold ore, Power Plants, Air Force Command HQ, Battle Lab, and Grizzly Tanks patrolling desert dunes.
- **Visual-Bar Takeaways:**
  1. **The 75/25 Team-Color Rule:** Roughly 75% of every structure is cool brushed steel, weathered concrete, dark charcoal shadow vents, and warm yellow hazard striping; saturated cobalt blue is reserved strictly for roof trim bands, trim caps, and pennants so bases look industrial rather than plastic.
  2. **Foundation Aprons & Grounding:** Every structure sits on a dark concrete foundation pad with crisp yellow-and-black vehicle-exit bay striping, tiny perimeter drums/crates, and a sharp cast shadow angled to the right/east that glues the footprint into the sand.
  3. **High-Frequency Ground Detail:** Even open desert has subtle sand-ripple texture, elevation shading facets, scattered pebbles, cacti with crisp shadows, dark asphalt with bright dashed centerlines + solid shoulders, and sweeping brown vehicle tread marks leading out of the refinery.

### 02. Coastal Allied Base Under Dreadnought Missile Barrage (`02_coastal_base_dreadnought_barrage.jpg`)
- **Local Path:** `/home/rlane/.gemini/antigravity-cli/brain/8669d5c3-1681-4077-951c-f981bdfde353/ra2_refs/02_coastal_base_dreadnought_barrage.jpg`
- **Source URL:** `https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/2229850/ss_e46d63df85e3c001e8488d48dba44a0d9e0869b0.1920x1080.jpg?t=1779987211`
- **Depicts:** Walled Allied tropical coastal base (War Factory, Construction Yard, Barracks, Power Plant, Pillboxes, concrete apron, oil barrels) taking heavy missile fire from Soviet Dreadnoughts offshore while red V3 Launchers, Rhino Tanks, and Terror Drones push along the beach.
- **Visual-Bar Takeaways:**
  1. **Shoreline & Cliff Transitions:** Deep slate-blue ocean transitions cleanly through a narrow turquoise/pale-sand shoal edge into warm sandy beaches and lush mottled grass; sheer orange-ochre rocky cliffs feature vertical striations, dark crevice shadows, and waterfall streaks.
  2. **Readable Combat VFX Over Busy Terrain:** Bright white-yellow explosion cores ringed by saturated orange fire and soft dark smoke read instantaneously over concrete aprons; missiles carry glowing orange-yellow flame trails AND cast dark elongated ground shadows onto the water and beach below.
  3. **Base Compound Cohesion:** Concrete courtyard tiling beneath structures plus perimeter concrete walls and scattered orange barrels immediately visually separate "constructed military base" from surrounding natural grass.

### 03. White House Assault — Apocalypse Tanks vs. Fortified GIs (`03_white_house_apocalypse_skirmish.jpg`)
- **Local Path:** `/home/rlane/.gemini/antigravity-cli/brain/8669d5c3-1681-4077-951c-f981bdfde353/ra2_refs/03_white_house_apocalypse_skirmish.jpg`
- **Source URL:** `https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/2229850/ss_6486c64f4760387c6a58ffbf1a00d14e5a184f87.1920x1080.jpg?t=1779987211`
- **Depicts:** Column of Soviet Apocalypse Tanks rolling down a dark asphalt boulevard and smashing through wrought-iron fencing against Allied deployed GIs in sandbag rings and blue Prism Towers defending the White House lawn, framed by dense temperate woodlands.
- **Visual-Bar Takeaways:**
  1. **Tank Silhouette & Value Contrast:** Apocalypse Tanks are dark olive/charcoal hulls with crisp metallic highlights and bold crimson side-skirt stripes + unmistakable twin gun barrels — every hull reads sharply against both dark asphalt and green grass without needing glowing outlines.
  2. **Rich, Non-Uniform Temperate Foliage:** Forest edges pack varied dark-green, olive, and autumn-brown broadleaf trees at mixed heights with deep under-canopy shadows, avoiding identical repetitive pine cones.
  3. **Layered Explosions, Muzzle Flashes & Scars:** Deployed GIs project bright elongated yellow-orange muzzle flashes; tank hits spawn hot bright centers with rising cool-grey smoke columns and dark jagged scorch marks/craters stamped directly onto the pavement and lawn.

### 04. Urban Street Combined-Arms & Garrisoned Building Skirmish (`04_urban_street_garrison_battle.jpg`)
- **Local Path:** `/home/rlane/.gemini/antigravity-cli/brain/8669d5c3-1681-4077-951c-f981bdfde353/ra2_refs/04_urban_street_garrison_battle.jpg`
- **Source URL:** `https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/2229850/ss_ebcf7169e1f226f973924b0692daccdc4a24a23c.1920x1080.jpg?t=1779987211`
- **Depicts:** Close-quarters city battle across four-lane crosswalked avenues and a striped parking lot: Soviet Conscripts, Rhino Tank, and Flak Track clashing with Allied Grizzly Tanks, IFVs, deployed GIs, Prism Towers, and an occupied civilian corner building firing muzzle flashes directly out of its windows.
- **Visual-Bar Takeaways:**
  1. **Unmistakable Urban Street Grammar:** Crisp dark charcoal asphalt with yellow double-centerlines, white dashed lane dividers, zebra crosswalk stripes, light concrete curbs, and warm terracotta/brick sidewalks create immediate urban readability and natural movement lanes.
  2. **Garrisoned Building Feedback:** Garrisoned structures broadcast active combat with punchy orange muzzle-flash bursts directly on window facades alongside dark window-grid rhythm and subtle architectural trim.
  3. **Infantry-to-Vehicle Scale:** Infantry are deliberately stylized (~40–50% tank height) with high-contrast helmets, shoulder color accents, and dark cast shadows so individual riflemen remain clearly legible beside tanks on busy city streets.

### 05. Pixel-Crisp Native Urban Blocks & Allied Base Compound (`05_urban_city_blocks_allied_compound.jpg`)
- **Local Path:** `/home/rlane/.gemini/antigravity-cli/brain/8669d5c3-1681-4077-951c-f981bdfde353/ra2_refs/05_urban_city_blocks_allied_compound.jpg`
- **Source URL:** `https://cncnet.org/storage/images/red-alert-2-screenshot-4.jpg`
- **Depicts:** Native 1:1 pixel-crisp 1920×1080 *Red Alert 2* urban diorama showing varied multi-story civilian office towers, hospital with helipad, parking lots with civilian vehicles, street-lining trees, a walled Allied compound (Barracks, Power Plants, Battle Lab, Prism Towers), and Soviet paratroopers descending.
- **Visual-Bar Takeaways:**
  1. **Rooftop & Facade Variety:** Civilian buildings never read as bare boxes — every roof carries recessed parapets, HVAC units, skylight vents, stair penthouses, or helipad markings, while facades feature distinct warm beige, cool concrete grey, and dark olive palettes with crisp recessed window grids.
  2. **Consistent Directional Cast Shadows:** Every skyscraper, tree, wall, and turret throws a crisp, soft-edged ~45% opacity shadow in one unified direction (east/southeast), giving flat isometric terrain tremendous perceived 3D height.
  3. **Warm-vs-Cool Material Separation:** Warm red-brick plazas and terracotta sidewalks frame cool steel-and-blue military structures and dark charcoal roads, making tactical choke points pop effortlessly at mid and strategic zoom.

### 06. Arctic River Gorge & Shattered Concrete Bridge Battle (`06_arctic_river_bridge_battle.jpg`)
- **Local Path:** `/home/rlane/.gemini/antigravity-cli/brain/8669d5c3-1681-4077-951c-f981bdfde353/ra2_refs/06_arctic_river_bridge_battle.jpg`
- **Source URL:** `https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/2229850/ss_54f690ea3f60d2321a4396c667131ee6f332aeea.1920x1080.jpg?t=1779987211`
- **Depicts:** Choke-point battle over a damaged asphalt-and-concrete bridge spanning a deep blue arctic river flanked by jagged snowy cliffs; Soviet base (Construction Yard, Iron Curtain, Tesla Coils arcing across the river, barbed-wire walls, V3s) faces Allied tanks and deployed GIs holding the opposite bridgehead.
- **Visual-Bar Takeaways:**
  1. **Bridge Masonry & Approach Weight:** Bridges read as heavy civil engineering — thick beveled concrete decks with road lane markings, deep vertical stone/concrete abutment walls plunging into dark water, subtle grime/scorch weathering, and ragged battle craters embedded in the deck.
  2. **Water-to-Land Value Contrast:** Deep navy-blue river water sits dramatically darker than bright shoreline banks and snow/ice edges, giving rivers an unmistakable silhouette even from far zoom.
  3. **Dramatic Cliff Shading:** Steep rock walls combine dark slate shadow faces with bright snow-capped ledges so impassable elevation drops never blend into passable terrain.

### 07. Kirov Airship Raid on Liberty Island (`07_kirov_airships_liberty_island.jpg`)
- **Local Path:** `/home/rlane/.gemini/antigravity-cli/brain/8669d5c3-1681-4077-951c-f981bdfde353/ra2_refs/07_kirov_airships_liberty_island.jpg`
- **Source URL:** `https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/2229850/ss_6989970b179d823c0e8a837629fedbeb373c2901.1920x1080.jpg?t=1779987211`
- **Depicts:** Six Soviet Kirov Airships dropping bombs over Liberty Island while Allied green Patriot Missile batteries and deployed GIs in sandbag rings return AA fire beside a stepped stone seawall and the Statue of Liberty.
- **Visual-Bar Takeaways:**
  1. **True Silhouette Aircraft Shadows:** Airborne units cast exact silhouette shadows (not generic circles) offset consistently below and to the side onto both rippled dark water and sunlit grass — instantly conveying altitude and ground footprint for targeting.
  2. **Specular Metallic Highlights on Units:** Kirov envelopes show strong top-left bright gold/yellow specular banding transitioning down into dark underside shading, plus crisp red team-color tail fins and nose shark-mouth markings.
  3. **Layered Masonry & Terrain Crispness:** The angled stone seawall has crisp top concrete coping, weathered horizontal stonework courses, dark water-line moss staining at the base, and vibrant mottled green grass directly behind it.

### 08. Carrier Hornet Air Strike on Arctic Soviet Refinery (`08_carrier_hornets_soviet_refinery.jpg`)
- **Local Path:** `/home/rlane/.gemini/antigravity-cli/brain/8669d5c3-1681-4077-951c-f981bdfde353/ra2_refs/08_carrier_hornets_soviet_refinery.jpg`
- **Source URL:** `https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/2229850/ss_e6f7543bfce5fa186216daef9b6c73adea4af5e1.1920x1080.jpg?t=1779987211`
- **Depicts:** Allied Aircraft Carriers launching a dense wave of Hornet strike jets over dark blue ocean (with Typhoon subs beneath) toward a Soviet coastal base featuring an Ore Refinery with twin smoking chimneys, War Miner in a gold ore field, Construction Yard, and Barracks.
- **Visual-Bar Takeaways:**
  1. **Air-Swarm Spatial Legibility:** Fourteen tiny aircraft remain completely readable over water because each pairs a crisp bright wing highlight + saturated green team stripes with a high-contrast dark plane-shaped shadow directly beneath on the sea surface, plus thin white contrails and smoky yellow-tipped missile arcs.
  2. **Living Industrial Structures:** The Soviet Ore Refinery looks alive through dark billowing smoke rising from twin blackened smokestacks, gleaming steel silos, deep red team-colored side vents, and a bright gold ore-dumping pit contrasting sharply against white snow.
  3. **Readable Resource Fields:** Gold ore clusters sparkle as distinct high-contrast granular nuggets scattered over textured ground — unmistakably legible from any zoom level.

### 09. Live Tank Push — Tread Tracks, Blast Craters & Tactical Feedback (`09_live_tank_push_craters_tracks.jpg`)
- **Local Path:** `/home/rlane/.gemini/antigravity-cli/brain/8669d5c3-1681-4077-951c-f981bdfde353/ra2_refs/09_live_tank_push_craters_tracks.jpg`
- **Source URL:** `https://static.wikia.nocookie.net/cnc_gamepedia_en/images/9/98/SCRN0005.jpg/revision/latest?cb=20180801164811&format=original`
- **Depicts:** Authentic unstretched 4:3 live skirmish capture showing a control-group `[3]` squad of veteran Soviet Apocalypse Tanks advancing across snow to destroy Allied Power Plants and a War Factory, complete with curving tread tracks, varied crater sizes, active explosions, and live tactical bars/order lines.
- **Visual-Bar Takeaways:**
  1. **Multi-Scale Persistent Battle Scars:** Ground craters vary organically between small black scorch pockmarks and wide recessed dirt-rimmed blast bowls (exposing brown subsoil beneath snow/grass), telling the visual history of a battle without obscuring unit silhouettes.
  2. **Tactile Vehicle Grounding:** Sweeping dark-brown tank tread trails curving across open terrain immediately connect moving armor to the world surface.
  3. **Ultra-Compact Tactical Overlays:** Crisp thin green/yellow health bars, tiny `[3]` control-group chips, and thin 1 px red/green attack/move lines convey full combat state without turning the battlefield into UI soup.

### 10. Late-Game Army Scale & Scorched Urban Damage States (`10_late_game_scale_kirov_armada.jpg`)
- **Local Path:** `/home/rlane/.gemini/antigravity-cli/brain/8669d5c3-1681-4077-951c-f981bdfde353/ra2_refs/10_late_game_scale_kirov_armada.jpg`
- **Source URL:** `https://static.wikia.nocookie.net/cnc_gamepedia_en/images/8/85/SCRN0002.jpg/revision/latest?cb=20180801164540&format=original`
- **Depicts:** Authentic unstretched 4:3 late-game mass assault — dozens of Soviet Kirov Airships, a dense Apocalypse Tank division, and Conscript squads converging on a burning, heavily scorched Moscow landmark surrounded by brick walls, trees, and cratered avenues.
- **Visual-Bar Takeaways:**
  1. **Building Damage Storytelling:** Heavily damaged structures show dramatic black charring, blasted roofs, broken windows, and live flickering orange fire/smoke plumes well before collapsing into rubble — giving instant visual HP feedback without even glancing at health bars.
  2. **Swarm Readability Through Value Separation:** Even with 40+ overlapping Kirovs and 20+ tanks on screen, individual hulls stay distinguishable because every unit has dark shaded undersides, crisp specular top highlights, and concentrated red team accents separating neighbor from neighbor.
  3. **Ground-to-Unit Value Balance:** Muted, slightly desaturated terrain (~35–55% value/saturation) lets higher-contrast units, warm explosions, and bold team trim pop effortlessly at large battle scale.

---

## 3. Visual Bar Checklist — Ochre Alert Current State vs. RA2 Target Bar

Grounded directly in Ochre Alert's current renderer (`web/src/renderer/sceneRenderer.ts`, `terrainMesh.ts`, `geometries.ts`, `palette.ts`, `vfxLayer.ts`):

| Visual Pillar | Ochre Alert Today (Current Renderer) | RA2 Visual Bar Target | Concrete Graphics Pass Action |
| :--- | :--- | :--- | :--- |
| **1. Cast Shadows & Grounding** | `shadowMap` disabled; `terrainMesh.receiveShadow = false`. **Only** helicopters have a circular `heliShadowMesh`. Buildings, tanks, infantry, and trees cast **zero** ground shadows, creating a "floating" look. | Every building, tank, infantryman, tree, wall, and aircraft casts a crisp, unified directional shadow (~40–50% dark opacity angled SE/E) plus tight base contact AO. Aircraft cast silhouette-matched shadows. | Enable cascaded/tight orthographic directional `PCFShadowMap` around camera frustum (or instanced projected ground-shadow meshes for units/trees/buildings) + darken bottom vertex ring of every structure/unit for baked contact AO. Replace helicopter circle shadow with a fuselage+rotor silhouette shadow. |
| **2. Ground & Terrain Texture** | `terrainMesh.ts` renders flat per-tile solid colors (`0x5d9444` grass, `0x545d68` road) with only `±0.016` checkerboard lightness and a 5% edge blend — zero surface grain, grass tufts, road lines, or concrete base pads. | Crisp high-frequency micro-textured ground: mottled grass blades/tufts, subtle dirt wear, dark charcoal asphalt with crisp yellow/white lane markings + crosswalks + concrete curbs, and paved concrete courtyards under bases. | Upgrade `terrainMat.onBeforeCompile` fragment shader (0 extra draw calls!) with deterministic world-space procedural micro-noise/tuft grain on grass, rock striations on steep cliff normals, asphalt grain + dashed lane markings + curbs on `TerrainKind.Road`, and subtle concrete apron slabs stamped beneath buildings. |
| **3. Water, Cliffs & Bridges** | Water is a flat uniform `0x1e86c4` `MeshPhongMaterial` plane; shorelines are single-tile flat `0x8a8168` tan cells; bridge decks are bare `0x86919f` checkered quads without lane markings or abutment stone detail. | Deep dark-blue rippled water with animated subtle wave sheen + bright shoal/foam shoreline rim; steep rocky cliff faces with striated dark crevices; heavy masonry bridge abutments + continuous road markings across decks. | Add custom water shader (deep navy center, turquoise shoal & crisp animated foam edge where water depth approaches shore, subtle scrolling wave normals). Add stone-course vertical shading on bridge walls + dark asphalt/lane lines on bridge decks + road-to-bridge threshold strips. |
| **4. Team Color & Material Contrast (75/25 Rule)** | `unitMat = MeshLambertMaterial({ vertexColors: true })` multiplied globally by `instanceColor` tints the **entire** hull/building toward team hue (making units read like monochromatic colored toys without metallic sheen). | **70–80% neutral industrial materials** (gunmetal steel, dark charcoal treads/vents, weathered concrete, hazard yellow) + **20–30% saturated team-color trim** (turret/hull stripes, shoulder pads, roof crests, flags) + crisp metallic specular highlights. | Add a per-vertex `aTeamMask` attribute (or encode team-mask in vertex alpha / secondary attribute) in `geometries.ts` + custom `onBeforeCompile` shader on `MeshStandardMaterial` / `MeshPhongMaterial` so `instanceColor` ONLY tints masked trim faces! Give steel/canopies crisp specular rim highlights and keep treads/barrels/concrete 100% neutral industrial grey. |
| **5. Buildings & Base Props** | Barracks, War Factory, and Helipad are clean low-poly silhouettes (`geometries.ts`), but lack perimeter concrete aprons, yellow-black hazard striping on vehicle bays, industrial props (vents/barrels/crates/cranes), and visual damage states. | Chunky industrial compounds on dark concrete pads with hazard-striped vehicle ramps, animated/smoking refinery & factory chimneys, small barrels/sandbags, and unmistakable scorched/burning damaged states below 50% HP. | Enrich `barracks`, `factory`, and `helipad` geometries with recessed concrete aprons, alternating yellow-black hazard bars, roof vents/pipes, and subtle side props (still 1 merged `BufferGeometry` per kind = **0 extra draw calls**). Add rising dark chimney smoke on active factories and black-scorch/fire damage visuals on `<50% HP` buildings. |
| **6. Urban Towns & Forests** | Civilian buildings have basic window bands and roofs; all trees are identical 2-cone pine trees (`geometries.ts:328`), creating visual repetition. | Diverse urban blocks (recessed parapets, rooftop HVAC/skylights, varied warm stucco/brick/cool concrete facades, terracotta/brick plazas) and mixed-height multi-tone forest clusters with broadleaf & pine silhouettes and under-canopy shadow. | Add 2–3 richer civilian facade/roof trims + warm terracotta/brick urban plaza tiles around towns; upgrade instanced foliage to richer multi-clustered dark/mid/warm-green crowns with randomized yaw/scale/tint variation and cast ground shadows. |
| **7. Explosions, Smoke & Battle Scars** | Flat low-poly spheres/cylinders for craters (`0x2a2723` flat disc) and explosions; no vehicle tread tracks; limited visual contrast between bright core fire and dark billowy charcoal smoke. | Punchy 3-layer explosions (white-hot flash core → bright orange fireball → billowing dark-grey charcoal smoke plume), organic multi-scale craters exposing brown subsoil + black scorch rings, bright directional muzzle flashes, and subtle fading tread marks. | Upgrade `vfxLayer.ts` explosions to layered bright-core + dark-smoke bursts with brief ground-light flash; upgrade `scorchCrater` to a multi-ring dirt-rim + charred-pit textured quad decal with random scale/rotation; add subtle fading tread/scorch decals and persistent fire/smoke emitters on burning buildings. |

---

## 4. Recommended Implementation Order (Preserving `<40` Draw-Call Budget)

To capture **~80% of *Red Alert 2*'s visual punch** while keeping Ochre Alert locked at 60+ FPS with 2,000 units:

1. **P0 — Shadows + Team-Color Masking + Specular Lighting (Highest Impact, ~0–2 extra draw calls):**
   - Enable tight camera-following directional shadows (`PCFSoftShadowMap` or `PCFShadowMap`, `2048×2048` frustum snapped to texels to prevent shadow shimmer) so **every building, tank, infantryman, tree, and helicopter** casts crisp unified SE shadows onto terrain and bridges.
   - Add per-vertex `teamMask` shader support on `unitMat` so `instanceColor` paints only the 20–30% trim surfaces while keeping 75% of hulls, concrete foundations, treads, barrels, and vents authentic neutral steel/charcoal/concrete with subtle Phong/Standard specular highlights.
2. **P0 — Procedural Terrain, Road & Water Shader Pass (0 extra draw calls):**
   - Enhance `terrainMesh.ts`'s `onBeforeCompile` shader with crisp world-space micro-texture grain (mottled grass, striated rock cliffs, asphalt grain + dashed road lines + crosswalk/curb edges, urban concrete/brick plazas) and replace flat water with a deep-navy-to-turquoise shoal/shoreline-foam animated water shader.
3. **P1 — Hero Architecture, Civilian Detail & Mixed Foliage (0 extra draw calls):**
   - Upgrade `geometries.ts` meshes for Barracks, War Factory (concrete apron, yellow-black hazard ramp, crane/pipes, vents), Helipad, Civilian Buildings (rooftop HVAC, cornice/window depth), Bridges (masonry courses + deck road stripes), and richer multi-tone trees with per-instance color/scale variation.
4. **P1 — Layered RA2 Combat VFX, Building Damage States & Textured Craters (~2–4 extra draw calls):**
   - Upgrade explosions to hot yellow-white core + orange fire + dark billowing charcoal smoke, add textured ragged dirt/ash craters, add smoking factory stacks and burning/charred `<50% HP` building states, and give helicopters a true silhouette-shaped ground shadow.
