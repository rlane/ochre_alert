# Competitive Model League — Round 3 (`mode=1v1`, `suite=mini`)

## Standings (Anchored at `baseline_v0 = 1000.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `opus_med` | **1900.8** | 86.0% | 45-5-6 | 86.5 / 120.0 | 0 | 434.1s | 293 cr | 28.9 |
| **#2** | `carbon_med` | **1754.3** | 71.0% | 37-13-6 | 59.4 / 120.0 | 0 | 279.4s | 585 cr | 24.5 |
| **#3** | `sonnet_high` | **1723.4** | 67.1% | 34-15-7 | 52.9 / 120.0 | 0 | 304.9s | 600 cr | 32.0 |
| **#4** | `neon_high` | **1688.7** | 63.2% | 34-19-3 | 62.4 / 120.0 | 0 | 260.1s | 321 cr | 27.9 |
| **#5** | `helium_high` | **1570.2** | 49.2% | 24-25-7 | 51.0 / 120.0 | 0 | 278.7s | 572 cr | 29.3 |
| **#6** | `hydrogen_high` | **1438.8** | 34.1% | 16-35-5 | 63.7 / 120.0 | 0 | 259.0s | 407 cr | 31.6 |
| **#7** | `champion_v3` | **1355.7** | 26.1% | 12-39-5 | 60.3 / 120.0 | 0 | 294.7s | 327 cr | 37.1 |
| **#8** | `baseline_v0` | **1000.0** | 3.3% | 0-51-5 | 37.4 / 120.0 | 0 | 412.8s | 163 cr | 58.4 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `opus_med` | `carbon_med` | `sonnet_high` | `neon_high` | `helium_high` | `hydrogen_high` | `champion_v3` | `baseline_v0` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | — | 87.9% | 38.1% | 82.3% | 93.4% | 100.0% | 100.0% | 100.0% |
| `carbon_med` | 12.1% | — | 42.7% | 62.5% | 84.2% | 100.0% | 100.0% | 95.7% |
| `sonnet_high` | 61.9% | 57.3% | — | 56.5% | 56.3% | 75.0% | 68.9% | 93.6% |
| `neon_high` | 17.7% | 37.5% | 43.5% | — | 68.9% | 87.5% | 87.5% | 100.0% |
| `helium_high` | 6.6% | 15.8% | 43.7% | 31.1% | — | 59.4% | 87.5% | 100.0% |
| `hydrogen_high` | 0.0% | 0.0% | 25.0% | 12.5% | 40.6% | — | 64.5% | 96.4% |
| `champion_v3` | 0.0% | 0.0% | 31.1% | 12.5% | 12.5% | 35.5% | — | 91.1% |
| `baseline_v0` | 0.0% | 4.3% | 6.4% | 0.0% | 0.0% | 3.6% | 8.9% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `opus_med`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=826s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("407s"), opp_fac=Some("345s"), my_scrap=200 vs opp=400)
```text
t=  60s | ME: cr=  100 b=1( 4000hp) E/I/T/H=1/8/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=   60 b=1( 4000hp) E/I/T/H=1/18/0/0 scr=   0 | OPP: cr=  840 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 180s | ME: cr=  160 b=1( 4000hp) E/I/T/H=2/17/0/0 scr=   0 | OPP: cr=  860 b=1( 4000hp) E/I/T/H=2/10/0/0 scr=   0
t= 300s | ME: cr= 1402 b=1( 4000hp) E/I/T/H=2/17/0/0 scr=   0 | OPP: cr= 2060 b=1( 4000hp) E/I/T/H=2/10/0/0 scr=   0
t= 450s | ME: cr=   92 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0 | OPP: cr=  320 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0
t= 600s | ME: cr=  262 b=2(10000hp) E/I/T/H=2/9/1/0 scr= 200 | OPP: cr=   56 b=2(10000hp) E/I/T/H=2/5/2/0 scr= 200
t= 826s | ME: cr=   33 b=0(    0hp) E/I/T/H=1/0/0/0 scr= 200 | OPP: cr=  173 b=2(10000hp) E/I/T/H=2/6/4/0 scr= 400
```

