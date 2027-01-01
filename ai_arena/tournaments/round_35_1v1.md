# Competitive Model League — Round 35 (`mode=1v1`, `suite=round:36`)

## Standings (Anchored at `hof_r34_carbon = 1900.0` Elo)

A win scores 100%. A timeout scores up to 25% for the side ahead and 0 for the other. Elo counts decided games only. Ahead% shows who was ahead, timeouts included, and does not count.

| Rank | Competitor | Elo | Score% | Ahead% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `hof_boss` | **1905.7** | 63.9% | 67.0% | 46-21-5 | 73.2 / 80.0 | 0 | 328.1s | 957 cr | 4.6 / 11077 cr | 79.0 |
| **#2** | `hof_r34_carbon` | **1900.0** | 61.3% | 65.3% | 44-21-7 | 72.6 / 80.0 | 0 | 376.1s | 798 cr | 4.4 / 10654 cr | 70.7 |
| **#3** | `opus_med` | **1864.6** | 53.0% | 59.6% | 38-23-11 | 55.0 / 80.0 | 0 | 206.2s | 2407 cr | 4.3 / 10854 cr | 75.7 |
| **#4** | `hof_r31_opus` | **1810.3** | 46.4% | 52.6% | 33-30-9 | 54.6 / 80.0 | 0 | 244.8s | 2531 cr | 4.3 / 11128 cr | 89.7 |
| **#5** | `carbon_med` | **1791.7** | 47.2% | 49.2% | 34-35-3 | 72.8 / 80.0 | 0 | 369.6s | 707 cr | 4.1 / 10498 cr | 73.1 |
| **#6** | `exp_ambush` | **1790.7** | 38.8% | 49.4% | 27-30-15 | 50.6 / 80.0 | 0 | 256.7s | 2901 cr | 4.0 / 11810 cr | 79.2 |
| **#7** | `sonnet_high` | **1773.8** | 45.8% | 46.3% | 33-38-1 | 65.5 / 80.0 | 0 | 211.4s | 598 cr | 4.6 / 8312 cr | 109.0 |
| **#8** | `exp_flanker` | **1744.0** | 32.3% | 41.8% | 23-34-15 | 48.9 / 80.0 | 0 | 257.9s | 2705 cr | 4.2 / 11946 cr | 92.0 |
| **#9** | `neon_high` | **1727.0** | 34.1% | 40.8% | 24-39-9 | 66.5 / 80.0 | 0 | 184.3s | 2144 cr | 3.8 / 10457 cr | 66.1 |
| **#10** | `helium_high` | **1638.0** | 20.0% | 28.0% | 14-45-13 | 67.2 / 80.0 | 0 | 206.4s | 1869 cr | 3.4 / 8022 cr | 67.7 |

## Head-to-Head Cross-Table (Row Score% vs Column)

Timeouts score little, so two bots may add up to less than 100%.

| Competitor | `hof_boss` | `hof_r34_carbon` | `opus_med` | `hof_r31_opus` | `carbon_med` | `exp_ambush` | `sonnet_high` | `exp_flanker` | `neon_high` | `helium_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_boss` | — | 50.0% | 50.5% | 37.5% | 75.0% | 75.0% | 87.5% | 75.0% | 37.5% | 87.5% |
| `hof_r34_carbon` | 38.7% | — | 25.0% | 75.0% | 62.7% | 62.5% | 37.5% | 100.0% | 62.5% | 87.5% |
| `opus_med` | 37.5% | 63.4% | — | 50.0% | 75.0% | 25.1% | 50.0% | 25.5% | 75.0% | 75.3% |
| `hof_r31_opus` | 50.7% | 25.0% | 38.4% | — | 12.5% | 51.8% | 51.5% | 25.5% | 62.6% | 100.0% |
| `carbon_med` | 25.0% | 12.7% | 25.0% | 87.5% | — | 62.5% | 37.5% | 75.0% | 62.5% | 37.5% |
| `exp_ambush` | 12.8% | 37.5% | 40.2% | 37.5% | 37.5% | — | 50.0% | 51.3% | 62.5% | 19.6% |
| `sonnet_high` | 12.5% | 62.5% | 50.0% | 37.5% | 62.5% | 50.0% | — | 37.5% | 37.5% | 62.5% |
| `exp_flanker` | 12.9% | 0.0% | 50.8% | 38.5% | 25.0% | 0.4% | 62.5% | — | 50.0% | 50.4% |
| `neon_high` | 62.5% | 15.4% | 1.5% | 14.2% | 25.9% | 37.5% | 62.5% | 37.5% | — | 50.0% |
| `helium_high` | 12.5% | 1.0% | 12.5% | 0.0% | 62.5% | 12.9% | 37.5% | 3.8% | 37.7% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `hof_boss`

