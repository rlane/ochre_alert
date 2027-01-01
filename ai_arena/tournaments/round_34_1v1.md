# Competitive Model League — Round 34 (`mode=1v1`, `suite=round:35`)

## Standings (Anchored at `hof_r33_carbon = 1900.0` Elo)

A win scores 100%. A timeout scores up to 25% for the side ahead and 0 for the other. Elo counts decided games only. Ahead% shows who was ahead, timeouts included, and does not count.

| Rank | Competitor | Elo | Score% | Ahead% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `carbon_med` | **2065.5** | 72.4% | 76.9% | 52-13-7 | 73.1 / 80.0 | 0 | 388.5s | 781 cr | 4.5 / 11190 cr | 62.0 |
| **#2** | `opus_med` | **1929.1** | 47.6% | 56.9% | 34-23-15 | 52.2 / 80.0 | 0 | 214.6s | 2763 cr | 4.5 / 11429 cr | 84.1 |
| **#3** | `hof_boss` | **1902.5** | 48.9% | 53.4% | 35-30-7 | 73.1 / 80.0 | 0 | 400.9s | 744 cr | 3.9 / 9883 cr | 81.3 |
| **#4** | `hof_r31_opus` | **1900.7** | 47.5% | 52.8% | 34-29-9 | 49.9 / 80.0 | 0 | 302.4s | 1976 cr | 4.1 / 10195 cr | 76.4 |
| **#5** | `hof_r33_carbon` | **1900.0** | 49.1% | 54.9% | 35-29-8 | 72.9 / 80.0 | 0 | 364.6s | 861 cr | 4.0 / 10688 cr | 83.6 |
| **#6** | `exp_flanker` | **1893.3** | 44.8% | 52.5% | 32-28-12 | 49.3 / 80.0 | 0 | 270.6s | 2783 cr | 4.3 / 11477 cr | 77.0 |
| **#7** | `exp_ambush` | **1841.4** | 37.2% | 46.9% | 26-32-14 | 49.6 / 80.0 | 0 | 297.6s | 2477 cr | 4.1 / 11862 cr | 74.9 |
| **#8** | `sonnet_high` | **1826.7** | 38.9% | 41.8% | 28-39-5 | 61.1 / 80.0 | 0 | 197.9s | 1302 cr | 4.3 / 10038 cr | 113.1 |
| **#9** | `neon_high` | **1821.4** | 39.3% | 42.4% | 28-40-4 | 62.6 / 80.0 | 0 | 187.8s | 1873 cr | 4.1 / 9674 cr | 55.8 |
| **#10** | `helium_high` | **1689.0** | 19.5% | 21.5% | 14-55-3 | 70.2 / 80.0 | 0 | 294.5s | 934 cr | 3.1 / 6619 cr | 101.1 |

## Head-to-Head Cross-Table (Row Score% vs Column)

Timeouts score little, so two bots may add up to less than 100%.

