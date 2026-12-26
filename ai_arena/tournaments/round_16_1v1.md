# Competitive Model League — Round 16 (`mode=1v1`, `suite=round:17`)

## Standings (Anchored at `hof_r15_opus = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `hof_r15_opus` | **1900.0** | 69.0% | 22-7-11 | 32.5 / 80.0 | 0 | 177.0s | 3395 cr | 3.5 / 10655 cr | 67.3 |
| **#2** | `carbon_med` | **1896.0** | 68.7% | 22-7-11 | 60.7 / 80.0 | 0 | 173.0s | 3060 cr | 3.6 / 10413 cr | 64.7 |
| **#3** | `opus_med` | **1881.3** | 66.1% | 19-6-15 | 32.9 / 80.0 | 0 | 177.0s | 3095 cr | 3.5 / 10406 cr | 71.1 |
| **#4** | `hof_r12_carbon` | **1694.3** | 38.7% | 13-22-5 | 56.9 / 80.0 | 0 | 177.0s | 2140 cr | 3.4 / 8898 cr | 68.8 |
| **#5** | `neon_high` | **1689.4** | 38.0% | 14-23-3 | 61.1 / 80.0 | 0 | 178.6s | 1660 cr | 3.3 / 8427 cr | 67.7 |
| **#6** | `sonnet_high` | **1546.6** | 19.3% | 5-30-5 | 40.6 / 80.0 | 0 | 195.4s | 1310 cr | 3.4 / 9396 cr | 80.0 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `hof_r15_opus` | `carbon_med` | `opus_med` | `hof_r12_carbon` | `neon_high` | `sonnet_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_r15_opus` | — | 70.6% | 43.2% | 75.6% | 62.5% | 93.3% |
| `carbon_med` | 29.4% | — | 64.4% | 75.0% | 82.4% | 92.3% |
| `opus_med` | 56.8% | 35.6% | — | 87.2% | 56.1% | 94.8% |
| `hof_r12_carbon` | 24.4% | 25.0% | 12.8% | — | 62.5% | 69.0% |
| `neon_high` | 37.5% | 17.6% | 43.9% | 37.5% | — | 53.8% |
| `sonnet_high` | 6.7% | 7.7% | 5.2% | 31.0% | 46.2% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `hof_r15_opus`

