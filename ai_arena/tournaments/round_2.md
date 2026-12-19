# Competitive Model League — Round 2 (`mode=1v1`, `suite=mini`)

## Standings (Anchored at `baseline_v0 = 1000.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `opus_med` | **2097.2** | 94.3% | 52-2-2 | 84.8 / 120.0 | 0 | 464.5s | 57 cr | 18.8 |
| **#2** | `neon_high` | **1815.4** | 72.4% | 38-13-5 | 65.3 / 120.0 | 0 | 256.7s | 443 cr | 27.8 |
| **#3** | `sonnet_high` | **1795.3** | 70.7% | 38-15-3 | 45.6 / 120.0 | 0 | 263.9s | 570 cr | 24.5 |
| **#4** | `carbon_med` | **1650.5** | 56.2% | 30-23-3 | 39.9 / 120.0 | 0 | 263.1s | 525 cr | 21.9 |
| **#5** | `helium_high` | **1620.4** | 52.7% | 27-24-5 | 54.5 / 120.0 | 0 | 272.4s | 706 cr | 27.8 |
| **#6** | `hydrogen_high` | **1383.7** | 30.5% | 16-38-2 | 63.6 / 120.0 | 0 | 258.4s | 350 cr | 32.1 |
| **#7** | `champion_v3` | **1229.4** | 18.4% | 8-44-4 | 63.3 / 120.0 | 0 | 291.2s | 338 cr | 39.5 |
| **#8** | `baseline_v0` | **1000.0** | 4.9% | 1-51-4 | 38.1 / 120.0 | 0 | 433.4s | 155 cr | 52.8 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `opus_med` | `neon_high` | `sonnet_high` | `carbon_med` | `helium_high` | `hydrogen_high` | `champion_v3` | `baseline_v0` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | — | 72.6% | 100.0% | 87.5% | 100.0% | 100.0% | 100.0% | 100.0% |
| `neon_high` | 27.4% | — | 54.7% | 75.0% | 75.0% | 87.5% | 87.1% | 100.0% |
| `sonnet_high` | 0.0% | 45.3% | — | 56.4% | 100.0% | 100.0% | 100.0% | 92.9% |
| `carbon_med` | 12.5% | 25.0% | 43.6% | — | 24.9% | 87.5% | 100.0% | 100.0% |
| `helium_high` | 0.0% | 25.0% | 0.0% | 75.1% | — | 86.6% | 87.5% | 94.5% |
| `hydrogen_high` | 0.0% | 12.5% | 0.0% | 12.5% | 13.4% | — | 87.5% | 87.5% |
| `champion_v3` | 0.0% | 12.9% | 0.0% | 0.0% | 12.5% | 12.5% | — | 91.1% |
| `baseline_v0` | 0.0% | 0.0% | 7.1% | 0.0% | 5.5% | 12.5% | 8.9% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `opus_med`

- **vs `neon_high`** (seed=105, biome=DesertIndustrial, dur=720s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("431s"), opp_fac=Some("350s"), my_scrap=400 vs opp=0)
```text
t=  60s | ME: cr=  100 b=1( 4000hp) E/I/T/H=1/8/0/0 scr=   0 | OPP: cr=  480 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 120s | ME: cr=   60 b=1( 4000hp) E/I/T/H=1/18/0/0 scr=   0 | OPP: cr= 1110 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 180s | ME: cr=   42 b=1( 4000hp) E/I/T/H=1/9/0/0 scr=   0 | OPP: cr= 1003 b=1( 1912hp) E/I/T/H=0/0/0/0 scr=   0
t= 300s | ME: cr= 1102 b=1( 4000hp) E/I/T/H=2/7/0/0 scr=   0 | OPP: cr= 2063 b=1( 4000hp) E/I/T/H=3/2/0/0 scr=   0
t= 450s | ME: cr=   72 b=2(10000hp) E/I/T/H=2/6/0/0 scr=   0 | OPP: cr=  223 b=2(10000hp) E/I/T/H=3/6/2/0 scr=   0
t= 600s | ME: cr=   22 b=2( 9855hp) E/I/T/H=2/1/0/0 scr= 400 | OPP: cr=  263 b=2(10000hp) E/I/T/H=2/6/3/0 scr=   0
t= 720s | ME: cr=  128 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 400 | OPP: cr=   29 b=2(10000hp) E/I/T/H=2/6/4/0 scr=   0
```

