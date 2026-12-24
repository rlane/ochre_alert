# Competitive Model League — Round 11 (`mode=1v1`, `suite=round:12`)

## Standings (Anchored at `hof_r10_sonnet = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `opus_med` | **2160.5** | 82.6% | 28-2-10 | 44.0 / 80.0 | 0 | 212.1s | 2070 cr | 3.8 / 7440 cr | 45.9 |
| **#2** | `sonnet_high` | **1972.8** | 58.2% | 19-11-10 | 54.0 / 80.0 | 0 | 189.4s | 1510 cr | 3.7 / 7261 cr | 55.6 |
| **#3** | `carbon_med` | **1966.7** | 57.4% | 14-11-15 | 58.3 / 80.0 | 0 | 203.5s | 2085 cr | 3.6 / 7683 cr | 56.7 |
| **#4** | `hof_r10_sonnet` | **1900.0** | 47.5% | 15-18-7 | 53.6 / 80.0 | 0 | 189.4s | 1270 cr | 3.6 / 7029 cr | 55.5 |
| **#5** | `neon_high` | **1842.4** | 39.2% | 13-20-7 | 61.8 / 80.0 | 0 | 182.7s | 1010 cr | 3.5 / 7079 cr | 52.4 |
| **#6** | `hof_r9_neon` | **1647.6** | 15.1% | 4-31-5 | 56.4 / 80.0 | 0 | 191.2s | 1055 cr | 2.8 / 5769 cr | 73.8 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `opus_med` | `sonnet_high` | `carbon_med` | `hof_r10_sonnet` | `neon_high` | `hof_r9_neon` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | — | 85.0% | 65.4% | 77.4% | 94.7% | 90.7% |
| `sonnet_high` | 15.0% | — | 49.4% | 61.0% | 70.4% | 95.1% |
| `carbon_med` | 34.6% | 50.6% | — | 51.3% | 63.0% | 87.5% |
| `hof_r10_sonnet` | 22.6% | 39.0% | 48.7% | — | 46.4% | 80.8% |
| `neon_high` | 5.3% | 29.6% | 37.0% | 53.6% | — | 70.2% |
| `hof_r9_neon` | 9.3% | 4.9% | 12.5% | 19.2% | 29.8% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `opus_med`

- **vs `sonnet_high`** (seed=11219, map=urban_desert, size=192x192, swapped=false, dur=1044s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("209s"), opp_fac=Some("201s"), my_scrap=1600 vs opp=4400, my_derr=3/7914cr vs opp=4/9742cr)
```text
t=  60s | ME: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr=  480 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0
t= 120s | ME: cr= 1219 b=1( 2000hp) E/I/T/H=2/5/0/0 d=1 scr=   0 | OPP: cr= 1080 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 180s | ME: cr=  105 b=2( 2840hp) E/I/T/H=2/6/0/0 d=2 scr=   0 | OPP: cr=   59 b=2( 2660hp) E/I/T/H=2/2/0/0 d=2 scr=   0
t= 300s | ME: cr=  235 b=2( 5000hp) E/I/T/H=2/8/3/0 d=3 scr=   0 | OPP: cr=  252 b=2( 5000hp) E/I/T/H=3/5/3/0 d=3 scr=   0
t= 450s | ME: cr=   54 b=2( 5000hp) E/I/T/H=2/8/6/0 d=3 scr=   0 | OPP: cr=  213 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr= 800
t= 600s | ME: cr=   22 b=2( 5000hp) E/I/T/H=1/5/4/0 d=3 scr= 200 | OPP: cr=   65 b=2( 5000hp) E/I/T/H=3/4/8/0 d=3 scr=1600
t= 900s | ME: cr=  329 b=2( 5000hp) E/I/T/H=1/8/7/0 d=2 scr=1600 | OPP: cr=   20 b=2( 5000hp) E/I/T/H=2/4/7/0 d=4 scr=2600
t=1044s | ME: cr=  365 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1600 | OPP: cr=  149 b=2( 5000hp) E/I/T/H=3/5/13/0 d=4 scr=4400
```

