# Competitive Model League — Round 33 (`mode=1v1`, `suite=round:34`)

## Standings (Anchored at `hof_r32_carbon = 1900.0` Elo)

A win scores 100%. A timeout scores up to 25% for the side ahead and 0 for the other. Elo counts decided games only. Ahead% shows who was ahead, timeouts included, and does not count.

| Rank | Competitor | Elo | Score% | Ahead% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `hof_boss` | **1908.3** | 66.8% | 70.6% | 48-18-6 | 72.8 / 80.0 | 0 | 366.3s | 807 cr | 5.2 / 11534 cr | 68.0 |
| **#2** | `hof_r32_carbon` | **1900.0** | 62.7% | 68.4% | 45-18-9 | 72.1 / 80.0 | 0 | 351.5s | 881 cr | 5.1 / 11402 cr | 55.8 |
| **#3** | `opus_med` | **1823.2** | 53.1% | 58.4% | 38-26-8 | 53.4 / 80.0 | 0 | 303.1s | 2332 cr | 5.3 / 12818 cr | 86.2 |
| **#4** | `hof_r31_opus` | **1790.8** | 48.8% | 53.7% | 35-30-7 | 52.2 / 80.0 | 0 | 302.5s | 2285 cr | 5.2 / 11768 cr | 81.2 |
| **#5** | `sonnet_high` | **1781.9** | 47.3% | 50.8% | 34-32-6 | 65.2 / 80.0 | 0 | 213.3s | 827 cr | 4.9 / 9692 cr | 111.5 |
| **#6** | `carbon_med` | **1771.6** | 48.8% | 51.1% | 35-34-3 | 72.3 / 80.0 | 0 | 364.0s | 669 cr | 4.8 / 9908 cr | 74.2 |
| **#7** | `exp_flanker` | **1752.1** | 43.2% | 47.1% | 31-35-6 | 48.7 / 80.0 | 0 | 273.2s | 2575 cr | 5.1 / 11981 cr | 75.1 |
| **#8** | `exp_ambush` | **1737.5** | 38.2% | 45.7% | 27-34-11 | 48.6 / 80.0 | 0 | 280.7s | 2561 cr | 4.8 / 11813 cr | 75.7 |
| **#9** | `helium_high` | **1635.8** | 24.3% | 30.4% | 17-46-9 | 66.0 / 80.0 | 0 | 197.0s | 1424 cr | 3.3 / 8230 cr | 112.2 |
| **#10** | `neon_high` | **1596.6** | 21.0% | 23.8% | 15-52-5 | 62.7 / 80.0 | 0 | 228.6s | 1553 cr | 3.9 / 8313 cr | 63.9 |

## Head-to-Head Cross-Table (Row Score% vs Column)

Timeouts score little, so two bots may add up to less than 100%.

| Competitor | `hof_boss` | `hof_r32_carbon` | `opus_med` | `hof_r31_opus` | `sonnet_high` | `carbon_med` | `exp_flanker` | `exp_ambush` | `helium_high` | `neon_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_boss` | — | 0.8% | 50.0% | 87.5% | 75.0% | 62.5% | 75.0% | 75.5% | 87.5% | 87.5% |
| `hof_r32_carbon` | 76.1% | — | 50.0% | 75.0% | 37.5% | 62.5% | 75.0% | 63.3% | 50.0% | 75.0% |
| `opus_med` | 37.5% | 38.2% | — | 37.8% | 38.9% | 50.0% | 62.5% | 50.1% | 87.5% | 75.0% |
| `hof_r31_opus` | 1.0% | 25.0% | 50.0% | — | 75.9% | 62.5% | 50.0% | 25.1% | 62.5% | 87.5% |
| `sonnet_high` | 25.0% | 62.5% | 38.3% | 12.5% | — | 50.0% | 75.0% | 37.5% | 50.0% | 75.0% |
| `carbon_med` | 37.5% | 13.4% | 38.7% | 37.5% | 50.0% | — | 37.5% | 75.0% | 75.0% | 75.0% |
| `exp_flanker` | 25.0% | 12.8% | 37.5% | 37.6% | 25.0% | 62.5% | — | 25.7% | 75.6% | 87.5% |
| `exp_ambush` | 12.5% | 25.0% | 37.5% | 50.4% | 51.0% | 25.0% | 39.8% | — | 52.4% | 50.0% |
| `helium_high` | 12.5% | 50.0% | 0.2% | 25.2% | 25.6% | 25.0% | 12.5% | 25.5% | — | 42.1% |
| `neon_high` | 0.5% | 1.4% | 25.0% | 12.5% | 25.0% | 25.0% | 12.5% | 50.0% | 37.5% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `hof_boss`

