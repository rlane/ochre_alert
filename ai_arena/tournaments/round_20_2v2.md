# Competitive Model League — Round 20 (`mode=2v2`, `suite=round:21`)

## Standings (Anchored at `hof_r19_neon = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `hof_boss` | **2098.9** | 66.9% | 38-18-8 | 54.7 / 80.0 | 0 | 159.4s | 1959 cr | 5.1 / 14586 cr | 107.7 |
| **#2** | `carbon_med` | **2036.3** | 57.3% | 21-17-26 | 65.2 / 80.0 | 0 | 173.2s | 3450 cr | 4.6 / 14722 cr | 130.8 |
| **#3** | `exp_ambush` | **2031.4** | 56.6% | 23-14-27 | 30.2 / 80.0 | 0 | 167.5s | 3594 cr | 4.7 / 15905 cr | 135.9 |
| **#4** | `hof_r18_opus` | **2030.9** | 56.4% | 21-7-36 | 30.1 / 80.0 | 0 | 174.5s | 4081 cr | 4.3 / 16545 cr | 147.0 |
| **#5** | `exp_flanker` | **2020.8** | 55.3% | 25-15-24 | 31.4 / 80.0 | 0 | 167.5s | 3778 cr | 4.5 / 15142 cr | 137.9 |
| **#6** | `opus_med` | **2003.0** | 52.5% | 18-10-36 | 31.8 / 80.0 | 0 | 177.6s | 3612 cr | 4.3 / 16869 cr | 155.7 |
| **#7** | `neon_high` | **1974.6** | 48.2% | 23-29-12 | 48.4 / 80.0 | 0 | 172.5s | 2244 cr | 4.5 / 13426 cr | 101.0 |
| **#8** | `hof_r19_neon` | **1900.0** | 37.1% | 15-36-13 | 50.7 / 80.0 | 0 | 174.2s | 1522 cr | 4.5 / 13829 cr | 143.7 |
| **#9** | `sonnet_high` | **1763.2** | 19.8% | 5-43-16 | 44.8 / 80.0 | 0 | 185.7s | 1778 cr | 3.6 / 12947 cr | 179.8 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `hof_boss` | `carbon_med` | `exp_ambush` | `hof_r18_opus` | `exp_flanker` | `opus_med` | `neon_high` | `hof_r19_neon` | `sonnet_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_boss` | — | 75.0% | 50.0% | 43.2% | 54.9% | 55.4% | 78.5% | 91.0% | 87.5% |
| `carbon_med` | 25.0% | — | 58.4% | 48.2% | 78.4% | 52.1% | 53.7% | 50.0% | 92.5% |
| `exp_ambush` | 50.0% | 41.6% | — | 46.4% | 56.9% | 53.7% | 44.8% | 67.0% | 92.1% |
| `hof_r18_opus` | 56.8% | 51.8% | 53.6% | — | 61.2% | 55.5% | 49.6% | 59.1% | 63.7% |
| `exp_flanker` | 45.1% | 21.6% | 43.1% | 38.8% | — | 56.2% | 78.8% | 65.8% | 92.7% |
| `opus_med` | 44.6% | 47.9% | 46.3% | 44.5% | 43.8% | — | 59.1% | 61.0% | 72.5% |
| `neon_high` | 21.5% | 46.3% | 55.2% | 50.4% | 21.2% | 40.9% | — | 75.0% | 75.0% |
| `hof_r19_neon` | 9.0% | 50.0% | 33.0% | 40.9% | 34.2% | 39.0% | 25.0% | — | 65.7% |
| `sonnet_high` | 12.5% | 7.5% | 7.9% | 36.3% | 7.3% | 27.5% | 25.0% | 34.3% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `hof_boss`