- **vs `neon_high`** (seed=11703, map=farmland, size=256x256, swapped=false, dur=1348s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("162s"), opp_fac=Some("179s"), my_scrap=2600 vs opp=5800, my_derr=3/11874cr vs opp=3/11826cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1660 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1415 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr=  179 b=2( 5000hp) E/I/T/H=3/6/1/0 d=3 scr=   0 | OPP: cr=  369 b=2( 5000hp) E/I/T/H=3/3/0/0 d=3 scr=   0
t= 300s | ME: cr=  299 b=2( 5000hp) E/I/T/H=3/8/6/0 d=3 scr=   0 | OPP: cr=   89 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0
t= 450s | ME: cr=  349 b=2( 5000hp) E/I/T/H=3/8/13/0 d=3 scr=   0 | OPP: cr=  139 b=2( 5000hp) E/I/T/H=3/5/13/0 d=3 scr=   0
t= 600s | ME: cr=   75 b=2( 5000hp) E/I/T/H=2/8/8/0 d=3 scr=1000 | OPP: cr=  237 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=1200
t= 900s | ME: cr=  149 b=2( 5000hp) E/I/T/H=2/8/6/0 d=3 scr=1800 | OPP: cr=  818 b=2( 5000hp) E/I/T/H=3/9/6/0 d=3 scr=3600
t=1348s | ME: cr=  177 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr=2600 | OPP: cr=  244 b=2( 5000hp) E/I/T/H=2/9/15/0 d=3 scr=5800
```

- **vs `neon_high`** (seed=11747, map=urban_desert, size=256x256, swapped=false, dur=1269s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("171s"), opp_fac=Some("172s"), my_scrap=4000 vs opp=3800, my_derr=4/13039cr vs opp=5/15659cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1774 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1447 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr=   82 b=2( 5000hp) E/I/T/H=3/6/0/0 d=3 scr=   0 | OPP: cr=   23 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=  362 b=2( 5000hp) E/I/T/H=3/8/6/0 d=3 scr=   0 | OPP: cr=   54 b=2( 5000hp) E/I/T/H=3/6/6/0 d=4 scr=   0
t= 450s | ME: cr=  306 b=2( 5000hp) E/I/T/H=3/8/15/0 d=4 scr=   0 | OPP: cr=  154 b=2( 5000hp) E/I/T/H=3/6/14/0 d=4 scr=   0
t= 600s | ME: cr=  134 b=2( 5000hp) E/I/T/H=1/5/3/0 d=4 scr=1000 | OPP: cr=  202 b=2( 5000hp) E/I/T/H=3/5/8/0 d=4 scr=1000
t= 900s | ME: cr=  201 b=2( 5000hp) E/I/T/H=1/8/3/0 d=3 scr=3200 | OPP: cr=  263 b=2( 5000hp) E/I/T/H=3/5/7/0 d=5 scr=2400
t=1269s | ME: cr=  170 b=0(    0hp) E/I/T/H=0/0/1/0 d=3 scr=4000 | OPP: cr=  362 b=2( 5000hp) E/I/T/H=3/6/13/0 d=5 scr=3800
```

### `carbon_med`

- **vs `neon_high`** (seed=11703, map=farmland, size=256x256, swapped=true, dur=839s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("184s"), opp_fac=Some("177s"), my_scrap=600 vs opp=600, my_derr=3/7164cr vs opp=3/6936cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1638 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1415 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr=  298 b=2( 4591hp) E/I/T/H=3/3/0/0 d=3 scr=   0 | OPP: cr=  386 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=   18 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0 | OPP: cr=  111 b=2( 5000hp) E/I/T/H=3/6/5/0 d=3 scr=   0
t= 450s | ME: cr=  308 b=2( 5000hp) E/I/T/H=3/7/13/0 d=3 scr=   0 | OPP: cr=  161 b=2( 5000hp) E/I/T/H=3/6/12/0 d=3 scr=   0
t= 600s | ME: cr=  354 b=2( 5000hp) E/I/T/H=3/8/7/0 d=3 scr= 400 | OPP: cr=  310 b=2( 5000hp) E/I/T/H=3/3/12/0 d=3 scr= 400
t= 838s | ME: cr=  382 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr= 600 | OPP: cr=  384 b=2( 5000hp) E/I/T/H=3/5/8/0 d=3 scr= 600
```

- **vs `hof_r15_opus`** (seed=11703, map=farmland, size=256x256, swapped=false, dur=826s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("172s"), opp_fac=Some("162s"), my_scrap=0 vs opp=1800, my_derr=3/7140cr vs opp=3/7176cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1416 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1660 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr=  380 b=2( 5000hp) E/I/T/H=3/3/0/0 d=3 scr=   0 | OPP: cr=  179 b=2( 5000hp) E/I/T/H=3/6/1/0 d=3 scr=   0
t= 300s | ME: cr=  100 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0 | OPP: cr=  299 b=2( 5000hp) E/I/T/H=3/8/6/0 d=3 scr=   0
t= 450s | ME: cr=  391 b=2( 5000hp) E/I/T/H=3/7/13/0 d=3 scr=   0 | OPP: cr=  349 b=2( 5000hp) E/I/T/H=3/8/13/0 d=3 scr=   0
t= 600s | ME: cr=  281 b=2( 5000hp) E/I/T/H=3/9/20/0 d=3 scr=   0 | OPP: cr=  399 b=2( 5000hp) E/I/T/H=3/8/20/0 d=3 scr=   0
t= 826s | ME: cr=  269 b=0(    0hp) E/I/T/H=1/0/1/0 d=3 scr=   0 | OPP: cr=  823 b=2( 5000hp) E/I/T/H=2/8/13/0 d=3 scr=1800
```

### `opus_med`

- **vs `neon_high`** (seed=11703, map=farmland, size=256x256, swapped=false, dur=891s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("162s"), opp_fac=Some("179s"), my_scrap=1800 vs opp=1000, my_derr=3/7752cr vs opp=3/7704cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1660 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1415 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr=  179 b=2( 5000hp) E/I/T/H=3/6/1/0 d=3 scr=   0 | OPP: cr=  369 b=2( 5000hp) E/I/T/H=3/3/0/0 d=3 scr=   0
t= 300s | ME: cr=  219 b=2( 5000hp) E/I/T/H=3/8/5/0 d=3 scr=   0 | OPP: cr=  329 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0
t= 450s | ME: cr=   29 b=2( 5000hp) E/I/T/H=3/7/12/0 d=3 scr=   0 | OPP: cr=  379 b=2( 5000hp) E/I/T/H=3/5/13/0 d=3 scr=   0
t= 600s | ME: cr=  224 b=2( 3321hp) E/I/T/H=0/4/1/0 d=3 scr=1000 | OPP: cr=  250 b=2( 5000hp) E/I/T/H=3/5/7/0 d=3 scr= 400
t= 890s | ME: cr=   41 b=0(    0hp) E/I/T/H=1/2/2/0 d=3 scr=1800 | OPP: cr=  137 b=2( 5000hp) E/I/T/H=3/5/9/0 d=3 scr=1000
```

- **vs `neon_high`** (seed=11719, map=alpine_village, size=192x192, swapped=false, dur=878s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("173s"), opp_fac=Some("168s"), my_scrap=1200 vs opp=1000, my_derr=2/5162cr vs opp=2/5198cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1671 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr=   31 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr=   65 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=  191 b=2( 5000hp) E/I/T/H=3/8/4/0 d=2 scr=   0 | OPP: cr=  145 b=2( 5000hp) E/I/T/H=3/5/5/0 d=2 scr=   0
t= 450s | ME: cr=  271 b=2( 5000hp) E/I/T/H=3/8/9/0 d=2 scr=   0 | OPP: cr=  131 b=2( 5000hp) E/I/T/H=3/5/10/0 d=2 scr=   0
t= 600s | ME: cr=  191 b=2( 5000hp) E/I/T/H=2/8/6/0 d=2 scr= 200 | OPP: cr=  114 b=2( 5000hp) E/I/T/H=3/5/12/0 d=2 scr=   0
t= 878s | ME: cr=   46 b=0(    0hp) E/I/T/H=0/1/0/0 d=2 scr=1200 | OPP: cr=  234 b=2( 5000hp) E/I/T/H=3/5/11/0 d=2 scr=1000
```

### `hof_r12_carbon`

- **vs `neon_high`** (seed=11703, map=farmland, size=256x256, swapped=false, dur=896s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("180s"), opp_fac=Some("173s"), my_scrap=2200 vs opp=1400, my_derr=3/7656cr vs opp=3/7782cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1638 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1415 b=1( 2000hp) E/I/T/H=3/2/0/0 d=1 scr=   0
t= 180s | ME: cr=  188 b=2( 5000hp) E/I/T/H=3/3/0/0 d=3 scr=   0 | OPP: cr=  314 b=2( 5000hp) E/I/T/H=3/3/0/0 d=3 scr=   0
t= 300s | ME: cr=  388 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0 | OPP: cr=   34 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0
t= 450s | ME: cr=  198 b=2( 5000hp) E/I/T/H=3/8/12/0 d=3 scr=   0 | OPP: cr=   84 b=2( 5000hp) E/I/T/H=3/5/13/0 d=3 scr=   0
t= 600s | ME: cr=  151 b=2( 5000hp) E/I/T/H=4/5/6/0 d=3 scr=1600 | OPP: cr=  203 b=2( 5000hp) E/I/T/H=3/3/9/0 d=3 scr= 200
t= 896s | ME: cr=   80 b=0(    0hp) E/I/T/H=1/0/0/0 d=3 scr=2200 | OPP: cr=  178 b=2( 5000hp) E/I/T/H=3/8/10/0 d=3 scr=1400
```

- **vs `neon_high`** (seed=11719, map=alpine_village, size=192x192, swapped=false, dur=1026s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("166s"), opp_fac=Some("170s"), my_scrap=2000 vs opp=1400, my_derr=2/6113cr vs opp=2/6050cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1732 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr=   92 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr=   29 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=  172 b=2( 5000hp) E/I/T/H=3/5/5/0 d=2 scr=   0 | OPP: cr=  189 b=2( 5000hp) E/I/T/H=3/5/4/0 d=2 scr=   0
t= 450s | ME: cr=  332 b=2( 5000hp) E/I/T/H=3/8/10/0 d=2 scr=   0 | OPP: cr=  189 b=2( 5000hp) E/I/T/H=3/5/10/0 d=2 scr=   0
t= 600s | ME: cr=  389 b=2( 4816hp) E/I/T/H=2/7/9/0 d=2 scr= 600 | OPP: cr=  260 b=2( 5000hp) E/I/T/H=3/2/7/0 d=2 scr=   0
t= 900s | ME: cr=   78 b=2( 5000hp) E/I/T/H=2/7/7/0 d=2 scr=2000 | OPP: cr=  323 b=2( 5000hp) E/I/T/H=3/5/12/0 d=2 scr=1200
t=1026s | ME: cr=  135 b=0(    0hp) E/I/T/H=1/0/0/0 d=2 scr=2000 | OPP: cr=  218 b=2( 5000hp) E/I/T/H=3/5/14/0 d=2 scr=1400
```

### `neon_high`

- **vs `carbon_med`** (seed=11703, map=farmland, size=256x256, swapped=false, dur=1242s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("179s"), opp_fac=Some("185s"), my_scrap=1800 vs opp=4000, my_derr=3/10872cr vs opp=3/10689cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1415 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1356 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr=  369 b=2( 5000hp) E/I/T/H=3/3/0/0 d=3 scr=   0 | OPP: cr=  345 b=2( 4397hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=   89 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0 | OPP: cr=  307 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0
t= 450s | ME: cr=  139 b=2( 5000hp) E/I/T/H=3/5/13/0 d=3 scr=   0 | OPP: cr=  197 b=2( 5000hp) E/I/T/H=3/7/13/0 d=3 scr=   0
t= 600s | ME: cr=  266 b=2( 5000hp) E/I/T/H=3/7/12/0 d=3 scr= 600 | OPP: cr=  164 b=2( 5000hp) E/I/T/H=2/7/7/0 d=3 scr= 600
t= 900s | ME: cr=  248 b=2( 5000hp) E/I/T/H=3/5/12/0 d=3 scr= 600 | OPP: cr=  276 b=2( 5000hp) E/I/T/H=4/7/12/0 d=3 scr=2000
t=1242s | ME: cr=  115 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr=1800 | OPP: cr=  375 b=2( 5000hp) E/I/T/H=5/9/14/0 d=3 scr=4000
```

- **vs `carbon_med`** (seed=11719, map=alpine_village, size=192x192, swapped=false, dur=1046s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("168s"), opp_fac=Some("164s"), my_scrap=1400 vs opp=2600, my_derr=2/6206cr vs opp=2/6266cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1766 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr=   65 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr=  126 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=  225 b=2( 5000hp) E/I/T/H=3/5/5/0 d=2 scr=   0 | OPP: cr=  206 b=2( 5000hp) E/I/T/H=3/5/5/0 d=2 scr=   0
t= 450s | ME: cr=  225 b=2( 5000hp) E/I/T/H=3/5/11/0 d=2 scr=   0 | OPP: cr=  206 b=2( 5000hp) E/I/T/H=3/5/11/0 d=2 scr=   0
t= 600s | ME: cr=   71 b=2( 5000hp) E/I/T/H=3/5/10/0 d=2 scr= 800 | OPP: cr=  224 b=2( 5000hp) E/I/T/H=3/6/5/0 d=2 scr=   0
t= 900s | ME: cr=   51 b=2( 5000hp) E/I/T/H=3/2/7/0 d=2 scr=1000 | OPP: cr=   23 b=2( 5000hp) E/I/T/H=3/5/10/0 d=2 scr=1800
t=1046s | ME: cr=  104 b=0(    0hp) E/I/T/H=1/0/0/0 d=2 scr=1400 | OPP: cr=  272 b=2( 5000hp) E/I/T/H=5/5/12/0 d=2 scr=2600
```

### `sonnet_high`

- **vs `neon_high`** (seed=11703, map=farmland, size=256x256, swapped=false, dur=679s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("207s"), opp_fac=Some("197s"), my_scrap=400 vs opp=1400, my_derr=3/5436cr vs opp=3/4842cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1361 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1415 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr=  144 b=2( 2975hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 2195 b=1( 2000hp) E/I/T/H=3/2/0/0 d=1 scr=   0
t= 300s | ME: cr=   40 b=2( 5000hp) E/I/T/H=3/8/4/0 d=3 scr=   0 | OPP: cr=   24 b=2( 5000hp) E/I/T/H=3/5/3/0 d=2 scr=   0
t= 450s | ME: cr=  163 b=2( 5000hp) E/I/T/H=3/8/3/0 d=3 scr= 400 | OPP: cr=  401 b=2( 5000hp) E/I/T/H=3/4/7/0 d=3 scr= 200
t= 600s | ME: cr=  151 b=2( 5000hp) E/I/T/H=2/8/3/0 d=3 scr= 400 | OPP: cr=  355 b=2( 5000hp) E/I/T/H=3/6/15/0 d=3 scr=1400
t= 679s | ME: cr=  195 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr= 400 | OPP: cr=  127 b=2( 5000hp) E/I/T/H=3/5/13/0 d=3 scr=1400
```

- **vs `neon_high`** (seed=11719, map=alpine_village, size=192x192, swapped=false, dur=786s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("177s"), opp_fac=Some("212s"), my_scrap=200 vs opp=2400, my_derr=2/4691cr vs opp=2/4196cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1757 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1300 b=1( 2000hp) E/I/T/H=3/4/0/0 d=1 scr=   0
t= 180s | ME: cr=   37 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 2078 b=1( 2000hp) E/I/T/H=3/2/0/0 d=1 scr=   0
t= 300s | ME: cr=  277 b=2( 5000hp) E/I/T/H=3/8/4/0 d=2 scr=   0 | OPP: cr=  177 b=2( 5000hp) E/I/T/H=2/5/2/0 d=2 scr=   0
t= 450s | ME: cr=  319 b=2( 5000hp) E/I/T/H=2/8/3/0 d=2 scr=   0 | OPP: cr=  146 b=2( 5000hp) E/I/T/H=3/7/5/0 d=2 scr=1200
t= 600s | ME: cr=  394 b=2( 5000hp) E/I/T/H=2/5/1/0 d=2 scr=   0 | OPP: cr=  160 b=2( 5000hp) E/I/T/H=3/5/10/0 d=2 scr=2000
t= 785s | ME: cr=  196 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr= 200 | OPP: cr=  282 b=2( 5000hp) E/I/T/H=3/5/16/0 d=2 scr=2400
```