- **vs `carbon_med`** (seed=13403, map=urban_desert, size=256x256, swapped=true, dur=786s, ahead=0.0%, my_bldg_hp=0 vs opp=9000, my_fac=Some("183s"), opp_fac=Some("354s"), my_scrap=800 vs opp=1200, my_derr=3/8282cr vs opp=6/14720cr)
```text
t=  60s | ME: cr=  240 b=1( 2000hp) E/I/T/H=4/4/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr= 1132 b=1( 2000hp) E/I/T/H=4/12/0/0 d=2 scr=   0 | OPP: cr=  303 b=1( 2000hp) E/I/T/H=3/18/0/0 d=2 scr=   0
t= 180s | ME: cr=  212 b=2( 4501hp) E/I/T/H=6/15/0/0 d=3 scr=   0 | OPP: cr=  943 b=1( 2000hp) E/I/T/H=3/33/0/0 d=4 scr=   0
t= 300s | ME: cr=   46 b=2( 5000hp) E/I/T/H=6/19/6/0 d=3 scr=   0 | OPP: cr= 1222 b=2( 4000hp) E/I/T/H=5/54/0/0 d=5 scr=   0
t= 450s | ME: cr=  118 b=2( 5000hp) E/I/T/H=4/15/12/0 d=3 scr= 200 | OPP: cr= 1022 b=3( 7000hp) E/I/T/H=7/40/4/0 d=5 scr=   0
t= 600s | ME: cr=  217 b=2( 5000hp) E/I/T/H=5/16/5/0 d=3 scr= 800 | OPP: cr=  445 b=4( 9000hp) E/I/T/H=7/42/5/0 d=5 scr= 800
t= 785s | ME: cr=   46 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr= 800 | OPP: cr=  146 b=4( 9000hp) E/I/T/H=7/42/14/0 d=6 scr=1200
```

- **vs `carbon_med`** (seed=13447, map=alpine_village, size=256x256, swapped=false, dur=755s, ahead=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("291s"), opp_fac=Some("446s"), my_scrap=0 vs opp=675, my_derr=2/4676cr vs opp=4/9796cr)
```text
t=  60s | ME: cr=  240 b=1( 2000hp) E/I/T/H=4/4/0/0 d=0 scr=   0 | OPP: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  470 b=1( 2000hp) E/I/T/H=4/16/0/0 d=2 scr=   0 | OPP: cr=  989 b=1( 2000hp) E/I/T/H=3/12/0/0 d=2 scr=   0
t= 180s | ME: cr=  870 b=1( 2000hp) E/I/T/H=4/20/0/0 d=2 scr=   0 | OPP: cr=  289 b=2( 4500hp) E/I/T/H=3/11/0/0 d=3 scr=   0
t= 300s | ME: cr=   30 b=2( 5000hp) E/I/T/H=6/20/0/0 d=2 scr=   0 | OPP: cr=  519 b=3( 7000hp) E/I/T/H=6/12/0/2 d=3 scr=   0
t= 450s | ME: cr=   50 b=2( 4924hp) E/I/T/H=5/13/2/0 d=2 scr=   0 | OPP: cr=  123 b=4(10000hp) E/I/T/H=6/14/0/2 d=3 scr=   0
t= 600s | ME: cr= 1077 b=1( 3000hp) E/I/T/H=0/8/5/0 d=1 scr=   0 | OPP: cr=   53 b=4(10000hp) E/I/T/H=6/23/2/4 d=4 scr= 475
t= 754s | ME: cr=  115 b=0(    0hp) E/I/T/H=0/1/0/0 d=1 scr=   0 | OPP: cr=  156 b=4(10000hp) E/I/T/H=6/24/4/8 d=4 scr= 675
```

### `hof_r32_carbon`

- **vs `carbon_med`** (seed=13447, map=alpine_village, size=256x256, swapped=true, dur=143s, ahead=0.0%, my_bldg_hp=0 vs opp=2000, my_fac=None, opp_fac=None, my_scrap=0 vs opp=0, my_derr=2/876cr vs opp=2/900cr)
```text
t=  60s | ME: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  230 b=1( 1320hp) E/I/T/H=3/17/0/0 d=2 scr=   0 | OPP: cr=  971 b=1( 2000hp) E/I/T/H=3/13/0/0 d=2 scr=   0
t= 143s | ME: cr=  163 b=0(    0hp) E/I/T/H=3/15/0/0 d=2 scr=   0 | OPP: cr= 1393 b=1( 2000hp) E/I/T/H=3/13/0/0 d=2 scr=   0
```