- **vs `neon_high`** (seed=13603, map=alpine_village, size=256x256, swapped=false, dur=833s, ahead=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("183s"), opp_fac=Some("180s"), my_scrap=200 vs opp=2400, my_derr=4/10636cr vs opp=4/8704cr)
```text
t=  60s | ME: cr=  240 b=1( 2000hp) E/I/T/H=4/4/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  933 b=1( 2000hp) E/I/T/H=4/14/0/0 d=2 scr=   0 | OPP: cr= 1622 b=1( 2000hp) E/I/T/H=3/8/0/0 d=3 scr=   0
t= 180s | ME: cr=  308 b=2( 4497hp) E/I/T/H=6/14/0/0 d=3 scr=   0 | OPP: cr=  142 b=2( 5000hp) E/I/T/H=2/12/0/0 d=3 scr=   0
t= 300s | ME: cr=  231 b=2( 5000hp) E/I/T/H=6/14/4/0 d=4 scr=   0 | OPP: cr=  374 b=2( 5000hp) E/I/T/H=2/7/5/0 d=2 scr= 600
t= 450s | ME: cr=  111 b=2( 5000hp) E/I/T/H=6/15/1/0 d=4 scr=   0 | OPP: cr=  118 b=2( 5000hp) E/I/T/H=2/6/10/0 d=2 scr=1400
t= 600s | ME: cr=  379 b=2( 5000hp) E/I/T/H=5/10/3/0 d=3 scr= 200 | OPP: cr=  391 b=2( 5000hp) E/I/T/H=2/7/15/0 d=3 scr=1600
t= 833s | ME: cr=  282 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr= 200 | OPP: cr=   90 b=2( 5000hp) E/I/T/H=3/7/26/0 d=3 scr=2400
```

- **vs `neon_high`** (seed=13619, map=urban_desert, size=192x192, swapped=false, dur=1076s, ahead=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=None, opp_fac=Some("183s"), my_scrap=2200 vs opp=3150, my_derr=3/8066cr vs opp=6/17700cr)
```text
t=  60s | ME: cr=  260 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr= 1091 b=1( 2000hp) E/I/T/H=3/12/0/0 d=2 scr=   0 | OPP: cr=  599 b=1( 2000hp) E/I/T/H=3/14/0/0 d=3 scr=   0
t= 180s | ME: cr=  451 b=2( 4500hp) E/I/T/H=4/3/0/0 d=2 scr=   0 | OPP: cr=  327 b=2( 4608hp) E/I/T/H=3/4/0/0 d=4 scr=   0
t= 300s | ME: cr=  230 b=2( 4500hp) E/I/T/H=6/7/0/2 d=3 scr=   0 | OPP: cr=  119 b=2( 5000hp) E/I/T/H=2/9/4/0 d=3 scr=   0
t= 450s | ME: cr=  263 b=2( 4500hp) E/I/T/H=2/3/0/2 d=2 scr=   0 | OPP: cr=  453 b=2( 5000hp) E/I/T/H=3/13/8/0 d=4 scr= 400
t= 600s | ME: cr=  501 b=2( 4500hp) E/I/T/H=3/4/0/2 d=2 scr=   0 | OPP: cr=  203 b=3( 7500hp) E/I/T/H=4/15/6/1 d=4 scr= 800
t= 900s | ME: cr=  321 b=2( 4500hp) E/I/T/H=4/3/0/1 d=1 scr=2200 | OPP: cr=  213 b=3( 7500hp) E/I/T/H=4/15/17/2 d=5 scr=2075
t=1076s | ME: cr=  298 b=0(    0hp) E/I/T/H=0/0/0/1 d=1 scr=2200 | OPP: cr=  417 b=3( 7500hp) E/I/T/H=4/15/24/3 d=5 scr=3150
```

### `hof_r34_carbon`