- **vs `carbon_med`** (seed=109, biome=SnowyAlpine, dur=865s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("481s"), opp_fac=Some("468s"), my_scrap=0 vs opp=200)
```text
t=  60s | ME: cr=  100 b=1( 4000hp) E/I/T/H=1/8/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=   60 b=1( 4000hp) E/I/T/H=1/18/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr=   20 b=1( 4000hp) E/I/T/H=1/11/0/0 scr=   0 | OPP: cr= 1040 b=1( 4000hp) E/I/T/H=1/0/0/0 scr=   0
t= 300s | ME: cr=  640 b=1( 4000hp) E/I/T/H=2/9/0/0 scr=   0 | OPP: cr=  840 b=1( 4000hp) E/I/T/H=2/5/0/0 scr=   0
t= 450s | ME: cr=   31 b=2( 4705hp) E/I/T/H=2/8/0/0 scr=   0 | OPP: cr=   60 b=2( 5476hp) E/I/T/H=2/5/0/0 scr=   0
t= 600s | ME: cr=  241 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0 | OPP: cr=  320 b=2(10000hp) E/I/T/H=2/3/3/0 scr= 200
t= 864s | ME: cr=   13 b=0(    0hp) E/I/T/H=1/1/0/0 scr=   0 | OPP: cr=  227 b=2(10000hp) E/I/T/H=3/3/6/0 scr= 200
```

### `neon_high`

- **vs `carbon_med`** (seed=105, biome=DesertIndustrial, dur=538s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("245s"), opp_fac=Some("248s"), my_scrap=0 vs opp=400)
```text
t=  60s | ME: cr=  480 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1080 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1737 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0 | OPP: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  377 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0 | OPP: cr=  360 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0
t= 450s | ME: cr=   27 b=2(10000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=   80 b=2(10000hp) E/I/T/H=2/1/3/0 scr= 400
t= 537s | ME: cr=  113 b=0(    0hp) E/I/T/H=0/2/0/0 scr=   0 | OPP: cr=  399 b=2(10000hp) E/I/T/H=2/3/4/0 scr= 400
```