- **vs `helium_high`** (seed=13419, map=farmland, size=192x192, swapped=false, dur=179s, ahead=0.0%, my_bldg_hp=0 vs opp=2000, my_fac=None, opp_fac=None, my_scrap=0 vs opp=0, my_derr=2/1272cr vs opp=2/1080cr)
```text
t=  60s | ME: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  663 b=1( 1786hp) E/I/T/H=2/8/0/0 d=2 scr=   0 | OPP: cr=   75 b=1( 2000hp) E/I/T/H=3/12/0/0 d=1 scr=   0
t= 178s | ME: cr=  762 b=0(    0hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr=  172 b=1( 2000hp) E/I/T/H=3/11/0/0 d=2 scr=   0
```

### `opus_med`

- **vs `neon_high`** (seed=13419, map=farmland, size=192x192, swapped=false, dur=1062s, ahead=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=Some("359s"), opp_fac=Some("168s"), my_scrap=2375 vs opp=1825, my_derr=2/5576cr vs opp=4/11604cr)
```text
t=  60s | ME: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=   33 b=2( 2615hp) E/I/T/H=3/7/0/0 d=2 scr=   0 | OPP: cr= 1486 b=1( 2000hp) E/I/T/H=3/8/0/0 d=2 scr=   0
t= 180s | ME: cr=  323 b=2( 4500hp) E/I/T/H=3/11/0/1 d=2 scr=   0 | OPP: cr=  166 b=2( 5000hp) E/I/T/H=3/8/0/0 d=2 scr=   0
t= 300s | ME: cr= 1309 b=2( 4500hp) E/I/T/H=3/13/0/1 d=2 scr=   0 | OPP: cr=  246 b=2( 5000hp) E/I/T/H=3/9/4/0 d=2 scr=   0
t= 450s | ME: cr=  131 b=3( 7500hp) E/I/T/H=1/13/0/1 d=1 scr=   0 | OPP: cr= 1619 b=2( 5000hp) E/I/T/H=3/10/8/0 d=3 scr=   0
t= 600s | ME: cr=   68 b=3( 7500hp) E/I/T/H=0/12/1/2 d=1 scr= 875 | OPP: cr=  403 b=3( 7500hp) E/I/T/H=4/12/7/1 d=3 scr= 400
t= 900s | ME: cr=  165 b=3( 7500hp) E/I/T/H=0/4/0/0 d=1 scr=2375 | OPP: cr=  125 b=3( 7500hp) E/I/T/H=4/11/10/2 d=3 scr=1150
t=1062s | ME: cr=  130 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr=2375 | OPP: cr=   20 b=3( 7500hp) E/I/T/H=3/12/20/2 d=4 scr=1825
```

- **vs `neon_high`** (seed=13447, map=alpine_village, size=256x256, swapped=true, dur=1000s, ahead=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=Some("401s"), opp_fac=Some("205s"), my_scrap=1350 vs opp=200, my_derr=3/11550cr vs opp=3/11646cr)
```text
t=  60s | ME: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  682 b=1( 2000hp) E/I/T/H=3/18/0/0 d=3 scr=   0 | OPP: cr=  941 b=1( 2000hp) E/I/T/H=3/18/0/0 d=3 scr=   0
t= 180s | ME: cr=  816 b=1( 1357hp) E/I/T/H=3/20/0/0 d=3 scr=   0 | OPP: cr= 1941 b=1( 2000hp) E/I/T/H=3/13/0/0 d=3 scr=   0
t= 300s | ME: cr=  864 b=1( 2000hp) E/I/T/H=3/16/0/0 d=3 scr=   0 | OPP: cr=  357 b=2( 5000hp) E/I/T/H=2/8/2/0 d=3 scr=   0
t= 450s | ME: cr=  101 b=2( 5000hp) E/I/T/H=2/17/3/0 d=3 scr=   0 | OPP: cr=  457 b=2( 5000hp) E/I/T/H=2/7/9/0 d=3 scr=   0
t= 600s | ME: cr=  216 b=3( 7500hp) E/I/T/H=2/17/7/0 d=3 scr= 200 | OPP: cr=  697 b=2( 5000hp) E/I/T/H=2/9/14/0 d=3 scr=   0
t= 900s | ME: cr=  209 b=1( 3000hp) E/I/T/H=1/0/12/0 d=3 scr=1350 | OPP: cr=  294 b=3( 7500hp) E/I/T/H=3/12/20/2 d=3 scr= 200
t=1000s | ME: cr=  331 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr=1350 | OPP: cr=  496 b=3( 7500hp) E/I/T/H=2/12/25/2 d=3 scr= 200
```