- **vs `neon_high`** (seed=13619, map=urban_desert, size=192x192, swapped=true, dur=561s, ahead=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=None, opp_fac=Some("184s"), my_scrap=0 vs opp=800, my_derr=2/3884cr vs opp=5/9030cr)
```text
t=  60s | ME: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  325 b=1( 2000hp) E/I/T/H=3/14/0/0 d=2 scr=   0 | OPP: cr=  901 b=1( 2000hp) E/I/T/H=3/17/0/0 d=4 scr=   0
t= 180s | ME: cr=  285 b=1( 2000hp) E/I/T/H=3/27/0/0 d=2 scr=   0 | OPP: cr=  381 b=2( 4418hp) E/I/T/H=3/6/0/0 d=4 scr=   0
t= 300s | ME: cr=   85 b=1( 2000hp) E/I/T/H=0/29/0/0 d=2 scr=   0 | OPP: cr=  141 b=2( 5000hp) E/I/T/H=3/7/6/0 d=4 scr=   0
t= 450s | ME: cr=   45 b=1( 2000hp) E/I/T/H=3/4/0/0 d=2 scr=   0 | OPP: cr=  215 b=2( 5000hp) E/I/T/H=3/7/12/0 d=4 scr= 400
t= 561s | ME: cr=   38 b=0(    0hp) E/I/T/H=3/0/0/0 d=1 scr=   0 | OPP: cr=  402 b=2( 5000hp) E/I/T/H=3/10/19/0 d=5 scr= 800
```

- **vs `carbon_med`** (seed=13603, map=alpine_village, size=256x256, swapped=false, dur=948s, ahead=0.0%, my_bldg_hp=0 vs opp=9000, my_fac=None, opp_fac=Some("427s"), my_scrap=0 vs opp=0, my_derr=3/7750cr vs opp=4/13760cr)
```text
t=  60s | ME: cr=  120 b=1( 2000hp) E/I/T/H=4/4/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  693 b=1( 2000hp) E/I/T/H=4/14/0/0 d=2 scr=   0 | OPP: cr=   33 b=1( 2000hp) E/I/T/H=3/20/0/0 d=1 scr=   0
t= 180s | ME: cr= 1067 b=1( 2000hp) E/I/T/H=4/19/0/0 d=3 scr=   0 | OPP: cr=  811 b=1( 2000hp) E/I/T/H=3/28/0/0 d=3 scr=   0
t= 300s | ME: cr= 1163 b=1( 2000hp) E/I/T/H=4/10/0/0 d=2 scr=   0 | OPP: cr=  756 b=1( 2000hp) E/I/T/H=3/51/0/0 d=4 scr=   0
t= 450s | ME: cr=  903 b=1( 2000hp) E/I/T/H=4/13/0/0 d=2 scr=   0 | OPP: cr=  816 b=3( 7000hp) E/I/T/H=3/56/1/0 d=4 scr=   0
t= 600s | ME: cr=  643 b=1( 2000hp) E/I/T/H=4/12/0/0 d=2 scr=   0 | OPP: cr= 3216 b=4( 9000hp) E/I/T/H=6/56/1/0 d=4 scr=   0
t= 900s | ME: cr=  123 b=1( 2000hp) E/I/T/H=4/4/0/0 d=2 scr=   0 | OPP: cr= 4966 b=4( 9000hp) E/I/T/H=6/52/14/0 d=4 scr=   0
t= 948s | ME: cr=   36 b=0(    0hp) E/I/T/H=4/1/0/0 d=2 scr=   0 | OPP: cr= 5026 b=4( 9000hp) E/I/T/H=6/52/16/0 d=4 scr=   0
```

### `opus_med`

- **vs `carbon_med`** (seed=13619, map=urban_desert, size=192x192, swapped=true, dur=1195s, ahead=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("277s"), opp_fac=Some("578s"), my_scrap=2750 vs opp=875, my_derr=4/11820cr vs opp=5/16910cr)
```text
t=  60s | ME: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  793 b=1( 2000hp) E/I/T/H=3/20/0/0 d=3 scr=   0 | OPP: cr= 1006 b=1( 2000hp) E/I/T/H=3/13/0/0 d=2 scr=   0
t= 180s | ME: cr= 1073 b=1( 2000hp) E/I/T/H=3/25/0/0 d=3 scr=   0 | OPP: cr=  245 b=2( 4500hp) E/I/T/H=4/5/0/1 d=3 scr=   0
t= 300s | ME: cr=  192 b=2( 5000hp) E/I/T/H=3/11/0/0 d=4 scr=   0 | OPP: cr=  256 b=2( 4500hp) E/I/T/H=6/9/0/1 d=2 scr=   0
t= 450s | ME: cr=  271 b=2( 5000hp) E/I/T/H=2/4/2/0 d=2 scr=   0 | OPP: cr=  411 b=3( 7000hp) E/I/T/H=4/12/0/2 d=4 scr=   0
t= 600s | ME: cr=  286 b=2( 5000hp) E/I/T/H=2/9/3/0 d=2 scr= 800 | OPP: cr=  282 b=4(10000hp) E/I/T/H=6/15/0/2 d=4 scr=   0
t= 900s | ME: cr=  967 b=2( 5000hp) E/I/T/H=2/25/10/0 d=2 scr=1400 | OPP: cr=  873 b=4(10000hp) E/I/T/H=6/24/3/5 d=4 scr=   0
t=1195s | ME: cr=  263 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=2750 | OPP: cr=  818 b=4(10000hp) E/I/T/H=6/24/9/8 d=4 scr= 875
```

