# Competitive Model League — Round 12 (`mode=1v1`, `suite=round:13`)

## Standings (Anchored at `hof_r11_opus = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `carbon_med` | **1933.5** | 71.7% | 22-6-12 | 57.8 / 80.0 | 0 | 183.7s | 1855 cr | 3.5 / 7721 cr | 52.0 |
| **#2** | `hof_r11_opus` | **1900.0** | 67.1% | 21-6-13 | 39.0 / 80.0 | 0 | 214.4s | 1865 cr | 3.3 / 7593 cr | 52.8 |
| **#3** | `opus_med` | **1894.3** | 66.3% | 19-7-14 | 38.9 / 80.0 | 0 | 214.4s | 2340 cr | 3.4 / 7712 cr | 55.3 |
| **#4** | `hof_r10_sonnet` | **1708.2** | 38.8% | 13-22-5 | 51.8 / 80.0 | 0 | 216.1s | 1065 cr | 3.0 / 6002 cr | 54.6 |
| **#5** | `sonnet_high` | **1699.1** | 37.5% | 12-22-6 | 56.7 / 80.0 | 0 | 227.2s | 1365 cr | 3.1 / 6285 cr | 61.8 |
| **#6** | `neon_high` | **1552.7** | 18.6% | 5-29-6 | 52.3 / 80.0 | 0 | 192.8s | 1190 cr | 3.2 / 6918 cr | 64.2 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `carbon_med` | `hof_r11_opus` | `opus_med` | `hof_r10_sonnet` | `sonnet_high` | `neon_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `carbon_med` | — | 57.8% | 57.4% | 71.7% | 77.2% | 94.6% |
| `hof_r11_opus` | 42.2% | — | 44.9% | 73.3% | 80.9% | 94.0% |
| `opus_med` | 42.6% | 55.1% | — | 69.9% | 69.3% | 94.6% |
| `hof_r10_sonnet` | 28.3% | 26.7% | 30.1% | — | 50.0% | 58.9% |
| `sonnet_high` | 22.8% | 19.1% | 30.7% | 50.0% | — | 65.0% |
| `neon_high` | 5.4% | 6.0% | 5.4% | 41.1% | 35.0% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `carbon_med`