### `hof_r31_opus`

- **vs `neon_high`** (seed=13403, map=urban_desert, size=256x256, swapped=false, dur=859s, ahead=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=Some("372s"), opp_fac=Some("184s"), my_scrap=875 vs opp=4250, my_derr=8/12364cr vs opp=10/15572cr)
```text
t=  60s | ME: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr= 1448 b=1( 2000hp) E/I/T/H=3/7/0/0 d=2 scr=   0 | OPP: cr= 1381 b=1( 2000hp) E/I/T/H=3/8/0/0 d=2 scr=   0
t= 180s | ME: cr=  322 b=2( 4500hp) E/I/T/H=3/17/0/1 d=3 scr=   0 | OPP: cr=  553 b=2( 4552hp) E/I/T/H=3/9/0/0 d=4 scr=   0
t= 300s | ME: cr= 1488 b=2( 4500hp) E/I/T/H=3/7/0/2 d=4 scr=   0 | OPP: cr=  467 b=2( 5000hp) E/I/T/H=3/12/6/0 d=4 scr= 475
t= 450s | ME: cr=  222 b=3( 7500hp) E/I/T/H=3/7/3/1 d=3 scr=   0 | OPP: cr=  112 b=3( 7500hp) E/I/T/H=4/12/9/1 d=5 scr=1225
t= 600s | ME: cr=  128 b=3( 7500hp) E/I/T/H=2/17/7/0 d=4 scr= 675 | OPP: cr=  335 b=3( 7500hp) E/I/T/H=4/12/17/3 d=4 scr=1700
t= 859s | ME: cr=  212 b=0(    0hp) E/I/T/H=0/0/0/1 d=3 scr= 875 | OPP: cr=  295 b=3( 7500hp) E/I/T/H=4/12/25/3 d=5 scr=4250
```

- **vs `carbon_med`** (seed=13447, map=alpine_village, size=256x256, swapped=false, dur=936s, ahead=0.0%, my_bldg_hp=0 vs opp=9000, my_fac=Some("152s"), opp_fac=Some("682s"), my_scrap=2200 vs opp=0, my_derr=3/10202cr vs opp=4/11388cr)
```text
t=  60s | ME: cr=  140 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr= 1697 b=1( 2000hp) E/I/T/H=3/8/0/0 d=3 scr=   0 | OPP: cr=  230 b=1( 2000hp) E/I/T/H=3/19/0/0 d=2 scr=   0
t= 180s | ME: cr=  297 b=2( 5000hp) E/I/T/H=3/10/1/0 d=3 scr=   0 | OPP: cr=  451 b=1( 2000hp) E/I/T/H=3/34/0/0 d=3 scr=   0
t= 300s | ME: cr=  301 b=2( 5000hp) E/I/T/H=1/14/3/0 d=3 scr= 200 | OPP: cr=  161 b=1( 2000hp) E/I/T/H=2/50/0/0 d=3 scr=   0
t= 450s | ME: cr=   31 b=2( 4549hp) E/I/T/H=1/7/1/0 d=3 scr=1400 | OPP: cr=  541 b=1( 2000hp) E/I/T/H=2/57/0/0 d=3 scr=   0
t= 600s | ME: cr=  294 b=2( 5000hp) E/I/T/H=1/10/4/0 d=3 scr=1400 | OPP: cr= 1541 b=2( 4000hp) E/I/T/H=2/44/0/0 d=3 scr=   0
t= 900s | ME: cr=   39 b=2( 4665hp) E/I/T/H=1/2/1/0 d=2 scr=2200 | OPP: cr=  316 b=4( 9000hp) E/I/T/H=5/43/5/0 d=4 scr=   0
t= 936s | ME: cr=  344 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=2200 | OPP: cr=   65 b=4( 9000hp) E/I/T/H=5/43/7/0 d=4 scr=   0
```

### `sonnet_high`

