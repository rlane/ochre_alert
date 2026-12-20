# Competitive Model League — Round 5 (`mode=1v1`, `suite=mini`)

## Standings (Anchored at `baseline_v0 = 1000.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `opus_med` | **1904.6** | 77.8% | 40-10-6 | 89.2 / 120.0 | 0 | 417.5s | 396 cr | 33.8 |
| **#2** | `sonnet_high` | **1876.0** | 74.5% | 37-10-9 | 56.2 / 120.0 | 0 | 281.1s | 763 cr | 38.9 |
| **#3** | `carbon_med` | **1848.3** | 71.9% | 38-14-4 | 61.2 / 120.0 | 0 | 260.0s | 546 cr | 23.5 |
| **#4** | `helium_high` | **1827.0** | 69.1% | 36-14-6 | 67.5 / 120.0 | 0 | 276.5s | 678 cr | 28.7 |
| **#5** | `neon_high` | **1670.5** | 51.9% | 27-25-4 | 62.7 / 120.0 | 0 | 262.5s | 396 cr | 30.5 |
| **#6** | `hydrogen_high` | **1456.9** | 30.8% | 15-36-5 | 69.0 / 120.0 | 0 | 276.5s | 420 cr | 42.9 |
| **#7** | `champion_v3` | **1339.6** | 21.5% | 10-42-4 | 52.8 / 120.0 | 0 | 305.0s | 392 cr | 42.0 |
| **#8** | `baseline_v0` | **1000.0** | 2.6% | 0-52-4 | 35.7 / 112.0 | 0 | 397.3s | 175 cr | 61.4 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `opus_med` | `sonnet_high` | `carbon_med` | `helium_high` | `neon_high` | `hydrogen_high` | `champion_v3` | `baseline_v0` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | — | 39.2% | 87.5% | 47.8% | 75.0% | 95.4% | 100.0% | 100.0% |
| `sonnet_high` | 60.8% | — | 43.5% | 49.5% | 76.3% | 100.0% | 94.7% | 96.4% |
| `carbon_med` | 12.5% | 56.5% | — | 56.5% | 91.8% | 85.7% | 100.0% | 100.0% |
| `helium_high` | 52.2% | 50.5% | 43.5% | — | 62.5% | 87.5% | 87.5% | 100.0% |
| `neon_high` | 25.0% | 23.7% | 8.2% | 37.5% | — | 93.8% | 75.0% | 100.0% |
| `hydrogen_high` | 4.6% | 0.0% | 14.3% | 12.5% | 6.2% | — | 83.3% | 94.4% |
| `champion_v3` | 0.0% | 5.3% | 0.0% | 12.5% | 25.0% | 16.7% | — | 91.1% |
| `baseline_v0` | 0.0% | 3.6% | 0.0% | 0.0% | 0.0% | 5.6% | 8.9% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `opus_med`

- **vs `neon_high`** (seed=114, biome=UrbanRiver, dur=613s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("471s"), opp_fac=Some("373s"), my_scrap=0 vs opp=0)
```text
t=  60s | ME: cr=  100 b=1( 4000hp) E/I/T/H=1/8/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=   40 b=1( 4000hp) E/I/T/H=1/16/0/0 scr=   0 | OPP: cr=  760 b=1( 4000hp) E/I/T/H=2/7/0/0 scr=   0
t= 180s | ME: cr=   80 b=1( 4000hp) E/I/T/H=1/24/0/0 scr=   0 | OPP: cr= 1419 b=1( 4000hp) E/I/T/H=2/8/0/0 scr=   0
t= 300s | ME: cr=  940 b=1( 4000hp) E/I/T/H=2/11/0/0 scr=   0 | OPP: cr= 1820 b=1( 4000hp) E/I/T/H=2/8/0/0 scr=   0
t= 450s | ME: cr=   43 b=2( 5905hp) E/I/T/H=1/3/0/0 scr=   0 | OPP: cr=  130 b=2(10000hp) E/I/T/H=3/2/2/0 scr=   0
t= 600s | ME: cr=   53 b=1( 2716hp) E/I/T/H=1/0/0/0 scr=   0 | OPP: cr=  180 b=2(10000hp) E/I/T/H=3/5/4/0 scr=   0
t= 613s | ME: cr=   37 b=0(    0hp) E/I/T/H=1/0/0/0 scr=   0 | OPP: cr=  244 b=2(10000hp) E/I/T/H=3/5/4/0 scr=   0
```

