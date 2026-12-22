# Competitive RTS AI Tournament (`mode=1v1`, `suite=round:9`)

## Standings (Anchored at `hof_r5_opus = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `neon_high` | **2148.5** | 82.0% | 30-4-6 | 77.2 / 120.0 | 0 | 235.5s | 550 cr | 2.5 / 3747 cr | 43.8 |
| **#2** | `opus_med` | **1967.3** | 58.1% | 13-8-19 | 99.4 / 120.0 | 0 | 320.4s | 1705 cr | 2.1 / 4225 cr | 71.9 |
| **#3** | `carbon_med` | **1952.5** | 56.1% | 16-10-14 | 82.2 / 120.0 | 0 | 228.6s | 900 cr | 2.1 / 4350 cr | 54.7 |
| **#4** | `hof_r5_opus` | **1900.0** | 48.5% | 12-14-14 | 95.7 / 120.0 | 0 | 321.2s | 1480 cr | 1.8 / 3665 cr | 67.7 |
| **#5** | `sonnet_high` | **1896.7** | 47.9% | 16-17-7 | 61.5 / 120.0 | 0 | 265.0s | 735 cr | 1.8 / 3349 cr | 52.3 |
| **#6** | `current` | **1546.2** | 7.5% | 3-37-0 | 54.4 / 120.0 | 0 | 311.8s | 240 cr | 0.6 / 737 cr | 36.6 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `neon_high` | `opus_med` | `carbon_med` | `hof_r5_opus` | `sonnet_high` | `current` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `neon_high` | — | 85.5% | 62.5% | 81.0% | 80.8% | 100.0% |
| `opus_med` | 14.5% | — | 62.2% | 59.1% | 54.6% | 100.0% |
| `carbon_med` | 37.5% | 37.8% | — | 61.7% | 43.5% | 100.0% |
| `hof_r5_opus` | 19.0% | 40.9% | 38.3% | — | 44.1% | 100.0% |
| `sonnet_high` | 19.2% | 45.4% | 56.5% | 55.9% | — | 62.5% |
| `current` | 0.0% | 0.0% | 0.0% | 0.0% | 37.5% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `neon_high`

- **vs `sonnet_high`** (seed=10983, biome=UrbanRiver, size=320x320, swapped=false, dur=677s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("241s"), opp_fac=Some("217s"), my_scrap=600 vs opp=1400, my_derr=3/5091cr vs opp=3/5184cr)
```text
t=  60s | ME: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0
t= 120s | ME: cr= 1298 b=1( 2000hp) E/I/T/H=2/2/0/0 d=1 scr=   0 | OPP: cr= 1280 b=1( 2000hp) E/I/T/H=2/5/0/0 d=1 scr=   0
t= 180s | ME: cr= 1758 b=1( 2000hp) E/I/T/H=2/6/0/0 d=1 scr=   0 | OPP: cr= 2060 b=1( 2000hp) E/I/T/H=2/4/0/0 d=1 scr=   0
t= 300s | ME: cr=   26 b=2( 5000hp) E/I/T/H=3/10/2/0 d=2 scr=   0 | OPP: cr=  368 b=2( 5000hp) E/I/T/H=3/7/4/0 d=3 scr=   0
t= 450s | ME: cr=   55 b=2( 5000hp) E/I/T/H=3/7/3/0 d=3 scr= 400 | OPP: cr=   69 b=2( 5000hp) E/I/T/H=3/5/5/0 d=3 scr=   0
t= 600s | ME: cr=  241 b=2( 4839hp) E/I/T/H=0/1/0/0 d=3 scr= 600 | OPP: cr=  172 b=2( 5000hp) E/I/T/H=2/6/7/0 d=3 scr=1400
t= 677s | ME: cr=  145 b=0(    0hp) E/I/T/H=0/0/1/0 d=3 scr= 600 | OPP: cr=  198 b=2( 5000hp) E/I/T/H=2/6/8/0 d=3 scr=1400
```