- **vs `neon_high`** (seed=13403, map=urban_desert, size=256x256, swapped=true, dur=1321s, ahead=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("201s"), opp_fac=Some("214s"), my_scrap=3400 vs opp=4400, my_derr=8/19692cr vs opp=11/22802cr)
```text
t=  60s | ME: cr=  160 b=1( 2000hp) E/I/T/H=2/7/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  427 b=1( 2000hp) E/I/T/H=4/12/0/0 d=1 scr=   0 | OPP: cr=  886 b=1( 2000hp) E/I/T/H=3/18/0/0 d=3 scr=   0
t= 180s | ME: cr=   26 b=2( 2411hp) E/I/T/H=4/12/0/0 d=3 scr=   0 | OPP: cr= 1897 b=1( 2000hp) E/I/T/H=3/14/0/0 d=4 scr=   0
t= 300s | ME: cr=  408 b=2( 5000hp) E/I/T/H=4/17/5/0 d=4 scr=   0 | OPP: cr=   65 b=2( 5000hp) E/I/T/H=3/2/5/0 d=3 scr=   0
t= 450s | ME: cr=  239 b=2( 5000hp) E/I/T/H=4/12/11/0 d=3 scr=   0 | OPP: cr=  250 b=2( 5000hp) E/I/T/H=3/10/11/0 d=5 scr=   0
t= 600s | ME: cr=  399 b=2( 5000hp) E/I/T/H=3/12/10/0 d=3 scr= 800 | OPP: cr=  996 b=2( 5000hp) E/I/T/H=4/8/15/0 d=5 scr=1000
t= 900s | ME: cr=  138 b=3( 6747hp) E/I/T/H=3/18/11/0 d=4 scr=3400 | OPP: cr=  826 b=2( 5000hp) E/I/T/H=4/10/11/0 d=4 scr=1800
t=1320s | ME: cr=  266 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=3400 | OPP: cr= 1364 b=2( 5000hp) E/I/T/H=4/10/23/0 d=6 scr=4400
```

- **vs `neon_high`** (seed=13447, map=alpine_village, size=256x256, swapped=true, dur=1063s, ahead=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=Some("227s"), opp_fac=Some("293s"), my_scrap=2000 vs opp=3075, my_derr=3/12302cr vs opp=3/12402cr)
```text
t=  60s | ME: cr=  220 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  220 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  712 b=1( 2000hp) E/I/T/H=4/16/0/0 d=2 scr=   0 | OPP: cr=  181 b=2( 2974hp) E/I/T/H=3/8/0/0 d=3 scr=   0
t= 180s | ME: cr= 1499 b=1( 2000hp) E/I/T/H=4/7/0/0 d=3 scr=   0 | OPP: cr=  245 b=2( 4278hp) E/I/T/H=2/9/0/1 d=3 scr=   0
t= 300s | ME: cr=  379 b=2( 5000hp) E/I/T/H=4/20/2/0 d=3 scr=   0 | OPP: cr=   62 b=3( 7500hp) E/I/T/H=2/10/0/1 d=3 scr=   0
t= 450s | ME: cr=  341 b=2( 5000hp) E/I/T/H=3/12/5/0 d=3 scr= 400 | OPP: cr=  282 b=3( 7500hp) E/I/T/H=3/6/2/1 d=3 scr= 400
t= 600s | ME: cr=  242 b=2( 5000hp) E/I/T/H=1/13/7/0 d=3 scr= 800 | OPP: cr=  228 b=3( 7500hp) E/I/T/H=4/6/2/1 d=3 scr=1075
t= 900s | ME: cr=  152 b=2( 4896hp) E/I/T/H=1/18/4/0 d=3 scr=2000 | OPP: cr=  229 b=3( 7500hp) E/I/T/H=3/10/15/2 d=3 scr=3075
t=1063s | ME: cr=   58 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr=2000 | OPP: cr=  125 b=3( 7500hp) E/I/T/H=2/8/19/2 d=3 scr=3075
```

### `carbon_med`

- **vs `neon_high`** (seed=13447, map=alpine_village, size=256x256, swapped=false, dur=194s, ahead=0.0%, my_bldg_hp=0 vs opp=3808, my_fac=None, opp_fac=None, my_scrap=0 vs opp=0, my_derr=3/1678cr vs opp=3/1950cr)
```text
t=  60s | ME: cr=  120 b=1( 2000hp) E/I/T/H=4/4/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  710 b=1( 2000hp) E/I/T/H=4/12/0/0 d=2 scr=   0 | OPP: cr=  929 b=1( 2000hp) E/I/T/H=3/18/0/0 d=3 scr=   0
t= 180s | ME: cr=  913 b=1(  768hp) E/I/T/H=4/11/0/0 d=3 scr=   0 | OPP: cr=  249 b=2( 2248hp) E/I/T/H=2/12/0/0 d=3 scr=   0
t= 193s | ME: cr=  900 b=0(    0hp) E/I/T/H=4/11/0/0 d=3 scr=   0 | OPP: cr=  156 b=2( 3808hp) E/I/T/H=2/11/0/0 d=3 scr=   0
```