- **vs `neon_high`** (seed=12147, map=farmland, size=256x256, swapped=true, dur=822s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("160s"), opp_fac=Some("168s"), my_scrap=1000 vs opp=1800, my_derr=3/8414cr vs opp=4/10924cr)
```text
t=  60s | ME: cr= 1360 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3895 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3454 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  375 b=4(10000hp) E/I/T/H=4/10/2/0 d=3 scr=   0 | OPP: cr=   14 b=4(10000hp) E/I/T/H=4/7/0/0 d=3 scr=   0
t= 300s | ME: cr=   95 b=4(10000hp) E/I/T/H=2/12/5/0 d=3 scr=   0 | OPP: cr=  458 b=4(10000hp) E/I/T/H=2/12/4/0 d=3 scr= 200
t= 450s | ME: cr=  309 b=4(10000hp) E/I/T/H=1/7/1/0 d=3 scr= 800 | OPP: cr=  596 b=4(10000hp) E/I/T/H=5/14/11/0 d=3 scr=1600
t= 600s | ME: cr=  225 b=4(10000hp) E/I/T/H=2/6/0/0 d=2 scr=1000 | OPP: cr=  279 b=4(10000hp) E/I/T/H=4/14/25/0 d=4 scr=1600
t= 822s | ME: cr= 1127 b=0(    0hp) E/I/T/H=3/3/0/0 d=2 scr=1000 | OPP: cr=  215 b=4(10000hp) E/I/T/H=4/14/43/0 d=4 scr=1800
```

- **vs `carbon_med`** (seed=12103, map=alpine_village, size=256x256, swapped=false, dur=847s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("157s"), opp_fac=Some("175s"), my_scrap=1400 vs opp=4000, my_derr=4/9736cr vs opp=5/10722cr)
```text
t=  60s | ME: cr= 1360 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 4005 b=2( 4000hp) E/I/T/H=4/5/0/0 d=3 scr=   0 | OPP: cr= 3138 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=  325 b=4( 9900hp) E/I/T/H=3/10/1/0 d=3 scr=   0 | OPP: cr=   86 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  325 b=4(10000hp) E/I/T/H=3/10/7/0 d=4 scr=   0 | OPP: cr=  296 b=4(10000hp) E/I/T/H=6/11/7/0 d=2 scr=   0
t= 450s | ME: cr=  309 b=4(10000hp) E/I/T/H=3/13/2/0 d=3 scr=1400 | OPP: cr=  616 b=4(10000hp) E/I/T/H=6/15/10/0 d=3 scr=1200
t= 600s | ME: cr=  469 b=4(10000hp) E/I/T/H=2/8/1/0 d=3 scr=1400 | OPP: cr=  190 b=4(10000hp) E/I/T/H=5/16/15/0 d=3 scr=3400
t= 847s | ME: cr=  268 b=0(    0hp) E/I/T/H=1/0/0/0 d=2 scr=1400 | OPP: cr=  704 b=4(10000hp) E/I/T/H=6/20/35/0 d=4 scr=4000
```

### `carbon_med`

