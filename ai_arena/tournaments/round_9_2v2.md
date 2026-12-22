# Competitive RTS AI Tournament (`mode=2v2`, `suite=round:10`)

## Standings (Anchored at `hof_r5_opus = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `carbon_med` | **2491.5** | 88.8% | 28-0-12 | 76.6 / 100.0 | 0 | 200.8s | 1989 cr | 2.7 / 7115 cr | 54.3 |
| **#2** | `neon_high` | **2367.4** | 78.9% | 29-6-5 | 63.5 / 100.0 | 0 | 219.2s | 1158 cr | 2.7 / 5609 cr | 78.7 |
| **#3** | `sonnet_high` | **2190.6** | 60.2% | 20-12-8 | 63.3 / 100.0 | 0 | 255.6s | 2091 cr | 2.2 / 5973 cr | 111.2 |
| **#4** | `opus_med` | **1904.7** | 28.6% | 6-22-12 | 71.6 / 100.0 | 0 | 210.0s | 2694 cr | 2.0 / 5510 cr | 122.3 |
| **#5** | `hof_r5_opus` | **1900.0** | 28.0% | 7-23-10 | 71.2 / 100.0 | 0 | 209.8s | 1878 cr | 1.8 / 4876 cr | 106.8 |
| **#6** | `current` | **1776.2** | 15.4% | 2-29-9 | 46.5 / 100.0 | 0 | 237.2s | 1084 cr | 1.2 / 2152 cr | 108.6 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `carbon_med` | `neon_high` | `sonnet_high` | `opus_med` | `hof_r5_opus` | `current` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `carbon_med` | — | 82.8% | 88.0% | 81.2% | 94.7% | 97.3% |
| `neon_high` | 17.2% | — | 77.4% | 100.0% | 100.0% | 100.0% |
| `sonnet_high` | 12.0% | 22.6% | — | 89.9% | 89.3% | 87.5% |
| `opus_med` | 18.8% | 0.0% | 10.1% | — | 53.0% | 61.2% |
| `hof_r5_opus` | 5.3% | 0.0% | 10.7% | 47.0% | — | 76.8% |
| `current` | 2.7% | 0.0% | 12.5% | 38.8% | 23.2% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `carbon_med`

