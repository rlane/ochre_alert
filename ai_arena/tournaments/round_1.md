# Competitive Model League — Round 1 (`mode=1v1`, `suite=mini`)

## Standings (Anchored at `baseline_v0 = 1000.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `carbon_med` | **2230.1** | 95.6% | 53-2-1 | 50.1 / 120.0 | 0 | 286.6s | 357 cr | 17.1 |
| **#2** | `opus_med` | **1888.7** | 69.7% | 30-10-16 | 77.9 / 120.0 | 0 | 328.7s | 629 cr | 38.9 |
| **#3** | `hydrogen_high` | **1792.2** | 59.3% | 26-18-12 | 68.7 / 120.0 | 0 | 273.2s | 621 cr | 39.1 |
| **#4** | `helium_high` | **1783.7** | 58.5% | 30-20-6 | 48.8 / 120.0 | 0 | 286.9s | 509 cr | 30.5 |
| **#5** | `neon_high` | **1783.3** | 58.5% | 31-21-4 | 51.5 / 120.0 | 0 | 272.8s | 296 cr | 29.8 |
| **#6** | `sonnet_high` | **1543.4** | 33.1% | 13-31-12 | 93.2 / 120.0 | 0 | 627.8s | 168 cr | 92.1 |
| **#7** | `champion_v3` | **1437.0** | 24.2% | 11-38-7 | 61.9 / 120.0 | 0 | 293.2s | 339 cr | 51.0 |
| **#8** | `baseline_v0` | **1000.0** | 1.1% | 0-54-2 | 37.6 / 90.0 | 0 | 472.0s | 133 cr | 61.5 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `carbon_med` | `opus_med` | `hydrogen_high` | `helium_high` | `neon_high` | `sonnet_high` | `champion_v3` | `baseline_v0` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `carbon_med` | — | 87.5% | 100.0% | 87.5% | 100.0% | 94.1% | 100.0% | 100.0% |
| `opus_med` | 12.5% | — | 73.1% | 78.8% | 63.0% | 63.2% | 97.2% | 100.0% |
| `hydrogen_high` | 0.0% | 26.9% | — | 72.1% | 52.7% | 90.8% | 72.8% | 100.0% |
| `helium_high` | 12.5% | 21.2% | 27.9% | — | 75.0% | 87.5% | 87.5% | 97.7% |
| `neon_high` | 0.0% | 37.0% | 47.3% | 25.0% | — | 100.0% | 100.0% | 100.0% |
| `sonnet_high` | 5.9% | 36.8% | 9.2% | 12.5% | 0.0% | — | 73.1% | 94.4% |
| `champion_v3` | 0.0% | 2.8% | 27.2% | 12.5% | 0.0% | 26.9% | — | 100.0% |
| `baseline_v0` | 0.0% | 0.0% | 0.0% | 2.3% | 0.0% | 5.6% | 0.0% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `carbon_med`