- **vs `opus_med`** (seed=11383, map=urban_desert, size=320x320, swapped=true, dur=976s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("189s"), opp_fac=Some("217s"), my_scrap=1600 vs opp=1600, my_derr=4/10351cr vs opp=5/12614cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  480 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0
t= 120s | ME: cr= 1312 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1080 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0
t= 180s | ME: cr=  140 b=2( 3872hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 2243 b=1( 2000hp) E/I/T/H=2/4/0/0 d=2 scr=   0
t= 300s | ME: cr=   70 b=2( 5000hp) E/I/T/H=4/5/5/0 d=4 scr=   0 | OPP: cr=  375 b=2( 5000hp) E/I/T/H=3/8/5/0 d=4 scr=   0
t= 450s | ME: cr=   10 b=2( 5000hp) E/I/T/H=4/8/13/0 d=4 scr=   0 | OPP: cr=  374 b=2( 5000hp) E/I/T/H=3/8/15/0 d=5 scr=   0
t= 600s | ME: cr=  111 b=2( 5000hp) E/I/T/H=4/8/21/0 d=4 scr=   0 | OPP: cr=  924 b=2( 5000hp) E/I/T/H=3/15/21/0 d=5 scr=   0
t= 900s | ME: cr=  180 b=2( 5000hp) E/I/T/H=3/5/6/0 d=4 scr=1200 | OPP: cr=  241 b=2( 5000hp) E/I/T/H=1/8/16/0 d=5 scr=1600
t= 976s | ME: cr=   91 b=0(    0hp) E/I/T/H=0/0/0/0 d=4 scr=1600 | OPP: cr=  272 b=2( 5000hp) E/I/T/H=3/8/11/0 d=5 scr=1600
```

- **vs `sonnet_high`** (seed=11347, map=alpine_village, size=256x256, swapped=true, dur=478s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=None, opp_fac=Some("210s"), my_scrap=0 vs opp=0, my_derr=2/1778cr vs opp=3/3681cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0
t= 120s | ME: cr= 1314 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1109 b=1( 2000hp) E/I/T/H=2/8/0/0 d=1 scr=   0
t= 180s | ME: cr= 1218 b=1( 2000hp) E/I/T/H=2/3/0/0 d=1 scr=   0 | OPP: cr= 2204 b=1( 2000hp) E/I/T/H=2/8/0/0 d=2 scr=   0
t= 300s | ME: cr=  840 b=1( 1059hp) E/I/T/H=0/7/0/0 d=1 scr=   0 | OPP: cr=  183 b=2( 5000hp) E/I/T/H=3/7/4/0 d=3 scr=   0
t= 450s | ME: cr= 1867 b=1( 1850hp) E/I/T/H=3/10/0/0 d=2 scr=   0 | OPP: cr=  233 b=2( 5000hp) E/I/T/H=3/4/11/0 d=3 scr=   0
t= 477s | ME: cr= 1804 b=0(    0hp) E/I/T/H=3/1/0/0 d=2 scr=   0 | OPP: cr=  367 b=2( 5000hp) E/I/T/H=3/5/10/0 d=3 scr=   0
```

### `hof_r11_opus`

- **vs `carbon_med`** (seed=11303, map=urban_desert, size=256x256, swapped=true, dur=947s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("221s"), opp_fac=Some("182s"), my_scrap=1800 vs opp=2600, my_derr=3/7830cr vs opp=4/10555cr)
```text
t=  60s | ME: cr=  480 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1080 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0 | OPP: cr= 1607 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr= 2373 b=1( 2000hp) E/I/T/H=2/4/0/0 d=2 scr=   0 | OPP: cr=  657 b=2( 4816hp) E/I/T/H=3/3/0/0 d=3 scr=   0
t= 300s | ME: cr=  371 b=2( 5000hp) E/I/T/H=2/8/5/0 d=3 scr=   0 | OPP: cr=  178 b=2( 5000hp) E/I/T/H=3/8/7/0 d=4 scr=   0
t= 450s | ME: cr=   21 b=2( 5000hp) E/I/T/H=2/8/12/0 d=3 scr=   0 | OPP: cr=  278 b=2( 5000hp) E/I/T/H=3/8/15/0 d=4 scr=   0
t= 600s | ME: cr=   22 b=2( 5000hp) E/I/T/H=2/8/11/0 d=3 scr=   0 | OPP: cr=   84 b=2( 5000hp) E/I/T/H=4/8/13/0 d=4 scr=1000
t= 900s | ME: cr=  256 b=1( 3000hp) E/I/T/H=1/0/1/0 d=3 scr=1400 | OPP: cr=  712 b=2( 5000hp) E/I/T/H=2/4/12/0 d=4 scr=2400
t= 946s | ME: cr=  290 b=0(    0hp) E/I/T/H=0/0/2/0 d=3 scr=1800 | OPP: cr=  153 b=2( 5000hp) E/I/T/H=2/6/13/0 d=4 scr=2600
```

- **vs `carbon_med`** (seed=11319, map=farmland, size=192x192, swapped=false, dur=825s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("192s"), opp_fac=Some("174s"), my_scrap=1400 vs opp=2600, my_derr=2/4694cr vs opp=2/4883cr)
```text
t=  60s | ME: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1274 b=1( 2000hp) E/I/T/H=2/5/0/0 d=1 scr=   0 | OPP: cr= 1717 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr=  150 b=2( 3590hp) E/I/T/H=2/6/0/0 d=2 scr=   0 | OPP: cr=   77 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=  310 b=2( 5000hp) E/I/T/H=2/8/4/0 d=2 scr=   0 | OPP: cr=  237 b=2( 5000hp) E/I/T/H=3/5/5/0 d=2 scr=   0
t= 450s | ME: cr=  310 b=2( 5000hp) E/I/T/H=2/8/10/0 d=2 scr=   0 | OPP: cr=  397 b=2( 5000hp) E/I/T/H=3/8/10/0 d=2 scr=   0
t= 600s | ME: cr=   84 b=2( 5000hp) E/I/T/H=3/8/6/0 d=2 scr= 400 | OPP: cr=  392 b=2( 5000hp) E/I/T/H=3/5/8/0 d=2 scr=1600
t= 824s | ME: cr=  316 b=0(    0hp) E/I/T/H=1/0/1/0 d=2 scr=1400 | OPP: cr=  505 b=2( 5000hp) E/I/T/H=4/5/12/0 d=2 scr=2600
```

### `opus_med`

- **vs `carbon_med`** (seed=11303, map=urban_desert, size=256x256, swapped=true, dur=832s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("221s"), opp_fac=Some("182s"), my_scrap=1400 vs opp=1000, my_derr=3/6804cr vs opp=4/9187cr)
```text
t=  60s | ME: cr=  480 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1080 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0 | OPP: cr= 1607 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr= 2373 b=1( 2000hp) E/I/T/H=2/4/0/0 d=2 scr=   0 | OPP: cr=  657 b=2( 4816hp) E/I/T/H=3/3/0/0 d=3 scr=   0
t= 300s | ME: cr=  371 b=2( 5000hp) E/I/T/H=2/8/5/0 d=3 scr=   0 | OPP: cr=  178 b=2( 5000hp) E/I/T/H=3/8/7/0 d=4 scr=   0
t= 450s | ME: cr=   21 b=2( 5000hp) E/I/T/H=2/8/12/0 d=3 scr=   0 | OPP: cr=  278 b=2( 5000hp) E/I/T/H=3/8/15/0 d=4 scr=   0
t= 600s | ME: cr=  118 b=2( 5000hp) E/I/T/H=3/8/15/0 d=3 scr=   0 | OPP: cr=  133 b=2( 5000hp) E/I/T/H=3/7/20/0 d=4 scr=   0
t= 832s | ME: cr=  303 b=0(    0hp) E/I/T/H=0/0/1/0 d=3 scr=1400 | OPP: cr=  203 b=2( 5000hp) E/I/T/H=4/7/19/0 d=4 scr=1000
```

- **vs `carbon_med`** (seed=11319, map=farmland, size=192x192, swapped=false, dur=980s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("192s"), opp_fac=Some("174s"), my_scrap=1000 vs opp=2000, my_derr=2/5624cr vs opp=2/5813cr)
```text
t=  60s | ME: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1274 b=1( 2000hp) E/I/T/H=2/5/0/0 d=1 scr=   0 | OPP: cr= 1717 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr=  150 b=2( 3590hp) E/I/T/H=2/6/0/0 d=2 scr=   0 | OPP: cr=   77 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=  310 b=2( 5000hp) E/I/T/H=2/8/4/0 d=2 scr=   0 | OPP: cr=  237 b=2( 5000hp) E/I/T/H=3/5/5/0 d=2 scr=   0
t= 450s | ME: cr=  310 b=2( 5000hp) E/I/T/H=2/8/10/0 d=2 scr=   0 | OPP: cr=  397 b=2( 5000hp) E/I/T/H=3/8/10/0 d=2 scr=   0
t= 600s | ME: cr=  310 b=2( 5000hp) E/I/T/H=2/8/16/0 d=2 scr=   0 | OPP: cr=  397 b=2( 5000hp) E/I/T/H=3/8/16/0 d=2 scr=   0
t= 900s | ME: cr=   57 b=2( 4952hp) E/I/T/H=0/1/1/0 d=2 scr=1000 | OPP: cr=  189 b=2( 5000hp) E/I/T/H=4/8/14/0 d=2 scr=1600
t= 979s | ME: cr=  306 b=0(    0hp) E/I/T/H=1/0/0/0 d=2 scr=1000 | OPP: cr=   52 b=2( 5000hp) E/I/T/H=4/8/17/0 d=2 scr=2000
```

### `hof_r10_sonnet`

- **vs `neon_high`** (seed=11347, map=alpine_village, size=256x256, swapped=false, dur=453s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("235s"), opp_fac=Some("180s"), my_scrap=600 vs opp=200, my_derr=3/2661cr vs opp=4/4078cr)
```text
t=  60s | ME: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1000 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr= 1274 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr= 1882 b=1( 2000hp) E/I/T/H=2/4/0/0 d=1 scr=   0 | OPP: cr=   39 b=2( 5000hp) E/I/T/H=3/5/0/0 d=3 scr=   0
t= 300s | ME: cr=    6 b=2( 5000hp) E/I/T/H=4/4/3/0 d=3 scr=   0 | OPP: cr=  319 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0
t= 450s | ME: cr=  601 b=1(  393hp) E/I/T/H=0/0/2/0 d=2 scr= 600 | OPP: cr=   37 b=2( 5000hp) E/I/T/H=3/5/10/0 d=4 scr= 200
t= 452s | ME: cr=  642 b=0(    0hp) E/I/T/H=0/0/2/0 d=2 scr= 600 | OPP: cr=   94 b=2( 5000hp) E/I/T/H=3/6/10/0 d=4 scr= 200
```

- **vs `neon_high`** (seed=11347, map=alpine_village, size=256x256, swapped=true, dur=545s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("196s"), opp_fac=Some("196s"), my_scrap=400 vs opp=1000, my_derr=3/4293cr vs opp=3/4323cr)
```text
t=  60s | ME: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1349 b=1( 2000hp) E/I/T/H=2/5/0/0 d=1 scr=   0 | OPP: cr= 1356 b=1( 2000hp) E/I/T/H=3/4/0/0 d=1 scr=   0
t= 180s | ME: cr=  142 b=2( 3106hp) E/I/T/H=3/4/0/0 d=2 scr=   0 | OPP: cr=  339 b=2( 3721hp) E/I/T/H=3/4/0/0 d=2 scr=   0
t= 300s | ME: cr=   22 b=2( 5000hp) E/I/T/H=3/4/5/0 d=3 scr=   0 | OPP: cr=   47 b=2( 5000hp) E/I/T/H=3/6/5/0 d=3 scr=   0
t= 450s | ME: cr=  341 b=2( 4858hp) E/I/T/H=2/1/2/0 d=3 scr= 200 | OPP: cr=  239 b=2( 5000hp) E/I/T/H=2/6/10/0 d=3 scr=1000
t= 545s | ME: cr=  371 b=0(    0hp) E/I/T/H=0/0/1/0 d=3 scr= 400 | OPP: cr=  357 b=2( 5000hp) E/I/T/H=3/5/13/0 d=3 scr=1000
```

### `sonnet_high`

- **vs `neon_high`** (seed=11347, map=alpine_village, size=256x256, swapped=false, dur=487s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("253s"), opp_fac=Some("179s"), my_scrap=200 vs opp=600, my_derr=3/2850cr vs opp=4/4474cr)
```text
t=  60s | ME: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  760 b=1( 2000hp) E/I/T/H=2/8/0/0 d=0 scr=   0 | OPP: cr= 1274 b=1( 2000hp) E/I/T/H=3/4/0/0 d=1 scr=   0
t= 180s | ME: cr= 1642 b=1( 2000hp) E/I/T/H=2/7/0/0 d=1 scr=   0 | OPP: cr=   39 b=2( 5000hp) E/I/T/H=3/5/0/0 d=3 scr=   0
t= 300s | ME: cr=  136 b=2( 5000hp) E/I/T/H=4/7/2/0 d=3 scr=   0 | OPP: cr=  319 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0
t= 450s | ME: cr=  299 b=1( 2811hp) E/I/T/H=0/0/2/0 d=2 scr= 200 | OPP: cr=  246 b=2( 5000hp) E/I/T/H=2/5/5/0 d=4 scr=   0
t= 486s | ME: cr=  697 b=0(    0hp) E/I/T/H=0/0/1/0 d=2 scr= 200 | OPP: cr=  192 b=2( 5000hp) E/I/T/H=3/6/7/0 d=4 scr= 600
```

- **vs `neon_high`** (seed=11347, map=alpine_village, size=256x256, swapped=true, dur=885s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("210s"), opp_fac=Some("196s"), my_scrap=0 vs opp=400, my_derr=3/6066cr vs opp=4/8902cr)
```text
t=  60s | ME: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1109 b=1( 2000hp) E/I/T/H=2/8/0/0 d=1 scr=   0 | OPP: cr= 1356 b=1( 2000hp) E/I/T/H=3/4/0/0 d=1 scr=   0
t= 180s | ME: cr= 2204 b=1( 2000hp) E/I/T/H=2/7/0/0 d=2 scr=   0 | OPP: cr=  259 b=2( 3721hp) E/I/T/H=3/5/0/0 d=2 scr=   0
t= 300s | ME: cr=  183 b=2( 5000hp) E/I/T/H=3/7/4/0 d=3 scr=   0 | OPP: cr=   54 b=2( 5000hp) E/I/T/H=3/7/5/0 d=3 scr=   0
t= 450s | ME: cr=  297 b=2( 4040hp) E/I/T/H=0/3/1/0 d=3 scr=   0 | OPP: cr=  104 b=2( 5000hp) E/I/T/H=3/4/8/0 d=3 scr=   0
t= 600s | ME: cr=  110 b=2( 4386hp) E/I/T/H=1/0/1/0 d=2 scr=   0 | OPP: cr=  133 b=2( 5000hp) E/I/T/H=3/5/12/0 d=4 scr= 200
t= 884s | ME: cr=  309 b=0(    0hp) E/I/T/H=1/0/1/0 d=2 scr=   0 | OPP: cr=   59 b=2( 5000hp) E/I/T/H=3/5/17/0 d=4 scr= 400
```

### `neon_high`

- **vs `carbon_med`** (seed=11303, map=urban_desert, size=256x256, swapped=false, dur=708s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("183s"), opp_fac=Some("182s"), my_scrap=1600 vs opp=1800, my_derr=2/4082cr vs opp=4/7507cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1279 b=1( 2000hp) E/I/T/H=3/4/0/0 d=1 scr=   0 | OPP: cr= 1687 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr=  209 b=2( 4463hp) E/I/T/H=3/4/0/0 d=2 scr=   0 | OPP: cr=  367 b=2( 4748hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=   49 b=2( 5000hp) E/I/T/H=3/5/4/0 d=2 scr=   0 | OPP: cr=   68 b=2( 5000hp) E/I/T/H=3/6/6/0 d=4 scr=   0
t= 450s | ME: cr=   83 b=2( 5000hp) E/I/T/H=2/5/3/0 d=2 scr= 200 | OPP: cr=  288 b=2( 5000hp) E/I/T/H=3/7/12/0 d=4 scr= 200
t= 600s | ME: cr=  279 b=2( 5000hp) E/I/T/H=3/4/2/0 d=2 scr=1400 | OPP: cr=  244 b=2( 5000hp) E/I/T/H=4/8/14/0 d=4 scr=1000
t= 708s | ME: cr=  306 b=0(    0hp) E/I/T/H=1/1/0/0 d=2 scr=1600 | OPP: cr=  374 b=2( 5000hp) E/I/T/H=4/7/14/0 d=4 scr=1800
```

- **vs `carbon_med`** (seed=11319, map=farmland, size=192x192, swapped=false, dur=732s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("184s"), opp_fac=Some("168s"), my_scrap=600 vs opp=1000, my_derr=2/4211cr vs opp=2/4334cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1264 b=1( 2000hp) E/I/T/H=3/4/0/0 d=1 scr=   0 | OPP: cr= 1719 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr=  195 b=2( 4301hp) E/I/T/H=3/4/0/0 d=2 scr=   0 | OPP: cr=   79 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=   35 b=2( 5000hp) E/I/T/H=3/5/4/0 d=2 scr=   0 | OPP: cr=  239 b=2( 5000hp) E/I/T/H=3/5/5/0 d=2 scr=   0
t= 450s | ME: cr=  375 b=2( 5000hp) E/I/T/H=3/5/3/0 d=2 scr=   0 | OPP: cr=   33 b=2( 5000hp) E/I/T/H=2/8/9/0 d=2 scr= 200
t= 600s | ME: cr=  310 b=2( 5000hp) E/I/T/H=3/5/3/0 d=2 scr=   0 | OPP: cr=  236 b=2( 5000hp) E/I/T/H=2/6/12/0 d=2 scr= 600
t= 732s | ME: cr=   84 b=0(    0hp) E/I/T/H=1/0/1/0 d=2 scr= 600 | OPP: cr=  102 b=2( 5000hp) E/I/T/H=4/8/15/0 d=2 scr=1000
```

