# Competitive Model League — Round 13 (`mode=2v2`, `suite=round:14`)

## Standings (Anchored at `hof_r12_carbon = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `hof_r12_carbon` | **1900.0** | 72.7% | 18-2-20 | 55.7 / 80.0 | 0 | 177.1s | 3265 cr | 4.0 / 12380 cr | 96.4 |
| **#2** | `carbon_med` | **1853.8** | 66.0% | 13-2-25 | 56.8 / 80.0 | 0 | 180.2s | 3145 cr | 4.1 / 12704 cr | 104.6 |
| **#3** | `opus_med` | **1785.9** | 55.6% | 5-1-34 | 31.0 / 80.0 | 0 | 178.7s | 4640 cr | 4.0 / 13324 cr | 97.6 |
| **#4** | `hof_r11_opus` | **1730.2** | 46.8% | 5-5-30 | 35.5 / 80.0 | 0 | 198.4s | 3160 cr | 4.1 / 12984 cr | 118.1 |
| **#5** | `neon_high` | **1619.3** | 30.0% | 2-15-23 | 61.2 / 80.0 | 0 | 204.2s | 2290 cr | 4.0 / 11370 cr | 131.9 |
| **#6** | `sonnet_high` | **1612.5** | 28.8% | 4-22-14 | 40.6 / 80.0 | 0 | 197.1s | 2305 cr | 3.8 / 11426 cr | 131.5 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `hof_r12_carbon` | `carbon_med` | `opus_med` | `hof_r11_opus` | `neon_high` | `sonnet_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_r12_carbon` | — | 59.7% | 62.4% | 69.5% | 72.0% | 100.0% |
| `carbon_med` | 40.3% | — | 53.6% | 59.7% | 83.7% | 92.7% |
| `opus_med` | 37.6% | 46.4% | — | 54.2% | 70.3% | 69.4% |
| `hof_r11_opus` | 30.5% | 40.3% | 45.8% | — | 61.0% | 56.6% |
| `neon_high` | 28.0% | 16.3% | 29.7% | 39.0% | — | 37.1% |
| `sonnet_high` | 0.0% | 7.3% | 30.6% | 43.4% | 62.9% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `hof_r12_carbon`

