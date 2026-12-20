# Competitive RTS AI Tournament (`mode=1v1`, `suite=round:6`)

## Standings (Anchored at `hof_r5_opus = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `carbon_med` | **1949.3** | 73.0% | 33-10-5 | 64.9 / 120.0 | 0 | 261.3s | 758 cr | 1.5 / 704 cr | 29.3 |
| **#2** | `sonnet_high` | **1927.4** | 70.6% | 31-11-6 | 53.7 / 120.0 | 0 | 280.9s | 725 cr | 1.5 / 823 cr | 34.8 |
| **#3** | `hof_r5_opus` | **1900.0** | 67.1% | 25-11-12 | 87.5 / 120.0 | 0 | 427.6s | 625 cr | 0.9 / 523 cr | 38.7 |
| **#4** | `helium_high` | **1817.2** | 55.7% | 20-15-13 | 67.0 / 120.0 | 0 | 276.0s | 838 cr | 0.8 / 504 cr | 37.3 |
| **#5** | `neon_high` | **1695.4** | 38.8% | 16-27-5 | 64.7 / 120.0 | 0 | 265.6s | 633 cr | 1.8 / 1094 cr | 43.8 |
| **#6** | `hydrogen_high` | **1655.9** | 33.5% | 14-29-5 | 71.3 / 120.0 | 0 | 277.6s | 546 cr | 0.9 / 466 cr | 40.6 |
| **#7** | `current` | **1442.0** | 11.3% | 4-40-4 | 48.7 / 120.0 | 0 | 297.1s | 308 cr | 0.0 / 0 cr | 41.6 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `carbon_med` | `sonnet_high` | `hof_r5_opus` | `helium_high` | `neon_high` | `hydrogen_high` | `current` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `carbon_med` | — | 62.5% | 37.6% | 66.9% | 87.5% | 87.5% | 96.0% |
| `sonnet_high` | 37.5% | — | 54.6% | 62.5% | 94.0% | 75.0% | 100.0% |
| `hof_r5_opus` | 62.4% | 45.4% | — | 57.3% | 50.0% | 100.0% | 87.5% |
| `helium_high` | 33.1% | 37.5% | 42.7% | — | 91.6% | 44.1% | 84.9% |
| `neon_high` | 12.5% | 6.0% | 50.0% | 8.4% | — | 68.5% | 87.5% |
| `hydrogen_high` | 12.5% | 25.0% | 0.0% | 55.9% | 31.5% | — | 76.2% |
| `current` | 4.0% | 0.0% | 12.5% | 15.1% | 12.5% | 23.8% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `carbon_med`

- **vs `hof_r5_opus`** (seed=10603, biome=TemperateTown, dur=209s, my_score=0.0%, my_bldg_hp=0 vs opp=4000, my_fac=None, opp_fac=None, my_scrap=0 vs opp=0, my_derr=0/0cr vs opp=0/0cr)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=  100 b=1( 4000hp) E/I/T/H=1/8/0/0 d=0 scr=   0
t= 120s | ME: cr= 1080 b=1( 4000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 4000hp) E/I/T/H=1/17/0/0 d=0 scr=   0
t= 180s | ME: cr= 1200 b=1( 2629hp) E/I/T/H=2/1/0/0 d=0 scr=   0 | OPP: cr=   20 b=1( 4000hp) E/I/T/H=1/13/0/0 d=0 scr=   0
t= 208s | ME: cr=  928 b=0(    0hp) E/I/T/H=0/1/0/0 d=0 scr=   0 | OPP: cr=   68 b=1( 4000hp) E/I/T/H=1/13/0/0 d=0 scr=   0
```

- **vs `hof_r5_opus`** (seed=10647, biome=SnowyAlpine, dur=243s, my_score=0.0%, my_bldg_hp=0 vs opp=4000, my_fac=None, opp_fac=None, my_scrap=0 vs opp=0, my_derr=1/86cr vs opp=0/0cr)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=  100 b=1( 4000hp) E/I/T/H=1/8/0/0 d=0 scr=   0
t= 120s | ME: cr= 1080 b=1( 4000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 4000hp) E/I/T/H=1/18/0/0 d=0 scr=   0
t= 180s | ME: cr= 1464 b=1( 4000hp) E/I/T/H=2/3/0/0 d=1 scr=   0 | OPP: cr=   20 b=1( 4000hp) E/I/T/H=1/23/0/0 d=0 scr=   0
t= 242s | ME: cr=  954 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr=   0 | OPP: cr=    7 b=1( 4000hp) E/I/T/H=1/15/0/0 d=0 scr=   0
```