- **vs `carbon_med`** (seed=13647, map=farmland, size=256x256, swapped=false, dur=171s, ahead=0.0%, my_bldg_hp=0 vs opp=394, my_fac=None, opp_fac=None, my_scrap=0 vs opp=0, my_derr=3/1494cr vs opp=3/1462cr)
```text
t=  60s | ME: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  120 b=1( 2000hp) E/I/T/H=4/4/0/0 d=0 scr=   0
t= 120s | ME: cr=  823 b=1( 2000hp) E/I/T/H=3/15/0/0 d=2 scr=   0 | OPP: cr=  922 b=1( 2000hp) E/I/T/H=4/12/0/0 d=2 scr=   0
t= 170s | ME: cr= 1563 b=0(    0hp) E/I/T/H=3/14/0/0 d=3 scr=   0 | OPP: cr=  234 b=2(  394hp) E/I/T/H=3/14/0/0 d=3 scr=   0
```

### `hof_r31_opus`

- **vs `neon_high`** (seed=13619, map=urban_desert, size=192x192, swapped=true, dur=916s, ahead=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("203s"), opp_fac=Some("245s"), my_scrap=2200 vs opp=2000, my_derr=4/8352cr vs opp=5/13366cr)
```text
t=  60s | ME: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  592 b=1( 2000hp) E/I/T/H=3/7/0/0 d=2 scr=   0 | OPP: cr=  284 b=1( 2000hp) E/I/T/H=3/10/0/0 d=2 scr=   0
t= 180s | ME: cr= 1897 b=1( 2000hp) E/I/T/H=3/7/0/0 d=3 scr=   0 | OPP: cr= 1044 b=1( 2000hp) E/I/T/H=3/16/0/0 d=2 scr=   0
t= 300s | ME: cr=  345 b=2( 5000hp) E/I/T/H=3/10/5/0 d=2 scr=   0 | OPP: cr=   39 b=2( 5000hp) E/I/T/H=3/6/3/0 d=4 scr=   0
t= 450s | ME: cr=  721 b=2( 5000hp) E/I/T/H=0/8/4/0 d=2 scr= 800 | OPP: cr=   86 b=2( 5000hp) E/I/T/H=2/5/5/0 d=4 scr= 200
t= 600s | ME: cr=  246 b=2( 5000hp) E/I/T/H=2/6/4/0 d=2 scr=2000 | OPP: cr=  138 b=2( 5000hp) E/I/T/H=2/6/6/0 d=4 scr= 200
t= 900s | ME: cr=   54 b=2( 3351hp) E/I/T/H=1/2/1/0 d=2 scr=2200 | OPP: cr=  772 b=2( 5000hp) E/I/T/H=3/10/20/0 d=4 scr=1800
t= 916s | ME: cr=  255 b=0(    0hp) E/I/T/H=0/0/1/0 d=2 scr=2200 | OPP: cr=  138 b=2( 5000hp) E/I/T/H=3/10/21/0 d=4 scr=2000
```

- **vs `carbon_med`** (seed=13603, map=alpine_village, size=256x256, swapped=false, dur=579s, ahead=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=None, opp_fac=Some("204s"), my_scrap=0 vs opp=0, my_derr=3/5294cr vs opp=4/7720cr)
```text
t=  60s | ME: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  120 b=1( 2000hp) E/I/T/H=4/4/0/0 d=0 scr=   0
t= 120s | ME: cr=  247 b=2( 3021hp) E/I/T/H=3/8/0/0 d=3 scr=   0 | OPP: cr=  660 b=1( 2000hp) E/I/T/H=4/14/0/0 d=2 scr=   0
t= 180s | ME: cr=   57 b=2( 4500hp) E/I/T/H=3/19/0/1 d=3 scr=   0 | OPP: cr= 2073 b=1( 2000hp) E/I/T/H=4/14/0/0 d=3 scr=   0
t= 300s | ME: cr=   95 b=2( 4500hp) E/I/T/H=0/46/0/0 d=2 scr=   0 | OPP: cr=  130 b=2( 5000hp) E/I/T/H=6/24/3/0 d=4 scr=   0
t= 450s | ME: cr=   35 b=2( 4500hp) E/I/T/H=0/47/0/0 d=2 scr=   0 | OPP: cr=  350 b=2( 5000hp) E/I/T/H=6/24/7/0 d=4 scr=   0
t= 579s | ME: cr=   37 b=0(    0hp) E/I/T/H=0/21/0/0 d=2 scr=   0 | OPP: cr=  104 b=2( 5000hp) E/I/T/H=6/24/8/0 d=4 scr=   0
```