- **vs `hof_r10_sonnet`** (seed=11219, map=urban_desert, size=192x192, swapped=true, dur=698s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("259s"), opp_fac=Some("184s"), my_scrap=1200 vs opp=1000, my_derr=4/4621cr vs opp=5/7154cr)
```text
t=  60s | ME: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0
t= 120s | ME: cr= 1219 b=1( 2000hp) E/I/T/H=2/5/0/0 d=1 scr=   0 | OPP: cr= 1640 b=1( 2000hp) E/I/T/H=2/4/0/0 d=2 scr=   0
t= 180s | ME: cr= 1799 b=1( 2000hp) E/I/T/H=1/5/0/0 d=1 scr=   0 | OPP: cr=  322 b=2( 4562hp) E/I/T/H=3/5/0/0 d=3 scr=   0
t= 300s | ME: cr=   76 b=2( 5000hp) E/I/T/H=2/8/2/0 d=2 scr=   0 | OPP: cr=  122 b=2( 5000hp) E/I/T/H=3/7/5/0 d=3 scr=   0
t= 450s | ME: cr=  164 b=2( 4870hp) E/I/T/H=1/8/3/0 d=2 scr= 600 | OPP: cr=  392 b=2( 5000hp) E/I/T/H=2/3/4/0 d=4 scr=   0
t= 600s | ME: cr=  212 b=2( 5000hp) E/I/T/H=0/3/2/0 d=3 scr=1200 | OPP: cr=  280 b=2( 5000hp) E/I/T/H=3/4/9/0 d=3 scr=   0
t= 697s | ME: cr=   97 b=0(    0hp) E/I/T/H=1/0/0/0 d=2 scr=1200 | OPP: cr=  181 b=2( 5000hp) E/I/T/H=3/4/10/0 d=4 scr=1000
```

### `sonnet_high`