### `sonnet_high`

- **vs `hof_r5_opus`** (seed=10619, biome=DesertIndustrial, dur=666s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("369s"), opp_fac=Some("433s"), my_scrap=0 vs opp=600, my_derr=2/887cr vs opp=1/491cr)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=  100 b=1( 4000hp) E/I/T/H=1/8/0/0 d=0 scr=   0
t= 120s | ME: cr=  900 b=1( 4000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=   40 b=1( 4000hp) E/I/T/H=2/16/0/0 d=0 scr=   0
t= 180s | ME: cr=  913 b=1( 3909hp) E/I/T/H=3/5/0/0 d=1 scr=   0 | OPP: cr=   86 b=1( 4000hp) E/I/T/H=2/15/0/0 d=1 scr=   0
t= 300s | ME: cr= 1673 b=1( 4000hp) E/I/T/H=3/6/0/0 d=1 scr=   0 | OPP: cr= 1146 b=1( 4000hp) E/I/T/H=1/6/0/0 d=1 scr=   0
t= 450s | ME: cr=  295 b=2(10000hp) E/I/T/H=3/6/2/0 d=2 scr=   0 | OPP: cr=   16 b=2(10000hp) E/I/T/H=2/6/0/0 d=1 scr=   0
t= 600s | ME: cr=  335 b=2(10000hp) E/I/T/H=3/2/1/0 d=2 scr=   0 | OPP: cr=  266 b=2(10000hp) E/I/T/H=4/10/3/0 d=1 scr= 400
t= 665s | ME: cr=  366 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=   0 | OPP: cr=   71 b=2(10000hp) E/I/T/H=4/10/4/0 d=1 scr= 600
```

- **vs `hof_r5_opus`** (seed=10647, biome=SnowyAlpine, dur=681s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("423s"), opp_fac=Some("414s"), my_scrap=0 vs opp=400, my_derr=1/544cr vs opp=1/414cr)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=  100 b=1( 4000hp) E/I/T/H=1/8/0/0 d=0 scr=   0
t= 120s | ME: cr=  900 b=1( 4000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 4000hp) E/I/T/H=1/18/0/0 d=0 scr=   0
t= 180s | ME: cr=  584 b=1( 4000hp) E/I/T/H=3/10/0/0 d=1 scr=   0 | OPP: cr=   80 b=1( 4000hp) E/I/T/H=2/17/0/0 d=0 scr=   0
t= 300s | ME: cr= 1104 b=1( 4000hp) E/I/T/H=3/10/0/0 d=1 scr=   0 | OPP: cr= 1313 b=1( 4000hp) E/I/T/H=2/15/0/0 d=1 scr=   0
t= 450s | ME: cr=  154 b=2(10000hp) E/I/T/H=3/10/1/0 d=1 scr=   0 | OPP: cr=  183 b=2(10000hp) E/I/T/H=3/16/1/0 d=1 scr=   0
t= 600s | ME: cr=  204 b=2( 9816hp) E/I/T/H=3/1/0/0 d=1 scr=   0 | OPP: cr=  133 b=2(10000hp) E/I/T/H=4/8/3/0 d=1 scr= 400
t= 680s | ME: cr=  391 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr=   0 | OPP: cr=   61 b=2(10000hp) E/I/T/H=4/8/4/0 d=1 scr= 400
```

### `hof_r5_opus`

- **vs `sonnet_high`** (seed=10603, biome=TemperateTown, dur=654s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("414s"), opp_fac=Some("379s"), my_scrap=0 vs opp=200, my_derr=1/388cr vs opp=1/518cr)
```text
t=  60s | ME: cr=  100 b=1( 4000hp) E/I/T/H=1/8/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=   60 b=1( 4000hp) E/I/T/H=1/18/0/0 d=0 scr=   0 | OPP: cr=  900 b=1( 4000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 180s | ME: cr=   80 b=1( 4000hp) E/I/T/H=2/18/0/0 d=0 scr=   0 | OPP: cr=  504 b=1( 4000hp) E/I/T/H=3/14/0/0 d=1 scr=   0
t= 300s | ME: cr= 1313 b=1( 4000hp) E/I/T/H=2/18/0/0 d=1 scr=   0 | OPP: cr= 1584 b=1( 4000hp) E/I/T/H=3/18/0/0 d=1 scr=   0
t= 450s | ME: cr=  183 b=2(10000hp) E/I/T/H=3/19/1/0 d=1 scr=   0 | OPP: cr=  234 b=2(10000hp) E/I/T/H=3/18/2/0 d=1 scr=   0
t= 600s | ME: cr=   53 b=2( 9908hp) E/I/T/H=1/1/0/0 d=1 scr=   0 | OPP: cr=  284 b=2(10000hp) E/I/T/H=3/6/4/0 d=1 scr=   0
t= 654s | ME: cr=  327 b=0(    0hp) E/I/T/H=1/0/0/0 d=1 scr=   0 | OPP: cr=  278 b=2(10000hp) E/I/T/H=3/6/6/0 d=1 scr= 200
```

- **vs `sonnet_high`** (seed=10603, biome=TemperateTown, dur=668s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("415s"), opp_fac=Some("409s"), my_scrap=0 vs opp=200, my_derr=1/403cr vs opp=2/926cr)
```text
t=  60s | ME: cr=  100 b=1( 4000hp) E/I/T/H=1/8/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=   60 b=1( 4000hp) E/I/T/H=1/18/0/0 d=0 scr=   0 | OPP: cr=  820 b=1( 4000hp) E/I/T/H=3/4/0/0 d=0 scr=   0
t= 180s | ME: cr=   80 b=1( 4000hp) E/I/T/H=2/14/0/0 d=0 scr=   0 | OPP: cr=  552 b=1( 4000hp) E/I/T/H=1/8/0/0 d=1 scr=   0
t= 300s | ME: cr= 1314 b=1( 4000hp) E/I/T/H=2/13/0/0 d=1 scr=   0 | OPP: cr= 1169 b=1( 4000hp) E/I/T/H=3/15/0/0 d=2 scr=   0
t= 450s | ME: cr=  184 b=2(10000hp) E/I/T/H=3/11/1/0 d=1 scr=   0 | OPP: cr=  369 b=2(10000hp) E/I/T/H=3/15/1/0 d=2 scr=   0
t= 600s | ME: cr=   54 b=2( 8120hp) E/I/T/H=0/0/0/0 d=1 scr=   0 | OPP: cr=  249 b=2(10000hp) E/I/T/H=3/6/4/0 d=2 scr=   0
t= 668s | ME: cr=  164 b=0(    0hp) E/I/T/H=0/0/1/0 d=1 scr=   0 | OPP: cr=   68 b=2(10000hp) E/I/T/H=3/4/6/0 d=2 scr= 200
```

### `helium_high`

- **vs `hof_r5_opus`** (seed=10603, biome=TemperateTown, dur=212s, my_score=0.0%, my_bldg_hp=0 vs opp=4000, my_fac=None, opp_fac=None, my_scrap=0 vs opp=0, my_derr=0/0cr vs opp=0/0cr)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=  100 b=1( 4000hp) E/I/T/H=1/8/0/0 d=0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 4000hp) E/I/T/H=1/18/0/0 d=0 scr=   0
t= 180s | ME: cr= 1280 b=1( 2903hp) E/I/T/H=0/1/0/0 d=0 scr=   0 | OPP: cr=   20 b=1( 4000hp) E/I/T/H=1/16/0/0 d=0 scr=   0
t= 211s | ME: cr=  956 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr=   0 | OPP: cr=   16 b=1( 4000hp) E/I/T/H=1/16/0/0 d=0 scr=   0
```

- **vs `sonnet_high`** (seed=10603, biome=TemperateTown, dur=785s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("243s"), opp_fac=Some("247s"), my_scrap=400 vs opp=1200, my_derr=1/644cr vs opp=1/649cr)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1160 b=1( 4000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr= 1160 b=1( 4000hp) E/I/T/H=2/2/0/0 d=0 scr=   0
t= 180s | ME: cr= 1798 b=1( 4000hp) E/I/T/H=2/3/0/0 d=1 scr=   0 | OPP: cr= 1724 b=1( 4000hp) E/I/T/H=2/3/0/0 d=1 scr=   0
t= 300s | ME: cr=  119 b=2(10000hp) E/I/T/H=2/3/1/0 d=1 scr=   0 | OPP: cr=   44 b=2(10000hp) E/I/T/H=2/3/1/0 d=1 scr=   0
t= 450s | ME: cr=   89 b=2(10000hp) E/I/T/H=2/5/2/0 d=1 scr=   0 | OPP: cr=  334 b=2(10000hp) E/I/T/H=2/5/2/0 d=1 scr=   0
t= 600s | ME: cr=  259 b=2(10000hp) E/I/T/H=2/5/2/0 d=1 scr= 400 | OPP: cr=   64 b=2(10000hp) E/I/T/H=2/6/4/0 d=1 scr= 400
t= 785s | ME: cr=  277 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr= 400 | OPP: cr=  102 b=2(10000hp) E/I/T/H=2/6/5/0 d=1 scr=1200
```