- **vs `carbon_med`** (seed=109, biome=SnowyAlpine, dur=802s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("233s"), opp_fac=Some("248s"), my_scrap=1600 vs opp=200)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1175 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1847 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  127 b=2(10000hp) E/I/T/H=2/5/2/0 scr=   0 | OPP: cr=  360 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0
t= 450s | ME: cr=   87 b=2(10000hp) E/I/T/H=1/3/1/0 scr= 200 | OPP: cr=  240 b=2(10000hp) E/I/T/H=3/3/1/0 scr=   0
t= 600s | ME: cr=  347 b=2(10000hp) E/I/T/H=2/6/1/0 scr= 800 | OPP: cr=  260 b=2(10000hp) E/I/T/H=3/3/2/0 scr= 200
t= 801s | ME: cr=  330 b=0(    0hp) E/I/T/H=0/0/0/0 scr=1600 | OPP: cr=  280 b=2(10000hp) E/I/T/H=3/3/4/0 scr= 200
```

### `sonnet_high`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=435s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("247s"), opp_fac=Some("247s"), my_scrap=0 vs opp=0)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1804 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  120 b=2(10000hp) E/I/T/H=2/6/0/0 scr=   0 | OPP: cr=   66 b=2(10000hp) E/I/T/H=2/5/2/0 scr=   0
t= 434s | ME: cr=  547 b=0(    0hp) E/I/T/H=0/2/0/0 scr=   0 | OPP: cr=  242 b=2(10000hp) E/I/T/H=2/6/5/0 scr=   0
```

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=588s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("248s"), opp_fac=Some("245s"), my_scrap=200 vs opp=0)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1808 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  125 b=2(10000hp) E/I/T/H=3/6/0/0 scr=   0 | OPP: cr=   73 b=2(10000hp) E/I/T/H=2/5/2/0 scr=   0
t= 450s | ME: cr=   36 b=2(10000hp) E/I/T/H=3/6/1/0 scr= 200 | OPP: cr=  113 b=2(10000hp) E/I/T/H=2/3/4/0 scr=   0
t= 587s | ME: cr=  549 b=0(    0hp) E/I/T/H=0/1/0/0 scr= 200 | OPP: cr=  246 b=2(10000hp) E/I/T/H=2/6/5/0 scr=   0
```

### `carbon_med`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=696s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("248s"), opp_fac=Some("233s"), my_scrap=200 vs opp=600)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1175 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1847 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  360 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0 | OPP: cr=  127 b=2(10000hp) E/I/T/H=2/5/2/0 scr=   0
t= 450s | ME: cr=   20 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0 | OPP: cr=  387 b=2(10000hp) E/I/T/H=2/3/2/0 scr= 400
t= 600s | ME: cr=  140 b=2(10000hp) E/I/T/H=2/3/1/0 scr= 200 | OPP: cr=  147 b=2(10000hp) E/I/T/H=2/5/3/0 scr= 600
t= 695s | ME: cr=  296 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 200 | OPP: cr=  173 b=2(10000hp) E/I/T/H=2/5/5/0 scr= 600
```

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=754s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("248s"), opp_fac=Some("248s"), my_scrap=600 vs opp=1000)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  360 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0 | OPP: cr=  280 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=  220 b=2(10000hp) E/I/T/H=2/3/2/0 scr= 200 | OPP: cr=  223 b=2(10000hp) E/I/T/H=2/8/2/0 scr= 600
t= 600s | ME: cr=   60 b=2(10000hp) E/I/T/H=1/2/1/0 scr= 400 | OPP: cr=  383 b=2(10000hp) E/I/T/H=2/5/3/0 scr=1000
t= 754s | ME: cr=  284 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 600 | OPP: cr=  396 b=2(10000hp) E/I/T/H=2/4/5/0 scr=1000
```

### `helium_high`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=668s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("250s"), opp_fac=Some("233s"), my_scrap=200 vs opp=600)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1175 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1847 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  360 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0 | OPP: cr=  127 b=2(10000hp) E/I/T/H=2/5/2/0 scr=   0
t= 450s | ME: cr=  340 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0 | OPP: cr=  367 b=2(10000hp) E/I/T/H=2/8/4/0 scr= 600
t= 600s | ME: cr=   60 b=2( 8601hp) E/I/T/H=0/0/0/0 scr= 200 | OPP: cr=  167 b=2(10000hp) E/I/T/H=2/6/4/0 scr= 600
t= 667s | ME: cr=   16 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 200 | OPP: cr=  338 b=2(10000hp) E/I/T/H=2/3/5/0 scr= 600
```

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=1064s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("249s"), opp_fac=Some("248s"), my_scrap=1400 vs opp=1000)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  360 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0 | OPP: cr=  280 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=  220 b=2(10000hp) E/I/T/H=2/3/3/0 scr= 200 | OPP: cr=   63 b=2(10000hp) E/I/T/H=2/4/1/0 scr= 200
t= 600s | ME: cr=  360 b=2(10000hp) E/I/T/H=2/3/2/0 scr= 400 | OPP: cr=  123 b=2(10000hp) E/I/T/H=2/6/2/0 scr= 600
t= 900s | ME: cr=  400 b=2(10000hp) E/I/T/H=2/6/0/0 scr=1200 | OPP: cr=  243 b=2(10000hp) E/I/T/H=2/6/2/0 scr=1000
t=1064s | ME: cr=   84 b=0(    0hp) E/I/T/H=0/0/0/0 scr=1400 | OPP: cr=  595 b=2(10000hp) E/I/T/H=3/3/5/0 scr=1000
```

### `hydrogen_high`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=1029s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("248s"), opp_fac=Some("248s"), my_scrap=200 vs opp=2200)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  120 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0 | OPP: cr=  280 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=   20 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0 | OPP: cr=  104 b=2(10000hp) E/I/T/H=2/5/1/0 scr= 400
t= 600s | ME: cr=   80 b=2(10000hp) E/I/T/H=2/5/2/0 scr=   0 | OPP: cr=  144 b=2(10000hp) E/I/T/H=2/3/2/0 scr=1000
t= 900s | ME: cr=  320 b=2(10000hp) E/I/T/H=2/5/1/0 scr= 200 | OPP: cr=  504 b=2(10000hp) E/I/T/H=2/6/2/0 scr=2000
t=1029s | ME: cr=  332 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 200 | OPP: cr=  173 b=2(10000hp) E/I/T/H=2/5/5/0 scr=2200
```

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=521s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("248s"), opp_fac=Some("248s"), my_scrap=0 vs opp=0)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  120 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0 | OPP: cr=  280 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=   20 b=2(10000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  263 b=2(10000hp) E/I/T/H=2/5/4/0 scr=   0
t= 521s | ME: cr=  333 b=0(    0hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=   79 b=2(10000hp) E/I/T/H=2/5/4/0 scr=   0
```

### `champion_v3`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=630s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("277s"), opp_fac=Some("247s"), my_scrap=400 vs opp=1000)
```text
t=  60s | ME: cr=  300 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=  900 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1500 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr= 1804 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=   20 b=2(10000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=   66 b=2(10000hp) E/I/T/H=2/5/2/0 scr=   0
t= 450s | ME: cr=  320 b=2(10000hp) E/I/T/H=2/4/1/0 scr= 400 | OPP: cr=   26 b=2(10000hp) E/I/T/H=2/5/2/0 scr=   0
t= 600s | ME: cr=  280 b=1( 3258hp) E/I/T/H=0/0/0/0 scr= 400 | OPP: cr=   26 b=2(10000hp) E/I/T/H=2/5/4/0 scr=1000
t= 629s | ME: cr=  175 b=0(    0hp) E/I/T/H=0/0/1/0 scr= 400 | OPP: cr=  300 b=2(10000hp) E/I/T/H=2/0/5/0 scr=1000
```

- **vs `neon_high`** (seed=105, biome=DesertIndustrial, dur=528s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("297s"), opp_fac=Some("245s"), my_scrap=0 vs opp=200)
```text
t=  60s | ME: cr=  220 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  480 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 120s | ME: cr=  820 b=1( 4000hp) E/I/T/H=3/6/0/0 scr=   0 | OPP: cr= 1080 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 180s | ME: cr= 1420 b=1( 4000hp) E/I/T/H=3/6/0/0 scr=   0 | OPP: cr= 1737 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 300s | ME: cr=   20 b=2(10000hp) E/I/T/H=3/6/0/0 scr=   0 | OPP: cr=  377 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0
t= 450s | ME: cr=   60 b=2(10000hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=  307 b=2(10000hp) E/I/T/H=2/5/3/0 scr= 200
t= 528s | ME: cr=   42 b=0(    0hp) E/I/T/H=0/1/0/0 scr=   0 | OPP: cr=  127 b=2(10000hp) E/I/T/H=2/6/4/0 scr= 200
```

### `baseline_v0`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=552s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=None, opp_fac=Some("275s"), my_scrap=0 vs opp=0)
```text
t=  60s | ME: cr=  300 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=  500 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr= 1000 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr=  780 b=1( 4000hp) E/I/T/H=3/4/0/0 scr=   0 | OPP: cr= 1444 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 300s | ME: cr= 1980 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=    4 b=2(10000hp) E/I/T/H=2/3/0/0 scr=   0
t= 450s | ME: cr=  220 b=2( 9000hp) E/I/T/H=1/3/0/0 scr=   0 | OPP: cr=  169 b=2(10000hp) E/I/T/H=2/5/4/0 scr=   0
t= 551s | ME: cr=   39 b=0(    0hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=  412 b=2(10000hp) E/I/T/H=3/6/3/0 scr=   0
```

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=514s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("416s"), opp_fac=Some("253s"), my_scrap=0 vs opp=0)
```text
t=  60s | ME: cr=  300 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=  500 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr= 1000 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 180s | ME: cr=  700 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr= 1648 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr= 1580 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  208 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0
t= 450s | ME: cr=   60 b=2( 9181hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=   98 b=2(10000hp) E/I/T/H=2/6/4/0 scr=   0
t= 514s | ME: cr=  384 b=0(    0hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=  406 b=2(10000hp) E/I/T/H=2/6/5/0 scr=   0
```