- **vs `sonnet_high`** (seed=11019, biome=DesertIndustrial, size=192x192, swapped=false, dur=1080s, my_score=45.7%, my_bldg_hp=13000 vs opp=10000, my_fac=Some("245s"), opp_fac=Some("254s"), my_scrap=2200 vs opp=3200, my_derr=1/4050cr vs opp=2/4708cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr=  880 b=2( 4000hp) E/I/T/H=4/9/0/0 d=0 scr=   0
t= 120s | ME: cr= 2434 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 2069 b=2( 4000hp) E/I/T/H=4/12/0/0 d=1 scr=   0
t= 180s | ME: cr= 3394 b=2( 4000hp) E/I/T/H=4/16/0/0 d=1 scr=   0 | OPP: cr= 3029 b=2( 4000hp) E/I/T/H=4/12/0/0 d=1 scr=   0
t= 300s | ME: cr=  274 b=4(10000hp) E/I/T/H=4/16/2/0 d=1 scr=   0 | OPP: cr=  469 b=4(10000hp) E/I/T/H=4/6/2/0 d=1 scr=   0
t= 450s | ME: cr=  314 b=4(10000hp) E/I/T/H=6/10/12/0 d=1 scr=   0 | OPP: cr=  309 b=4(10000hp) E/I/T/H=4/9/6/0 d=1 scr=   0
t= 600s | ME: cr= 3649 b=4(10000hp) E/I/T/H=5/2/8/0 d=1 scr= 600 | OPP: cr=  249 b=4(10000hp) E/I/T/H=4/8/4/0 d=1 scr= 400
t= 900s | ME: cr=  728 b=5(13000hp) E/I/T/H=6/5/4/0 d=1 scr=1400 | OPP: cr=  142 b=4(10000hp) E/I/T/H=4/6/7/0 d=1 scr=2400
t=1080s | ME: cr=  445 b=5(13000hp) E/I/T/H=3/4/5/0 d=0 scr=2200 | OPP: cr=  535 b=4(10000hp) E/I/T/H=4/9/10/0 d=2 scr=3200
```

- **vs `neon_high`** (seed=11083, biome=UrbanRiver, size=320x320, swapped=true, dur=1080s, my_score=47.8%, my_bldg_hp=9933 vs opp=10000, my_fac=Some("207s"), opp_fac=Some("213s"), my_scrap=3200 vs opp=2200, my_derr=3/12198cr vs opp=3/11782cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2916 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 2702 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 180s | ME: cr= 2712 b=3( 4180hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 4129 b=2( 4000hp) E/I/T/H=4/8/0/0 d=2 scr=   0
t= 300s | ME: cr=  392 b=4(10000hp) E/I/T/H=6/13/6/0 d=3 scr=   0 | OPP: cr=  157 b=4(10000hp) E/I/T/H=4/15/5/0 d=3 scr=   0
t= 450s | ME: cr=  659 b=4(10000hp) E/I/T/H=4/9/8/0 d=3 scr=   0 | OPP: cr=  442 b=4(10000hp) E/I/T/H=6/13/12/0 d=3 scr=1400
t= 600s | ME: cr=  529 b=4(10000hp) E/I/T/H=4/12/8/0 d=3 scr=1000 | OPP: cr=  608 b=4(10000hp) E/I/T/H=5/13/5/0 d=3 scr=1400
t= 900s | ME: cr=  331 b=4(10000hp) E/I/T/H=5/9/4/0 d=3 scr=3000 | OPP: cr=  562 b=4(10000hp) E/I/T/H=6/10/8/0 d=3 scr=2000
t=1080s | ME: cr=  563 b=4( 9933hp) E/I/T/H=2/5/5/0 d=3 scr=3200 | OPP: cr= 1174 b=4(10000hp) E/I/T/H=5/8/6/0 d=3 scr=2200
```

### `neon_high`

- **vs `carbon_med`** (seed=11003, biome=TemperateTown, size=256x256, swapped=false, dur=884s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("216s"), opp_fac=Some("194s"), my_scrap=1200 vs opp=600, my_derr=3/6302cr vs opp=3/7346cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2562 b=2( 4000hp) E/I/T/H=4/7/0/0 d=1 scr=   0 | OPP: cr= 2973 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr= 3922 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr=  253 b=4( 6494hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  507 b=4(10000hp) E/I/T/H=4/17/4/0 d=2 scr=   0 | OPP: cr=  693 b=4(10000hp) E/I/T/H=6/10/6/0 d=2 scr=   0
t= 450s | ME: cr=  554 b=4(10000hp) E/I/T/H=6/7/6/0 d=2 scr= 400 | OPP: cr=  699 b=4(10000hp) E/I/T/H=5/7/10/0 d=2 scr=   0
t= 600s | ME: cr= 1266 b=4(10000hp) E/I/T/H=5/2/5/0 d=2 scr=1000 | OPP: cr=  899 b=4(10000hp) E/I/T/H=6/4/10/0 d=2 scr= 400
t= 884s | ME: cr=  830 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1200 | OPP: cr= 2156 b=4(10000hp) E/I/T/H=6/1/11/0 d=2 scr= 600
```

- **vs `carbon_med`** (seed=11019, biome=DesertIndustrial, size=192x192, swapped=false, dur=912s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("219s"), opp_fac=Some("212s"), my_scrap=1200 vs opp=1600, my_derr=1/2994cr vs opp=2/4364cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2357 b=2( 4000hp) E/I/T/H=4/10/0/0 d=1 scr=   0 | OPP: cr= 2500 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 180s | ME: cr= 3797 b=2( 4000hp) E/I/T/H=4/10/0/0 d=1 scr=   0 | OPP: cr= 3940 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 300s | ME: cr=  357 b=4(10000hp) E/I/T/H=4/14/4/0 d=1 scr=   0 | OPP: cr=  260 b=4(10000hp) E/I/T/H=4/8/4/0 d=1 scr=   0
t= 450s | ME: cr=  282 b=4(10000hp) E/I/T/H=4/11/4/0 d=1 scr=   0 | OPP: cr=  173 b=4(10000hp) E/I/T/H=4/9/10/0 d=1 scr= 400
t= 600s | ME: cr=  447 b=4(10000hp) E/I/T/H=5/10/3/0 d=1 scr= 400 | OPP: cr= 1655 b=4(10000hp) E/I/T/H=5/1/10/0 d=1 scr= 400
t= 900s | ME: cr=  454 b=1( 1239hp) E/I/T/H=0/0/0/0 d=0 scr=1200 | OPP: cr= 1750 b=4(10000hp) E/I/T/H=6/0/10/0 d=2 scr=1600
t= 911s | ME: cr=  673 b=0(    0hp) E/I/T/H=0/0/1/0 d=0 scr=1200 | OPP: cr= 1076 b=4(10000hp) E/I/T/H=6/0/10/0 d=2 scr=1600
```

### `sonnet_high`

- **vs `neon_high`** (seed=11003, biome=TemperateTown, size=256x256, swapped=true, dur=810s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("289s"), opp_fac=Some("206s"), my_scrap=400 vs opp=1000, my_derr=2/5836cr vs opp=2/6068cr)
```text
t=  60s | ME: cr=  800 b=2( 4000hp) E/I/T/H=4/10/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr=  960 b=2( 4000hp) E/I/T/H=6/13/0/0 d=0 scr=   0 | OPP: cr= 2378 b=2( 4000hp) E/I/T/H=4/9/0/0 d=1 scr=   0
t= 180s | ME: cr= 2161 b=2( 4000hp) E/I/T/H=8/24/0/0 d=2 scr=   0 | OPP: cr= 4231 b=2( 4000hp) E/I/T/H=4/9/0/0 d=2 scr=   0
t= 300s | ME: cr=  801 b=4(10000hp) E/I/T/H=8/18/0/0 d=2 scr=   0 | OPP: cr=   51 b=4(10000hp) E/I/T/H=5/11/4/0 d=2 scr=   0
t= 450s | ME: cr=  678 b=4(10000hp) E/I/T/H=7/10/3/0 d=2 scr=   0 | OPP: cr=  511 b=4(10000hp) E/I/T/H=6/10/5/0 d=2 scr= 200
t= 600s | ME: cr=   94 b=4(10000hp) E/I/T/H=7/6/2/0 d=2 scr=   0 | OPP: cr=  516 b=4(10000hp) E/I/T/H=6/10/10/0 d=2 scr=1000
t= 809s | ME: cr=  712 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr= 400 | OPP: cr= 1497 b=4(10000hp) E/I/T/H=6/8/12/0 d=2 scr=1000
```

- **vs `neon_high`** (seed=11019, biome=DesertIndustrial, size=192x192, swapped=false, dur=799s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("242s"), opp_fac=Some("240s"), my_scrap=400 vs opp=1400, my_derr=2/3692cr vs opp=3/3310cr)
```text
t=  60s | ME: cr=  880 b=2( 4000hp) E/I/T/H=4/9/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2149 b=2( 4000hp) E/I/T/H=4/12/0/0 d=1 scr=   0 | OPP: cr= 2196 b=2( 4000hp) E/I/T/H=4/8/0/0 d=1 scr=   0
t= 180s | ME: cr= 3269 b=2( 4000hp) E/I/T/H=4/13/0/0 d=1 scr=   0 | OPP: cr= 3635 b=2( 4000hp) E/I/T/H=4/8/0/0 d=1 scr=   0
t= 300s | ME: cr=  204 b=4(10000hp) E/I/T/H=4/10/4/0 d=2 scr=   0 | OPP: cr=  470 b=4(10000hp) E/I/T/H=4/7/2/0 d=0 scr=   0
t= 450s | ME: cr=  542 b=4(10000hp) E/I/T/H=4/8/4/0 d=1 scr=   0 | OPP: cr=  195 b=4(10000hp) E/I/T/H=5/9/5/0 d=1 scr= 600
t= 600s | ME: cr=  174 b=4(10000hp) E/I/T/H=4/4/2/0 d=1 scr=   0 | OPP: cr=  603 b=4(10000hp) E/I/T/H=6/6/8/0 d=1 scr=1000
t= 798s | ME: cr=  589 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr= 400 | OPP: cr= 2084 b=4(10000hp) E/I/T/H=6/4/13/0 d=2 scr=1400
```

### `opus_med`

- **vs `neon_high`** (seed=11003, biome=TemperateTown, size=256x256, swapped=false, dur=744s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("196s"), opp_fac=Some("201s"), my_scrap=2775 vs opp=1625, my_derr=2/5588cr vs opp=2/5432cr)
```text
t=  60s | ME: cr=  960 b=2( 4000hp) E/I/T/H=4/8/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2752 b=2( 4000hp) E/I/T/H=4/8/0/0 d=2 scr=   0 | OPP: cr= 2478 b=2( 4000hp) E/I/T/H=4/7/0/0 d=1 scr=   0
t= 180s | ME: cr=  232 b=4( 6654hp) E/I/T/H=4/8/0/0 d=2 scr=   0 | OPP: cr= 4117 b=2( 4000hp) E/I/T/H=4/9/0/0 d=2 scr=   0
t= 300s | ME: cr=  577 b=4( 9500hp) E/I/T/H=5/10/2/0 d=2 scr= 325 | OPP: cr=  342 b=4(10000hp) E/I/T/H=5/10/6/0 d=2 scr= 325
t= 450s | ME: cr=  379 b=4( 9500hp) E/I/T/H=5/11/2/0 d=2 scr=2050 | OPP: cr=  628 b=4(10000hp) E/I/T/H=6/10/4/0 d=2 scr= 325
t= 600s | ME: cr=  709 b=4( 9500hp) E/I/T/H=5/24/3/0 d=2 scr=2775 | OPP: cr=  488 b=4(10000hp) E/I/T/H=6/10/10/0 d=2 scr= 325
t= 744s | ME: cr=  439 b=0(    0hp) E/I/T/H=0/1/0/0 d=2 scr=2775 | OPP: cr= 1066 b=4(10000hp) E/I/T/H=6/9/17/0 d=2 scr=1625
```

- **vs `neon_high`** (seed=11003, biome=TemperateTown, size=256x256, swapped=true, dur=714s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("203s"), opp_fac=Some("217s"), my_scrap=2600 vs opp=1000, my_derr=2/4996cr vs opp=3/5758cr)
```text
t=  60s | ME: cr=  960 b=2( 4000hp) E/I/T/H=4/8/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2513 b=2( 4000hp) E/I/T/H=4/8/0/0 d=1 scr=   0 | OPP: cr= 2459 b=2( 4000hp) E/I/T/H=4/7/0/0 d=1 scr=   0
t= 180s | ME: cr= 4433 b=2( 4000hp) E/I/T/H=4/8/0/0 d=2 scr=   0 | OPP: cr= 3999 b=2( 4000hp) E/I/T/H=4/9/0/0 d=2 scr=   0
t= 300s | ME: cr=  153 b=4(10000hp) E/I/T/H=6/16/4/0 d=2 scr=   0 | OPP: cr=  719 b=4(10000hp) E/I/T/H=4/17/4/0 d=2 scr=   0
t= 450s | ME: cr=  215 b=4(10000hp) E/I/T/H=3/14/9/0 d=2 scr= 200 | OPP: cr=  254 b=4(10000hp) E/I/T/H=5/15/7/0 d=2 scr= 400
t= 600s | ME: cr=  151 b=4(10000hp) E/I/T/H=2/5/0/0 d=2 scr=2600 | OPP: cr=  627 b=4(10000hp) E/I/T/H=6/8/8/0 d=2 scr=1000
t= 714s | ME: cr=  656 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr=2600 | OPP: cr=  140 b=4(10000hp) E/I/T/H=6/14/10/0 d=3 scr=1000
```

### `hof_r5_opus`

- **vs `neon_high`** (seed=11003, biome=TemperateTown, size=256x256, swapped=false, dur=481s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("196s"), opp_fac=Some("201s"), my_scrap=1250 vs opp=325, my_derr=2/3172cr vs opp=3/3890cr)
```text
t=  60s | ME: cr=  960 b=2( 4000hp) E/I/T/H=4/8/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2752 b=2( 4000hp) E/I/T/H=4/8/0/0 d=2 scr=   0 | OPP: cr= 2478 b=2( 4000hp) E/I/T/H=4/7/0/0 d=1 scr=   0
t= 180s | ME: cr=  232 b=4( 6654hp) E/I/T/H=4/8/0/0 d=2 scr=   0 | OPP: cr= 4117 b=2( 4000hp) E/I/T/H=4/9/0/0 d=2 scr=   0
t= 300s | ME: cr=  272 b=4( 9500hp) E/I/T/H=5/11/1/0 d=2 scr=   0 | OPP: cr=  522 b=4(10000hp) E/I/T/H=4/12/6/0 d=2 scr= 325
t= 450s | ME: cr=  175 b=3( 6647hp) E/I/T/H=0/1/0/0 d=1 scr=1250 | OPP: cr=  404 b=4(10000hp) E/I/T/H=6/10/14/0 d=3 scr= 325
t= 481s | ME: cr=  743 b=0(    0hp) E/I/T/H=0/1/0/0 d=1 scr=1250 | OPP: cr=  200 b=4(10000hp) E/I/T/H=6/10/16/0 d=3 scr= 325
```

- **vs `neon_high`** (seed=11003, biome=TemperateTown, size=256x256, swapped=true, dur=660s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("203s"), opp_fac=Some("217s"), my_scrap=600 vs opp=800, my_derr=2/4384cr vs opp=3/5490cr)
```text
t=  60s | ME: cr=  960 b=2( 4000hp) E/I/T/H=4/8/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2513 b=2( 4000hp) E/I/T/H=4/8/0/0 d=1 scr=   0 | OPP: cr= 2459 b=2( 4000hp) E/I/T/H=4/7/0/0 d=1 scr=   0
t= 180s | ME: cr= 4433 b=2( 4000hp) E/I/T/H=4/8/0/0 d=2 scr=   0 | OPP: cr= 3999 b=2( 4000hp) E/I/T/H=4/9/0/0 d=2 scr=   0
t= 300s | ME: cr=  153 b=4(10000hp) E/I/T/H=6/16/4/0 d=2 scr=   0 | OPP: cr=  719 b=4(10000hp) E/I/T/H=4/17/4/0 d=2 scr=   0
t= 450s | ME: cr=  524 b=4(10000hp) E/I/T/H=7/9/2/0 d=2 scr= 200 | OPP: cr=  239 b=4(10000hp) E/I/T/H=4/13/8/0 d=2 scr= 400
t= 600s | ME: cr=  155 b=2( 4708hp) E/I/T/H=0/1/0/0 d=1 scr= 600 | OPP: cr=  521 b=4(10000hp) E/I/T/H=6/10/7/0 d=3 scr= 800
t= 659s | ME: cr= 1116 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr= 600 | OPP: cr= 1276 b=4(10000hp) E/I/T/H=6/12/9/0 d=3 scr= 800
```

### `current`

- **vs `neon_high`** (seed=11003, biome=TemperateTown, size=256x256, swapped=false, dur=774s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("267s"), opp_fac=Some("197s"), my_scrap=1125 vs opp=600, my_derr=1/1734cr vs opp=2/5696cr)
```text
t=  60s | ME: cr= 1320 b=2( 4000hp) E/I/T/H=6/1/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2520 b=2( 4000hp) E/I/T/H=6/1/0/0 d=0 scr=   0 | OPP: cr= 2484 b=2( 4000hp) E/I/T/H=4/7/0/0 d=1 scr=   0
t= 180s | ME: cr= 3160 b=2( 4000hp) E/I/T/H=6/7/0/0 d=0 scr=   0 | OPP: cr= 4148 b=2( 4000hp) E/I/T/H=4/7/0/0 d=2 scr=   0
t= 300s | ME: cr=  400 b=4( 9500hp) E/I/T/H=6/7/0/0 d=0 scr=   0 | OPP: cr=  308 b=4(10000hp) E/I/T/H=4/11/4/0 d=2 scr=   0
t= 450s | ME: cr=  132 b=4( 9500hp) E/I/T/H=2/7/2/2 d=1 scr=   0 | OPP: cr= 1446 b=4(10000hp) E/I/T/H=4/7/7/0 d=2 scr= 200
t= 600s | ME: cr=  441 b=4( 9500hp) E/I/T/H=5/9/2/0 d=1 scr= 800 | OPP: cr=  795 b=4(10000hp) E/I/T/H=6/10/5/0 d=2 scr= 400
t= 773s | ME: cr=  256 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr=1125 | OPP: cr= 1186 b=4(10000hp) E/I/T/H=5/6/12/0 d=2 scr= 600
```

- **vs `neon_high`** (seed=11003, biome=TemperateTown, size=256x256, swapped=true, dur=500s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("220s"), opp_fac=Some("188s"), my_scrap=0 vs opp=800, my_derr=1/1374cr vs opp=4/4520cr)
```text
t=  60s | ME: cr= 1320 b=2( 4000hp) E/I/T/H=6/1/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2520 b=2( 4000hp) E/I/T/H=6/1/0/0 d=0 scr=   0 | OPP: cr= 2539 b=2( 4000hp) E/I/T/H=4/7/0/0 d=1 scr=   0
t= 180s | ME: cr= 3400 b=2( 4000hp) E/I/T/H=6/5/0/0 d=0 scr=   0 | OPP: cr= 2055 b=3( 5337hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  675 b=4(10000hp) E/I/T/H=6/7/1/0 d=1 scr=   0 | OPP: cr=  415 b=4(10000hp) E/I/T/H=4/16/4/0 d=2 scr=   0
t= 450s | ME: cr=  123 b=3( 6459hp) E/I/T/H=0/1/0/0 d=1 scr=   0 | OPP: cr=  286 b=4(10000hp) E/I/T/H=6/10/14/0 d=3 scr= 800
t= 500s | ME: cr=  403 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr=   0 | OPP: cr=  130 b=4(10000hp) E/I/T/H=6/13/16/0 d=4 scr= 800
```