- **vs `helium_high`** (seed=105, biome=DesertIndustrial, dur=569s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("248s"), opp_fac=Some("257s"), my_scrap=400 vs opp=400)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  480 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1080 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 180s | ME: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1680 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 300s | ME: cr=  360 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0 | OPP: cr=  200 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0
t= 450s | ME: cr=   80 b=2(10000hp) E/I/T/H=1/3/0/0 scr= 400 | OPP: cr=  260 b=2(10000hp) E/I/T/H=2/5/2/0 scr=   0
t= 568s | ME: cr=  270 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 400 | OPP: cr=   10 b=2(10000hp) E/I/T/H=2/10/4/0 scr= 400
```

- **vs `opus_med`** (seed=105, biome=DesertIndustrial, dur=1000s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("248s"), opp_fac=Some("264s"), my_scrap=1800 vs opp=1000)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  400 b=1( 4000hp) E/I/T/H=2/5/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1000 b=1( 4000hp) E/I/T/H=2/5/0/0 scr=   0
t= 180s | ME: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1600 b=1( 4000hp) E/I/T/H=2/5/0/0 scr=   0
t= 300s | ME: cr=  360 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0 | OPP: cr=   40 b=2(10000hp) E/I/T/H=2/6/1/0 scr=   0
t= 450s | ME: cr=  300 b=2(10000hp) E/I/T/H=2/4/1/0 scr= 200 | OPP: cr=  220 b=2(10000hp) E/I/T/H=2/5/2/0 scr= 200
t= 600s | ME: cr=  100 b=2(10000hp) E/I/T/H=3/4/1/0 scr= 600 | OPP: cr=  160 b=2(10000hp) E/I/T/H=2/7/2/0 scr= 400
t= 900s | ME: cr=  240 b=2(10000hp) E/I/T/H=2/3/2/0 scr=1800 | OPP: cr=  200 b=2(10000hp) E/I/T/H=2/7/2/0 scr= 600
t=1000s | ME: cr=   21 b=0(    0hp) E/I/T/H=0/0/0/0 scr=1800 | OPP: cr=  161 b=2(10000hp) E/I/T/H=2/8/4/0 scr=1000
```

### `opus_med`

- **vs `neon_high`** (seed=105, biome=DesertIndustrial, dur=682s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("264s"), opp_fac=Some("255s"), my_scrap=800 vs opp=200)
```text
t=  60s | ME: cr=  400 b=1( 4000hp) E/I/T/H=2/5/0/0 scr=   0 | OPP: cr=  480 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 120s | ME: cr= 1000 b=1( 4000hp) E/I/T/H=2/5/0/0 scr=   0 | OPP: cr= 1080 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 180s | ME: cr= 1600 b=1( 4000hp) E/I/T/H=2/5/0/0 scr=   0 | OPP: cr= 1680 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 300s | ME: cr=   40 b=2(10000hp) E/I/T/H=2/6/0/0 scr=   0 | OPP: cr=  200 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0
t= 450s | ME: cr=   40 b=2(10000hp) E/I/T/H=2/1/0/0 scr= 400 | OPP: cr=  280 b=2(10000hp) E/I/T/H=2/4/1/0 scr= 200
t= 600s | ME: cr=   60 b=2(10000hp) E/I/T/H=1/0/0/0 scr= 800 | OPP: cr=   20 b=2(10000hp) E/I/T/H=2/2/3/0 scr= 200
t= 682s | ME: cr=   84 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 800 | OPP: cr=   44 b=2(10000hp) E/I/T/H=2/5/3/0 scr= 200
```

- **vs `neon_high`** (seed=114, biome=UrbanRiver, dur=770s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("273s"), opp_fac=Some("247s"), my_scrap=1000 vs opp=0)
```text
t=  60s | ME: cr=  480 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=  920 b=1( 4000hp) E/I/T/H=2/6/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 180s | ME: cr= 1520 b=1( 4000hp) E/I/T/H=2/6/0/0 scr=   0 | OPP: cr= 1760 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 300s | ME: cr=   40 b=2(10000hp) E/I/T/H=2/6/1/0 scr=   0 | OPP: cr=  200 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=   60 b=2(10000hp) E/I/T/H=0/2/0/0 scr= 200 | OPP: cr=  100 b=2(10000hp) E/I/T/H=2/4/2/0 scr=   0
t= 600s | ME: cr=   80 b=2( 9862hp) E/I/T/H=0/3/0/0 scr= 800 | OPP: cr=   80 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0
t= 770s | ME: cr=  244 b=0(    0hp) E/I/T/H=0/0/0/0 scr=1000 | OPP: cr=  824 b=2(10000hp) E/I/T/H=2/4/3/0 scr=   0
```