- **vs `neon_high`** (seed=114, biome=UrbanRiver, dur=562s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("408s"), opp_fac=Some("326s"), my_scrap=0 vs opp=0)
```text
t=  60s | ME: cr=  100 b=1( 4000hp) E/I/T/H=1/8/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=   40 b=1( 4000hp) E/I/T/H=2/16/0/0 scr=   0 | OPP: cr= 1000 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr=   28 b=1( 4000hp) E/I/T/H=2/24/0/0 scr=   0 | OPP: cr= 1332 b=1( 4000hp) E/I/T/H=2/8/0/0 scr=   0
t= 300s | ME: cr= 1189 b=1( 4000hp) E/I/T/H=2/11/0/0 scr=   0 | OPP: cr= 2162 b=1( 4000hp) E/I/T/H=2/7/0/0 scr=   0
t= 450s | ME: cr=  309 b=2(10000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=   62 b=2(10000hp) E/I/T/H=3/5/3/0 scr=   0
t= 562s | ME: cr=   37 b=0(    0hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=  370 b=2(10000hp) E/I/T/H=3/5/5/0 scr=   0
```

### `sonnet_high`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=680s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("259s"), opp_fac=Some("245s"), my_scrap=400 vs opp=0)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 180s | ME: cr= 1792 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0 | OPP: cr= 1808 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 300s | ME: cr=  358 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0 | OPP: cr=   74 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=  158 b=2( 9769hp) E/I/T/H=2/5/2/0 scr= 400 | OPP: cr=  174 b=2(10000hp) E/I/T/H=3/5/3/0 scr=   0
t= 600s | ME: cr=   18 b=2( 9133hp) E/I/T/H=1/1/0/0 scr= 400 | OPP: cr=  134 b=2(10000hp) E/I/T/H=3/6/4/0 scr=   0
t= 679s | ME: cr=  577 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 400 | OPP: cr=  132 b=2(10000hp) E/I/T/H=3/8/4/0 scr=   0
```

- **vs `carbon_med`** (seed=101, biome=TemperateTown, dur=674s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("259s"), opp_fac=Some("238s"), my_scrap=0 vs opp=600)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1792 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0 | OPP: cr= 1813 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  358 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0 | OPP: cr=   53 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=  318 b=2(10000hp) E/I/T/H=2/6/1/0 scr=   0 | OPP: cr=  235 b=2(10000hp) E/I/T/H=3/5/0/0 scr=   0
t= 600s | ME: cr=  198 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0 | OPP: cr=  235 b=2(10000hp) E/I/T/H=3/8/5/0 scr= 600
t= 674s | ME: cr=  412 b=0(    0hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=  249 b=2(10000hp) E/I/T/H=3/8/6/0 scr= 600
```

### `carbon_med`

- **vs `helium_high`** (seed=101, biome=TemperateTown, dur=757s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("243s"), opp_fac=Some("241s"), my_scrap=200 vs opp=400)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1168 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1762 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1828 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=   82 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0 | OPP: cr=   68 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0
t= 450s | ME: cr=   66 b=2(10000hp) E/I/T/H=3/1/2/0 scr=   0 | OPP: cr=   58 b=2(10000hp) E/I/T/H=3/5/1/0 scr= 200
t= 600s | ME: cr=   46 b=2(10000hp) E/I/T/H=3/2/3/0 scr= 200 | OPP: cr=  188 b=2(10000hp) E/I/T/H=2/2/3/0 scr= 200
t= 757s | ME: cr=  335 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 200 | OPP: cr=  199 b=2(10000hp) E/I/T/H=2/12/5/0 scr= 400
```

- **vs `helium_high`** (seed=105, biome=DesertIndustrial, dur=649s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("237s"), opp_fac=Some("252s"), my_scrap=1000 vs opp=200)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  480 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 120s | ME: cr= 1168 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1101 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 180s | ME: cr= 1828 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1761 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 300s | ME: cr=   68 b=2(10000hp) E/I/T/H=2/4/2/0 scr=   0 | OPP: cr=   81 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=   63 b=2(10000hp) E/I/T/H=2/5/3/0 scr= 800 | OPP: cr=  271 b=2(10000hp) E/I/T/H=2/5/2/0 scr=   0
t= 600s | ME: cr=   63 b=2( 7413hp) E/I/T/H=0/1/0/0 scr=1000 | OPP: cr=  181 b=2(10000hp) E/I/T/H=3/10/4/0 scr= 200
t= 648s | ME: cr=    7 b=0(    0hp) E/I/T/H=0/1/0/0 scr=1000 | OPP: cr=   76 b=2(10000hp) E/I/T/H=3/11/5/0 scr= 200
```