### `neon_high`

- **vs `hof_r5_opus`** (seed=10619, biome=DesertIndustrial, dur=212s, my_score=0.0%, my_bldg_hp=0 vs opp=4000, my_fac=None, opp_fac=None, my_scrap=0 vs opp=0, my_derr=2/189cr vs opp=1/39cr)
```text
t=  60s | ME: cr=  400 b=1( 4000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=  100 b=1( 4000hp) E/I/T/H=1/8/0/0 d=0 scr=   0
t= 120s | ME: cr= 1030 b=1( 4000hp) E/I/T/H=2/4/0/0 d=1 scr=   0 | OPP: cr=   40 b=1( 4000hp) E/I/T/H=2/15/0/0 d=0 scr=   0
t= 180s | ME: cr= 1163 b=1( 2192hp) E/I/T/H=0/0/0/0 d=2 scr=   0 | OPP: cr=    7 b=1( 4000hp) E/I/T/H=2/13/0/0 d=1 scr=   0
t= 212s | ME: cr=  908 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=   0 | OPP: cr=   39 b=1( 4000hp) E/I/T/H=2/10/0/0 d=1 scr=   0
```

- **vs `hof_r5_opus`** (seed=10619, biome=DesertIndustrial, dur=679s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("367s"), opp_fac=Some("410s"), my_scrap=0 vs opp=200, my_derr=1/556cr vs opp=1/423cr)
```text
t=  60s | ME: cr=  480 b=1( 4000hp) E/I/T/H=2/4/0/0 d=0 scr=   0 | OPP: cr=  100 b=1( 4000hp) E/I/T/H=1/8/0/0 d=0 scr=   0
t= 120s | ME: cr=  680 b=1( 4000hp) E/I/T/H=2/9/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 4000hp) E/I/T/H=1/17/0/0 d=0 scr=   0
t= 180s | ME: cr=  636 b=1( 4000hp) E/I/T/H=2/3/0/0 d=1 scr=   0 | OPP: cr=   80 b=1( 4000hp) E/I/T/H=2/8/0/0 d=0 scr=   0
t= 300s | ME: cr= 1717 b=1( 4000hp) E/I/T/H=2/8/0/0 d=1 scr=   0 | OPP: cr= 1324 b=1( 4000hp) E/I/T/H=2/8/0/0 d=1 scr=   0
t= 450s | ME: cr=  367 b=2(10000hp) E/I/T/H=2/4/0/0 d=1 scr=   0 | OPP: cr=  194 b=2(10000hp) E/I/T/H=3/7/1/0 d=1 scr=   0
t= 600s | ME: cr=   57 b=2( 6966hp) E/I/T/H=0/4/0/0 d=1 scr=   0 | OPP: cr=  344 b=2(10000hp) E/I/T/H=4/9/2/0 d=1 scr= 200
t= 679s | ME: cr=   50 b=0(    0hp) E/I/T/H=0/2/0/0 d=1 scr=   0 | OPP: cr=  257 b=2(10000hp) E/I/T/H=4/10/4/0 d=1 scr= 200
```