- **vs `sonnet_high`** (seed=101, biome=TemperateTown, dur=730s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("406s"), opp_fac=Some("383s"), my_scrap=0 vs opp=800)
```text
t=  60s | ME: cr=  100 b=1( 4000hp) E/I/T/H=1/8/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=   60 b=1( 4000hp) E/I/T/H=1/17/0/0 scr=   0 | OPP: cr=  440 b=1( 4000hp) E/I/T/H=2/10/0/0 scr=   0
t= 180s | ME: cr=  160 b=1( 4000hp) E/I/T/H=2/17/0/0 scr=   0 | OPP: cr=  400 b=1( 4000hp) E/I/T/H=2/17/0/0 scr=   0
t= 300s | ME: cr= 1401 b=1( 4000hp) E/I/T/H=2/17/0/0 scr=   0 | OPP: cr= 1600 b=1( 4000hp) E/I/T/H=2/18/0/0 scr=   0
t= 450s | ME: cr=  371 b=2(10000hp) E/I/T/H=2/8/1/0 scr=   0 | OPP: cr=  100 b=2(10000hp) E/I/T/H=2/18/1/0 scr=   0
t= 600s | ME: cr=  101 b=2(10000hp) E/I/T/H=2/9/3/0 scr=   0 | OPP: cr=  300 b=2(10000hp) E/I/T/H=2/11/5/0 scr= 400
t= 730s | ME: cr=  254 b=0(    0hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=  118 b=2(10000hp) E/I/T/H=4/6/7/0 scr= 800
```

### `carbon_med`