- **vs `carbon_med`** (seed=11403, map=farmland, size=256x256, swapped=true, dur=1034s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("180s"), opp_fac=Some("174s"), my_scrap=800 vs opp=3800, my_derr=3/11266cr vs opp=5/13138cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1391 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 120s | ME: cr= 3026 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3414 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  722 b=4( 9895hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  134 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  242 b=4(10000hp) E/I/T/H=4/10/8/0 d=3 scr=   0 | OPP: cr=  454 b=4(10000hp) E/I/T/H=4/10/10/0 d=3 scr=   0
t= 450s | ME: cr=  362 b=4(10000hp) E/I/T/H=6/16/20/0 d=3 scr=   0 | OPP: cr=  134 b=4(10000hp) E/I/T/H=4/23/18/0 d=3 scr=   0
t= 600s | ME: cr=  362 b=4(10000hp) E/I/T/H=6/16/30/0 d=3 scr=   0 | OPP: cr=  414 b=4(10000hp) E/I/T/H=6/28/30/0 d=3 scr=   0
t= 900s | ME: cr=  586 b=4(10000hp) E/I/T/H=5/8/5/0 d=3 scr= 600 | OPP: cr=  786 b=4(10000hp) E/I/T/H=6/26/22/0 d=3 scr=2600
t=1033s | ME: cr= 1035 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr= 800 | OPP: cr=  362 b=4(10000hp) E/I/T/H=9/28/31/0 d=5 scr=3800
```

- **vs `hof_r11_opus`** (seed=11483, map=farmland, size=320x320, swapped=true, dur=1032s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("166s"), opp_fac=Some("192s"), my_scrap=3000 vs opp=2400, my_derr=4/15856cr vs opp=4/15544cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr=  960 b=2( 4000hp) E/I/T/H=4/8/0/0 d=0 scr=   0
t= 120s | ME: cr= 3126 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 2925 b=2( 4000hp) E/I/T/H=4/8/0/0 d=2 scr=   0
t= 180s | ME: cr=  457 b=4(10000hp) E/I/T/H=4/7/1/0 d=4 scr=   0 | OPP: cr= 3065 b=3( 4879hp) E/I/T/H=4/8/0/0 d=4 scr=   0
t= 300s | ME: cr=  337 b=4(10000hp) E/I/T/H=4/10/10/0 d=4 scr=   0 | OPP: cr=  345 b=4(10000hp) E/I/T/H=6/16/8/0 d=4 scr=   0
t= 450s | ME: cr=  257 b=4(10000hp) E/I/T/H=6/16/22/0 d=4 scr=   0 | OPP: cr=  145 b=4(10000hp) E/I/T/H=6/16/22/0 d=4 scr=   0
t= 600s | ME: cr=  746 b=4(10000hp) E/I/T/H=7/15/24/0 d=4 scr=1600 | OPP: cr=  425 b=4(10000hp) E/I/T/H=8/14/18/0 d=4 scr= 200
t= 900s | ME: cr=  318 b=4(10000hp) E/I/T/H=3/6/3/0 d=4 scr=2800 | OPP: cr=  725 b=4(10000hp) E/I/T/H=3/15/23/0 d=4 scr=2200
t=1032s | ME: cr=  799 b=0(    0hp) E/I/T/H=1/0/0/0 d=4 scr=3000 | OPP: cr=  331 b=4(10000hp) E/I/T/H=7/7/22/0 d=4 scr=2400
```

### `carbon_med`

- **vs `hof_r12_carbon`** (seed=11403, map=farmland, size=256x256, swapped=false, dur=990s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("174s"), opp_fac=Some("179s"), my_scrap=400 vs opp=2400, my_derr=3/11542cr vs opp=3/11394cr)
```text
t=  60s | ME: cr= 1396 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3416 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3081 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=  136 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  788 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  456 b=4(10000hp) E/I/T/H=4/10/10/0 d=3 scr=   0 | OPP: cr=  308 b=4(10000hp) E/I/T/H=4/10/8/0 d=3 scr=   0
t= 450s | ME: cr=  136 b=4(10000hp) E/I/T/H=4/24/18/0 d=3 scr=   0 | OPP: cr=  428 b=4(10000hp) E/I/T/H=6/16/20/0 d=3 scr=   0
t= 600s | ME: cr=  416 b=4(10000hp) E/I/T/H=6/28/30/0 d=3 scr=   0 | OPP: cr=  427 b=4(10000hp) E/I/T/H=6/16/32/0 d=3 scr=   0
t= 900s | ME: cr=  288 b=4(10000hp) E/I/T/H=4/5/2/0 d=3 scr= 400 | OPP: cr=  328 b=4(10000hp) E/I/T/H=5/10/15/0 d=3 scr= 600
t= 990s | ME: cr=  615 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr= 400 | OPP: cr=  331 b=4(10000hp) E/I/T/H=7/13/20/0 d=3 scr=2400
```

- **vs `hof_r12_carbon`** (seed=11447, map=urban_desert, size=256x256, swapped=false, dur=1008s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("180s"), opp_fac=Some("166s"), my_scrap=1000 vs opp=3000, my_derr=4/14852cr vs opp=5/15706cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3095 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3446 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  342 b=4( 9141hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  466 b=4(10000hp) E/I/T/H=5/6/1/0 d=3 scr=   0
t= 300s | ME: cr=  355 b=4(10000hp) E/I/T/H=6/10/10/0 d=4 scr=   0 | OPP: cr=  512 b=4(10000hp) E/I/T/H=6/10/10/0 d=4 scr=   0
t= 450s | ME: cr=  395 b=4(10000hp) E/I/T/H=6/27/20/0 d=4 scr=   0 | OPP: cr=  632 b=4(10000hp) E/I/T/H=6/16/23/0 d=4 scr=   0
t= 600s | ME: cr=  515 b=4(10000hp) E/I/T/H=6/27/33/0 d=4 scr=   0 | OPP: cr=  432 b=4(10000hp) E/I/T/H=6/16/36/0 d=4 scr=   0
t= 900s | ME: cr=  587 b=4(10000hp) E/I/T/H=2/4/4/0 d=4 scr= 600 | OPP: cr=  307 b=4(10000hp) E/I/T/H=6/10/29/0 d=4 scr=2800
t=1007s | ME: cr=  203 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr=1000 | OPP: cr=  623 b=4(10000hp) E/I/T/H=6/13/37/0 d=5 scr=3000
```

### `opus_med`

- **vs `hof_r12_carbon`** (seed=11419, map=alpine_village, size=192x192, swapped=true, dur=1080s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("187s"), opp_fac=Some("177s"), my_scrap=400 vs opp=4200, my_derr=2/8468cr vs opp=2/8456cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2953 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3019 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=  233 b=4( 6205hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 2499 b=3( 7000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  273 b=4(10000hp) E/I/T/H=6/15/5/0 d=2 scr=   0 | OPP: cr=  539 b=4(10000hp) E/I/T/H=4/10/7/0 d=2 scr=   0
t= 450s | ME: cr=  393 b=4(10000hp) E/I/T/H=6/16/15/0 d=2 scr=   0 | OPP: cr=  259 b=4(10000hp) E/I/T/H=4/16/16/0 d=2 scr=   0
t= 600s | ME: cr=  193 b=4(10000hp) E/I/T/H=6/16/25/0 d=2 scr=   0 | OPP: cr=  259 b=4(10000hp) E/I/T/H=6/16/25/0 d=2 scr=   0
t= 900s | ME: cr=  467 b=4(10000hp) E/I/T/H=1/13/3/0 d=2 scr= 400 | OPP: cr=  306 b=4(10000hp) E/I/T/H=5/11/20/0 d=2 scr=2800
t=1079s | ME: cr=  342 b=0(    0hp) E/I/T/H=1/0/0/0 d=2 scr= 400 | OPP: cr=  495 b=4(10000hp) E/I/T/H=6/15/25/0 d=2 scr=4200
```

- **vs `hof_r12_carbon`** (seed=11403, map=farmland, size=256x256, swapped=false, dur=1080s, my_score=22.6%, my_bldg_hp=8000 vs opp=10000, my_fac=Some("169s"), opp_fac=Some("178s"), my_scrap=2600 vs opp=3600, my_derr=4/12684cr vs opp=5/13122cr)
```text
t=  60s | ME: cr= 1372 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2939 b=2( 4000hp) E/I/T/H=3/5/0/0 d=2 scr=   0 | OPP: cr= 3079 b=2( 4000hp) E/I/T/H=4/5/0/0 d=2 scr=   0
t= 180s | ME: cr=  210 b=4( 9326hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  711 b=4( 9325hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  650 b=4(10000hp) E/I/T/H=6/16/7/0 d=3 scr=   0 | OPP: cr=  231 b=4(10000hp) E/I/T/H=4/10/8/0 d=3 scr=   0
t= 450s | ME: cr=  650 b=4(10000hp) E/I/T/H=6/16/19/0 d=3 scr=   0 | OPP: cr=  351 b=4(10000hp) E/I/T/H=6/16/20/0 d=3 scr=   0
t= 600s | ME: cr=  650 b=4(10000hp) E/I/T/H=6/16/31/0 d=3 scr=   0 | OPP: cr=  351 b=4(10000hp) E/I/T/H=6/16/31/0 d=3 scr=   0
t= 900s | ME: cr=  265 b=4(10000hp) E/I/T/H=1/15/5/0 d=3 scr=2400 | OPP: cr=  351 b=4(10000hp) E/I/T/H=8/14/20/0 d=3 scr=3000
t=1080s | ME: cr=  248 b=3( 8000hp) E/I/T/H=0/0/0/0 d=2 scr=2600 | OPP: cr=  435 b=4(10000hp) E/I/T/H=6/11/28/0 d=4 scr=3600
```

### `hof_r11_opus`

- **vs `carbon_med`** (seed=11419, map=alpine_village, size=192x192, swapped=false, dur=863s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("208s"), opp_fac=Some("198s"), my_scrap=1200 vs opp=2800, my_derr=2/6568cr vs opp=3/6918cr)
```text
t=  60s | ME: cr=  800 b=2( 4000hp) E/I/T/H=4/10/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2393 b=2( 4000hp) E/I/T/H=4/10/0/0 d=1 scr=   0 | OPP: cr= 2873 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr= 4310 b=2( 4000hp) E/I/T/H=4/10/0/0 d=2 scr=   0 | OPP: cr=  153 b=4( 5546hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  190 b=4(10000hp) E/I/T/H=6/16/4/0 d=2 scr=   0 | OPP: cr=  793 b=4(10000hp) E/I/T/H=4/10/6/0 d=2 scr=   0
t= 450s | ME: cr=  390 b=4(10000hp) E/I/T/H=6/16/16/0 d=2 scr=   0 | OPP: cr=  673 b=4(10000hp) E/I/T/H=4/14/16/0 d=2 scr=   0
t= 600s | ME: cr=  293 b=4(10000hp) E/I/T/H=2/11/5/0 d=2 scr= 400 | OPP: cr=   86 b=4(10000hp) E/I/T/H=6/5/20/0 d=2 scr=1000
t= 863s | ME: cr=  900 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr=1200 | OPP: cr=  522 b=4(10000hp) E/I/T/H=7/17/29/0 d=3 scr=2800
```

- **vs `hof_r12_carbon`** (seed=11403, map=farmland, size=256x256, swapped=false, dur=849s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("182s"), opp_fac=Some("179s"), my_scrap=1400 vs opp=2800, my_derr=3/9290cr vs opp=4/10132cr)
```text
t=  60s | ME: cr=  960 b=2( 4000hp) E/I/T/H=4/8/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2517 b=2( 4000hp) E/I/T/H=4/10/0/0 d=2 scr=   0 | OPP: cr= 2984 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr= 2193 b=3( 6590hp) E/I/T/H=4/11/0/0 d=3 scr=   0 | OPP: cr=  694 b=4( 9528hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  433 b=4(10000hp) E/I/T/H=6/16/6/0 d=3 scr=   0 | OPP: cr=  214 b=4(10000hp) E/I/T/H=4/10/8/0 d=3 scr=   0
t= 450s | ME: cr=  433 b=4(10000hp) E/I/T/H=6/16/18/0 d=3 scr=   0 | OPP: cr=  334 b=4(10000hp) E/I/T/H=6/16/20/0 d=3 scr=   0
t= 600s | ME: cr=  358 b=4(10000hp) E/I/T/H=2/11/9/0 d=3 scr= 200 | OPP: cr=  444 b=4(10000hp) E/I/T/H=6/10/18/0 d=3 scr=1200
t= 849s | ME: cr=  762 b=0(    0hp) E/I/T/H=0/0/1/0 d=2 scr=1400 | OPP: cr=  694 b=4(10000hp) E/I/T/H=7/16/23/0 d=4 scr=2800
```

### `neon_high`

- **vs `carbon_med`** (seed=11403, map=farmland, size=256x256, swapped=false, dur=975s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("171s"), opp_fac=Some("172s"), my_scrap=1600 vs opp=4200, my_derr=4/11596cr vs opp=5/11574cr)
```text
t=  60s | ME: cr= 1020 b=2( 4000hp) E/I/T/H=5/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2424 b=2( 4000hp) E/I/T/H=5/6/0/0 d=1 scr=   0 | OPP: cr= 3463 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr= 2448 b=3( 7000hp) E/I/T/H=5/7/0/0 d=3 scr=   0 | OPP: cr=  183 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  248 b=4(10000hp) E/I/T/H=5/10/7/0 d=3 scr=   0 | OPP: cr=  503 b=4(10000hp) E/I/T/H=4/10/10/0 d=3 scr=   0
t= 450s | ME: cr=  208 b=4(10000hp) E/I/T/H=5/8/12/0 d=3 scr=   0 | OPP: cr=  149 b=4(10000hp) E/I/T/H=6/20/18/0 d=3 scr= 800
t= 600s | ME: cr=  614 b=4(10000hp) E/I/T/H=6/14/16/0 d=4 scr=1600 | OPP: cr=  326 b=4(10000hp) E/I/T/H=4/13/11/0 d=2 scr= 800
t= 900s | ME: cr=  100 b=4(10000hp) E/I/T/H=1/0/0/0 d=3 scr=1600 | OPP: cr=  937 b=4(10000hp) E/I/T/H=7/8/12/0 d=3 scr=4000
t= 974s | ME: cr=  702 b=0(    0hp) E/I/T/H=0/0/1/0 d=2 scr=1600 | OPP: cr=  175 b=4(10000hp) E/I/T/H=7/21/18/0 d=4 scr=4200
```

- **vs `carbon_med`** (seed=11419, map=alpine_village, size=192x192, swapped=false, dur=790s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("182s"), opp_fac=Some("191s"), my_scrap=1400 vs opp=1600, my_derr=2/6012cr vs opp=2/6104cr)
```text
t=  60s | ME: cr= 1020 b=2( 4000hp) E/I/T/H=5/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2878 b=2( 4000hp) E/I/T/H=5/6/0/0 d=2 scr=   0 | OPP: cr= 3071 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr= 2358 b=3( 6605hp) E/I/T/H=5/6/0/0 d=2 scr=   0 | OPP: cr=  351 b=4( 7310hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  398 b=4(10000hp) E/I/T/H=5/10/6/0 d=2 scr=   0 | OPP: cr=  191 b=4(10000hp) E/I/T/H=4/10/6/0 d=2 scr=   0
t= 450s | ME: cr=  258 b=4(10000hp) E/I/T/H=6/2/15/0 d=2 scr=   0 | OPP: cr=  523 b=4(10000hp) E/I/T/H=4/10/16/0 d=2 scr=   0
t= 600s | ME: cr=  230 b=4(10000hp) E/I/T/H=3/8/4/0 d=2 scr=1200 | OPP: cr=  404 b=4(10000hp) E/I/T/H=6/7/11/0 d=2 scr= 400
t= 789s | ME: cr=  481 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1400 | OPP: cr=   94 b=4(10000hp) E/I/T/H=7/16/18/0 d=2 scr=1600
```

### `sonnet_high`

- **vs `neon_high`** (seed=11419, map=alpine_village, size=192x192, swapped=false, dur=777s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("215s"), opp_fac=Some("255s"), my_scrap=2400 vs opp=800, my_derr=2/5996cr vs opp=2/4976cr)
```text
t=  60s | ME: cr=  760 b=2( 4000hp) E/I/T/H=6/8/0/0 d=0 scr=   0 | OPP: cr= 1020 b=2( 4000hp) E/I/T/H=5/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2705 b=2( 4000hp) E/I/T/H=6/7/0/0 d=2 scr=   0 | OPP: cr= 1900 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 180s | ME: cr= 4065 b=2( 4000hp) E/I/T/H=6/7/0/0 d=2 scr=   0 | OPP: cr= 2159 b=2( 4000hp) E/I/T/H=5/7/0/0 d=0 scr=   0
t= 300s | ME: cr=  145 b=4(10000hp) E/I/T/H=6/9/4/0 d=2 scr=   0 | OPP: cr=  343 b=4(10000hp) E/I/T/H=5/8/0/0 d=2 scr=   0
t= 450s | ME: cr=  345 b=4(10000hp) E/I/T/H=6/9/16/0 d=2 scr=   0 | OPP: cr=  383 b=4(10000hp) E/I/T/H=5/10/10/0 d=2 scr=   0
t= 600s | ME: cr=  516 b=4( 9233hp) E/I/T/H=1/0/5/0 d=2 scr= 600 | OPP: cr=  623 b=4(10000hp) E/I/T/H=6/8/10/0 d=2 scr= 400
t= 776s | ME: cr=  570 b=0(    0hp) E/I/T/H=1/0/2/0 d=2 scr=2400 | OPP: cr=  295 b=4(10000hp) E/I/T/H=6/9/17/0 d=2 scr= 800
```

- **vs `neon_high`** (seed=11483, map=farmland, size=320x320, swapped=true, dur=865s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("176s"), opp_fac=Some("195s"), my_scrap=2600 vs opp=3400, my_derr=4/12444cr vs opp=6/11924cr)
```text
t=  60s | ME: cr=  760 b=2( 4000hp) E/I/T/H=6/8/0/0 d=0 scr=   0 | OPP: cr= 1020 b=2( 4000hp) E/I/T/H=5/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2729 b=2( 4000hp) E/I/T/H=6/8/0/0 d=2 scr=   0 | OPP: cr= 2561 b=2( 4000hp) E/I/T/H=5/5/0/0 d=1 scr=   0
t= 180s | ME: cr=  568 b=4(10000hp) E/I/T/H=6/10/0/0 d=4 scr=   0 | OPP: cr= 2049 b=3( 4258hp) E/I/T/H=5/4/0/0 d=2 scr=   0
t= 300s | ME: cr=  728 b=4(10000hp) E/I/T/H=6/9/10/0 d=4 scr=   0 | OPP: cr=  269 b=4(10000hp) E/I/T/H=5/10/6/0 d=3 scr=   0
t= 450s | ME: cr=  632 b=4(10000hp) E/I/T/H=6/8/20/0 d=4 scr= 600 | OPP: cr=  269 b=4(10000hp) E/I/T/H=5/10/8/0 d=3 scr=   0
t= 600s | ME: cr=  390 b=4(10000hp) E/I/T/H=6/8/9/0 d=4 scr=1400 | OPP: cr=  236 b=4(10000hp) E/I/T/H=3/7/13/0 d=4 scr=   0
t= 865s | ME: cr= 1030 b=0(    0hp) E/I/T/H=0/0/1/0 d=2 scr=2600 | OPP: cr=  907 b=4(10000hp) E/I/T/H=5/10/17/0 d=6 scr=3400
```