- **vs `carbon_med`** (seed=10919, biome=DesertIndustrial, size=192x192, swapped=true, dur=601s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("257s"), opp_fac=Some("204s"), my_scrap=600 vs opp=0, my_derr=1/1762cr vs opp=1/1696cr)
```text
t=  60s | ME: cr=  480 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1197 b=1( 2000hp) E/I/T/H=2/3/0/0 d=1 scr=   0 | OPP: cr= 1413 b=1( 2000hp) E/I/T/H=2/3/0/0 d=1 scr=   0
t= 180s | ME: cr= 1497 b=1( 2000hp) E/I/T/H=2/8/0/0 d=1 scr=   0 | OPP: cr= 2193 b=1( 2000hp) E/I/T/H=2/3/0/0 d=1 scr=   0
t= 300s | ME: cr=  377 b=2( 5000hp) E/I/T/H=2/9/1/0 d=1 scr=   0 | OPP: cr=   93 b=2( 5000hp) E/I/T/H=3/5/2/0 d=1 scr=   0
t= 450s | ME: cr=  247 b=2( 5000hp) E/I/T/H=3/6/4/0 d=1 scr= 600 | OPP: cr=  123 b=2( 5000hp) E/I/T/H=3/6/3/0 d=1 scr=   0
t= 600s | ME: cr=  478 b=1(  158hp) E/I/T/H=0/0/4/0 d=1 scr= 600 | OPP: cr=  258 b=2( 5000hp) E/I/T/H=4/5/5/0 d=1 scr=   0
t= 601s | ME: cr=  496 b=0(    0hp) E/I/T/H=0/0/4/0 d=1 scr= 600 | OPP: cr=  259 b=2( 5000hp) E/I/T/H=4/5/5/0 d=1 scr=   0
```

### `opus_med`

- **vs `neon_high`** (seed=10903, biome=TemperateTown, size=256x256, swapped=false, dur=653s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("269s"), opp_fac=Some("232s"), my_scrap=600 vs opp=400, my_derr=2/3551cr vs opp=2/3737cr)
```text
t=  60s | ME: cr=  100 b=1( 2000hp) E/I/T/H=1/8/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  162 b=1( 2000hp) E/I/T/H=2/17/0/0 d=1 scr=   0 | OPP: cr=  787 b=1( 2000hp) E/I/T/H=2/9/0/0 d=1 scr=   0
t= 180s | ME: cr=  942 b=1( 2000hp) E/I/T/H=2/19/0/0 d=1 scr=   0 | OPP: cr= 1734 b=1( 2000hp) E/I/T/H=2/11/0/0 d=2 scr=   0
t= 300s | ME: cr=  249 b=2( 5000hp) E/I/T/H=3/20/1/0 d=2 scr=   0 | OPP: cr=   74 b=2( 5000hp) E/I/T/H=3/12/2/0 d=2 scr=   0
t= 450s | ME: cr=  109 b=2( 5000hp) E/I/T/H=3/7/5/0 d=2 scr=   0 | OPP: cr=   34 b=2( 5000hp) E/I/T/H=3/8/3/0 d=2 scr= 200
t= 600s | ME: cr=  106 b=2( 4677hp) E/I/T/H=1/1/1/0 d=2 scr= 600 | OPP: cr=  153 b=2( 5000hp) E/I/T/H=3/9/4/0 d=2 scr= 400
t= 653s | ME: cr=  378 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr= 600 | OPP: cr=  967 b=2( 5000hp) E/I/T/H=3/8/4/0 d=2 scr= 400
```

