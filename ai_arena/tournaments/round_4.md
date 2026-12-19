# Competitive Model League — Round 4 (`mode=1v1`, `suite=mini`)

## Standings (Anchored at `baseline_v0 = 1000.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `opus_med` | **1863.8** | 87.9% | 44-3-9 | 90.6 / 120.0 | 0 | 430.1s | 360 cr | 29.6 |
| **#2** | `sonnet_high` | **1716.2** | 74.4% | 38-11-7 | 52.9 / 120.0 | 0 | 274.6s | 533 cr | 32.3 |
| **#3** | `carbon_med` | **1604.3** | 61.2% | 30-17-9 | 59.9 / 120.0 | 0 | 284.5s | 600 cr | 26.6 |
| **#4** | `helium_high` | **1552.7** | 54.9% | 27-21-8 | 64.2 / 120.0 | 0 | 279.3s | 718 cr | 37.7 |
| **#5** | `neon_high` | **1486.6** | 46.9% | 25-29-2 | 66.0 / 120.0 | 0 | 257.7s | 364 cr | 33.8 |
| **#6** | `hydrogen_high` | **1405.5** | 36.9% | 20-35-1 | 68.6 / 120.0 | 0 | 294.2s | 374 cr | 38.4 |
| **#7** | `champion_v3` | **1381.5** | 33.8% | 17-35-4 | 50.7 / 120.0 | 0 | 302.5s | 238 cr | 34.0 |
| **#8** | `baseline_v0` | **1000.0** | 4.2% | 0-50-6 | 36.6 / 110.0 | 0 | 361.1s | 299 cr | 63.6 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `opus_med` | `sonnet_high` | `carbon_med` | `helium_high` | `neon_high` | `hydrogen_high` | `champion_v3` | `baseline_v0` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | — | 87.3% | 90.0% | 76.9% | 87.5% | 100.0% | 82.9% | 90.9% |
| `sonnet_high` | 12.7% | — | 69.9% | 68.9% | 75.0% | 100.0% | 100.0% | 94.3% |
| `carbon_med` | 10.0% | 30.1% | — | 68.6% | 75.0% | 62.5% | 87.5% | 94.4% |
| `helium_high` | 23.1% | 31.1% | 31.4% | — | 43.9% | 54.5% | 100.0% | 100.0% |
| `neon_high` | 12.5% | 25.0% | 25.0% | 56.1% | — | 62.5% | 46.9% | 100.0% |
| `hydrogen_high` | 0.0% | 0.0% | 37.5% | 45.5% | 37.5% | — | 37.5% | 100.0% |
| `champion_v3` | 17.1% | 0.0% | 12.5% | 0.0% | 53.1% | 62.5% | — | 91.1% |
| `baseline_v0` | 9.1% | 5.7% | 5.6% | 0.0% | 0.0% | 0.0% | 8.9% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `opus_med`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=757s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("503s"), opp_fac=Some("466s"), my_scrap=0 vs opp=0)
```text
t=  60s | ME: cr=  100 b=1( 4000hp) E/I/T/H=1/8/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=   60 b=1( 4000hp) E/I/T/H=1/17/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr=   20 b=1( 4000hp) E/I/T/H=1/13/0/0 scr=   0 | OPP: cr= 1104 b=1( 4000hp) E/I/T/H=1/2/0/0 scr=   0
t= 300s | ME: cr=  400 b=1( 4000hp) E/I/T/H=2/8/0/0 scr=   0 | OPP: cr=  444 b=1( 4000hp) E/I/T/H=3/8/0/0 scr=   0
t= 450s | ME: cr= 1996 b=1( 4000hp) E/I/T/H=2/8/0/0 scr=   0 | OPP: cr= 2203 b=1( 4000hp) E/I/T/H=3/8/0/0 scr=   0
t= 600s | ME: cr=   66 b=2(10000hp) E/I/T/H=1/4/1/0 scr=   0 | OPP: cr=  363 b=2(10000hp) E/I/T/H=3/8/2/0 scr=   0
t= 756s | ME: cr=  129 b=0(    0hp) E/I/T/H=1/0/0/0 scr=   0 | OPP: cr=   82 b=2(10000hp) E/I/T/H=3/6/4/0 scr=   0
```