### `hydrogen_high`

- **vs `hof_r5_opus`** (seed=10603, biome=TemperateTown, dur=212s, my_score=0.0%, my_bldg_hp=0 vs opp=4000, my_fac=None, opp_fac=None, my_scrap=0 vs opp=0, my_derr=1/72cr vs opp=0/0cr)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=  100 b=1( 4000hp) E/I/T/H=1/8/0/0 d=0 scr=   0
t= 120s | ME: cr=  840 b=1( 4000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 4000hp) E/I/T/H=1/18/0/0 d=0 scr=   0
t= 180s | ME: cr=  400 b=1( 3543hp) E/I/T/H=0/1/0/0 d=1 scr=   0 | OPP: cr=   20 b=1( 4000hp) E/I/T/H=1/16/0/0 d=0 scr=   0
t= 211s | ME: cr=  191 b=0(    0hp) E/I/T/H=0/1/0/0 d=1 scr=   0 | OPP: cr=   19 b=1( 4000hp) E/I/T/H=1/17/0/0 d=0 scr=   0
```

- **vs `hof_r5_opus`** (seed=10603, biome=TemperateTown, dur=217s, my_score=0.0%, my_bldg_hp=0 vs opp=4000, my_fac=None, opp_fac=None, my_scrap=0 vs opp=0, my_derr=1/68cr vs opp=0/0cr)
```text
t=  60s | ME: cr=  560 b=1( 4000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=  100 b=1( 4000hp) E/I/T/H=1/8/0/0 d=0 scr=   0
t= 120s | ME: cr=  840 b=1( 4000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 4000hp) E/I/T/H=1/18/0/0 d=0 scr=   0
t= 180s | ME: cr=  872 b=1( 2988hp) E/I/T/H=0/0/0/0 d=1 scr=   0 | OPP: cr=   20 b=1( 4000hp) E/I/T/H=1/13/0/0 d=0 scr=   0
t= 216s | ME: cr=  636 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr=   0 | OPP: cr=   68 b=1( 4000hp) E/I/T/H=1/18/0/0 d=0 scr=   0
```

### `current`

- **vs `hof_r5_opus`** (seed=10603, biome=TemperateTown, dur=210s, my_score=0.0%, my_bldg_hp=0 vs opp=4000, my_fac=None, opp_fac=None, my_scrap=0 vs opp=0, my_derr=0/0cr vs opp=0/0cr)
```text
t=  60s | ME: cr=  300 b=1( 4000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  100 b=1( 4000hp) E/I/T/H=1/8/0/0 d=0 scr=   0
t= 120s | ME: cr=  900 b=1( 4000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 4000hp) E/I/T/H=1/18/0/0 d=0 scr=   0
t= 180s | ME: cr=  960 b=1( 3037hp) E/I/T/H=0/0/0/0 d=0 scr=   0 | OPP: cr=   20 b=1( 4000hp) E/I/T/H=1/18/0/0 d=0 scr=   0
t= 210s | ME: cr=  761 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr=   0 | OPP: cr=   81 b=1( 4000hp) E/I/T/H=1/22/0/0 d=0 scr=   0
```

- **vs `hof_r5_opus`** (seed=10603, biome=TemperateTown, dur=680s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("302s"), opp_fac=Some("405s"), my_scrap=0 vs opp=200, my_derr=0/0cr vs opp=1/502cr)
```text
t=  60s | ME: cr=  300 b=1( 4000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  100 b=1( 4000hp) E/I/T/H=1/8/0/0 d=0 scr=   0
t= 120s | ME: cr=  740 b=1( 4000hp) E/I/T/H=3/6/0/0 d=0 scr=   0 | OPP: cr=   40 b=1( 4000hp) E/I/T/H=2/15/0/0 d=0 scr=   0
t= 180s | ME: cr= 1260 b=1( 4000hp) E/I/T/H=3/6/0/0 d=0 scr=   0 | OPP: cr=   82 b=1( 4000hp) E/I/T/H=2/14/0/0 d=1 scr=   0
t= 300s | ME: cr=  180 b=2( 9594hp) E/I/T/H=3/4/0/0 d=0 scr=   0 | OPP: cr= 1402 b=1( 4000hp) E/I/T/H=2/7/0/0 d=1 scr=   0
t= 450s | ME: cr=  140 b=2(10000hp) E/I/T/H=2/5/1/0 d=0 scr=   0 | OPP: cr=  172 b=2(10000hp) E/I/T/H=3/8/1/0 d=1 scr=   0
t= 600s | ME: cr=   80 b=2( 9665hp) E/I/T/H=0/0/0/0 d=0 scr=   0 | OPP: cr=   82 b=2(10000hp) E/I/T/H=3/8/3/0 d=1 scr= 200
t= 679s | ME: cr=   80 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr=   0 | OPP: cr=   82 b=2(10000hp) E/I/T/H=3/5/3/0 d=1 scr= 200
```