### `carbon_med`

- **vs `neon_high`** (seed=13603, map=alpine_village, size=256x256, swapped=false, dur=333s, ahead=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=None, opp_fac=Some("216s"), my_scrap=0 vs opp=0, my_derr=3/3306cr vs opp=3/3526cr)
```text
t=  60s | ME: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  381 b=1( 2000hp) E/I/T/H=3/12/0/0 d=1 scr=   0 | OPP: cr=  502 b=1( 2000hp) E/I/T/H=3/18/0/0 d=3 scr=   0
t= 180s | ME: cr= 1127 b=1( 2000hp) E/I/T/H=3/7/0/0 d=3 scr=   0 | OPP: cr= 1722 b=1( 2000hp) E/I/T/H=2/12/0/0 d=3 scr=   0
t= 300s | ME: cr=  284 b=1( 1550hp) E/I/T/H=1/8/0/1 d=3 scr=   0 | OPP: cr=  202 b=2( 5000hp) E/I/T/H=2/10/3/0 d=3 scr=   0
t= 333s | ME: cr=  433 b=0(    0hp) E/I/T/H=1/2/0/3 d=3 scr=   0 | OPP: cr=  297 b=2( 5000hp) E/I/T/H=2/13/5/0 d=3 scr=   0
```

- **vs `neon_high`** (seed=13683, map=alpine_village, size=320x320, swapped=false, dur=772s, ahead=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=Some("503s"), opp_fac=Some("147s"), my_scrap=550 vs opp=2725, my_derr=4/11452cr vs opp=4/11892cr)
```text
t=  60s | ME: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  124 b=2( 2297hp) E/I/T/H=3/11/0/0 d=3 scr=   0 | OPP: cr=  209 b=2( 2221hp) E/I/T/H=3/7/0/0 d=4 scr=   0
t= 180s | ME: cr=  354 b=2( 4500hp) E/I/T/H=6/11/0/1 d=3 scr=   0 | OPP: cr=  329 b=2( 5000hp) E/I/T/H=3/8/2/0 d=4 scr=   0
t= 300s | ME: cr=  667 b=3( 7000hp) E/I/T/H=4/11/0/2 d=4 scr=   0 | OPP: cr=  289 b=3( 6797hp) E/I/T/H=3/7/5/0 d=4 scr=   0
t= 450s | ME: cr= 1493 b=3( 7000hp) E/I/T/H=4/11/0/3 d=4 scr=   0 | OPP: cr=   79 b=3( 7500hp) E/I/T/H=2/12/5/3 d=4 scr= 875
t= 600s | ME: cr=   25 b=4(10000hp) E/I/T/H=4/10/0/1 d=4 scr=   0 | OPP: cr=  456 b=3( 7500hp) E/I/T/H=1/13/12/4 d=4 scr=1975
t= 771s | ME: cr=   59 b=0(    0hp) E/I/T/H=0/1/0/1 d=4 scr= 550 | OPP: cr=  192 b=3( 7500hp) E/I/T/H=2/13/18/5 d=4 scr=2725
```

### `exp_ambush`

- **vs `neon_high`** (seed=13603, map=alpine_village, size=256x256, swapped=false, dur=208s, ahead=0.0%, my_bldg_hp=0 vs opp=4352, my_fac=None, opp_fac=None, my_scrap=0 vs opp=0, my_derr=3/2010cr vs opp=3/2014cr)
```text
t=  60s | ME: cr=  520 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  659 b=2( 2359hp) E/I/T/H=3/4/0/0 d=3 scr=   0 | OPP: cr=  502 b=1( 2000hp) E/I/T/H=3/19/0/0 d=3 scr=   0
t= 180s | ME: cr=  421 b=1( 1266hp) E/I/T/H=1/9/0/0 d=3 scr=   0 | OPP: cr= 1822 b=1( 2000hp) E/I/T/H=3/11/0/0 d=3 scr=   0
t= 207s | ME: cr= 1023 b=0(    0hp) E/I/T/H=1/8/0/0 d=3 scr=   0 | OPP: cr=   30 b=2( 4352hp) E/I/T/H=3/8/0/0 d=3 scr=   0
```