| Competitor | `carbon_med` | `opus_med` | `hof_boss` | `hof_r31_opus` | `hof_r33_carbon` | `exp_flanker` | `exp_ambush` | `sonnet_high` | `neon_high` | `helium_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `carbon_med` | — | 75.0% | 76.2% | 100.0% | 62.8% | 75.0% | 62.5% | 37.5% | 62.5% | 100.0% |
| `opus_med` | 13.3% | — | 50.0% | 38.8% | 50.0% | 37.7% | 37.5% | 38.9% | 75.0% | 87.5% |
| `hof_boss` | 12.5% | 50.0% | — | 51.1% | 62.5% | 62.5% | 51.0% | 25.1% | 75.0% | 50.1% |
| `hof_r31_opus` | 0.0% | 38.0% | 37.5% | — | 62.5% | 25.2% | 26.3% | 75.0% | 75.0% | 88.2% |
| `hof_r33_carbon` | 13.1% | 14.7% | 37.5% | 37.5% | — | 88.0% | 50.9% | 37.5% | 75.0% | 87.5% |
| `exp_flanker` | 12.8% | 26.4% | 37.5% | 50.8% | 0.0% | — | 37.5% | 62.8% | 87.5% | 87.5% |
| `exp_ambush` | 25.2% | 39.2% | 25.1% | 40.5% | 25.0% | 28.0% | — | 76.4% | 25.0% | 50.0% |
| `sonnet_high` | 62.5% | 37.5% | 62.5% | 25.0% | 62.5% | 25.0% | 12.5% | — | 0.0% | 62.5% |
| `neon_high` | 25.8% | 1.8% | 13.9% | 25.0% | 25.0% | 12.5% | 75.0% | 100.0% | — | 75.0% |
| `helium_high` | 0.0% | 12.5% | 37.5% | 0.0% | 12.5% | 0.4% | 50.0% | 37.5% | 25.0% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `carbon_med`

- **vs `neon_high`** (seed=13519, map=alpine_village, size=192x192, swapped=true, dur=901s, ahead=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=Some("237s"), opp_fac=Some("178s"), my_scrap=675 vs opp=1475, my_derr=2/7048cr vs opp=2/7056cr)
```text
t=  60s | ME: cr=  120 b=1( 2000hp) E/I/T/H=4/4/0/0 d=0 scr=   0 | OPP: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  401 b=1( 2000hp) E/I/T/H=4/19/0/0 d=2 scr=   0 | OPP: cr= 1311 b=1( 2000hp) E/I/T/H=3/9/0/0 d=2 scr=   0
t= 180s | ME: cr= 1401 b=1( 2000hp) E/I/T/H=4/20/0/0 d=2 scr=   0 | OPP: cr=  311 b=2( 5000hp) E/I/T/H=3/11/0/0 d=2 scr=   0
t= 300s | ME: cr=   81 b=2( 5000hp) E/I/T/H=6/16/2/0 d=2 scr=   0 | OPP: cr=  471 b=2( 5000hp) E/I/T/H=3/4/4/0 d=2 scr=   0
t= 450s | ME: cr=  161 b=2( 5000hp) E/I/T/H=6/14/1/0 d=2 scr=   0 | OPP: cr= 1484 b=2( 5000hp) E/I/T/H=2/6/7/0 d=2 scr= 600
t= 600s | ME: cr=   83 b=2( 5000hp) E/I/T/H=5/8/1/0 d=2 scr= 200 | OPP: cr=  425 b=3( 7500hp) E/I/T/H=2/6/7/3 d=2 scr=1000
t= 900s | ME: cr=  220 b=1(  569hp) E/I/T/H=2/3/0/0 d=2 scr= 675 | OPP: cr=  448 b=3( 7500hp) E/I/T/H=2/7/17/4 d=2 scr=1475
t= 900s | ME: cr=  234 b=0(    0hp) E/I/T/H=2/3/0/0 d=2 scr= 675 | OPP: cr=  465 b=3( 7500hp) E/I/T/H=2/7/17/4 d=2 scr=1475
```

- **vs `neon_high`** (seed=13547, map=urban_desert, size=256x256, swapped=true, dur=716s, ahead=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=Some("217s"), opp_fac=Some("184s"), my_scrap=1150 vs opp=2750, my_derr=5/9406cr vs opp=6/11540cr)
```text
t=  60s | ME: cr=  120 b=1( 2000hp) E/I/T/H=4/4/0/0 d=0 scr=   0 | OPP: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  384 b=1( 2000hp) E/I/T/H=4/14/0/0 d=1 scr=   0 | OPP: cr= 1405 b=1( 2000hp) E/I/T/H=3/7/0/0 d=2 scr=   0
t= 180s | ME: cr= 1550 b=1( 2000hp) E/I/T/H=4/14/0/0 d=2 scr=   0 | OPP: cr=  457 b=2( 4544hp) E/I/T/H=3/11/0/0 d=4 scr=   0
t= 300s | ME: cr=   62 b=2( 5000hp) E/I/T/H=6/15/3/0 d=3 scr=   0 | OPP: cr=  232 b=3( 7500hp) E/I/T/H=2/5/3/0 d=5 scr=   0
t= 450s | ME: cr=  315 b=2( 5000hp) E/I/T/H=6/10/1/0 d=4 scr= 675 | OPP: cr=  118 b=3( 7500hp) E/I/T/H=1/4/5/2 d=4 scr= 800
t= 600s | ME: cr=  162 b=2( 5000hp) E/I/T/H=6/14/1/0 d=4 scr=1150 | OPP: cr=   32 b=3( 7500hp) E/I/T/H=2/7/11/5 d=4 scr=2150
t= 716s | ME: cr=   99 b=0(    0hp) E/I/T/H=0/3/0/0 d=3 scr=1150 | OPP: cr=   60 b=3( 7500hp) E/I/T/H=3/10/18/7 d=5 scr=2750
```

### `opus_med`

- **vs `carbon_med`** (seed=13503, map=farmland, size=256x256, swapped=false, dur=445s, ahead=0.0%, my_bldg_hp=0 vs opp=8486, my_fac=Some("245s"), opp_fac=None, my_scrap=400 vs opp=0, my_derr=2/3260cr vs opp=4/5532cr)
```text
t=  60s | ME: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  365 b=1( 2000hp) E/I/T/H=2/18/0/0 d=2 scr=   0 | OPP: cr=  686 b=1( 2000hp) E/I/T/H=3/12/0/0 d=1 scr=   0
t= 180s | ME: cr= 1185 b=1( 2000hp) E/I/T/H=3/9/0/0 d=2 scr=   0 | OPP: cr=   45 b=2( 3807hp) E/I/T/H=3/12/0/0 d=3 scr=   0
t= 300s | ME: cr=   65 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr=  115 b=3( 7000hp) E/I/T/H=4/9/0/2 d=4 scr=   0
t= 444s | ME: cr=  219 b=0(    0hp) E/I/T/H=0/0/1/0 d=2 scr= 400 | OPP: cr=   70 b=4( 8486hp) E/I/T/H=6/11/0/2 d=4 scr=   0
```

- **vs `carbon_med`** (seed=13503, map=farmland, size=256x256, swapped=true, dur=1400s, ahead=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("329s"), opp_fac=Some("705s"), my_scrap=3150 vs opp=0, my_derr=3/12214cr vs opp=4/19548cr)
```text
t=  60s | ME: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  618 b=1( 2000hp) E/I/T/H=3/16/0/0 d=3 scr=   0 | OPP: cr=  679 b=1( 2000hp) E/I/T/H=3/12/0/0 d=1 scr=   0
t= 180s | ME: cr=  818 b=1( 2000hp) E/I/T/H=3/18/0/0 d=3 scr=   0 | OPP: cr= 1012 b=1( 2000hp) E/I/T/H=3/9/0/0 d=2 scr=   0
t= 300s | ME: cr= 1778 b=1( 2000hp) E/I/T/H=3/8/0/0 d=3 scr=   0 | OPP: cr=  252 b=2( 3552hp) E/I/T/H=3/13/0/0 d=2 scr=   0
t= 450s | ME: cr=   79 b=2( 5000hp) E/I/T/H=2/5/5/0 d=2 scr=   0 | OPP: cr=  328 b=3( 7000hp) E/I/T/H=4/12/0/2 d=4 scr=   0
t= 600s | ME: cr=   44 b=2( 4674hp) E/I/T/H=1/4/1/0 d=2 scr= 600 | OPP: cr=  991 b=3( 7000hp) E/I/T/H=4/11/0/3 d=4 scr=   0
t= 900s | ME: cr=  105 b=2( 5000hp) E/I/T/H=2/20/9/0 d=2 scr=1075 | OPP: cr=  652 b=4(10000hp) E/I/T/H=6/23/0/6 d=4 scr=   0
t=1399s | ME: cr=    8 b=0(    0hp) E/I/T/H=1/0/1/0 d=2 scr=3150 | OPP: cr=  472 b=4(10000hp) E/I/T/H=5/24/9/5 d=4 scr=   0
```

### `hof_boss`

- **vs `neon_high`** (seed=13583, map=farmland, size=320x320, swapped=false, dur=899s, ahead=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=Some("348s"), opp_fac=Some("151s"), my_scrap=0 vs opp=2000, my_derr=5/14414cr vs opp=5/12858cr)
```text
t=  60s | ME: cr=  180 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  526 b=1( 2000hp) E/I/T/H=3/20/0/0 d=2 scr=   0 | OPP: cr= 1835 b=1( 2000hp) E/I/T/H=3/7/0/0 d=3 scr=   0
t= 180s | ME: cr=  380 b=1( 2000hp) E/I/T/H=3/29/0/0 d=3 scr=   0 | OPP: cr=  115 b=2( 5000hp) E/I/T/H=2/3/1/0 d=3 scr=   0
t= 300s | ME: cr= 1037 b=2( 4000hp) E/I/T/H=6/36/0/0 d=5 scr=   0 | OPP: cr=  113 b=2( 5000hp) E/I/T/H=2/2/7/0 d=3 scr=   0
t= 450s | ME: cr=  130 b=3( 7000hp) E/I/T/H=6/9/2/0 d=4 scr=   0 | OPP: cr=   32 b=3( 7500hp) E/I/T/H=3/6/5/0 d=4 scr= 800
t= 600s | ME: cr=  250 b=3( 7000hp) E/I/T/H=4/9/2/0 d=4 scr=   0 | OPP: cr=  370 b=3( 7500hp) E/I/T/H=1/7/7/4 d=4 scr=1600
t= 899s | ME: cr=  106 b=0(    0hp) E/I/T/H=0/0/0/0 d=4 scr=   0 | OPP: cr=  753 b=3( 7500hp) E/I/T/H=2/10/24/5 d=4 scr=2000
```

- **vs `carbon_med`** (seed=13503, map=farmland, size=256x256, swapped=false, dur=709s, ahead=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=None, opp_fac=Some("466s"), my_scrap=0 vs opp=0, my_derr=3/4454cr vs opp=6/10692cr)
```text
t=  60s | ME: cr=  260 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  916 b=1( 2000hp) E/I/T/H=3/13/0/0 d=1 scr=   0 | OPP: cr=  686 b=1( 2000hp) E/I/T/H=3/13/0/0 d=1 scr=   0
t= 180s | ME: cr=  476 b=2( 4500hp) E/I/T/H=3/13/0/0 d=1 scr=   0 | OPP: cr=  455 b=2( 4182hp) E/I/T/H=3/13/0/0 d=2 scr=   0
t= 300s | ME: cr=  465 b=3( 6615hp) E/I/T/H=4/12/0/1 d=3 scr=   0 | OPP: cr=  590 b=3( 7000hp) E/I/T/H=6/12/0/1 d=3 scr=   0
t= 450s | ME: cr=  301 b=3( 7000hp) E/I/T/H=4/5/0/2 d=1 scr=   0 | OPP: cr=   64 b=4( 7304hp) E/I/T/H=6/11/0/2 d=5 scr=   0
t= 600s | ME: cr=   40 b=3( 7000hp) E/I/T/H=2/9/0/2 d=1 scr=   0 | OPP: cr=  384 b=4(10000hp) E/I/T/H=6/23/1/4 d=5 scr=   0
t= 708s | ME: cr=  484 b=0(    0hp) E/I/T/H=0/1/0/0 d=1 scr=   0 | OPP: cr=  686 b=4(10000hp) E/I/T/H=6/23/6/5 d=5 scr=   0
```

### `hof_r31_opus`

- **vs `neon_high`** (seed=13503, map=farmland, size=256x256, swapped=false, dur=1184s, ahead=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=Some("178s"), opp_fac=Some("170s"), my_scrap=5225 vs opp=3000, my_derr=3/12730cr vs opp=4/13968cr)
```text
t=  60s | ME: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr= 1313 b=1( 2000hp) E/I/T/H=3/8/0/0 d=2 scr=   0 | OPP: cr= 1494 b=1( 2000hp) E/I/T/H=3/7/0/0 d=2 scr=   0
t= 180s | ME: cr=  393 b=2( 5000hp) E/I/T/H=3/8/0/0 d=2 scr=   0 | OPP: cr=  174 b=2( 5000hp) E/I/T/H=3/7/0/0 d=2 scr=   0
t= 300s | ME: cr=  359 b=2( 5000hp) E/I/T/H=3/10/3/0 d=3 scr=   0 | OPP: cr=   24 b=3( 7500hp) E/I/T/H=1/7/2/1 d=3 scr=   0
t= 450s | ME: cr=  379 b=2( 5000hp) E/I/T/H=3/13/5/0 d=3 scr=1000 | OPP: cr=  324 b=3( 7500hp) E/I/T/H=2/7/7/3 d=3 scr= 400
t= 600s | ME: cr=  383 b=2( 5000hp) E/I/T/H=2/13/4/0 d=3 scr=2025 | OPP: cr=  263 b=3( 7500hp) E/I/T/H=1/7/9/2 d=3 scr=1000
t= 900s | ME: cr=   10 b=2( 5000hp) E/I/T/H=2/16/4/0 d=3 scr=4950 | OPP: cr=   76 b=3( 7500hp) E/I/T/H=1/7/16/3 d=3 scr=2200
t=1183s | ME: cr=   51 b=0(    0hp) E/I/T/H=1/0/1/0 d=2 scr=5225 | OPP: cr=  170 b=3( 7500hp) E/I/T/H=3/9/10/5 d=4 scr=3000
```

- **vs `neon_high`** (seed=13547, map=urban_desert, size=256x256, swapped=false, dur=960s, ahead=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=Some("234s"), opp_fac=Some("211s"), my_scrap=1425 vs opp=4150, my_derr=4/12216cr vs opp=7/16686cr)
```text
t=  60s | ME: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr= 1036 b=1( 2000hp) E/I/T/H=2/10/0/0 d=2 scr=   0 | OPP: cr=  297 b=1( 2000hp) E/I/T/H=3/20/0/0 d=2 scr=   0
t= 180s | ME: cr= 1696 b=1( 2000hp) E/I/T/H=2/12/0/0 d=2 scr=   0 | OPP: cr= 2155 b=1( 2000hp) E/I/T/H=3/13/0/0 d=5 scr=   0
t= 300s | ME: cr=  134 b=2( 5000hp) E/I/T/H=3/9/4/0 d=3 scr=   0 | OPP: cr=  268 b=2( 5000hp) E/I/T/H=3/7/5/0 d=4 scr=   0
t= 450s | ME: cr=   99 b=2( 5000hp) E/I/T/H=2/6/4/0 d=3 scr= 400 | OPP: cr=   82 b=2( 5000hp) E/I/T/H=3/10/10/0 d=5 scr= 200
t= 600s | ME: cr=   46 b=3( 7465hp) E/I/T/H=2/11/7/0 d=4 scr= 400 | OPP: cr=   68 b=2( 5000hp) E/I/T/H=3/10/19/0 d=4 scr= 600
t= 900s | ME: cr=   38 b=3( 7500hp) E/I/T/H=1/3/0/0 d=3 scr=1425 | OPP: cr=  359 b=3( 7500hp) E/I/T/H=3/12/21/3 d=5 scr=2675
t= 960s | ME: cr=   23 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr=1425 | OPP: cr=  186 b=3( 7500hp) E/I/T/H=4/12/25/3 d=5 scr=4150
```

### `hof_r33_carbon`

- **vs `neon_high`** (seed=13503, map=farmland, size=256x256, swapped=true, dur=514s, ahead=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("197s"), opp_fac=Some("190s"), my_scrap=0 vs opp=1800, my_derr=4/5316cr vs opp=6/5408cr)
```text
t=  60s | ME: cr=  120 b=1( 2000hp) E/I/T/H=4/4/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  506 b=1( 2000hp) E/I/T/H=4/14/0/0 d=1 scr=   0 | OPP: cr= 1222 b=1( 2000hp) E/I/T/H=3/8/0/0 d=2 scr=   0
t= 180s | ME: cr=   64 b=2( 2686hp) E/I/T/H=4/14/0/0 d=3 scr=   0 | OPP: cr=  250 b=2( 3827hp) E/I/T/H=2/13/0/0 d=2 scr=   0
t= 300s | ME: cr=  387 b=2( 5000hp) E/I/T/H=5/11/4/0 d=3 scr=   0 | OPP: cr=  401 b=2( 5000hp) E/I/T/H=2/9/5/0 d=2 scr=   0
t= 450s | ME: cr=   57 b=2( 5000hp) E/I/T/H=5/8/0/0 d=2 scr=   0 | OPP: cr=  388 b=2( 5000hp) E/I/T/H=3/9/10/0 d=3 scr=1000
t= 514s | ME: cr=  172 b=0(    0hp) E/I/T/H=1/0/0/0 d=1 scr=   0 | OPP: cr=  549 b=2( 5000hp) E/I/T/H=4/10/13/0 d=4 scr=1800
```

- **vs `neon_high`** (seed=13583, map=farmland, size=320x320, swapped=false, dur=1266s, ahead=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("392s"), opp_fac=Some("211s"), my_scrap=600 vs opp=3600, my_derr=5/20166cr vs opp=6/18772cr)
```text
t=  60s | ME: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  286 b=1( 2000hp) E/I/T/H=3/19/0/0 d=2 scr=   0 | OPP: cr=  635 b=1( 2000hp) E/I/T/H=3/19/0/0 d=3 scr=   0
t= 180s | ME: cr=  632 b=1( 2000hp) E/I/T/H=3/32/0/0 d=3 scr=   0 | OPP: cr= 2295 b=1( 2000hp) E/I/T/H=3/13/0/0 d=4 scr=   0
t= 300s | ME: cr=  152 b=2( 2644hp) E/I/T/H=3/57/0/0 d=3 scr=   0 | OPP: cr=  455 b=2( 5000hp) E/I/T/H=3/10/4/0 d=4 scr=   0
t= 450s | ME: cr=  939 b=3( 7000hp) E/I/T/H=3/38/2/0 d=4 scr=   0 | OPP: cr=  254 b=2( 5000hp) E/I/T/H=3/8/2/0 d=4 scr= 600
t= 600s | ME: cr=  345 b=3( 7000hp) E/I/T/H=6/12/5/0 d=5 scr= 400 | OPP: cr=  272 b=2( 4337hp) E/I/T/H=2/4/3/0 d=3 scr=1000
t= 900s | ME: cr=   53 b=4( 9000hp) E/I/T/H=6/25/0/0 d=4 scr= 600 | OPP: cr=  152 b=2( 5000hp) E/I/T/H=3/10/12/0 d=4 scr=2800
t=1265s | ME: cr=  570 b=0(    0hp) E/I/T/H=0/1/0/0 d=3 scr= 600 | OPP: cr=  860 b=2( 5000hp) E/I/T/H=4/10/31/0 d=5 scr=3600
```

### `exp_flanker`

- **vs `neon_high`** (seed=13503, map=farmland, size=256x256, swapped=false, dur=943s, ahead=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=Some("261s"), opp_fac=Some("176s"), my_scrap=2350 vs opp=3700, my_derr=2/6592cr vs opp=5/14810cr)
```text
t=  60s | ME: cr=  520 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  353 b=2( 2521hp) E/I/T/H=3/4/0/0 d=2 scr=   0 | OPP: cr= 1414 b=1( 2000hp) E/I/T/H=3/8/0/0 d=2 scr=   0
t= 180s | ME: cr=  943 b=2( 4500hp) E/I/T/H=3/4/0/1 d=2 scr=   0 | OPP: cr=   70 b=2( 5000hp) E/I/T/H=3/8/0/0 d=3 scr=   0
t= 300s | ME: cr=  403 b=3( 7500hp) E/I/T/H=2/8/1/1 d=2 scr=   0 | OPP: cr=  475 b=2( 5000hp) E/I/T/H=3/8/7/0 d=4 scr=   0
t= 450s | ME: cr=  323 b=3( 7500hp) E/I/T/H=0/2/2/2 d=2 scr= 400 | OPP: cr=  798 b=2( 5000hp) E/I/T/H=3/7/10/0 d=4 scr=   0
t= 600s | ME: cr=   54 b=3( 7500hp) E/I/T/H=1/8/3/2 d=2 scr= 800 | OPP: cr=  138 b=3( 7500hp) E/I/T/H=3/12/9/1 d=4 scr=1550
t= 900s | ME: cr=   86 b=2( 4386hp) E/I/T/H=2/7/0/0 d=1 scr=1950 | OPP: cr= 1312 b=3( 7500hp) E/I/T/H=4/12/15/3 d=5 scr=3700
t= 943s | ME: cr=  228 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr=2350 | OPP: cr=  546 b=3( 7500hp) E/I/T/H=4/12/18/3 d=5 scr=3700
```

- **vs `carbon_med`** (seed=13503, map=farmland, size=256x256, swapped=false, dur=388s, ahead=0.0%, my_bldg_hp=0 vs opp=4000, my_fac=None, opp_fac=None, my_scrap=0 vs opp=0, my_derr=2/2436cr vs opp=5/4782cr)
```text
t=  60s | ME: cr=  520 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  351 b=2( 2521hp) E/I/T/H=3/4/0/0 d=2 scr=   0 | OPP: cr=   16 b=1( 2000hp) E/I/T/H=3/19/0/0 d=1 scr=   0
t= 180s | ME: cr=  781 b=2( 4500hp) E/I/T/H=3/4/0/1 d=2 scr=   0 | OPP: cr=  459 b=1( 2000hp) E/I/T/H=3/33/0/0 d=3 scr=   0
t= 300s | ME: cr=  729 b=2( 4500hp) E/I/T/H=3/13/0/1 d=1 scr=   0 | OPP: cr=  671 b=1( 2000hp) E/I/T/H=3/57/0/0 d=4 scr=   0
t= 388s | ME: cr=  216 b=0(    0hp) E/I/T/H=0/2/0/1 d=1 scr=   0 | OPP: cr=  446 b=2( 4000hp) E/I/T/H=3/57/0/0 d=5 scr=   0
```

### `exp_ambush`

- **vs `neon_high`** (seed=13503, map=farmland, size=256x256, swapped=false, dur=770s, ahead=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=Some("443s"), opp_fac=Some("195s"), my_scrap=1025 vs opp=750, my_derr=2/5604cr vs opp=5/11934cr)
```text
t=  60s | ME: cr=  520 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=   33 b=2( 2167hp) E/I/T/H=3/6/0/0 d=2 scr=   0 | OPP: cr=  294 b=1( 2000hp) E/I/T/H=3/20/0/0 d=2 scr=   0
t= 180s | ME: cr=  479 b=2( 4500hp) E/I/T/H=2/7/0/0 d=2 scr=   0 | OPP: cr=   63 b=2( 2421hp) E/I/T/H=3/6/0/0 d=4 scr=   0
t= 300s | ME: cr=  886 b=2( 4500hp) E/I/T/H=2/11/0/1 d=2 scr=   0 | OPP: cr=  303 b=2( 5000hp) E/I/T/H=3/9/5/0 d=4 scr=   0
t= 450s | ME: cr=   51 b=3( 7500hp) E/I/T/H=2/12/0/1 d=2 scr=   0 | OPP: cr=   23 b=3( 7500hp) E/I/T/H=3/12/8/2 d=4 scr=   0
t= 600s | ME: cr=   99 b=3( 7500hp) E/I/T/H=2/4/1/0 d=2 scr= 750 | OPP: cr=  286 b=3( 7500hp) E/I/T/H=4/12/12/2 d=4 scr= 475
t= 769s | ME: cr=  249 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr=1025 | OPP: cr=  602 b=3( 7500hp) E/I/T/H=4/12/21/2 d=5 scr= 750
```

- **vs `neon_high`** (seed=13503, map=farmland, size=256x256, swapped=true, dur=1229s, ahead=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=Some("443s"), opp_fac=Some("202s"), my_scrap=4550 vs opp=2850, my_derr=2/8752cr vs opp=5/19418cr)
```text
t=  60s | ME: cr=  520 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=   86 b=2( 3341hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr=  262 b=1( 2000hp) E/I/T/H=2/20/0/0 d=2 scr=   0
t= 180s | ME: cr=   64 b=2( 2792hp) E/I/T/H=3/7/0/0 d=1 scr=   0 | OPP: cr=  173 b=2( 2641hp) E/I/T/H=2/9/0/0 d=4 scr=   0
t= 300s | ME: cr=  525 b=2( 3888hp) E/I/T/H=1/6/0/1 d=2 scr=   0 | OPP: cr=  173 b=2( 5000hp) E/I/T/H=2/9/5/0 d=4 scr=   0
t= 450s | ME: cr=   65 b=3( 7500hp) E/I/T/H=2/7/0/1 d=2 scr= 200 | OPP: cr=  396 b=3( 7500hp) E/I/T/H=3/12/8/0 d=4 scr=   0
t= 600s | ME: cr=  356 b=3( 7500hp) E/I/T/H=2/5/3/0 d=2 scr=1025 | OPP: cr=  376 b=3( 7500hp) E/I/T/H=3/12/11/0 d=4 scr=   0
t= 900s | ME: cr=  547 b=3( 7396hp) E/I/T/H=0/7/0/2 d=2 scr=2325 | OPP: cr=  300 b=3( 7500hp) E/I/T/H=3/12/12/1 d=4 scr= 750
t=1228s | ME: cr=  509 b=0(    0hp) E/I/T/H=1/3/0/0 d=1 scr=4550 | OPP: cr=  334 b=3( 7500hp) E/I/T/H=3/12/25/3 d=5 scr=2850
```

### `sonnet_high`

- **vs `neon_high`** (seed=13503, map=farmland, size=256x256, swapped=false, dur=955s, ahead=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("184s"), opp_fac=Some("172s"), my_scrap=1800 vs opp=3800, my_derr=4/10992cr vs opp=4/11188cr)
```text
t=  60s | ME: cr=  200 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr= 1174 b=1( 2000hp) E/I/T/H=4/12/0/0 d=3 scr=   0 | OPP: cr= 1414 b=1( 2000hp) E/I/T/H=3/8/0/0 d=2 scr=   0
t= 180s | ME: cr=   21 b=2( 4547hp) E/I/T/H=3/15/0/0 d=2 scr=   0 | OPP: cr=   97 b=2( 4844hp) E/I/T/H=3/8/0/0 d=3 scr=   0
t= 300s | ME: cr=   82 b=2( 5000hp) E/I/T/H=3/16/3/0 d=3 scr=   0 | OPP: cr=  298 b=2( 5000hp) E/I/T/H=3/8/7/0 d=3 scr=   0
t= 450s | ME: cr=  621 b=1( 3000hp) E/I/T/H=1/17/5/0 d=3 scr= 800 | OPP: cr=  392 b=2( 5000hp) E/I/T/H=3/9/5/0 d=3 scr= 600
t= 600s | ME: cr=  408 b=1( 3000hp) E/I/T/H=1/6/11/0 d=3 scr=1200 | OPP: cr=  263 b=2( 5000hp) E/I/T/H=2/10/11/0 d=3 scr=1000
t= 900s | ME: cr=  211 b=1( 3000hp) E/I/T/H=0/3/1/0 d=3 scr=1800 | OPP: cr=  276 b=2( 5000hp) E/I/T/H=2/7/24/0 d=3 scr=2800
t= 955s | ME: cr=   79 b=0(    0hp) E/I/T/H=1/0/1/0 d=3 scr=1800 | OPP: cr=  839 b=2( 5000hp) E/I/T/H=4/7/23/0 d=3 scr=3800
```

- **vs `neon_high`** (seed=13503, map=farmland, size=256x256, swapped=true, dur=567s, ahead=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("170s"), opp_fac=Some("162s"), my_scrap=0 vs opp=1200, my_derr=3/4966cr vs opp=4/8000cr)
```text
t=  60s | ME: cr=  200 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr= 1184 b=1( 2000hp) E/I/T/H=4/12/0/0 d=3 scr=   0 | OPP: cr= 1376 b=1( 2000hp) E/I/T/H=3/8/0/0 d=2 scr=   0
t= 180s | ME: cr=  264 b=2( 5000hp) E/I/T/H=4/15/0/0 d=3 scr=   0 | OPP: cr=  133 b=2( 5000hp) E/I/T/H=3/8/1/0 d=3 scr=   0
t= 300s | ME: cr=  248 b=2( 5000hp) E/I/T/H=2/13/4/0 d=2 scr=   0 | OPP: cr=  174 b=2( 5000hp) E/I/T/H=3/8/8/0 d=4 scr=   0
t= 450s | ME: cr=   48 b=2( 5000hp) E/I/T/H=2/13/5/0 d=2 scr=   0 | OPP: cr=  474 b=2( 5000hp) E/I/T/H=3/8/17/0 d=4 scr=   0
t= 567s | ME: cr=  111 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=   0 | OPP: cr=  800 b=2( 5000hp) E/I/T/H=4/8/14/0 d=4 scr=1200
```

### `neon_high`

- **vs `carbon_med`** (seed=13503, map=farmland, size=256x256, swapped=false, dur=508s, ahead=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("218s"), opp_fac=Some("442s"), my_scrap=0 vs opp=600, my_derr=2/3472cr vs opp=5/6050cr)
```text
t=  60s | ME: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr= 1494 b=1( 2000hp) E/I/T/H=3/7/0/0 d=2 scr=   0 | OPP: cr=  676 b=1( 2000hp) E/I/T/H=3/13/0/0 d=1 scr=   0
t= 180s | ME: cr=   14 b=2( 2191hp) E/I/T/H=2/10/0/0 d=2 scr=   0 | OPP: cr= 1436 b=1( 2000hp) E/I/T/H=3/12/0/0 d=1 scr=   0
t= 300s | ME: cr=  494 b=2( 5000hp) E/I/T/H=1/10/4/0 d=2 scr=   0 | OPP: cr= 1661 b=2( 4500hp) E/I/T/H=4/12/0/1 d=4 scr=   0
t= 450s | ME: cr=   97 b=1( 1636hp) E/I/T/H=0/0/0/0 d=1 scr=   0 | OPP: cr=  328 b=4(10000hp) E/I/T/H=6/15/0/2 d=5 scr= 400
t= 507s | ME: cr=  369 b=0(    0hp) E/I/T/H=0/0/1/0 d=1 scr=   0 | OPP: cr=  206 b=4(10000hp) E/I/T/H=6/24/0/4 d=5 scr= 600
```

- **vs `carbon_med`** (seed=13503, map=farmland, size=256x256, swapped=true, dur=806s, ahead=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("172s"), opp_fac=Some("392s"), my_scrap=675 vs opp=2450, my_derr=4/6352cr vs opp=6/12488cr)
```text
t=  60s | ME: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr= 1222 b=1( 2000hp) E/I/T/H=3/8/0/0 d=2 scr=   0 | OPP: cr=  686 b=1( 2000hp) E/I/T/H=3/13/0/0 d=1 scr=   0
t= 180s | ME: cr=  139 b=2( 5000hp) E/I/T/H=2/11/0/0 d=2 scr=   0 | OPP: cr=  208 b=2( 4500hp) E/I/T/H=4/13/0/0 d=3 scr=   0
t= 300s | ME: cr=  731 b=2( 5000hp) E/I/T/H=2/8/4/0 d=1 scr=   0 | OPP: cr=  995 b=3( 7000hp) E/I/T/H=4/11/0/2 d=5 scr=   0
t= 450s | ME: cr=  412 b=3( 7500hp) E/I/T/H=2/5/2/2 d=2 scr= 475 | OPP: cr=  481 b=4(10000hp) E/I/T/H=6/19/0/1 d=4 scr= 400
t= 600s | ME: cr=  412 b=3( 7500hp) E/I/T/H=2/7/2/2 d=2 scr= 675 | OPP: cr=  300 b=4(10000hp) E/I/T/H=6/20/1/3 d=4 scr= 400
t= 806s | ME: cr=  359 b=0(    0hp) E/I/T/H=1/0/1/0 d=1 scr= 675 | OPP: cr= 1020 b=4(10000hp) E/I/T/H=6/24/4/8 d=5 scr=2450
```

### `helium_high`

- **vs `neon_high`** (seed=13503, map=farmland, size=256x256, swapped=false, dur=375s, ahead=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("257s"), opp_fac=Some("189s"), my_scrap=0 vs opp=0, my_derr=3/2646cr vs opp=5/4498cr)
```text
t=  60s | ME: cr=  477 b=1( 2000hp) E/I/T/H=3/5/0/0 d=1 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=   81 b=2( 2624hp) E/I/T/H=3/10/0/0 d=2 scr=   0 | OPP: cr= 1414 b=1( 2000hp) E/I/T/H=3/8/0/0 d=2 scr=   0
t= 180s | ME: cr= 1274 b=2( 4000hp) E/I/T/H=3/12/0/0 d=2 scr=   0 | OPP: cr=  160 b=2( 3516hp) E/I/T/H=3/10/0/0 d=2 scr=   0
t= 300s | ME: cr=   87 b=3( 7000hp) E/I/T/H=3/11/0/0 d=1 scr=   0 | OPP: cr=  325 b=2( 5000hp) E/I/T/H=3/10/6/0 d=4 scr=   0
t= 374s | ME: cr=   74 b=0(    0hp) E/I/T/H=1/0/0/0 d=1 scr=   0 | OPP: cr=  268 b=2( 5000hp) E/I/T/H=3/10/11/0 d=4 scr=   0
```

- **vs `neon_high`** (seed=13503, map=farmland, size=256x256, swapped=true, dur=450s, ahead=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("313s"), opp_fac=Some("162s"), my_scrap=0 vs opp=600, my_derr=3/3374cr vs opp=5/5682cr)
```text
t=  60s | ME: cr=  220 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr= 1316 b=1( 2000hp) E/I/T/H=3/7/0/0 d=2 scr=   0 | OPP: cr= 1382 b=1( 2000hp) E/I/T/H=3/8/0/0 d=2 scr=   0
t= 180s | ME: cr=  396 b=2( 4000hp) E/I/T/H=3/14/0/0 d=2 scr=   0 | OPP: cr=  299 b=2( 5000hp) E/I/T/H=3/10/0/0 d=3 scr=   0
t= 300s | ME: cr=   36 b=3( 6025hp) E/I/T/H=1/15/0/0 d=2 scr=   0 | OPP: cr=   78 b=2( 5000hp) E/I/T/H=2/10/5/0 d=3 scr= 200
t= 450s | ME: cr=   94 b=1(   82hp) E/I/T/H=0/1/0/0 d=1 scr=   0 | OPP: cr=  394 b=2( 5000hp) E/I/T/H=3/10/11/0 d=4 scr= 600
t= 450s | ME: cr=   97 b=0(    0hp) E/I/T/H=0/1/0/0 d=1 scr=   0 | OPP: cr=  400 b=2( 5000hp) E/I/T/H=3/10/11/0 d=4 scr= 600
```