### `hydrogen_high`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=804s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("248s"), opp_fac=Some("247s"), my_scrap=400 vs opp=600)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 180s | ME: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1760 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 300s | ME: cr=  200 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0 | OPP: cr=  200 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=   80 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0 | OPP: cr=   60 b=2(10000hp) E/I/T/H=2/6/2/0 scr= 200
t= 600s | ME: cr=   40 b=2(10000hp) E/I/T/H=2/2/0/0 scr= 400 | OPP: cr=  200 b=2(10000hp) E/I/T/H=2/4/2/0 scr= 200
t= 804s | ME: cr=  305 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 400 | OPP: cr=  325 b=2(10000hp) E/I/T/H=2/6/4/0 scr= 600
```

- **vs `neon_high`** (seed=109, biome=SnowyAlpine, dur=648s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("248s"), opp_fac=Some("247s"), my_scrap=600 vs opp=800)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 180s | ME: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1760 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 300s | ME: cr=  200 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0 | OPP: cr=  200 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=   20 b=2(10000hp) E/I/T/H=2/5/2/0 scr= 400 | OPP: cr=   60 b=2(10000hp) E/I/T/H=2/6/1/0 scr= 200
t= 600s | ME: cr=   60 b=2( 8810hp) E/I/T/H=0/0/0/0 scr= 600 | OPP: cr=   80 b=2(10000hp) E/I/T/H=2/7/4/0 scr= 800
t= 648s | ME: cr=  381 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 600 | OPP: cr=  161 b=2(10000hp) E/I/T/H=2/6/5/0 scr= 800
```

### `helium_high`

- **vs `neon_high`** (seed=105, biome=DesertIndustrial, dur=572s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("257s"), opp_fac=Some("255s"), my_scrap=200 vs opp=200)
```text
t=  60s | ME: cr=  480 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0 | OPP: cr=  480 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 120s | ME: cr= 1080 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0 | OPP: cr= 1080 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 180s | ME: cr= 1680 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0 | OPP: cr= 1680 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 300s | ME: cr=  200 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0 | OPP: cr=  200 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0
t= 450s | ME: cr=   80 b=2(10000hp) E/I/T/H=2/4/1/0 scr= 200 | OPP: cr=   20 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0
t= 571s | ME: cr=  338 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 200 | OPP: cr=   78 b=2(10000hp) E/I/T/H=2/6/3/0 scr= 200
```

- **vs `neon_high`** (seed=114, biome=UrbanRiver, dur=783s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("249s"), opp_fac=Some("247s"), my_scrap=600 vs opp=600)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 180s | ME: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1760 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 300s | ME: cr=  280 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0 | OPP: cr=  200 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0
t= 450s | ME: cr=  380 b=2(10000hp) E/I/T/H=2/8/2/0 scr= 200 | OPP: cr=  300 b=2(10000hp) E/I/T/H=2/4/2/0 scr= 200
t= 600s | ME: cr=  340 b=2(10000hp) E/I/T/H=2/3/1/0 scr= 600 | OPP: cr=  120 b=2(10000hp) E/I/T/H=2/5/2/0 scr= 600
t= 783s | ME: cr=   51 b=0(    0hp) E/I/T/H=0/3/0/0 scr= 600 | OPP: cr=  191 b=2(10000hp) E/I/T/H=2/2/3/0 scr= 600
```

### `neon_high`

- **vs `carbon_med`** (seed=101, biome=TemperateTown, dur=595s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("247s"), opp_fac=Some("249s"), my_scrap=0 vs opp=200)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  200 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0 | OPP: cr=  360 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0
t= 450s | ME: cr=   20 b=2( 8652hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=  360 b=2(10000hp) E/I/T/H=3/4/2/0 scr= 200
t= 595s | ME: cr=  272 b=0(    0hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=   52 b=2(10000hp) E/I/T/H=3/4/5/0 scr= 200
```