- **vs `neon_high`** (seed=13619, map=urban_desert, size=192x192, swapped=false, dur=430s, ahead=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("215s"), opp_fac=Some("155s"), my_scrap=0 vs opp=275, my_derr=3/4070cr vs opp=4/5904cr)
```text
t=  60s | ME: cr=  520 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  248 b=2( 4500hp) E/I/T/H=3/6/0/0 d=3 scr=   0 | OPP: cr= 1451 b=1( 2000hp) E/I/T/H=3/8/0/0 d=2 scr=   0
t= 180s | ME: cr= 1628 b=2( 4500hp) E/I/T/H=3/5/0/1 d=3 scr=   0 | OPP: cr=  220 b=2( 5000hp) E/I/T/H=3/8/1/0 d=3 scr=   0
t= 300s | ME: cr=   46 b=3( 7500hp) E/I/T/H=2/7/2/1 d=2 scr=   0 | OPP: cr=   53 b=2( 5000hp) E/I/T/H=3/9/8/0 d=4 scr=   0
t= 429s | ME: cr=   45 b=0(    0hp) E/I/T/H=1/0/0/1 d=1 scr=   0 | OPP: cr=  868 b=2( 5000hp) E/I/T/H=4/11/10/0 d=5 scr= 275
```

### `sonnet_high`

- **vs `neon_high`** (seed=13603, map=alpine_village, size=256x256, swapped=true, dur=1146s, ahead=0.0%, my_bldg_hp=0 vs opp=3000, my_fac=None, opp_fac=Some("179s"), my_scrap=0 vs opp=1800, my_derr=5/14250cr vs opp=5/13242cr)
```text
t=  60s | ME: cr=  200 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  519 b=1( 2000hp) E/I/T/H=4/16/0/0 d=2 scr=   0 | OPP: cr= 1567 b=1( 2000hp) E/I/T/H=3/8/0/0 d=3 scr=   0
t= 180s | ME: cr=  172 b=2( 4000hp) E/I/T/H=4/26/0/0 d=4 scr=   0 | OPP: cr=   98 b=2( 5000hp) E/I/T/H=2/10/0/0 d=2 scr=   0
t= 300s | ME: cr=  274 b=2( 4000hp) E/I/T/H=4/56/0/0 d=4 scr=   0 | OPP: cr=  357 b=2( 5000hp) E/I/T/H=2/4/5/0 d=2 scr=   0
t= 450s | ME: cr=   74 b=2( 4000hp) E/I/T/H=4/35/0/0 d=3 scr=   0 | OPP: cr=   65 b=1( 3000hp) E/I/T/H=2/2/5/0 d=3 scr= 600
t= 600s | ME: cr=   14 b=2( 4000hp) E/I/T/H=4/8/0/0 d=3 scr=   0 | OPP: cr=  987 b=1( 3000hp) E/I/T/H=1/0/8/0 d=3 scr=1800
t= 900s | ME: cr=   54 b=2( 4000hp) E/I/T/H=4/44/0/0 d=3 scr=   0 | OPP: cr= 1087 b=1( 3000hp) E/I/T/H=1/0/20/0 d=3 scr=1800
t=1146s | ME: cr=   69 b=0(    0hp) E/I/T/H=1/4/0/0 d=3 scr=   0 | OPP: cr= 1042 b=1( 3000hp) E/I/T/H=1/0/23/0 d=3 scr=1800
```

- **vs `neon_high`** (seed=13647, map=farmland, size=256x256, swapped=false, dur=715s, ahead=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=None, opp_fac=Some("164s"), my_scrap=0 vs opp=2200, my_derr=3/6482cr vs opp=4/9404cr)
```text
t=  60s | ME: cr=  160 b=1( 2000hp) E/I/T/H=2/7/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  234 b=1( 2000hp) E/I/T/H=3/15/0/0 d=1 scr=   0 | OPP: cr= 1293 b=1( 2000hp) E/I/T/H=3/8/0/0 d=2 scr=   0
t= 180s | ME: cr=   72 b=2( 2429hp) E/I/T/H=4/20/0/0 d=3 scr=   0 | OPP: cr=   35 b=2( 5000hp) E/I/T/H=3/8/1/0 d=3 scr=   0
t= 300s | ME: cr=   72 b=2( 4000hp) E/I/T/H=2/41/0/0 d=3 scr=   0 | OPP: cr=   69 b=2( 5000hp) E/I/T/H=3/6/7/0 d=3 scr=   0
t= 450s | ME: cr=    5 b=2( 4000hp) E/I/T/H=1/22/0/0 d=2 scr=   0 | OPP: cr=  169 b=2( 5000hp) E/I/T/H=2/10/14/0 d=4 scr= 200
t= 600s | ME: cr=    5 b=2( 4000hp) E/I/T/H=1/21/0/0 d=2 scr=   0 | OPP: cr=  300 b=2( 5000hp) E/I/T/H=4/10/18/0 d=4 scr= 800
t= 714s | ME: cr=  112 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=   0 | OPP: cr= 1425 b=2( 5000hp) E/I/T/H=4/10/17/0 d=4 scr=2200
```