- **vs `neon_high`** (seed=13447, map=alpine_village, size=256x256, swapped=true, dur=1014s, ahead=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("263s"), opp_fac=Some("198s"), my_scrap=2000 vs opp=4000, my_derr=4/12476cr vs opp=4/11300cr)
```text
t=  60s | ME: cr=  120 b=1( 2000hp) E/I/T/H=4/4/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  606 b=1( 2000hp) E/I/T/H=4/12/0/0 d=2 scr=   0 | OPP: cr=  941 b=1( 2000hp) E/I/T/H=3/18/0/0 d=3 scr=   0
t= 180s | ME: cr=  954 b=1( 2000hp) E/I/T/H=4/17/0/0 d=3 scr=   0 | OPP: cr=  261 b=2( 2821hp) E/I/T/H=3/6/0/0 d=3 scr=   0
t= 300s | ME: cr=   63 b=2( 5000hp) E/I/T/H=6/15/1/0 d=4 scr=   0 | OPP: cr=   92 b=2( 4210hp) E/I/T/H=2/5/4/0 d=2 scr=   0
t= 450s | ME: cr=  113 b=2( 5000hp) E/I/T/H=6/15/4/0 d=4 scr=   0 | OPP: cr=  106 b=2( 5000hp) E/I/T/H=2/6/6/0 d=2 scr= 600
t= 600s | ME: cr=   60 b=2( 5000hp) E/I/T/H=6/10/1/0 d=3 scr= 800 | OPP: cr=  242 b=2( 5000hp) E/I/T/H=2/7/8/0 d=3 scr=1200
t= 900s | ME: cr=   63 b=2( 5000hp) E/I/T/H=5/12/1/0 d=3 scr=1800 | OPP: cr=  147 b=2( 5000hp) E/I/T/H=3/8/21/0 d=3 scr=3400
t=1013s | ME: cr=  395 b=0(    0hp) E/I/T/H=0/0/1/0 d=3 scr=2000 | OPP: cr=  363 b=2( 5000hp) E/I/T/H=3/10/26/0 d=3 scr=4000
```

### `exp_flanker`

- **vs `neon_high`** (seed=13403, map=urban_desert, size=256x256, swapped=true, dur=946s, ahead=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=Some("239s"), opp_fac=Some("264s"), my_scrap=200 vs opp=4475, my_derr=4/10724cr vs opp=7/17538cr)
```text
t=  60s | ME: cr=  520 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  220 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  505 b=2( 4500hp) E/I/T/H=3/4/0/0 d=2 scr=   0 | OPP: cr=  219 b=2( 2562hp) E/I/T/H=3/6/0/0 d=2 scr=   0
t= 180s | ME: cr= 1267 b=2( 4500hp) E/I/T/H=3/4/0/1 d=3 scr=   0 | OPP: cr= 1236 b=2( 4500hp) E/I/T/H=2/6/0/1 d=3 scr=   0
t= 300s | ME: cr=   66 b=3( 7500hp) E/I/T/H=3/11/2/1 d=3 scr=   0 | OPP: cr=  128 b=3( 7500hp) E/I/T/H=3/12/2/2 d=4 scr=   0
t= 450s | ME: cr=  734 b=3( 7500hp) E/I/T/H=1/12/5/3 d=3 scr=   0 | OPP: cr=   54 b=3( 7500hp) E/I/T/H=3/15/10/1 d=5 scr=   0
t= 600s | ME: cr=   15 b=3( 7500hp) E/I/T/H=1/11/7/1 d=3 scr=   0 | OPP: cr=   48 b=3( 7500hp) E/I/T/H=4/13/7/3 d=5 scr=1900
t= 900s | ME: cr=  396 b=1( 1672hp) E/I/T/H=0/0/1/0 d=2 scr= 200 | OPP: cr= 1134 b=3( 7500hp) E/I/T/H=4/15/10/5 d=6 scr=4475
t= 945s | ME: cr=  288 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr= 200 | OPP: cr=  533 b=3( 7500hp) E/I/T/H=4/15/13/6 d=6 scr=4475
```

- **vs `carbon_med`** (seed=13419, map=farmland, size=192x192, swapped=false, dur=593s, ahead=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=None, opp_fac=Some("186s"), my_scrap=0 vs opp=200, my_derr=3/1646cr vs opp=5/8558cr)
```text
t=  60s | ME: cr=  520 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  120 b=1( 2000hp) E/I/T/H=4/4/0/0 d=0 scr=   0
t= 120s | ME: cr=  313 b=2( 3750hp) E/I/T/H=3/6/0/0 d=2 scr=   0 | OPP: cr=  860 b=1( 2000hp) E/I/T/H=4/14/0/0 d=2 scr=   0
t= 180s | ME: cr=  609 b=2( 4500hp) E/I/T/H=3/6/0/1 d=0 scr=   0 | OPP: cr=  373 b=2( 4128hp) E/I/T/H=6/16/0/0 d=4 scr=   0
t= 300s | ME: cr= 1564 b=2( 4500hp) E/I/T/H=2/9/0/1 d=1 scr=   0 | OPP: cr=   89 b=2( 5000hp) E/I/T/H=5/24/5/0 d=3 scr=   0
t= 450s | ME: cr=  526 b=2( 4500hp) E/I/T/H=0/10/0/0 d=0 scr=   0 | OPP: cr=   42 b=2( 5000hp) E/I/T/H=5/24/10/0 d=4 scr=   0
t= 593s | ME: cr=  170 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr=   0 | OPP: cr=  106 b=2( 5000hp) E/I/T/H=7/24/17/0 d=4 scr= 200
```