- **vs `carbon_med`** (seed=101, biome=TemperateTown, dur=666s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("247s"), opp_fac=Some("248s"), my_scrap=400 vs opp=400)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1760 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0 | OPP: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  200 b=2(10000hp) E/I/T/H=2/4/1/0 scr=   0 | OPP: cr=  360 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0
t= 450s | ME: cr=   80 b=2(10000hp) E/I/T/H=2/4/1/0 scr= 400 | OPP: cr=   40 b=2(10000hp) E/I/T/H=3/4/1/0 scr= 200
t= 600s | ME: cr=   20 b=2( 8341hp) E/I/T/H=0/2/0/0 scr= 400 | OPP: cr=  300 b=2(10000hp) E/I/T/H=3/4/4/0 scr= 400
t= 665s | ME: cr=  359 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 400 | OPP: cr=   79 b=2(10000hp) E/I/T/H=3/4/5/0 scr= 400
```

### `sonnet_high`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=825s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=None, opp_fac=Some("383s"), my_scrap=200 vs opp=0)
```text
t=  60s | ME: cr=  140 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=   20 b=1( 4000hp) E/I/T/H=3/10/0/0 scr=   0 | OPP: cr=  840 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr=   60 b=1( 4000hp) E/I/T/H=3/9/0/0 scr=   0 | OPP: cr= 1280 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 300s | ME: cr=   60 b=1( 4000hp) E/I/T/H=3/12/0/0 scr=   0 | OPP: cr=   40 b=2( 4481hp) E/I/T/H=2/1/0/0 scr=   0
t= 450s | ME: cr=   40 b=1( 4000hp) E/I/T/H=3/10/0/0 scr=   0 | OPP: cr=  280 b=2(10000hp) E/I/T/H=2/5/0/0 scr=   0
t= 600s | ME: cr=   60 b=1( 4000hp) E/I/T/H=3/11/0/0 scr= 200 | OPP: cr=   20 b=2(10000hp) E/I/T/H=2/5/1/0 scr=   0
t= 824s | ME: cr=   68 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 200 | OPP: cr=  108 b=2(10000hp) E/I/T/H=2/5/4/0 scr=   0
```

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=611s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=None, opp_fac=Some("295s"), my_scrap=200 vs opp=0)
```text
t=  60s | ME: cr=  140 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=  100 b=1( 4000hp) E/I/T/H=3/10/0/0 scr=   0 | OPP: cr=  920 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 180s | ME: cr=   60 b=1( 4000hp) E/I/T/H=3/9/0/0 scr=   0 | OPP: cr= 1360 b=1( 4000hp) E/I/T/H=2/5/0/0 scr=   0
t= 300s | ME: cr=   60 b=1( 4000hp) E/I/T/H=3/11/0/0 scr=   0 | OPP: cr=   40 b=2(10000hp) E/I/T/H=2/4/0/0 scr=   0
t= 450s | ME: cr=   40 b=1( 4000hp) E/I/T/H=3/8/0/0 scr=   0 | OPP: cr=  260 b=2(10000hp) E/I/T/H=2/5/2/0 scr=   0
t= 600s | ME: cr=   60 b=1( 1053hp) E/I/T/H=0/0/0/0 scr= 200 | OPP: cr=  160 b=2(10000hp) E/I/T/H=2/6/3/0 scr=   0
t= 610s | ME: cr=    9 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 200 | OPP: cr=  269 b=2(10000hp) E/I/T/H=2/5/3/0 scr=   0
```

### `champion_v3`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=904s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("291s"), opp_fac=Some("247s"), my_scrap=1200 vs opp=1000)
```text
t=  60s | ME: cr=  300 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=  900 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 180s | ME: cr= 1500 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr= 1760 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr=  180 b=2(10000hp) E/I/T/H=3/4/0/0 scr=   0 | OPP: cr=   40 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0
t= 450s | ME: cr=  120 b=2(10000hp) E/I/T/H=3/6/1/0 scr= 200 | OPP: cr=  360 b=2(10000hp) E/I/T/H=2/4/2/0 scr= 200
t= 600s | ME: cr=  260 b=2(10000hp) E/I/T/H=3/4/0/0 scr= 600 | OPP: cr=  320 b=2(10000hp) E/I/T/H=2/4/2/0 scr= 600
t= 900s | ME: cr=   20 b=1(  555hp) E/I/T/H=0/0/0/0 scr=1200 | OPP: cr=  360 b=2(10000hp) E/I/T/H=2/5/3/0 scr=1000
t= 904s | ME: cr=   60 b=0(    0hp) E/I/T/H=0/1/0/0 scr=1200 | OPP: cr=  400 b=2(10000hp) E/I/T/H=2/5/3/0 scr=1000
```

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=633s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("294s"), opp_fac=Some("247s"), my_scrap=800 vs opp=200)
```text
t=  60s | ME: cr=  300 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=  740 b=1( 4000hp) E/I/T/H=3/7/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 180s | ME: cr= 1340 b=1( 4000hp) E/I/T/H=3/3/0/0 scr=   0 | OPP: cr= 1760 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 300s | ME: cr=  260 b=2(10000hp) E/I/T/H=3/3/0/0 scr=   0 | OPP: cr=  120 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0
t= 450s | ME: cr=   80 b=2( 9870hp) E/I/T/H=0/2/0/0 scr= 400 | OPP: cr=  140 b=2(10000hp) E/I/T/H=2/6/2/0 scr= 200
t= 600s | ME: cr=   60 b=1( 3308hp) E/I/T/H=0/1/0/0 scr= 800 | OPP: cr=  200 b=2(10000hp) E/I/T/H=2/6/4/0 scr= 200
t= 633s | ME: cr=   70 b=0(    0hp) E/I/T/H=0/0/0/0 scr= 800 | OPP: cr=  130 b=2(10000hp) E/I/T/H=2/6/5/0 scr= 200
```

### `baseline_v0`

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=507s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=None, opp_fac=Some("263s"), my_scrap=0 vs opp=0)
```text
t=  60s | ME: cr=  300 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=  660 b=1( 4000hp) E/I/T/H=3/4/0/0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 180s | ME: cr=  940 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr= 1680 b=1( 4000hp) E/I/T/H=2/2/0/0 scr=   0
t= 300s | ME: cr= 1980 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=   40 b=2(10000hp) E/I/T/H=2/3/1/0 scr=   0
t= 450s | ME: cr=   60 b=2( 6782hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=  420 b=2(10000hp) E/I/T/H=2/6/3/0 scr=   0
t= 507s | ME: cr=   74 b=0(    0hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=  994 b=2(10000hp) E/I/T/H=2/6/3/0 scr=   0
```

- **vs `neon_high`** (seed=101, biome=TemperateTown, dur=488s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=None, opp_fac=Some("263s"), my_scrap=0 vs opp=0)
```text
t=  60s | ME: cr=  300 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 120s | ME: cr=  580 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr= 1000 b=1( 4000hp) E/I/T/H=2/4/0/0 scr=   0
t= 180s | ME: cr=  860 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr= 1600 b=1( 4000hp) E/I/T/H=2/3/0/0 scr=   0
t= 300s | ME: cr= 1420 b=1( 4000hp) E/I/T/H=3/5/0/0 scr=   0 | OPP: cr=   40 b=2(10000hp) E/I/T/H=2/3/0/0 scr=   0
t= 450s | ME: cr= 1300 b=1( 4000hp) E/I/T/H=1/1/0/0 scr=   0 | OPP: cr=  340 b=2(10000hp) E/I/T/H=2/5/3/0 scr=   0
t= 487s | ME: cr= 1080 b=0(    0hp) E/I/T/H=0/0/0/0 scr=   0 | OPP: cr=  240 b=2(10000hp) E/I/T/H=2/6/4/0 scr=   0
```