- **vs `neon_high`** (seed=11203, map=alpine_village, size=256x256, swapped=false, dur=486s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("169s"), opp_fac=Some("166s"), my_scrap=1000 vs opp=200, my_derr=3/4176cr vs opp=4/4630cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1905 b=1( 2000hp) E/I/T/H=3/5/0/0 d=3 scr=   0 | OPP: cr= 1470 b=1( 2000hp) E/I/T/H=3/4/0/0 d=2 scr=   0
t= 180s | ME: cr=  125 b=2( 5000hp) E/I/T/H=3/8/0/0 d=3 scr=   0 | OPP: cr=  236 b=2( 5000hp) E/I/T/H=3/5/1/0 d=3 scr=   0
t= 300s | ME: cr=  245 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0 | OPP: cr=  116 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0
t= 450s | ME: cr=    5 b=1( 3000hp) E/I/T/H=1/2/2/0 d=2 scr=1000 | OPP: cr=  265 b=2( 5000hp) E/I/T/H=2/4/9/0 d=4 scr=   0
t= 486s | ME: cr=  144 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1000 | OPP: cr=  303 b=2( 5000hp) E/I/T/H=2/4/10/0 d=4 scr= 200
```

- **vs `neon_high`** (seed=11283, map=alpine_village, size=320x320, swapped=false, dur=823s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("207s"), opp_fac=Some("170s"), my_scrap=1200 vs opp=800, my_derr=4/8191cr vs opp=5/9479cr)
```text
t=  60s | ME: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1302 b=1( 2000hp) E/I/T/H=2/5/0/0 d=1 scr=   0 | OPP: cr= 1669 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr=   61 b=2( 2180hp) E/I/T/H=2/5/0/0 d=2 scr=   0 | OPP: cr=  349 b=2( 5000hp) E/I/T/H=3/4/0/0 d=2 scr=   0
t= 300s | ME: cr=  136 b=2( 5000hp) E/I/T/H=4/5/5/0 d=4 scr=   0 | OPP: cr=  180 b=2( 5000hp) E/I/T/H=3/5/6/0 d=4 scr=   0
t= 450s | ME: cr=  274 b=2( 5000hp) E/I/T/H=2/5/4/0 d=4 scr= 600 | OPP: cr=   40 b=2( 5000hp) E/I/T/H=3/4/5/0 d=4 scr=   0
t= 600s | ME: cr=  226 b=2( 5000hp) E/I/T/H=2/5/4/0 d=4 scr= 800 | OPP: cr=  356 b=2( 5000hp) E/I/T/H=3/4/9/0 d=4 scr=   0
t= 823s | ME: cr=  140 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr=1200 | OPP: cr=  334 b=2( 5000hp) E/I/T/H=3/4/11/0 d=5 scr= 800
```

### `carbon_med`

- **vs `neon_high`** (seed=11247, map=farmland, size=256x256, swapped=false, dur=664s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("176s"), opp_fac=Some("201s"), my_scrap=1400 vs opp=2000, my_derr=3/5460cr vs opp=4/5683cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1723 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1130 b=1( 2000hp) E/I/T/H=3/4/0/0 d=1 scr=   0
t= 180s | ME: cr=  287 b=2( 5000hp) E/I/T/H=3/4/0/0 d=3 scr=   0 | OPP: cr= 2178 b=1( 2000hp) E/I/T/H=3/5/0/0 d=2 scr=   0
t= 300s | ME: cr=  627 b=2( 5000hp) E/I/T/H=4/7/4/0 d=3 scr=   0 | OPP: cr=  205 b=2( 5000hp) E/I/T/H=3/6/4/0 d=3 scr=   0
t= 450s | ME: cr= 1894 b=2( 5000hp) E/I/T/H=4/3/3/0 d=3 scr=   0 | OPP: cr=  360 b=2( 5000hp) E/I/T/H=2/4/4/0 d=3 scr=   0
t= 600s | ME: cr=  129 b=2( 5000hp) E/I/T/H=2/8/2/0 d=2 scr=1200 | OPP: cr=  290 b=2( 5000hp) E/I/T/H=3/4/8/0 d=4 scr= 800
t= 663s | ME: cr=  289 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1400 | OPP: cr=  253 b=2( 5000hp) E/I/T/H=3/6/10/0 d=4 scr=2000
```

- **vs `neon_high`** (seed=11283, map=alpine_village, size=320x320, swapped=false, dur=837s, my_score=0.0%, my_bldg_hp=0 vs opp=3000, my_fac=Some("222s"), opp_fac=Some("170s"), my_scrap=1800 vs opp=1000, my_derr=4/8257cr vs opp=4/9001cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1060 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr= 1669 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr= 1990 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr=  349 b=2( 5000hp) E/I/T/H=3/4/0/0 d=2 scr=   0
t= 300s | ME: cr=   55 b=2( 5000hp) E/I/T/H=4/6/3/0 d=3 scr=   0 | OPP: cr=  182 b=2( 5000hp) E/I/T/H=3/6/6/0 d=4 scr=   0
t= 450s | ME: cr= 1013 b=2( 5000hp) E/I/T/H=4/6/7/0 d=4 scr= 800 | OPP: cr=  232 b=2( 5000hp) E/I/T/H=3/2/6/0 d=4 scr=   0
t= 600s | ME: cr=   82 b=3( 8000hp) E/I/T/H=4/11/6/0 d=4 scr=1600 | OPP: cr=  349 b=1( 2773hp) E/I/T/H=1/3/9/0 d=4 scr= 200
t= 836s | ME: cr=  260 b=0(    0hp) E/I/T/H=0/0/2/0 d=4 scr=1800 | OPP: cr=  187 b=1( 3000hp) E/I/T/H=1/0/11/0 d=4 scr=1000
```

### `hof_r10_sonnet`

- **vs `neon_high`** (seed=11203, map=alpine_village, size=256x256, swapped=false, dur=673s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("169s"), opp_fac=Some("166s"), my_scrap=400 vs opp=1800, my_derr=3/5985cr vs opp=3/5937cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1905 b=1( 2000hp) E/I/T/H=3/5/0/0 d=3 scr=   0 | OPP: cr= 1470 b=1( 2000hp) E/I/T/H=3/4/0/0 d=2 scr=   0
t= 180s | ME: cr=   45 b=2( 5000hp) E/I/T/H=3/9/0/0 d=3 scr=   0 | OPP: cr=  236 b=2( 5000hp) E/I/T/H=3/5/1/0 d=3 scr=   0
t= 300s | ME: cr=  325 b=2( 5000hp) E/I/T/H=3/4/6/0 d=3 scr=   0 | OPP: cr=  116 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0
t= 450s | ME: cr=  205 b=2( 5000hp) E/I/T/H=3/4/6/0 d=3 scr= 200 | OPP: cr=    6 b=2( 5000hp) E/I/T/H=3/4/5/0 d=3 scr=   0
t= 600s | ME: cr=    8 b=2( 5000hp) E/I/T/H=2/4/1/0 d=3 scr= 200 | OPP: cr=  367 b=2( 5000hp) E/I/T/H=3/4/11/0 d=3 scr=1600
t= 673s | ME: cr=  306 b=0(    0hp) E/I/T/H=0/0/1/0 d=3 scr= 400 | OPP: cr=   64 b=2( 5000hp) E/I/T/H=2/4/12/0 d=3 scr=1800
```

- **vs `neon_high`** (seed=11247, map=farmland, size=256x256, swapped=false, dur=772s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("180s"), opp_fac=Some("190s"), my_scrap=2400 vs opp=1000, my_derr=3/6468cr vs opp=4/6493cr)
```text
t=  60s | ME: cr=  480 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1477 b=1( 2000hp) E/I/T/H=2/3/0/0 d=1 scr=   0 | OPP: cr= 1130 b=1( 2000hp) E/I/T/H=3/5/0/0 d=1 scr=   0
t= 180s | ME: cr=  226 b=2( 5000hp) E/I/T/H=3/4/0/0 d=2 scr=   0 | OPP: cr=  106 b=2( 3329hp) E/I/T/H=3/5/0/0 d=2 scr=   0
t= 300s | ME: cr=  113 b=2( 5000hp) E/I/T/H=3/4/5/0 d=3 scr=   0 | OPP: cr=  279 b=2( 5000hp) E/I/T/H=3/5/4/0 d=3 scr=   0
t= 450s | ME: cr=  435 b=2( 4953hp) E/I/T/H=3/4/6/0 d=3 scr= 600 | OPP: cr=   95 b=2( 5000hp) E/I/T/H=2/4/7/0 d=3 scr= 400
t= 600s | ME: cr=  261 b=2( 4953hp) E/I/T/H=2/3/5/0 d=3 scr=1600 | OPP: cr=  585 b=2( 5000hp) E/I/T/H=2/4/7/0 d=3 scr= 400
t= 772s | ME: cr=  361 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=2400 | OPP: cr=  335 b=2( 5000hp) E/I/T/H=2/6/13/0 d=4 scr=1000
```

### `neon_high`

- **vs `carbon_med`** (seed=11203, map=alpine_village, size=256x256, swapped=true, dur=836s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("172s"), opp_fac=Some("160s"), my_scrap=800 vs opp=2400, my_derr=3/7311cr vs opp=3/7377cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1581 b=1( 2000hp) E/I/T/H=3/5/0/0 d=2 scr=   0 | OPP: cr= 1760 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr=  232 b=2( 5000hp) E/I/T/H=3/6/0/0 d=3 scr=   0 | OPP: cr=   57 b=2( 5000hp) E/I/T/H=3/4/1/0 d=3 scr=   0
t= 300s | ME: cr=  112 b=2( 5000hp) E/I/T/H=3/6/6/0 d=3 scr=   0 | OPP: cr=  317 b=2( 5000hp) E/I/T/H=4/8/4/0 d=3 scr=   0
t= 450s | ME: cr=  396 b=2( 5000hp) E/I/T/H=2/4/4/0 d=3 scr=   0 | OPP: cr= 1422 b=2( 5000hp) E/I/T/H=4/10/8/0 d=3 scr=1400
t= 600s | ME: cr=  180 b=2( 5000hp) E/I/T/H=2/4/4/0 d=3 scr=   0 | OPP: cr= 1245 b=2( 5000hp) E/I/T/H=4/2/11/0 d=3 scr=2000
t= 835s | ME: cr=   65 b=0(    0hp) E/I/T/H=1/0/0/0 d=3 scr= 800 | OPP: cr=  693 b=2( 5000hp) E/I/T/H=4/9/11/0 d=3 scr=2400
```

- **vs `carbon_med`** (seed=11247, map=farmland, size=256x256, swapped=true, dur=800s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("210s"), opp_fac=Some("183s"), my_scrap=1600 vs opp=3400, my_derr=3/6534cr vs opp=5/7361cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1227 b=1( 2000hp) E/I/T/H=3/5/0/0 d=1 scr=   0 | OPP: cr= 1336 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr=  222 b=2( 2784hp) E/I/T/H=3/5/0/0 d=2 scr=   0 | OPP: cr=  244 b=2( 4583hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=   99 b=2( 5000hp) E/I/T/H=3/8/5/0 d=3 scr=   0 | OPP: cr=  607 b=2( 5000hp) E/I/T/H=4/7/4/0 d=3 scr=   0
t= 450s | ME: cr=  209 b=2( 5000hp) E/I/T/H=2/4/5/0 d=3 scr= 200 | OPP: cr= 1311 b=2( 5000hp) E/I/T/H=4/8/6/0 d=3 scr=1600
t= 600s | ME: cr=  103 b=2( 5000hp) E/I/T/H=3/4/4/0 d=3 scr= 800 | OPP: cr=  331 b=2( 5000hp) E/I/T/H=4/10/9/0 d=3 scr=2400
t= 800s | ME: cr=   94 b=0(    0hp) E/I/T/H=0/1/0/0 d=1 scr=1600 | OPP: cr= 1695 b=2( 5000hp) E/I/T/H=4/10/13/0 d=5 scr=3400
```

### `hof_r9_neon`

- **vs `neon_high`** (seed=11203, map=alpine_village, size=256x256, swapped=false, dur=907s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("164s"), opp_fac=Some("157s"), my_scrap=1600 vs opp=200, my_derr=2/5432cr vs opp=3/8076cr)
```text
t=  60s | ME: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1872 b=1( 2000hp) E/I/T/H=2/3/0/0 d=2 scr=   0 | OPP: cr= 1896 b=1( 2000hp) E/I/T/H=3/5/0/0 d=3 scr=   0
t= 180s | ME: cr=   72 b=2( 5000hp) E/I/T/H=2/5/0/0 d=2 scr=   0 | OPP: cr=  356 b=2( 5000hp) E/I/T/H=3/5/1/0 d=3 scr=   0
t= 300s | ME: cr=  152 b=2( 5000hp) E/I/T/H=2/13/3/0 d=2 scr=   0 | OPP: cr=  236 b=2( 5000hp) E/I/T/H=3/5/7/0 d=3 scr=   0
t= 450s | ME: cr=  166 b=2( 5000hp) E/I/T/H=3/4/3/0 d=2 scr= 200 | OPP: cr=  371 b=2( 5000hp) E/I/T/H=3/4/8/0 d=3 scr= 200
t= 600s | ME: cr=  200 b=2( 5000hp) E/I/T/H=2/6/3/0 d=2 scr=1000 | OPP: cr=   54 b=2( 5000hp) E/I/T/H=2/4/3/0 d=3 scr= 200
t= 900s | ME: cr=   94 b=1(  565hp) E/I/T/H=1/0/0/0 d=2 scr=1600 | OPP: cr=  221 b=2( 5000hp) E/I/T/H=2/4/10/0 d=3 scr= 200
t= 906s | ME: cr=  171 b=0(    0hp) E/I/T/H=1/0/1/0 d=2 scr=1600 | OPP: cr=  350 b=2( 5000hp) E/I/T/H=2/4/11/0 d=3 scr= 200
```

- **vs `neon_high`** (seed=11203, map=alpine_village, size=256x256, swapped=true, dur=879s, my_score=0.0%, my_bldg_hp=0 vs opp=4964, my_fac=Some("183s"), opp_fac=Some("169s"), my_scrap=1200 vs opp=1000, my_derr=2/5282cr vs opp=3/7707cr)
```text
t=  60s | ME: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1565 b=1( 2000hp) E/I/T/H=2/7/0/0 d=2 scr=   0 | OPP: cr= 1661 b=1( 2000hp) E/I/T/H=3/4/0/0 d=2 scr=   0
t= 180s | ME: cr=  325 b=2( 4706hp) E/I/T/H=2/7/0/0 d=2 scr=   0 | OPP: cr=  232 b=2( 5000hp) E/I/T/H=3/6/0/0 d=3 scr=   0
t= 300s | ME: cr=    5 b=2( 5000hp) E/I/T/H=2/13/3/0 d=2 scr=   0 | OPP: cr=  112 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0
t= 450s | ME: cr=   97 b=2( 5000hp) E/I/T/H=1/6/2/0 d=2 scr= 200 | OPP: cr=  169 b=2( 5000hp) E/I/T/H=3/3/7/0 d=3 scr= 600
t= 600s | ME: cr=  261 b=2( 5000hp) E/I/T/H=3/7/2/0 d=2 scr=1200 | OPP: cr=  136 b=2( 5000hp) E/I/T/H=3/0/6/0 d=3 scr= 600
t= 879s | ME: cr=  517 b=0(    0hp) E/I/T/H=1/1/4/0 d=2 scr=1200 | OPP: cr=   66 b=2( 4964hp) E/I/T/H=3/4/10/0 d=3 scr=1000
```