### `helium_high`

- **vs `neon_high`** (seed=105, biome=DesertIndustrial, dur=487s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("253s"), opp_fac=Some("242s"), my_scrap=0 vs opp=400)
```text
t=  60s | ME: cr=  480 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0 | OPP: cr=  480 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 120s | ME: cr= 1080 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0 | OPP: cr= 1110 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 180s | ME: cr= 1686 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0 | OPP: cr= 1770 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 300s | ME: cr=    6 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0 | OPP: cr=   17 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0
t= 450s | ME: cr=   96 b=1( 4821hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=   37 b=2(10000hp) E/I/T/H=3/5/2/0 scr=   0
t= 486s | ME: cr=  100 b=0(    0hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=  317 b=2(10000hp) E/I/T/H=3/6/3/0 scr= 400
```

- **vs `neon_high`** (seed=109, biome=SnowyAlpine, dur=722s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("241s"), opp_fac=Some("247s"), my_scrap=600 vs opp=0)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1168 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1828 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1804 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 300s | ME: cr=   68 b=2(10000hp) E/I/T/H=2/3/2/0 scr=   0 | OPP: cr=   67 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=  338 b=2(10000hp) E/I/T/H=2/5/2/0 scr= 400 | OPP: cr=  247 b=2(10000hp) E/I/T/H=3/5/3/0 scr=   0
t= 600s | ME: cr=   48 b=2( 8199hp) E/I/T/H=0/1/0/0 scr= 600 | OPP: cr=  367 b=2(10000hp) E/I/T/H=3/5/2/0 scr=   0
t= 721s | ME: cr=   27 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 600 | OPP: cr=   67 b=2(10000hp) E/I/T/H=3/7/5/0 scr=   0
```

### `neon_high`

- **vs `carbon_med`** (seed=101, biome=TemperateTown, dur=536s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("264s"), opp_fac=Some("238s"), my_scrap=600 vs opp=600)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1603 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0 | OPP: cr= 1813 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  251 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0 | OPP: cr=   53 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=   51 b=2(10000hp) E/I/T/H=2/2/0/0 scr= 400 | OPP: cr=    3 b=2(10000hp) E/I/T/H=3/7/3/0 scr= 400
t= 536s | ME: cr=  289 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 600 | OPP: cr=  200 b=2(10000hp) E/I/T/H=3/8/5/0 scr= 600
```

- **vs `carbon_med`** (seed=105, biome=DesertIndustrial, dur=530s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("245s"), opp_fac=Some("235s"), my_scrap=0 vs opp=600)
```text
t=  60s | ME: cr=  480 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1080 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0 | OPP: cr= 1186 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1735 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1846 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  295 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0 | OPP: cr=    6 b=2(10000hp) E/I/T/H=2/4/2/0 scr=   0
t= 450s | ME: cr=   65 b=2(10000hp) E/I/T/H=3/4/1/0 scr=   0 | OPP: cr=  216 b=2(10000hp) E/I/T/H=3/8/5/0 scr= 600
t= 529s | ME: cr=  304 b=0(    0hp) E/I/T/H=0/2/0/0 scr=   0 | OPP: cr=  134 b=2(10000hp) E/I/T/H=3/6/5/0 scr= 600
```

### `hydrogen_high`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=819s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("261s"), opp_fac=Some("254s"), my_scrap=600 vs opp=800)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1080 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 180s | ME: cr= 1639 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1704 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 300s | ME: cr=  119 b=2(10000hp) E/I/T/H=2/4/0/0 scr=   0 | OPP: cr=  184 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=   49 b=2(10000hp) E/I/T/H=2/5/2/0 scr= 400 | OPP: cr=   32 b=2(10000hp) E/I/T/H=3/4/2/0 scr=   0
t= 600s | ME: cr=  239 b=2(10000hp) E/I/T/H=3/3/1/0 scr= 400 | OPP: cr=   52 b=2(10000hp) E/I/T/H=3/6/1/0 scr= 800
t= 818s | ME: cr=  106 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 600 | OPP: cr=  237 b=2(10000hp) E/I/T/H=3/6/4/0 scr= 800
```

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=871s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("255s"), opp_fac=Some("237s"), my_scrap=600 vs opp=600)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1000 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0 | OPP: cr= 1174 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1632 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1834 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  272 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0 | OPP: cr=   74 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=  102 b=2(10000hp) E/I/T/H=2/5/2/0 scr= 200 | OPP: cr=   64 b=2(10000hp) E/I/T/H=3/6/2/0 scr= 400
t= 600s | ME: cr=   72 b=2(10000hp) E/I/T/H=1/2/1/0 scr= 200 | OPP: cr=  194 b=2(10000hp) E/I/T/H=3/5/2/0 scr= 600
t= 871s | ME: cr=  336 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 600 | OPP: cr=   58 b=2(10000hp) E/I/T/H=3/6/4/0 scr= 600
```