- **vs `neon_high`** (seed=12119, map=urban_desert, size=192x192, swapped=false, dur=692s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("156s"), opp_fac=Some("173s"), my_scrap=200 vs opp=800, my_derr=3/6158cr vs opp=4/10092cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3355 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3466 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  315 b=4(10000hp) E/I/T/H=4/7/1/0 d=3 scr=   0 | OPP: cr=  586 b=4(10000hp) E/I/T/H=4/5/0/0 d=3 scr=   0
t= 300s | ME: cr=  375 b=4(10000hp) E/I/T/H=4/12/4/0 d=2 scr= 200 | OPP: cr=  547 b=4(10000hp) E/I/T/H=4/12/5/0 d=4 scr= 200
t= 450s | ME: cr=   55 b=4(10000hp) E/I/T/H=3/3/0/0 d=2 scr= 200 | OPP: cr=  390 b=4(10000hp) E/I/T/H=5/14/18/0 d=4 scr= 800
t= 600s | ME: cr=   91 b=4(10000hp) E/I/T/H=2/2/0/0 d=2 scr= 200 | OPP: cr=  535 b=4(10000hp) E/I/T/H=5/14/30/0 d=4 scr= 800
t= 692s | ME: cr=  319 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr= 200 | OPP: cr=  440 b=4(10000hp) E/I/T/H=5/14/38/0 d=4 scr= 800
```

- **vs `neon_high`** (seed=12119, map=urban_desert, size=192x192, swapped=true, dur=660s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("179s"), opp_fac=Some("172s"), my_scrap=400 vs opp=400, my_derr=3/5790cr vs opp=4/9568cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3044 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3485 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  275 b=4( 8769hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  365 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  479 b=4(10000hp) E/I/T/H=2/9/2/0 d=2 scr= 400 | OPP: cr=  507 b=4(10000hp) E/I/T/H=4/14/9/0 d=4 scr=   0
t= 450s | ME: cr=  339 b=4(10000hp) E/I/T/H=2/5/0/0 d=2 scr= 400 | OPP: cr=  299 b=4(10000hp) E/I/T/H=4/14/21/0 d=4 scr= 400
t= 600s | ME: cr=   55 b=4(10000hp) E/I/T/H=0/4/0/0 d=2 scr= 400 | OPP: cr=  172 b=4(10000hp) E/I/T/H=4/14/33/0 d=4 scr= 400
t= 659s | ME: cr=  385 b=0(    0hp) E/I/T/H=0/1/0/0 d=2 scr= 400 | OPP: cr=  464 b=4(10000hp) E/I/T/H=4/14/38/0 d=4 scr= 400
```

### `exp_ambush`

- **vs `neon_high`** (seed=12147, map=farmland, size=256x256, swapped=false, dur=1456s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("179s"), opp_fac=Some("174s"), my_scrap=4000 vs opp=2400, my_derr=3/14558cr vs opp=4/19840cr)
```text
t=  60s | ME: cr= 1240 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3419 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3415 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  161 b=4( 9934hp) E/I/T/H=4/8/0/0 d=3 scr=   0 | OPP: cr=  775 b=4(10000hp) E/I/T/H=4/8/0/0 d=3 scr=   0
t= 300s | ME: cr=  121 b=4(10000hp) E/I/T/H=6/16/8/0 d=3 scr=   0 | OPP: cr=  135 b=4(10000hp) E/I/T/H=4/14/8/0 d=3 scr=   0
t= 450s | ME: cr=  221 b=4(10000hp) E/I/T/H=2/15/11/0 d=3 scr= 200 | OPP: cr=  739 b=4(10000hp) E/I/T/H=3/14/12/0 d=3 scr= 400
t= 600s | ME: cr=  295 b=4(10000hp) E/I/T/H=2/16/6/0 d=3 scr=2000 | OPP: cr=  102 b=4(10000hp) E/I/T/H=3/13/14/0 d=3 scr= 600
t= 900s | ME: cr=  494 b=4(10000hp) E/I/T/H=1/8/2/0 d=2 scr=3600 | OPP: cr=  600 b=4(10000hp) E/I/T/H=4/14/27/0 d=4 scr=1800
t=1455s | ME: cr=  477 b=0(    0hp) E/I/T/H=0/3/0/0 d=2 scr=4000 | OPP: cr=  302 b=4(10000hp) E/I/T/H=4/14/62/0 d=4 scr=2400
```

- **vs `neon_high`** (seed=12147, map=farmland, size=256x256, swapped=true, dur=1373s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("177s"), opp_fac=Some("173s"), my_scrap=3000 vs opp=3000, my_derr=3/13798cr vs opp=4/18616cr)
```text
t=  60s | ME: cr= 1240 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3330 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3460 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=   22 b=4(10000hp) E/I/T/H=4/7/0/0 d=3 scr=   0 | OPP: cr=   20 b=4(10000hp) E/I/T/H=4/8/0/0 d=3 scr=   0
t= 300s | ME: cr=  382 b=4(10000hp) E/I/T/H=6/15/7/0 d=3 scr=   0 | OPP: cr=  180 b=4(10000hp) E/I/T/H=4/14/8/0 d=3 scr=   0
t= 450s | ME: cr=  103 b=4(10000hp) E/I/T/H=6/14/4/0 d=3 scr= 400 | OPP: cr=  116 b=4(10000hp) E/I/T/H=3/10/13/0 d=3 scr=   0
t= 600s | ME: cr=  561 b=4(10000hp) E/I/T/H=5/12/5/0 d=3 scr=1000 | OPP: cr=  165 b=4(10000hp) E/I/T/H=3/13/7/0 d=3 scr=1000
t= 900s | ME: cr=   89 b=4(10000hp) E/I/T/H=1/8/1/0 d=2 scr=2400 | OPP: cr=  705 b=4(10000hp) E/I/T/H=5/14/25/0 d=4 scr=2800
t=1373s | ME: cr=  581 b=0(    0hp) E/I/T/H=0/4/0/0 d=2 scr=3000 | OPP: cr=  321 b=4(10000hp) E/I/T/H=3/14/63/0 d=4 scr=3000
```

### `hof_r18_opus`

- **vs `neon_high`** (seed=12147, map=farmland, size=256x256, swapped=false, dur=1048s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("184s"), opp_fac=Some("174s"), my_scrap=600 vs opp=5600, my_derr=3/10078cr vs opp=4/14528cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3179 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3415 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=   41 b=4( 8818hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  775 b=4(10000hp) E/I/T/H=4/8/0/0 d=3 scr=   0
t= 300s | ME: cr=  401 b=4(10000hp) E/I/T/H=6/14/6/0 d=3 scr=   0 | OPP: cr=  135 b=4(10000hp) E/I/T/H=4/14/8/0 d=3 scr=   0
t= 450s | ME: cr=   40 b=4(10000hp) E/I/T/H=4/13/3/0 d=3 scr= 400 | OPP: cr=  855 b=4(10000hp) E/I/T/H=6/14/11/0 d=3 scr= 600
t= 600s | ME: cr=  449 b=4(10000hp) E/I/T/H=4/13/6/0 d=2 scr= 600 | OPP: cr=  585 b=4(10000hp) E/I/T/H=4/14/22/0 d=4 scr=2600
t= 900s | ME: cr=  529 b=4(10000hp) E/I/T/H=8/13/24/0 d=2 scr= 600 | OPP: cr=  185 b=4(10000hp) E/I/T/H=4/14/48/0 d=4 scr=2600
t=1047s | ME: cr=  847 b=0(    0hp) E/I/T/H=0/0/1/0 d=2 scr= 600 | OPP: cr=  981 b=4(10000hp) E/I/T/H=6/14/22/0 d=4 scr=5600
```

- **vs `neon_high`** (seed=12147, map=farmland, size=256x256, swapped=true, dur=1161s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("182s"), opp_fac=Some("173s"), my_scrap=1200 vs opp=2600, my_derr=3/11366cr vs opp=4/15960cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3090 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3460 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  542 b=4( 9346hp) E/I/T/H=4/7/0/0 d=3 scr=   0 | OPP: cr=   20 b=4(10000hp) E/I/T/H=4/8/0/0 d=3 scr=   0
t= 300s | ME: cr=  662 b=4(10000hp) E/I/T/H=6/10/6/0 d=3 scr=   0 | OPP: cr=  180 b=4(10000hp) E/I/T/H=4/14/8/0 d=3 scr=   0
t= 450s | ME: cr=  589 b=4(10000hp) E/I/T/H=1/9/6/0 d=3 scr= 600 | OPP: cr=  298 b=4(10000hp) E/I/T/H=4/14/12/0 d=3 scr= 400
t= 600s | ME: cr=  381 b=4(10000hp) E/I/T/H=2/10/1/0 d=3 scr=1000 | OPP: cr=  360 b=4(10000hp) E/I/T/H=3/14/20/0 d=3 scr=1000
t= 900s | ME: cr=  304 b=4(10000hp) E/I/T/H=2/7/4/0 d=2 scr=1200 | OPP: cr=  374 b=4(10000hp) E/I/T/H=4/14/41/0 d=4 scr=1400
t=1161s | ME: cr=  339 b=0(    0hp) E/I/T/H=0/1/0/0 d=2 scr=1200 | OPP: cr=  235 b=4(10000hp) E/I/T/H=5/14/61/0 d=4 scr=2600
```

### `exp_flanker`

- **vs `neon_high`** (seed=12147, map=farmland, size=256x256, swapped=true, dur=1236s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("177s"), opp_fac=Some("173s"), my_scrap=2800 vs opp=3000, my_derr=3/12218cr vs opp=4/16884cr)
```text
t=  60s | ME: cr= 1240 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3330 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3460 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=   22 b=4(10000hp) E/I/T/H=4/7/0/0 d=3 scr=   0 | OPP: cr=   20 b=4(10000hp) E/I/T/H=4/8/0/0 d=3 scr=   0
t= 300s | ME: cr=  462 b=4(10000hp) E/I/T/H=6/12/8/0 d=3 scr=   0 | OPP: cr=  180 b=4(10000hp) E/I/T/H=4/14/8/0 d=3 scr=   0
t= 450s | ME: cr=  593 b=4(10000hp) E/I/T/H=2/12/9/0 d=3 scr=1200 | OPP: cr=  492 b=4(10000hp) E/I/T/H=4/13/11/0 d=3 scr= 600
t= 600s | ME: cr=  187 b=4(10000hp) E/I/T/H=2/11/6/0 d=3 scr=1800 | OPP: cr=  291 b=4(10000hp) E/I/T/H=4/14/17/0 d=3 scr=2400
t= 900s | ME: cr=  393 b=4(10000hp) E/I/T/H=1/4/1/0 d=2 scr=2800 | OPP: cr=  390 b=4(10000hp) E/I/T/H=4/14/37/0 d=4 scr=2800
t=1235s | ME: cr=  464 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=2800 | OPP: cr=  488 b=4(10000hp) E/I/T/H=4/14/63/0 d=4 scr=3000
```

- **vs `carbon_med`** (seed=12103, map=alpine_village, size=256x256, swapped=false, dur=1388s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("159s"), opp_fac=Some("174s"), my_scrap=3000 vs opp=3600, my_derr=5/14990cr vs opp=7/19278cr)
```text
t=  60s | ME: cr= 1240 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3631 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3418 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  151 b=4(10000hp) E/I/T/H=4/11/1/0 d=3 scr=   0 | OPP: cr=  138 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  349 b=4(10000hp) E/I/T/H=6/10/11/0 d=3 scr=   0 | OPP: cr=  220 b=4(10000hp) E/I/T/H=5/12/8/0 d=3 scr=   0
t= 450s | ME: cr=  250 b=4(10000hp) E/I/T/H=5/7/24/0 d=3 scr=   0 | OPP: cr=  739 b=4(10000hp) E/I/T/H=6/15/19/0 d=3 scr=   0
t= 600s | ME: cr=  256 b=4(10000hp) E/I/T/H=4/10/9/0 d=3 scr= 800 | OPP: cr=  296 b=4(10000hp) E/I/T/H=6/18/14/0 d=3 scr=1000
t= 900s | ME: cr=  429 b=4(10000hp) E/I/T/H=2/9/3/0 d=2 scr=1600 | OPP: cr=  806 b=4(10000hp) E/I/T/H=6/20/31/0 d=4 scr=1800
t=1388s | ME: cr=  423 b=0(    0hp) E/I/T/H=1/0/0/0 d=1 scr=3000 | OPP: cr=  598 b=4(10000hp) E/I/T/H=6/20/44/0 d=5 scr=3600
```

### `opus_med`

- **vs `neon_high`** (seed=12147, map=farmland, size=256x256, swapped=false, dur=1459s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("184s"), opp_fac=Some("174s"), my_scrap=2000 vs opp=2800, my_derr=3/15422cr vs opp=4/19072cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3179 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3415 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=   41 b=4( 8818hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  775 b=4(10000hp) E/I/T/H=4/8/0/0 d=3 scr=   0
t= 300s | ME: cr=   41 b=4(10000hp) E/I/T/H=4/14/6/0 d=3 scr=   0 | OPP: cr=  135 b=4(10000hp) E/I/T/H=4/14/8/0 d=3 scr=   0
t= 450s | ME: cr=  381 b=4(10000hp) E/I/T/H=1/13/4/0 d=3 scr=   0 | OPP: cr=  215 b=4(10000hp) E/I/T/H=2/11/10/0 d=3 scr= 600
t= 600s | ME: cr=  156 b=4(10000hp) E/I/T/H=2/15/11/0 d=3 scr=1600 | OPP: cr=  304 b=4(10000hp) E/I/T/H=1/14/11/0 d=3 scr=1200
t= 900s | ME: cr=  380 b=4(10000hp) E/I/T/H=2/7/6/0 d=3 scr=1600 | OPP: cr=  380 b=4(10000hp) E/I/T/H=2/14/29/0 d=3 scr=1600
t=1459s | ME: cr=  463 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=2000 | OPP: cr=  658 b=4(10000hp) E/I/T/H=4/14/63/0 d=4 scr=2800
```

- **vs `neon_high`** (seed=12147, map=farmland, size=256x256, swapped=true, dur=1278s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("182s"), opp_fac=Some("173s"), my_scrap=1000 vs opp=1200, my_derr=3/12558cr vs opp=4/17552cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3090 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3460 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  542 b=4( 9385hp) E/I/T/H=4/7/0/0 d=3 scr=   0 | OPP: cr=   20 b=4(10000hp) E/I/T/H=4/8/0/0 d=3 scr=   0
t= 300s | ME: cr=  462 b=4(10000hp) E/I/T/H=4/14/6/0 d=3 scr=   0 | OPP: cr=  340 b=4(10000hp) E/I/T/H=4/14/8/0 d=3 scr=   0
t= 450s | ME: cr=  222 b=4(10000hp) E/I/T/H=4/14/5/0 d=3 scr= 200 | OPP: cr=  421 b=4(10000hp) E/I/T/H=2/12/12/0 d=3 scr=   0
t= 600s | ME: cr=  344 b=4(10000hp) E/I/T/H=2/17/5/0 d=3 scr= 600 | OPP: cr=   80 b=4(10000hp) E/I/T/H=2/14/15/0 d=3 scr= 200
t= 900s | ME: cr=  191 b=4(10000hp) E/I/T/H=1/6/3/0 d=2 scr=1000 | OPP: cr=  111 b=4(10000hp) E/I/T/H=5/14/34/0 d=4 scr=1200
t=1277s | ME: cr=  408 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1000 | OPP: cr=  402 b=4(10000hp) E/I/T/H=5/14/65/0 d=4 scr=1200
```

### `neon_high`

- **vs `carbon_med`** (seed=12103, map=alpine_village, size=256x256, swapped=false, dur=1044s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("182s"), opp_fac=Some("178s"), my_scrap=600 vs opp=4000, my_derr=3/9574cr vs opp=6/15556cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3503 b=2( 4000hp) E/I/T/H=4/5/0/0 d=3 scr=   0 | OPP: cr= 3138 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=   63 b=4( 8263hp) E/I/T/H=3/2/0/0 d=3 scr=   0 | OPP: cr=  711 b=4( 9585hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  123 b=4(10000hp) E/I/T/H=2/13/6/0 d=3 scr=   0 | OPP: cr=  631 b=4(10000hp) E/I/T/H=4/12/8/0 d=3 scr=   0
t= 450s | ME: cr=  547 b=4(10000hp) E/I/T/H=4/11/6/0 d=2 scr= 400 | OPP: cr=  223 b=4(10000hp) E/I/T/H=4/13/13/0 d=4 scr= 400
t= 600s | ME: cr=  446 b=4(10000hp) E/I/T/H=4/7/7/0 d=2 scr= 400 | OPP: cr=  622 b=4(10000hp) E/I/T/H=5/15/21/0 d=4 scr=1000
t= 900s | ME: cr=  108 b=4(10000hp) E/I/T/H=2/7/2/0 d=2 scr= 600 | OPP: cr=  351 b=4(10000hp) E/I/T/H=6/18/28/0 d=4 scr=3800
t=1043s | ME: cr=  382 b=0(    0hp) E/I/T/H=1/1/0/0 d=0 scr= 600 | OPP: cr=  630 b=4(10000hp) E/I/T/H=6/20/40/0 d=6 scr=4000
```

- **vs `carbon_med`** (seed=12147, map=farmland, size=256x256, swapped=true, dur=986s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("173s"), opp_fac=Some("178s"), my_scrap=1400 vs opp=2400, my_derr=3/9738cr vs opp=4/13396cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3460 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3090 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=   20 b=4(10000hp) E/I/T/H=4/8/0/0 d=3 scr=   0 | OPP: cr=   10 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  236 b=4(10000hp) E/I/T/H=4/12/6/0 d=3 scr=   0 | OPP: cr=  383 b=4(10000hp) E/I/T/H=5/12/5/0 d=3 scr= 200
t= 450s | ME: cr=  455 b=4(10000hp) E/I/T/H=2/11/2/0 d=3 scr= 800 | OPP: cr=  694 b=4(10000hp) E/I/T/H=6/16/14/0 d=3 scr=1000
t= 600s | ME: cr=  120 b=4(10000hp) E/I/T/H=2/7/1/0 d=2 scr=1400 | OPP: cr=  465 b=4(10000hp) E/I/T/H=6/18/24/0 d=4 scr=1800
t= 900s | ME: cr=   40 b=4(10000hp) E/I/T/H=0/2/0/0 d=2 scr=1400 | OPP: cr=  375 b=4(10000hp) E/I/T/H=6/19/48/0 d=4 scr=2200
t= 985s | ME: cr=  296 b=0(    0hp) E/I/T/H=1/0/0/0 d=2 scr=1400 | OPP: cr=  894 b=4(10000hp) E/I/T/H=6/19/54/0 d=4 scr=2400
```

### `hof_r19_neon`

- **vs `neon_high`** (seed=12103, map=alpine_village, size=256x256, swapped=false, dur=725s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("175s"), opp_fac=Some("171s"), my_scrap=600 vs opp=1000, my_derr=5/8066cr vs opp=6/9824cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3213 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3184 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=  348 b=4( 9649hp) E/I/T/H=4/5/0/0 d=3 scr=   0 | OPP: cr=  399 b=4( 8167hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  391 b=4(10000hp) E/I/T/H=3/12/8/0 d=3 scr=   0 | OPP: cr=  576 b=4(10000hp) E/I/T/H=4/14/8/0 d=3 scr=   0
t= 450s | ME: cr=  168 b=4(10000hp) E/I/T/H=2/11/1/0 d=3 scr= 200 | OPP: cr=   67 b=4(10000hp) E/I/T/H=4/13/15/0 d=3 scr= 800
t= 600s | ME: cr=  118 b=4(10000hp) E/I/T/H=0/5/0/0 d=2 scr= 600 | OPP: cr=  490 b=4(10000hp) E/I/T/H=4/14/28/0 d=4 scr=1000
t= 725s | ME: cr=  224 b=0(    0hp) E/I/T/H=1/0/0/0 d=2 scr= 600 | OPP: cr=  471 b=4(10000hp) E/I/T/H=4/14/38/0 d=4 scr=1000
```

- **vs `neon_high`** (seed=12103, map=alpine_village, size=256x256, swapped=true, dur=1170s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("172s"), opp_fac=Some("174s"), my_scrap=600 vs opp=1400, my_derr=5/11162cr vs opp=6/17384cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3184 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3213 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=  319 b=4( 8085hp) E/I/T/H=4/5/0/0 d=3 scr=   0 | OPP: cr=  428 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  208 b=4(10000hp) E/I/T/H=4/11/8/0 d=3 scr=   0 | OPP: cr=  299 b=4(10000hp) E/I/T/H=4/14/9/0 d=3 scr=   0
t= 450s | ME: cr=  262 b=4(10000hp) E/I/T/H=2/9/8/0 d=2 scr= 200 | OPP: cr=  265 b=4(10000hp) E/I/T/H=6/14/11/0 d=4 scr= 600
t= 600s | ME: cr=  234 b=4(10000hp) E/I/T/H=2/8/1/0 d=2 scr= 600 | OPP: cr=  670 b=4(10000hp) E/I/T/H=5/14/14/0 d=4 scr=1000
t= 900s | ME: cr=  134 b=4(10000hp) E/I/T/H=0/5/0/0 d=2 scr= 600 | OPP: cr=  217 b=4(10000hp) E/I/T/H=6/14/41/0 d=4 scr=1400
t=1169s | ME: cr=  323 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr= 600 | OPP: cr=  409 b=4(10000hp) E/I/T/H=6/14/65/0 d=4 scr=1400
```

### `sonnet_high`

- **vs `neon_high`** (seed=12103, map=alpine_village, size=256x256, swapped=false, dur=1360s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("192s"), opp_fac=Some("172s"), my_scrap=1800 vs opp=1800, my_derr=5/14982cr vs opp=6/18128cr)
```text
t=  60s | ME: cr=  920 b=2( 4000hp) E/I/T/H=6/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2995 b=2( 4000hp) E/I/T/H=6/6/0/0 d=2 scr=   0 | OPP: cr= 3281 b=2( 4000hp) E/I/T/H=3/5/0/0 d=3 scr=   0
t= 180s | ME: cr=  569 b=4( 6638hp) E/I/T/H=6/6/0/0 d=3 scr=   0 | OPP: cr=  631 b=4( 9365hp) E/I/T/H=4/5/0/0 d=3 scr=   0
t= 300s | ME: cr=  569 b=4(10000hp) E/I/T/H=6/18/6/0 d=3 scr=   0 | OPP: cr=  643 b=4(10000hp) E/I/T/H=4/14/7/0 d=3 scr=   0
t= 450s | ME: cr=  466 b=4(10000hp) E/I/T/H=6/17/13/0 d=3 scr= 200 | OPP: cr=  231 b=4(10000hp) E/I/T/H=4/9/13/0 d=3 scr=   0
t= 600s | ME: cr=  306 b=4(10000hp) E/I/T/H=4/18/5/0 d=3 scr=1200 | OPP: cr=  371 b=4(10000hp) E/I/T/H=4/14/18/0 d=3 scr=1000
t= 900s | ME: cr=  325 b=4(10000hp) E/I/T/H=4/18/6/0 d=3 scr=1600 | OPP: cr=  601 b=4(10000hp) E/I/T/H=3/14/36/0 d=3 scr=1600
t=1360s | ME: cr=  333 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1800 | OPP: cr= 1473 b=4(10000hp) E/I/T/H=5/14/61/0 d=4 scr=1800
```

- **vs `neon_high`** (seed=12103, map=alpine_village, size=256x256, swapped=true, dur=1351s, my_score=0.0%, my_bldg_hp=0 vs opp=9999, my_fac=Some("174s"), opp_fac=Some("170s"), my_scrap=2000 vs opp=2400, my_derr=3/14802cr vs opp=4/17260cr)
```text
t=  60s | ME: cr=  920 b=2( 4000hp) E/I/T/H=6/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3116 b=2( 4000hp) E/I/T/H=6/5/0/0 d=3 scr=   0 | OPP: cr= 3525 b=2( 3000hp) E/I/T/H=4/5/0/0 d=3 scr=   0
t= 180s | ME: cr=  556 b=4( 9306hp) E/I/T/H=6/6/0/0 d=3 scr=   0 | OPP: cr=  350 b=4( 9653hp) E/I/T/H=4/4/0/0 d=3 scr=   0
t= 300s | ME: cr=  636 b=4(10000hp) E/I/T/H=6/18/6/0 d=3 scr=   0 | OPP: cr=  119 b=4( 9999hp) E/I/T/H=3/14/6/0 d=3 scr=   0
t= 450s | ME: cr=  356 b=4(10000hp) E/I/T/H=6/14/6/0 d=3 scr= 200 | OPP: cr=  121 b=4( 9999hp) E/I/T/H=4/10/15/0 d=3 scr= 400
t= 600s | ME: cr=  301 b=4(10000hp) E/I/T/H=4/10/3/0 d=3 scr= 800 | OPP: cr=  407 b=4( 9999hp) E/I/T/H=1/14/23/0 d=3 scr=1200
t= 900s | ME: cr=  250 b=4(10000hp) E/I/T/H=4/7/2/0 d=3 scr=1600 | OPP: cr=  304 b=4( 9999hp) E/I/T/H=3/14/36/0 d=3 scr=1600
t=1350s | ME: cr=  337 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=2000 | OPP: cr=  691 b=4( 9999hp) E/I/T/H=5/14/60/0 d=4 scr=2400
```