### `exp_flanker`

- **vs `neon_high`** (seed=13603, map=alpine_village, size=256x256, swapped=false, dur=208s, ahead=0.0%, my_bldg_hp=0 vs opp=4352, my_fac=None, opp_fac=None, my_scrap=0 vs opp=0, my_derr=3/2010cr vs opp=3/2014cr)
```text
t=  60s | ME: cr=  520 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  659 b=2( 2359hp) E/I/T/H=3/4/0/0 d=3 scr=   0 | OPP: cr=  502 b=1( 2000hp) E/I/T/H=3/19/0/0 d=3 scr=   0
t= 180s | ME: cr=  421 b=1( 1266hp) E/I/T/H=1/9/0/0 d=3 scr=   0 | OPP: cr= 1822 b=1( 2000hp) E/I/T/H=3/11/0/0 d=3 scr=   0
t= 207s | ME: cr= 1023 b=0(    0hp) E/I/T/H=1/8/0/0 d=3 scr=   0 | OPP: cr=   30 b=2( 4352hp) E/I/T/H=3/8/0/0 d=3 scr=   0
```

- **vs `neon_high`** (seed=13619, map=urban_desert, size=192x192, swapped=false, dur=765s, ahead=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=Some("351s"), opp_fac=Some("188s"), my_scrap=675 vs opp=950, my_derr=3/6402cr vs opp=4/11636cr)
```text
t=  60s | ME: cr=  520 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=   70 b=2( 4500hp) E/I/T/H=3/4/0/0 d=2 scr=   0 | OPP: cr=  599 b=1( 2000hp) E/I/T/H=3/20/0/0 d=3 scr=   0
t= 180s | ME: cr=  125 b=2( 4364hp) E/I/T/H=1/10/0/1 d=2 scr=   0 | OPP: cr=    8 b=2( 4094hp) E/I/T/H=2/8/0/0 d=4 scr=   0
t= 300s | ME: cr= 1650 b=2( 4500hp) E/I/T/H=2/12/0/1 d=2 scr=   0 | OPP: cr=  328 b=2( 5000hp) E/I/T/H=2/10/5/0 d=4 scr=   0
t= 450s | ME: cr=   11 b=3( 7417hp) E/I/T/H=0/3/1/1 d=2 scr= 200 | OPP: cr=  236 b=3( 5594hp) E/I/T/H=2/10/8/0 d=4 scr= 200
t= 600s | ME: cr=  144 b=2( 5500hp) E/I/T/H=0/1/1/1 d=2 scr= 675 | OPP: cr=  447 b=3( 7500hp) E/I/T/H=4/12/9/1 d=4 scr= 200
t= 765s | ME: cr=  188 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr= 675 | OPP: cr=  369 b=3( 7500hp) E/I/T/H=3/11/17/2 d=4 scr= 950
```

### `neon_high`

- **vs `carbon_med`** (seed=13619, map=urban_desert, size=192x192, swapped=false, dur=354s, ahead=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("197s"), opp_fac=Some("196s"), my_scrap=0 vs opp=0, my_derr=2/2140cr vs opp=5/5686cr)
```text
t=  60s | ME: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  120 b=1( 2000hp) E/I/T/H=4/4/0/0 d=0 scr=   0
t= 120s | ME: cr= 1531 b=1( 2000hp) E/I/T/H=3/5/0/0 d=2 scr=   0 | OPP: cr=  733 b=1( 2000hp) E/I/T/H=4/16/0/0 d=3 scr=   0
t= 180s | ME: cr=   51 b=2( 2454hp) E/I/T/H=3/10/0/0 d=2 scr=   0 | OPP: cr=   79 b=2( 2660hp) E/I/T/H=4/20/0/0 d=4 scr=   0
t= 300s | ME: cr=  222 b=2( 4033hp) E/I/T/H=1/0/4/0 d=1 scr=   0 | OPP: cr=  455 b=2( 5000hp) E/I/T/H=6/19/6/0 d=5 scr=   0
t= 353s | ME: cr=  157 b=0(    0hp) E/I/T/H=1/0/0/0 d=1 scr=   0 | OPP: cr=  361 b=2( 5000hp) E/I/T/H=6/19/8/0 d=5 scr=   0
```