- **vs `neon_high`** (seed=105, biome=DesertIndustrial, dur=535s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("237s"), opp_fac=Some("245s"), my_scrap=0 vs opp=0)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  480 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 120s | ME: cr= 1172 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1080 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 180s | ME: cr= 1832 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1737 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 300s | ME: cr=   72 b=2(10000hp) E/I/T/H=2/4/2/0 scr=   0 | OPP: cr=  377 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0
t= 450s | ME: cr=   22 b=2( 8112hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=   27 b=2(10000hp) E/I/T/H=2/3/2/0 scr=   0
t= 535s | ME: cr=  157 b=0(    0hp) E/I/T/H=0/0/1/0 scr=   0 | OPP: cr=    2 b=2(10000hp) E/I/T/H=2/6/3/0 scr=   0
```

- **vs `neon_high`** (seed=114, biome=UrbanRiver, dur=817s, my_score=0.0%, my_bldg_hp=0 vs opp=15000, my_fac=Some("249s"), opp_fac=Some("251s"), my_scrap=800 vs opp=1200)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1788 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  360 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0 | OPP: cr=   28 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=  400 b=2(10000hp) E/I/T/H=3/8/4/0 scr= 400 | OPP: cr=  294 b=2(10000hp) E/I/T/H=2/4/3/0 scr=   0
t= 600s | ME: cr=  140 b=2(10000hp) E/I/T/H=3/6/2/0 scr= 400 | OPP: cr=  494 b=2(10000hp) E/I/T/H=2/3/3/0 scr=   0
t= 817s | ME: cr=   10 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 800 | OPP: cr=  198 b=3(15000hp) E/I/T/H=3/3/2/0 scr=1200
```

### `sonnet_high`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=852s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("263s"), opp_fac=Some("247s"), my_scrap=400 vs opp=400)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1080 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1680 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1804 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=   40 b=2(10000hp) E/I/T/H=2/5/0/0 scr=   0 | OPP: cr=   66 b=2(10000hp) E/I/T/H=2/5/2/0 scr=   0
t= 450s | ME: cr=  260 b=2(10000hp) E/I/T/H=2/6/2/0 scr=   0 | OPP: cr=   26 b=2(10000hp) E/I/T/H=2/2/2/0 scr=   0
t= 600s | ME: cr=  200 b=2(10000hp) E/I/T/H=2/6/3/0 scr= 200 | OPP: cr=  146 b=2(10000hp) E/I/T/H=2/5/3/0 scr=   0
t= 852s | ME: cr=  702 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 400 | OPP: cr=  353 b=2(10000hp) E/I/T/H=2/7/4/0 scr= 400
```

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=409s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=None, opp_fac=Some("239s"), my_scrap=0 vs opp=0)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1808 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr= 2360 b=1( 4000hp) E/I/T/H=3/8/0/0 scr=   0 | OPP: cr=   48 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 408s | ME: cr= 1966 b=0(    0hp) E/I/T/H=0/2/0/0 scr=   0 | OPP: cr=  362 b=2(10000hp) E/I/T/H=2/5/3/0 scr=   0
```

### `neon_high`

- **vs `carbon_med`** (seed=101, biome=TemperateTown, dur=687s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("247s"), opp_fac=Some("249s"), my_scrap=200 vs opp=800)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1804 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=   66 b=2(10000hp) E/I/T/H=2/5/2/0 scr=   0 | OPP: cr=  360 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0
t= 450s | ME: cr=  266 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0 | OPP: cr=   80 b=2(10000hp) E/I/T/H=3/6/2/0 scr= 800
t= 600s | ME: cr=  146 b=2(10000hp) E/I/T/H=1/2/1/0 scr= 200 | OPP: cr=   60 b=2(10000hp) E/I/T/H=3/7/3/0 scr= 800
t= 687s | ME: cr=   32 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 200 | OPP: cr=  212 b=2(10000hp) E/I/T/H=3/5/6/0 scr= 800
```

- **vs `carbon_med`** (seed=101, biome=TemperateTown, dur=822s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("248s"), opp_fac=Some("248s"), my_scrap=400 vs opp=1200)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  280 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0 | OPP: cr=  360 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0
t= 450s | ME: cr=  292 b=2(10000hp) E/I/T/H=2/4/2/0 scr=   0 | OPP: cr=  160 b=2(10000hp) E/I/T/H=3/6/4/0 scr= 400
t= 600s | ME: cr=  322 b=2(10000hp) E/I/T/H=2/5/1/0 scr= 400 | OPP: cr=  140 b=2(10000hp) E/I/T/H=3/5/2/0 scr= 800
t= 821s | ME: cr=   58 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 400 | OPP: cr=  515 b=2(10000hp) E/I/T/H=3/5/4/0 scr=1200
```

### `helium_high`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=846s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("249s"), opp_fac=Some("248s"), my_scrap=600 vs opp=800)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 180s | ME: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1760 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 300s | ME: cr=  360 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0 | OPP: cr=  200 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=  180 b=2(10000hp) E/I/T/H=2/4/2/0 scr=   0 | OPP: cr=   17 b=2(10000hp) E/I/T/H=2/4/3/0 scr=   0
t= 600s | ME: cr=   40 b=2(10000hp) E/I/T/H=2/4/3/0 scr= 400 | OPP: cr=  137 b=2(10000hp) E/I/T/H=2/5/3/0 scr= 400
t= 845s | ME: cr=   59 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 600 | OPP: cr=  128 b=2(10000hp) E/I/T/H=2/6/4/0 scr= 800
```

- **vs `neon_high`** (seed=105, biome=DesertIndustrial, dur=632s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("257s"), opp_fac=Some("236s"), my_scrap=400 vs opp=0)
```text
t=  60s | ME: cr=  480 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0 | OPP: cr=  480 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 120s | ME: cr= 1080 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0 | OPP: cr= 1110 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 180s | ME: cr= 1680 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0 | OPP: cr= 1803 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 300s | ME: cr=  280 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0 | OPP: cr=   83 b=2(10000hp) E/I/T/H=2/6/2/0 scr=   0
t= 450s | ME: cr=  220 b=2(10000hp) E/I/T/H=2/2/0/0 scr= 200 | OPP: cr=   43 b=2(10000hp) E/I/T/H=2/4/2/0 scr=   0
t= 600s | ME: cr=  140 b=1( 4139hp) E/I/T/H=0/0/0/0 scr= 400 | OPP: cr=  323 b=2(10000hp) E/I/T/H=2/6/3/0 scr=   0
t= 631s | ME: cr=   57 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 400 | OPP: cr=  224 b=2(10000hp) E/I/T/H=2/7/4/0 scr=   0
```

### `hydrogen_high`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=707s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("248s"), opp_fac=Some("248s"), my_scrap=800 vs opp=0)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 180s | ME: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1760 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 300s | ME: cr=  280 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0 | OPP: cr=  200 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=  180 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0 | OPP: cr=   71 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0
t= 600s | ME: cr=   80 b=2(10000hp) E/I/T/H=2/4/0/0 scr= 800 | OPP: cr=  191 b=2(10000hp) E/I/T/H=2/5/3/0 scr=   0
t= 706s | ME: cr=   30 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 800 | OPP: cr=  115 b=2(10000hp) E/I/T/H=2/6/4/0 scr=   0
```

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=894s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("248s"), opp_fac=Some("248s"), my_scrap=800 vs opp=1400)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  200 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0 | OPP: cr=  280 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=  200 b=2(10000hp) E/I/T/H=1/5/2/0 scr= 600 | OPP: cr=  346 b=2(10000hp) E/I/T/H=2/6/2/0 scr= 200
t= 600s | ME: cr=  260 b=2(10000hp) E/I/T/H=2/5/2/0 scr= 600 | OPP: cr=  286 b=2(10000hp) E/I/T/H=2/4/2/0 scr= 400
t= 893s | ME: cr=   16 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 800 | OPP: cr=  469 b=2(10000hp) E/I/T/H=2/6/5/0 scr=1400
```

### `champion_v3`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=721s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("293s"), opp_fac=Some("317s"), my_scrap=800 vs opp=400)
```text
t=  60s | ME: cr=  300 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=  740 b=1( 4000hp) E/I/T/H=3/7/0/0 scr=   0 | OPP: cr=  840 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 180s | ME: cr= 1340 b=1( 4000hp) E/I/T/H=3/2/0/0 scr=   0 | OPP: cr=  884 b=1( 4000hp) E/I/T/H=2/10/0/0 scr=   0
t= 300s | ME: cr=  180 b=2(10000hp) E/I/T/H=3/4/0/0 scr=   0 | OPP: cr=   77 b=2( 5894hp) E/I/T/H=2/10/0/0 scr=   0
t= 450s | ME: cr=  320 b=2(10000hp) E/I/T/H=3/4/1/0 scr=   0 | OPP: cr=   97 b=2(10000hp) E/I/T/H=2/5/3/0 scr=   0
t= 600s | ME: cr=   60 b=2(10000hp) E/I/T/H=1/2/0/0 scr= 400 | OPP: cr=   57 b=2(10000hp) E/I/T/H=2/5/2/0 scr= 400
t= 721s | ME: cr=  351 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 800 | OPP: cr=  451 b=2(10000hp) E/I/T/H=2/6/5/0 scr= 400
```

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=820s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("286s"), opp_fac=Some("255s"), my_scrap=1200 vs opp=1400)
```text
t=  60s | ME: cr=  300 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=  900 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1420 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr= 1708 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=   20 b=2(10000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=   43 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=  240 b=2(10000hp) E/I/T/H=3/5/2/0 scr= 400 | OPP: cr=  223 b=2(10000hp) E/I/T/H=2/3/1/0 scr= 400
t= 600s | ME: cr=  140 b=2(10000hp) E/I/T/H=3/5/1/0 scr= 800 | OPP: cr=  203 b=2(10000hp) E/I/T/H=2/7/3/0 scr=1400
t= 819s | ME: cr=  378 b=0(    0hp) E/I/T/H=0/0/0/0 scr=1200 | OPP: cr=  362 b=2(10000hp) E/I/T/H=2/6/4/0 scr=1400
```

### `baseline_v0`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=553s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=None, opp_fac=Some("258s"), my_scrap=0 vs opp=0)
```text
t=  60s | ME: cr=  300 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=  500 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  920 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 180s | ME: cr= 1100 b=1( 4000hp) E/I/T/H=3/4/0/0 scr=   0 | OPP: cr= 1564 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 300s | ME: cr=  300 b=2( 8844hp) E/I/T/H=3/4/0/0 scr=   0 | OPP: cr=  306 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0
t= 450s | ME: cr=   20 b=2( 5287hp) E/I/T/H=0/1/0/0 scr=   0 | OPP: cr=  746 b=2(10000hp) E/I/T/H=2/6/3/0 scr=   0
t= 552s | ME: cr=    6 b=0(    0hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr= 1977 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0
```

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=503s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=None, opp_fac=Some("268s"), my_scrap=0 vs opp=0)
```text
t=  60s | ME: cr=  300 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=  500 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  920 b=1( 4000hp) E/I/T/H=2/5/0/0 scr=   0
t= 180s | ME: cr=  700 b=1( 4000hp) E/I/T/H=3/4/0/0 scr=   0 | OPP: cr= 1488 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 300s | ME: cr= 1100 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  128 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0
t= 450s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/0/0/0 scr=   0 | OPP: cr=   18 b=2(10000hp) E/I/T/H=2/5/3/0 scr=   0
t= 503s | ME: cr=  811 b=0(    0hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=  122 b=2(10000hp) E/I/T/H=2/6/4/0 scr=   0
```