### `exp_ambush`

- **vs `neon_high`** (seed=13403, map=urban_desert, size=256x256, swapped=false, dur=755s, ahead=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=Some("242s"), opp_fac=Some("200s"), my_scrap=1675 vs opp=1675, my_derr=5/8106cr vs opp=8/15316cr)
```text
t=  60s | ME: cr=  520 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  488 b=2( 2839hp) E/I/T/H=3/4/0/0 d=2 scr=   0 | OPP: cr=  584 b=1( 2000hp) E/I/T/H=3/18/0/0 d=2 scr=   0
t= 180s | ME: cr=  678 b=2( 4500hp) E/I/T/H=3/5/0/1 d=2 scr=   0 | OPP: cr=  364 b=2( 3159hp) E/I/T/H=3/6/0/0 d=5 scr=   0
t= 300s | ME: cr=  274 b=3( 5947hp) E/I/T/H=2/4/2/1 d=4 scr=   0 | OPP: cr=  396 b=2( 5000hp) E/I/T/H=3/12/6/0 d=4 scr=   0
t= 450s | ME: cr=  231 b=3( 7500hp) E/I/T/H=3/12/0/0 d=2 scr= 875 | OPP: cr=  267 b=3( 7500hp) E/I/T/H=3/12/11/2 d=6 scr=   0
t= 600s | ME: cr=  314 b=2( 1456hp) E/I/T/H=1/1/0/1 d=2 scr=1075 | OPP: cr= 1285 b=3( 7500hp) E/I/T/H=2/11/10/3 d=6 scr=1275
t= 754s | ME: cr=  778 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1675 | OPP: cr=  804 b=3( 7500hp) E/I/T/H=4/12/15/3 d=6 scr=1675
```

- **vs `neon_high`** (seed=13403, map=urban_desert, size=256x256, swapped=true, dur=619s, ahead=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=None, opp_fac=Some("208s"), my_scrap=275 vs opp=0, my_derr=4/6696cr vs opp=6/11596cr)
```text
t=  60s | ME: cr=  520 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  505 b=2( 4500hp) E/I/T/H=3/4/0/0 d=2 scr=   0 | OPP: cr=  659 b=1( 2000hp) E/I/T/H=3/18/0/0 d=2 scr=   0
t= 180s | ME: cr=  556 b=1( 2000hp) E/I/T/H=3/9/0/1 d=3 scr=   0 | OPP: cr=  121 b=2( 2956hp) E/I/T/H=2/7/0/0 d=4 scr=   0
t= 300s | ME: cr= 1548 b=2( 4310hp) E/I/T/H=2/11/0/1 d=3 scr=   0 | OPP: cr=  205 b=2( 5000hp) E/I/T/H=3/12/5/0 d=5 scr=   0
t= 450s | ME: cr=  431 b=1( 1543hp) E/I/T/H=1/5/0/0 d=3 scr=   0 | OPP: cr=  315 b=3( 7500hp) E/I/T/H=3/12/9/0 d=5 scr=   0
t= 600s | ME: cr= 1114 b=1( 2092hp) E/I/T/H=0/12/0/0 d=2 scr= 275 | OPP: cr=  245 b=3( 7500hp) E/I/T/H=3/12/18/3 d=6 scr=   0
t= 618s | ME: cr=  267 b=0(    0hp) E/I/T/H=0/3/0/0 d=2 scr= 275 | OPP: cr=   78 b=3( 7500hp) E/I/T/H=3/12/19/2 d=6 scr=   0
```

### `helium_high`