- **vs `carbon_med`** (seed=13619, map=urban_desert, size=192x192, swapped=true, dur=402s, ahead=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("155s"), opp_fac=Some("192s"), my_scrap=0 vs opp=0, my_derr=4/3980cr vs opp=6/5872cr)
```text
t=  60s | ME: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  120 b=1( 2000hp) E/I/T/H=4/4/0/0 d=0 scr=   0
t= 120s | ME: cr= 1564 b=1( 2000hp) E/I/T/H=3/5/0/0 d=2 scr=   0 | OPP: cr=  711 b=1( 2000hp) E/I/T/H=4/16/0/0 d=3 scr=   0
t= 180s | ME: cr=  562 b=2( 5000hp) E/I/T/H=3/4/1/0 d=2 scr=   0 | OPP: cr=  104 b=2( 3041hp) E/I/T/H=4/20/0/0 d=4 scr=   0
t= 300s | ME: cr=  113 b=3( 5084hp) E/I/T/H=3/3/1/0 d=3 scr=   0 | OPP: cr=  166 b=2( 5000hp) E/I/T/H=6/16/5/0 d=3 scr=   0
t= 401s | ME: cr=  374 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr=   0 | OPP: cr=  398 b=2( 5000hp) E/I/T/H=6/18/11/0 d=5 scr=   0
```

### `helium_high`

- **vs `neon_high`** (seed=13603, map=alpine_village, size=256x256, swapped=true, dur=1127s, ahead=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=Some("237s"), opp_fac=Some("159s"), my_scrap=2850 vs opp=6125, my_derr=3/11162cr vs opp=4/14952cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr= 1771 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1634 b=1( 2000hp) E/I/T/H=3/8/0/0 d=3 scr=   0
t= 180s | ME: cr=  901 b=2( 4500hp) E/I/T/H=3/1/0/0 d=2 scr=   0 | OPP: cr=  154 b=2( 5000hp) E/I/T/H=3/6/1/0 d=3 scr=   0
t= 300s | ME: cr=  259 b=3( 7500hp) E/I/T/H=3/8/1/1 d=3 scr=   0 | OPP: cr=  314 b=2( 5000hp) E/I/T/H=3/7/7/0 d=3 scr=   0
t= 450s | ME: cr=  140 b=3( 7500hp) E/I/T/H=3/7/2/1 d=3 scr= 200 | OPP: cr=  411 b=2( 5000hp) E/I/T/H=3/15/7/0 d=3 scr=1200
t= 600s | ME: cr=  161 b=3( 7500hp) E/I/T/H=0/7/0/1 d=3 scr= 200 | OPP: cr=   46 b=3( 7500hp) E/I/T/H=3/15/10/2 d=3 scr=1875
t= 900s | ME: cr=  305 b=3( 7396hp) E/I/T/H=1/13/1/0 d=2 scr=1900 | OPP: cr=  216 b=3( 7500hp) E/I/T/H=3/15/16/2 d=4 scr=4025
t=1127s | ME: cr=  967 b=0(    0hp) E/I/T/H=3/6/0/0 d=2 scr=2850 | OPP: cr=  132 b=3( 7500hp) E/I/T/H=4/15/14/2 d=4 scr=6125
```

- **vs `neon_high`** (seed=13647, map=farmland, size=256x256, swapped=false, dur=774s, ahead=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=None, opp_fac=Some("212s"), my_scrap=0 vs opp=400, my_derr=6/7076cr vs opp=6/8444cr)
```text
t=  60s | ME: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=   48 b=1( 2000hp) E/I/T/H=3/20/0/0 d=1 scr=   0 | OPP: cr= 1133 b=1( 2000hp) E/I/T/H=2/9/0/0 d=2 scr=   0
t= 180s | ME: cr=  475 b=1( 2000hp) E/I/T/H=3/32/0/0 d=3 scr=   0 | OPP: cr= 1891 b=1( 2000hp) E/I/T/H=2/12/0/0 d=1 scr=   0
t= 300s | ME: cr=  235 b=2( 4000hp) E/I/T/H=3/16/0/0 d=3 scr=   0 | OPP: cr=   72 b=2( 5000hp) E/I/T/H=2/11/1/0 d=1 scr=   0
t= 450s | ME: cr=  141 b=2( 4000hp) E/I/T/H=2/15/0/0 d=1 scr=   0 | OPP: cr=  363 b=2( 5000hp) E/I/T/H=3/4/4/0 d=3 scr=   0
t= 600s | ME: cr=   41 b=2( 4000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr=  137 b=2( 5000hp) E/I/T/H=2/10/13/0 d=4 scr= 400
t= 773s | ME: cr=   94 b=0(    0hp) E/I/T/H=3/1/0/0 d=2 scr=   0 | OPP: cr=  391 b=2( 5000hp) E/I/T/H=3/10/20/0 d=4 scr= 400
```