### `champion_v3`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=574s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("309s"), opp_fac=Some("300s"), my_scrap=0 vs opp=600)
```text
t=  60s | ME: cr=  300 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=  820 b=1( 4000hp) E/I/T/H=3/6/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 180s | ME: cr= 1180 b=1( 4000hp) E/I/T/H=3/3/0/0 scr=   0 | OPP: cr= 1083 b=1( 4000hp) E/I/T/H=2/8/0/0 scr=   0
t= 300s | ME: cr=  100 b=2( 6864hp) E/I/T/H=3/4/0/0 scr=   0 | OPP: cr=  275 b=2(10000hp) E/I/T/H=2/8/0/0 scr=   0
t= 450s | ME: cr=  160 b=2(10000hp) E/I/T/H=3/3/0/0 scr=   0 | OPP: cr=  315 b=2(10000hp) E/I/T/H=3/5/2/0 scr= 200
t= 574s | ME: cr=   24 b=0(    0hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=   48 b=2(10000hp) E/I/T/H=3/3/4/0 scr= 600
```

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=672s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("278s"), opp_fac=Some("250s"), my_scrap=400 vs opp=1000)
```text
t=  60s | ME: cr=  300 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=  900 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 180s | ME: cr= 1500 b=1( 4000hp) E/I/T/H=3/2/0/0 scr=   0 | OPP: cr= 1648 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  340 b=2(10000hp) E/I/T/H=3/4/0/0 scr=   0 | OPP: cr=  392 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=  360 b=2(10000hp) E/I/T/H=2/5/1/0 scr= 200 | OPP: cr=   52 b=2(10000hp) E/I/T/H=3/6/1/0 scr= 400
t= 600s | ME: cr=   40 b=2( 9695hp) E/I/T/H=0/1/0/0 scr= 400 | OPP: cr=   12 b=2(10000hp) E/I/T/H=3/5/3/0 scr=1000
t= 671s | ME: cr=   39 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 400 | OPP: cr=  315 b=2(10000hp) E/I/T/H=3/7/4/0 scr=1000
```

### `baseline_v0`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=522s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=None, opp_fac=Some("282s"), my_scrap=0 vs opp=0)
```text
t=  60s | ME: cr=  300 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=  500 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  840 b=1( 4000hp) E/I/T/H=2/5/0/0 scr=   0
t= 180s | ME: cr= 1100 b=1( 4000hp) E/I/T/H=3/4/0/0 scr=   0 | OPP: cr= 1283 b=1( 4000hp) E/I/T/H=2/5/0/0 scr=   0
t= 300s | ME: cr=  300 b=2( 8784hp) E/I/T/H=3/4/0/0 scr=   0 | OPP: cr=    8 b=2(10000hp) E/I/T/H=2/5/0/0 scr=   0
t= 450s | ME: cr=   20 b=2( 7516hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=  348 b=2(10000hp) E/I/T/H=3/6/3/0 scr=   0
t= 522s | ME: cr=   20 b=0(    0hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=  812 b=2(10000hp) E/I/T/H=3/6/4/0 scr=   0
```

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=476s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=None, opp_fac=Some("290s"), my_scrap=0 vs opp=0)
```text
t=  60s | ME: cr=  300 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=  380 b=1( 4000hp) E/I/T/H=1/4/0/0 scr=   0 | OPP: cr=  600 b=1( 4000hp) E/I/T/H=2/6/0/0 scr=   0
t= 180s | ME: cr=  580 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr= 1248 b=1( 4000hp) E/I/T/H=2/7/0/0 scr=   0
t= 300s | ME: cr= 1780 b=1( 4000hp) E/I/T/H=3/4/0/0 scr=   0 | OPP: cr=  368 b=2(10000hp) E/I/T/H=2/7/0/0 scr=   0
t= 450s | ME: cr= 1340 b=1( 3418hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=  318 b=2(10000hp) E/I/T/H=3/5/3/0 scr=   0
t= 475s | ME: cr= 1197 b=0(    0hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=  120 b=2(10000hp) E/I/T/H=3/6/4/0 scr=   0
```