- **vs `neon_high`** (seed=10903, biome=TemperateTown, size=256x256, swapped=true, dur=490s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("327s"), opp_fac=Some("261s"), my_scrap=200 vs opp=0, my_derr=2/2528cr vs opp=2/2654cr)
```text
t=  60s | ME: cr=  100 b=1( 2000hp) E/I/T/H=1/8/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  162 b=1( 2000hp) E/I/T/H=2/17/0/0 d=1 scr=   0 | OPP: cr= 1132 b=1( 2000hp) E/I/T/H=2/4/0/0 d=1 scr=   0
t= 180s | ME: cr=   42 b=1( 2000hp) E/I/T/H=2/23/0/0 d=1 scr=   0 | OPP: cr= 1490 b=1( 2000hp) E/I/T/H=3/10/0/0 d=2 scr=   0
t= 300s | ME: cr= 2167 b=1( 2000hp) E/I/T/H=2/10/0/0 d=2 scr=   0 | OPP: cr=  330 b=2( 5000hp) E/I/T/H=3/10/1/0 d=2 scr=   0
t= 450s | ME: cr=   47 b=2( 5000hp) E/I/T/H=1/2/0/0 d=2 scr= 200 | OPP: cr=  456 b=2( 5000hp) E/I/T/H=3/12/5/0 d=2 scr=   0
t= 490s | ME: cr=  190 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr= 200 | OPP: cr=   60 b=2( 5000hp) E/I/T/H=3/14/6/0 d=2 scr=   0
```

### `carbon_med`