- **vs `helium_high`** (seed=109, biome=SnowyAlpine, dur=959s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("451s"), opp_fac=Some("446s"), my_scrap=400 vs opp=1600)
```text
t=  60s | ME: cr=  100 b=1( 4000hp) E/I/T/H=1/8/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=   60 b=1( 4000hp) E/I/T/H=1/17/0/0 scr=   0 | OPP: cr=  920 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr=   80 b=1( 4000hp) E/I/T/H=2/7/0/0 scr=   0 | OPP: cr=  320 b=1( 4000hp) E/I/T/H=2/5/0/0 scr=   0
t= 300s | ME: cr=  914 b=1( 4000hp) E/I/T/H=2/5/0/0 scr=   0 | OPP: cr=  880 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 450s | ME: cr=  364 b=2( 9751hp) E/I/T/H=2/5/0/0 scr=   0 | OPP: cr=  329 b=2(10000hp) E/I/T/H=2/3/0/0 scr=   0
t= 600s | ME: cr=   74 b=2(10000hp) E/I/T/H=3/4/2/0 scr=   0 | OPP: cr=  299 b=2(10000hp) E/I/T/H=2/5/2/0 scr=   0
t= 900s | ME: cr=  174 b=2(10000hp) E/I/T/H=3/1/1/0 scr= 400 | OPP: cr=  139 b=2(10000hp) E/I/T/H=3/11/4/0 scr=1600
t= 959s | ME: cr=  268 b=0(    0hp) E/I/T/H=1/0/0/0 scr= 400 | OPP: cr=   73 b=2(10000hp) E/I/T/H=3/11/5/0 scr=1600
```

### `sonnet_high`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=463s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("247s"), opp_fac=Some("247s"), my_scrap=0 vs opp=0)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1724 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1803 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 300s | ME: cr=   44 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0 | OPP: cr=   66 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=  434 b=1( 1932hp) E/I/T/H=0/1/0/0 scr=   0 | OPP: cr=  306 b=2(10000hp) E/I/T/H=3/6/3/0 scr=   0
t= 462s | ME: cr=  576 b=0(    0hp) E/I/T/H=0/1/0/0 scr=   0 | OPP: cr=   61 b=2(10000hp) E/I/T/H=3/6/3/0 scr=   0
```

- **vs `neon_high`** (seed=109, biome=SnowyAlpine, dur=463s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("247s"), opp_fac=Some("247s"), my_scrap=0 vs opp=0)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1724 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1803 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 300s | ME: cr=   44 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0 | OPP: cr=   66 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=  434 b=1( 1932hp) E/I/T/H=0/1/0/0 scr=   0 | OPP: cr=  306 b=2(10000hp) E/I/T/H=3/6/3/0 scr=   0
t= 462s | ME: cr=  576 b=0(    0hp) E/I/T/H=0/1/0/0 scr=   0 | OPP: cr=   61 b=2(10000hp) E/I/T/H=3/6/3/0 scr=   0
```

### `carbon_med`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=480s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("307s"), opp_fac=Some("239s"), my_scrap=200 vs opp=0)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=  960 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1260 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1807 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  160 b=2( 8342hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=   47 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=  180 b=1( 4492hp) E/I/T/H=1/0/0/0 scr= 200 | OPP: cr=  317 b=2(10000hp) E/I/T/H=3/5/3/0 scr=   0
t= 480s | ME: cr=   84 b=0(    0hp) E/I/T/H=1/0/0/0 scr= 200 | OPP: cr=   92 b=2(10000hp) E/I/T/H=3/6/4/0 scr=   0
```

- **vs `neon_high`** (seed=109, biome=SnowyAlpine, dur=665s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("237s"), opp_fac=Some("248s"), my_scrap=200 vs opp=800)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1165 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1825 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0 | OPP: cr= 1803 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=   65 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0 | OPP: cr=   65 b=2(10000hp) E/I/T/H=2/5/2/0 scr=   0
t= 450s | ME: cr=  235 b=2(10000hp) E/I/T/H=3/3/1/0 scr=   0 | OPP: cr=  245 b=2(10000hp) E/I/T/H=3/5/2/0 scr=   0
t= 600s | ME: cr=   45 b=2( 8533hp) E/I/T/H=0/0/0/0 scr= 200 | OPP: cr=  205 b=2(10000hp) E/I/T/H=3/6/4/0 scr= 800
t= 664s | ME: cr=  117 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 200 | OPP: cr=  182 b=2(10000hp) E/I/T/H=3/6/5/0 scr= 800
```