- **vs `neon_high`** (seed=13447, map=alpine_village, size=256x256, swapped=false, dur=171s, ahead=0.0%, my_bldg_hp=0 vs opp=2326, my_fac=None, opp_fac=None, my_scrap=0 vs opp=0, my_derr=3/1698cr vs opp=3/1686cr)
```text
t=  60s | ME: cr=  734 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr= 1779 b=1( 2000hp) E/I/T/H=3/4/0/0 d=2 scr=   0 | OPP: cr=  929 b=1( 2000hp) E/I/T/H=3/18/0/0 d=3 scr=   0
t= 171s | ME: cr=  154 b=0(    0hp) E/I/T/H=2/2/0/0 d=3 scr=   0 | OPP: cr=   58 b=2( 2326hp) E/I/T/H=3/11/0/0 d=3 scr=   0
```

- **vs `neon_high`** (seed=13447, map=alpine_village, size=256x256, swapped=true, dur=172s, ahead=0.0%, my_bldg_hp=0 vs opp=2210, my_fac=None, opp_fac=None, my_scrap=0 vs opp=0, my_derr=3/1582cr vs opp=3/1698cr)
```text
t=  60s | ME: cr=  730 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr= 1767 b=1( 2000hp) E/I/T/H=3/4/0/0 d=2 scr=   0 | OPP: cr=  941 b=1( 2000hp) E/I/T/H=3/18/0/0 d=3 scr=   0
t= 171s | ME: cr= 2048 b=0(    0hp) E/I/T/H=3/3/0/0 d=3 scr=   0 | OPP: cr=   82 b=2( 2210hp) E/I/T/H=3/14/0/0 d=3 scr=   0
```

### `neon_high`

- **vs `carbon_med`** (seed=13403, map=urban_desert, size=256x256, swapped=false, dur=506s, ahead=0.0%, my_bldg_hp=0 vs opp=7000, my_fac=Some("192s"), opp_fac=Some("336s"), my_scrap=200 vs opp=0, my_derr=5/6286cr vs opp=6/8684cr)
```text
t=  60s | ME: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  584 b=1( 2000hp) E/I/T/H=3/18/0/0 d=2 scr=   0 | OPP: cr=  303 b=1( 2000hp) E/I/T/H=3/17/0/0 d=2 scr=   0
t= 180s | ME: cr=   64 b=2( 3341hp) E/I/T/H=3/5/0/0 d=4 scr=   0 | OPP: cr=  944 b=1( 2000hp) E/I/T/H=3/31/0/0 d=4 scr=   0
t= 300s | ME: cr=  355 b=2( 5000hp) E/I/T/H=2/4/4/0 d=3 scr=   0 | OPP: cr= 1451 b=2( 4000hp) E/I/T/H=5/49/0/0 d=5 scr=   0
t= 450s | ME: cr=  461 b=2( 4295hp) E/I/T/H=2/3/4/0 d=3 scr= 200 | OPP: cr=  701 b=3( 7000hp) E/I/T/H=7/33/5/0 d=5 scr=   0
t= 506s | ME: cr=  415 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr= 200 | OPP: cr=  787 b=3( 7000hp) E/I/T/H=7/32/8/0 d=5 scr=   0
```

- **vs `carbon_med`** (seed=13403, map=urban_desert, size=256x256, swapped=true, dur=741s, ahead=0.0%, my_bldg_hp=0 vs opp=9000, my_fac=Some("221s"), opp_fac=Some("434s"), my_scrap=1200 vs opp=400, my_derr=3/8490cr vs opp=4/10172cr)
```text
t=  60s | ME: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=   60 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0
t= 120s | ME: cr=  659 b=1( 2000hp) E/I/T/H=3/14/0/0 d=2 scr=   0 | OPP: cr=   14 b=1( 2000hp) E/I/T/H=3/13/0/0 d=1 scr=   0
t= 180s | ME: cr= 2066 b=1( 2000hp) E/I/T/H=2/8/0/0 d=3 scr=   0 | OPP: cr=  209 b=1( 2000hp) E/I/T/H=3/25/0/0 d=2 scr=   0
t= 300s | ME: cr=  206 b=2( 5000hp) E/I/T/H=2/2/3/0 d=3 scr=   0 | OPP: cr=  864 b=2( 4000hp) E/I/T/H=3/40/0/0 d=4 scr=   0
t= 450s | ME: cr=  247 b=2( 5000hp) E/I/T/H=1/2/1/0 d=3 scr= 400 | OPP: cr=  364 b=3( 7000hp) E/I/T/H=3/24/1/0 d=4 scr=   0
t= 600s | ME: cr=  194 b=1( 3000hp) E/I/T/H=1/1/3/0 d=3 scr= 600 | OPP: cr=  814 b=3( 7000hp) E/I/T/H=3/15/6/0 d=4 scr=   0
t= 740s | ME: cr=  156 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr=1200 | OPP: cr=   55 b=4( 9000hp) E/I/T/H=7/34/7/0 d=4 scr= 400
```