- **vs `neon_high`** (seed=10903, biome=TemperateTown, size=256x256, swapped=false, dur=495s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("190s"), opp_fac=Some("205s"), my_scrap=0 vs opp=400, my_derr=2/2753cr vs opp=2/2783cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1280 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1107 b=1( 2000hp) E/I/T/H=2/6/0/0 d=1 scr=   0
t= 180s | ME: cr=  146 b=2( 3320hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 2175 b=1( 2000hp) E/I/T/H=2/8/0/0 d=2 scr=   0
t= 300s | ME: cr=  146 b=2( 5000hp) E/I/T/H=3/7/4/0 d=2 scr=   0 | OPP: cr=  115 b=2( 5000hp) E/I/T/H=3/14/3/0 d=2 scr=   0
t= 450s | ME: cr=   83 b=2( 5000hp) E/I/T/H=1/2/0/0 d=2 scr=   0 | OPP: cr=   15 b=2( 5000hp) E/I/T/H=3/5/6/0 d=2 scr= 400
t= 494s | ME: cr=  317 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=   0 | OPP: cr=    9 b=2( 5000hp) E/I/T/H=3/7/6/0 d=2 scr= 400
```

- **vs `neon_high`** (seed=10903, biome=TemperateTown, size=256x256, swapped=true, dur=690s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("179s"), opp_fac=Some("257s"), my_scrap=200 vs opp=1600, my_derr=2/3407cr vs opp=4/4708cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1060 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr= 1452 b=1( 2000hp) E/I/T/H=2/3/0/0 d=1 scr=   0
t= 180s | ME: cr=  281 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1392 b=1( 2000hp) E/I/T/H=2/10/0/0 d=1 scr=   0
t= 300s | ME: cr=  281 b=2( 5000hp) E/I/T/H=3/7/4/0 d=2 scr=   0 | OPP: cr=   10 b=2( 5000hp) E/I/T/H=2/15/2/0 d=2 scr=   0
t= 450s | ME: cr=   56 b=2( 5000hp) E/I/T/H=4/4/4/0 d=2 scr=   0 | OPP: cr=   22 b=2( 5000hp) E/I/T/H=2/6/4/0 d=2 scr=1000
t= 600s | ME: cr=   75 b=2( 5000hp) E/I/T/H=3/4/2/0 d=1 scr= 200 | OPP: cr= 1146 b=2( 5000hp) E/I/T/H=3/6/5/0 d=3 scr=1600
t= 690s | ME: cr=  286 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr= 200 | OPP: cr=  760 b=2( 5000hp) E/I/T/H=3/9/6/0 d=4 scr=1600
```

### `hof_r5_opus`

- **vs `neon_high`** (seed=10903, biome=TemperateTown, size=256x256, swapped=false, dur=601s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("269s"), opp_fac=Some("232s"), my_scrap=600 vs opp=400, my_derr=2/3233cr vs opp=2/3419cr)
```text
t=  60s | ME: cr=  100 b=1( 2000hp) E/I/T/H=1/8/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  162 b=1( 2000hp) E/I/T/H=2/17/0/0 d=1 scr=   0 | OPP: cr=  787 b=1( 2000hp) E/I/T/H=2/9/0/0 d=1 scr=   0
t= 180s | ME: cr=  942 b=1( 2000hp) E/I/T/H=2/19/0/0 d=1 scr=   0 | OPP: cr= 1734 b=1( 2000hp) E/I/T/H=2/11/0/0 d=2 scr=   0
t= 300s | ME: cr=  249 b=2( 5000hp) E/I/T/H=3/20/1/0 d=2 scr=   0 | OPP: cr=   74 b=2( 5000hp) E/I/T/H=3/12/2/0 d=2 scr=   0
t= 450s | ME: cr=  349 b=2( 5000hp) E/I/T/H=3/7/2/0 d=2 scr=   0 | OPP: cr=  294 b=2( 5000hp) E/I/T/H=2/9/3/0 d=2 scr= 400
t= 600s | ME: cr=  396 b=1(  363hp) E/I/T/H=0/0/0/0 d=2 scr= 600 | OPP: cr=  534 b=2( 5000hp) E/I/T/H=3/9/5/0 d=2 scr= 400
t= 600s | ME: cr=    7 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr= 600 | OPP: cr=  545 b=2( 5000hp) E/I/T/H=3/9/5/0 d=2 scr= 400
```

- **vs `neon_high`** (seed=10903, biome=TemperateTown, size=256x256, swapped=true, dur=457s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("327s"), opp_fac=Some("261s"), my_scrap=400 vs opp=0, my_derr=2/2324cr vs opp=2/2450cr)
```text
t=  60s | ME: cr=  100 b=1( 2000hp) E/I/T/H=1/8/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  162 b=1( 2000hp) E/I/T/H=2/17/0/0 d=1 scr=   0 | OPP: cr= 1132 b=1( 2000hp) E/I/T/H=2/4/0/0 d=1 scr=   0
t= 180s | ME: cr=   42 b=1( 2000hp) E/I/T/H=2/23/0/0 d=1 scr=   0 | OPP: cr= 1490 b=1( 2000hp) E/I/T/H=3/10/0/0 d=2 scr=   0
t= 300s | ME: cr= 2167 b=1( 2000hp) E/I/T/H=2/10/0/0 d=2 scr=   0 | OPP: cr=  330 b=2( 5000hp) E/I/T/H=3/10/1/0 d=2 scr=   0
t= 450s | ME: cr=  305 b=1( 1153hp) E/I/T/H=0/0/0/0 d=2 scr= 400 | OPP: cr=   75 b=2( 5000hp) E/I/T/H=3/13/5/0 d=2 scr=   0
t= 456s | ME: cr=  396 b=0(    0hp) E/I/T/H=1/0/0/0 d=2 scr= 400 | OPP: cr=   22 b=2( 5000hp) E/I/T/H=3/14/5/0 d=2 scr=   0
```

### `sonnet_high`

- **vs `neon_high`** (seed=10903, biome=TemperateTown, size=256x256, swapped=false, dur=498s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("280s"), opp_fac=Some("205s"), my_scrap=400 vs opp=0, my_derr=2/2111cr vs opp=3/3381cr)
```text
t=  60s | ME: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1000 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr= 1107 b=1( 2000hp) E/I/T/H=2/5/0/0 d=1 scr=   0
t= 180s | ME: cr= 1004 b=1( 2000hp) E/I/T/H=4/10/0/0 d=1 scr=   0 | OPP: cr= 2174 b=1( 2000hp) E/I/T/H=2/8/0/0 d=2 scr=   0
t= 300s | ME: cr=  205 b=2( 5000hp) E/I/T/H=4/13/1/0 d=2 scr=   0 | OPP: cr=   34 b=2( 5000hp) E/I/T/H=3/9/3/0 d=2 scr=   0
t= 450s | ME: cr=    9 b=2( 5000hp) E/I/T/H=0/0/1/0 d=1 scr= 400 | OPP: cr=  297 b=2( 5000hp) E/I/T/H=3/8/5/0 d=3 scr=   0
t= 498s | ME: cr=  328 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr= 400 | OPP: cr=   97 b=2( 5000hp) E/I/T/H=3/12/7/0 d=3 scr=   0
```

- **vs `neon_high`** (seed=10919, biome=DesertIndustrial, size=192x192, swapped=false, dur=635s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("319s"), opp_fac=Some("233s"), my_scrap=200 vs opp=600, my_derr=1/1606cr vs opp=2/2294cr)
```text
t=  60s | ME: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr=  480 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0
t= 120s | ME: cr= 1000 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr= 1030 b=1( 2000hp) E/I/T/H=2/7/0/0 d=1 scr=   0
t= 180s | ME: cr=  933 b=1( 2000hp) E/I/T/H=3/15/0/0 d=1 scr=   0 | OPP: cr= 1810 b=1( 2000hp) E/I/T/H=2/8/0/0 d=1 scr=   0
t= 300s | ME: cr=   53 b=2( 2621hp) E/I/T/H=3/13/0/0 d=1 scr=   0 | OPP: cr=  270 b=2( 5000hp) E/I/T/H=3/8/2/0 d=1 scr=   0
t= 450s | ME: cr=  243 b=2( 5000hp) E/I/T/H=3/6/1/0 d=1 scr=   0 | OPP: cr=  320 b=2( 5000hp) E/I/T/H=3/2/4/0 d=1 scr=   0
t= 600s | ME: cr=  125 b=2( 4232hp) E/I/T/H=1/1/0/0 d=0 scr= 200 | OPP: cr=  831 b=2( 5000hp) E/I/T/H=3/3/6/0 d=2 scr= 600
t= 634s | ME: cr=  230 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr= 200 | OPP: cr=   44 b=2( 5000hp) E/I/T/H=3/6/6/0 d=2 scr= 600
```

### `current`

- **vs `neon_high`** (seed=10903, biome=TemperateTown, size=256x256, swapped=false, dur=354s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("281s"), opp_fac=Some("200s"), my_scrap=0 vs opp=0, my_derr=0/0cr vs opp=2/1943cr)
```text
t=  60s | ME: cr=  300 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  900 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr= 1107 b=1( 2000hp) E/I/T/H=2/8/0/0 d=1 scr=   0
t= 180s | ME: cr= 1500 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=   55 b=2( 2564hp) E/I/T/H=2/8/0/0 d=2 scr=   0
t= 300s | ME: cr=  180 b=2( 5000hp) E/I/T/H=2/1/0/0 d=0 scr=   0 | OPP: cr=  195 b=2( 5000hp) E/I/T/H=3/14/3/0 d=2 scr=   0
t= 354s | ME: cr=   54 b=0(    0hp) E/I/T/H=0/1/0/0 d=0 scr=   0 | OPP: cr=   22 b=2( 5000hp) E/I/T/H=3/14/4/0 d=2 scr=   0
```

- **vs `neon_high`** (seed=10903, biome=TemperateTown, size=256x256, swapped=true, dur=563s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("277s"), opp_fac=Some("233s"), my_scrap=0 vs opp=200, my_derr=0/0cr vs opp=2/3023cr)
```text
t=  60s | ME: cr=  300 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  900 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr= 1052 b=1( 2000hp) E/I/T/H=2/8/0/0 d=1 scr=   0
t= 180s | ME: cr= 1500 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr= 2090 b=1( 2000hp) E/I/T/H=2/8/0/0 d=2 scr=   0
t= 300s | ME: cr=   20 b=2( 5000hp) E/I/T/H=3/4/0/0 d=0 scr=   0 | OPP: cr=   30 b=2( 5000hp) E/I/T/H=3/8/2/0 d=2 scr=   0
t= 450s | ME: cr=  321 b=2( 5000hp) E/I/T/H=3/3/1/0 d=0 scr=   0 | OPP: cr=  390 b=2( 5000hp) E/I/T/H=3/6/3/0 d=2 scr=   0
t= 562s | ME: cr=   80 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr=   0 | OPP: cr=  551 b=2( 5000hp) E/I/T/H=3/8/6/0 d=2 scr= 200
```