### `helium_high`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=558s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("247s"), opp_fac=Some("247s"), my_scrap=0 vs opp=0)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1804 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  399 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0 | OPP: cr=   67 b=2(10000hp) E/I/T/H=2/5/2/0 scr=   0
t= 450s | ME: cr=   69 b=2( 9680hp) E/I/T/H=0/2/0/0 scr=   0 | OPP: cr=   87 b=2(10000hp) E/I/T/H=3/6/3/0 scr=   0
t= 558s | ME: cr=  219 b=0(    0hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=  186 b=2(10000hp) E/I/T/H=3/6/5/0 scr=   0
```

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=685s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("246s"), opp_fac=Some("233s"), my_scrap=600 vs opp=400)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1174 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1762 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1843 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=   82 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0 | OPP: cr=  123 b=2(10000hp) E/I/T/H=2/5/2/0 scr=   0
t= 450s | ME: cr=   72 b=2(10000hp) E/I/T/H=2/5/1/0 scr= 200 | OPP: cr=  383 b=2(10000hp) E/I/T/H=3/5/1/0 scr=   0
t= 600s | ME: cr=  162 b=2(10000hp) E/I/T/H=2/5/1/0 scr= 200 | OPP: cr=   23 b=2(10000hp) E/I/T/H=3/9/3/0 scr= 400
t= 684s | ME: cr=   34 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 600 | OPP: cr=  401 b=2(10000hp) E/I/T/H=3/5/5/0 scr= 400
```

### `neon_high`

- **vs `carbon_med`** (seed=101, biome=TemperateTown, dur=628s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("248s"), opp_fac=Some("250s"), my_scrap=200 vs opp=800)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1803 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1781 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 300s | ME: cr=   65 b=2(10000hp) E/I/T/H=2/5/2/0 scr=   0 | OPP: cr=   21 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0
t= 450s | ME: cr=   85 b=2(10000hp) E/I/T/H=3/5/1/0 scr=   0 | OPP: cr=  251 b=2(10000hp) E/I/T/H=4/6/4/0 scr= 400
t= 600s | ME: cr=    5 b=2( 5307hp) E/I/T/H=0/0/0/0 scr= 200 | OPP: cr=   30 b=2(10000hp) E/I/T/H=4/9/5/0 scr= 800
t= 627s | ME: cr=  340 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 200 | OPP: cr=  365 b=2(10000hp) E/I/T/H=4/9/6/0 scr= 800
```

- **vs `carbon_med`** (seed=105, biome=DesertIndustrial, dur=583s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("245s"), opp_fac=Some("233s"), my_scrap=0 vs opp=400)
```text
t=  60s | ME: cr=  480 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1080 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0 | OPP: cr= 1172 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1735 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0 | OPP: cr= 1840 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  375 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0 | OPP: cr=  120 b=2(10000hp) E/I/T/H=2/5/2/0 scr=   0
t= 450s | ME: cr=    5 b=2(10000hp) E/I/T/H=3/7/1/0 scr=   0 | OPP: cr=  320 b=2(10000hp) E/I/T/H=3/6/3/0 scr= 200
t= 582s | ME: cr=  385 b=0(    0hp) E/I/T/H=0/1/0/0 scr=   0 | OPP: cr=  112 b=2(10000hp) E/I/T/H=3/7/6/0 scr= 400
```

### `hydrogen_high`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=696s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("264s"), opp_fac=Some("237s"), my_scrap=400 vs opp=400)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1080 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0 | OPP: cr= 1174 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1680 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1834 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  120 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0 | OPP: cr=   74 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=  220 b=2(10000hp) E/I/T/H=2/4/2/0 scr= 200 | OPP: cr=   24 b=2(10000hp) E/I/T/H=3/4/2/0 scr=   0
t= 600s | ME: cr=  120 b=2(10000hp) E/I/T/H=1/4/0/0 scr= 400 | OPP: cr=   34 b=2(10000hp) E/I/T/H=3/5/2/0 scr= 400
t= 695s | ME: cr=  335 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 400 | OPP: cr=   44 b=2(10000hp) E/I/T/H=3/6/4/0 scr= 400
```

- **vs `neon_high`** (seed=105, biome=DesertIndustrial, dur=497s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("264s"), opp_fac=Some("236s"), my_scrap=0 vs opp=200)
```text
t=  60s | ME: cr=  480 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0 | OPP: cr=  480 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 120s | ME: cr= 1080 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0 | OPP: cr= 1110 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 180s | ME: cr= 1680 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1803 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 300s | ME: cr=  280 b=2(10000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=   83 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0
t= 450s | ME: cr=   20 b=1( 4077hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=  343 b=2(10000hp) E/I/T/H=3/7/3/0 scr=   0
t= 496s | ME: cr=   89 b=0(    0hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=   66 b=2(10000hp) E/I/T/H=3/9/4/0 scr= 200
```

### `champion_v3`

- **vs `neon_high`** (seed=105, biome=DesertIndustrial, dur=847s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("293s"), opp_fac=Some("245s"), my_scrap=600 vs opp=2200)
```text
t=  60s | ME: cr=  220 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  480 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 120s | ME: cr=  740 b=1( 4000hp) E/I/T/H=3/6/0/0 scr=   0 | OPP: cr= 1080 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1340 b=1( 4000hp) E/I/T/H=3/6/0/0 scr=   0 | OPP: cr= 1735 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  340 b=2(10000hp) E/I/T/H=3/6/0/0 scr=   0 | OPP: cr=  295 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0
t= 450s | ME: cr=  400 b=2(10000hp) E/I/T/H=3/4/0/0 scr=   0 | OPP: cr=   85 b=2(10000hp) E/I/T/H=2/6/2/0 scr= 200
t= 600s | ME: cr=  380 b=2(10000hp) E/I/T/H=3/5/1/0 scr= 400 | OPP: cr=   75 b=2(10000hp) E/I/T/H=3/3/2/0 scr=1200
t= 846s | ME: cr=  328 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 600 | OPP: cr=   30 b=2(10000hp) E/I/T/H=3/6/3/0 scr=2200
```

- **vs `neon_high`** (seed=105, biome=DesertIndustrial, dur=852s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("300s"), opp_fac=Some("244s"), my_scrap=400 vs opp=2200)
```text
t=  60s | ME: cr=  220 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  480 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 120s | ME: cr=  660 b=1( 4000hp) E/I/T/H=3/7/0/0 scr=   0 | OPP: cr= 1027 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 180s | ME: cr= 1260 b=1( 4000hp) E/I/T/H=3/7/0/0 scr=   0 | OPP: cr= 1710 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 300s | ME: cr=  260 b=2(10000hp) E/I/T/H=3/7/0/0 scr=   0 | OPP: cr=   70 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0
t= 450s | ME: cr=   80 b=2(10000hp) E/I/T/H=2/7/2/0 scr= 400 | OPP: cr=   50 b=2(10000hp) E/I/T/H=3/6/2/0 scr= 600
t= 600s | ME: cr=  140 b=2(10000hp) E/I/T/H=2/6/1/0 scr= 400 | OPP: cr=   10 b=2(10000hp) E/I/T/H=3/8/1/0 scr=1000
t= 852s | ME: cr=   22 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 400 | OPP: cr=  337 b=2(10000hp) E/I/T/H=3/6/4/0 scr=2200
```

### `baseline_v0`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=474s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=None, opp_fac=Some("258s"), my_scrap=0 vs opp=0)
```text
t=  60s | ME: cr=  300 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=  500 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  920 b=1( 4000hp) E/I/T/H=2/5/0/0 scr=   0
t= 180s | ME: cr=  940 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr= 1563 b=1( 4000hp) E/I/T/H=2/5/0/0 scr=   0
t= 300s | ME: cr= 1820 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  306 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0
t= 450s | ME: cr=   40 b=1( 1306hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=  646 b=2(10000hp) E/I/T/H=3/6/2/0 scr=   0
t= 473s | ME: cr=   38 b=0(    0hp) E/I/T/H=0/3/0/0 scr=   0 | OPP: cr=  931 b=2(10000hp) E/I/T/H=3/6/2/0 scr=   0
```

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=812s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("341s"), opp_fac=Some("246s"), my_scrap=200 vs opp=800)
```text
t=  60s | ME: cr=  300 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=  740 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 180s | ME: cr= 1180 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr= 1728 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 300s | ME: cr= 2220 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  288 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=  400 b=2(10000hp) E/I/T/H=4/4/1/0 scr= 200 | OPP: cr=  358 b=2(10000hp) E/I/T/H=3/5/1/0 scr= 200
t= 600s | ME: cr=   60 b=2(10000hp) E/I/T/H=0/5/0/0 scr= 200 | OPP: cr=  128 b=2(10000hp) E/I/T/H=3/7/3/0 scr= 800
t= 812s | ME: cr=   24 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 200 | OPP: cr=   64 b=2(10000hp) E/I/T/H=3/6/4/0 scr= 800
```

