# Competitive Model League — Round 13 (`mode=1v1`, `suite=round:14`)

## Standings (Anchored at `hof_r12_carbon = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `opus_med` | **2141.8** | 80.8% | 25-1-14 | 33.2 / 80.0 | 0 | 177.0s | 2825 cr | 3.5 / 7928 cr | 39.6 |
| **#2** | `hof_r11_opus` | **1985.6** | 60.4% | 20-9-11 | 33.4 / 80.0 | 0 | 207.6s | 1485 cr | 3.7 / 7567 cr | 50.7 |
| **#3** | `carbon_med` | **1956.6** | 56.0% | 13-9-18 | 59.2 / 80.0 | 0 | 182.0s | 1850 cr | 3.5 / 8255 cr | 59.6 |
| **#4** | `hof_r12_carbon` | **1900.0** | 47.3% | 12-15-13 | 56.1 / 80.0 | 0 | 178.8s | 1950 cr | 3.7 / 8261 cr | 59.6 |
| **#5** | `sonnet_high` | **1805.2** | 33.5% | 8-22-10 | 42.4 / 80.0 | 0 | 188.8s | 1780 cr | 3.5 / 7742 cr | 56.0 |
| **#6** | `neon_high` | **1717.4** | 21.9% | 5-27-8 | 58.0 / 80.0 | 0 | 196.7s | 1180 cr | 3.5 / 7035 cr | 60.7 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `opus_med` | `hof_r11_opus` | `carbon_med` | `hof_r12_carbon` | `sonnet_high` | `neon_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | — | 82.5% | 64.6% | 87.8% | 87.5% | 81.8% |
| `hof_r11_opus` | 17.5% | — | 62.6% | 53.8% | 73.6% | 94.7% |
| `carbon_med` | 35.4% | 37.4% | — | 63.4% | 65.2% | 78.7% |
| `hof_r12_carbon` | 12.2% | 46.2% | 36.6% | — | 73.8% | 67.4% |
| `sonnet_high` | 12.5% | 26.4% | 34.8% | 26.2% | — | 67.7% |
| `neon_high` | 18.2% | 5.3% | 21.3% | 32.6% | 32.3% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `opus_med`

- **vs `hof_r11_opus`** (seed=11483, map=farmland, size=320x320, swapped=true, dur=878s, my_score=0.0%, my_bldg_hp=0 vs opp=2812, my_fac=Some("159s"), opp_fac=Some("196s"), my_scrap=2200 vs opp=800, my_derr=4/10213cr vs opp=4/9577cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  480 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0
t= 120s | ME: cr= 1983 b=1( 2000hp) E/I/T/H=3/3/0/0 d=3 scr=   0 | OPP: cr= 1398 b=1( 2000hp) E/I/T/H=2/4/0/0 d=1 scr=   0
t= 180s | ME: cr=  104 b=2( 5000hp) E/I/T/H=3/8/1/0 d=4 scr=   0 | OPP: cr=  396 b=2( 3823hp) E/I/T/H=2/4/0/0 d=2 scr=   0
t= 300s | ME: cr=  344 b=2( 5000hp) E/I/T/H=3/8/8/0 d=4 scr=   0 | OPP: cr=  211 b=2( 5000hp) E/I/T/H=2/8/6/0 d=4 scr=   0
t= 450s | ME: cr=   44 b=2( 5000hp) E/I/T/H=3/8/16/0 d=4 scr=   0 | OPP: cr=  311 b=2( 5000hp) E/I/T/H=2/8/15/0 d=4 scr=   0
t= 600s | ME: cr=  299 b=2( 5000hp) E/I/T/H=1/7/12/0 d=4 scr= 200 | OPP: cr=  371 b=2( 5000hp) E/I/T/H=2/8/5/0 d=4 scr=   0
t= 877s | ME: cr=  169 b=0(    0hp) E/I/T/H=0/6/17/0 d=4 scr=2200 | OPP: cr=    5 b=1( 2812hp) E/I/T/H=1/3/13/0 d=4 scr= 800
```

- **vs `carbon_med`** (seed=11419, map=alpine_village, size=192x192, swapped=false, dur=1080s, my_score=27.2%, my_bldg_hp=5000 vs opp=5000, my_fac=Some("180s"), opp_fac=Some("181s"), my_scrap=1400 vs opp=2000, my_derr=2/6260cr vs opp=2/6269cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1373 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1288 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr=  316 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr=  245 b=2( 4895hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=  236 b=2( 5000hp) E/I/T/H=3/8/4/0 d=2 scr=   0 | OPP: cr=    5 b=2( 5000hp) E/I/T/H=3/5/4/0 d=2 scr=   0
t= 450s | ME: cr=  236 b=2( 5000hp) E/I/T/H=3/8/10/0 d=2 scr=   0 | OPP: cr=  325 b=2( 5000hp) E/I/T/H=3/11/9/0 d=2 scr=   0
t= 600s | ME: cr=  236 b=2( 5000hp) E/I/T/H=3/8/16/0 d=2 scr=   0 | OPP: cr=   85 b=2( 5000hp) E/I/T/H=3/14/14/0 d=2 scr=   0
t= 900s | ME: cr=  164 b=2( 5000hp) E/I/T/H=1/8/1/0 d=2 scr=1000 | OPP: cr=   98 b=2( 5000hp) E/I/T/H=4/12/11/0 d=2 scr=1600
t=1080s | ME: cr=   54 b=2( 5000hp) E/I/T/H=1/0/1/0 d=2 scr=1400 | OPP: cr=  322 b=2( 5000hp) E/I/T/H=5/8/14/0 d=2 scr=2000
```

### `hof_r11_opus`

- **vs `carbon_med`** (seed=11403, map=farmland, size=256x256, swapped=true, dur=668s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("201s"), opp_fac=Some("172s"), my_scrap=200 vs opp=2000, my_derr=3/5514cr vs opp=3/5742cr)
```text
t=  60s | ME: cr=  480 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1375 b=1( 2000hp) E/I/T/H=2/4/0/0 d=1 scr=   0 | OPP: cr= 1739 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr=  256 b=2( 3200hp) E/I/T/H=2/4/0/0 d=2 scr=   0 | OPP: cr=    7 b=2( 5000hp) E/I/T/H=3/3/0/0 d=3 scr=   0
t= 300s | ME: cr=   60 b=2( 5000hp) E/I/T/H=2/8/5/0 d=3 scr=   0 | OPP: cr=   47 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0
t= 450s | ME: cr=  110 b=2( 5000hp) E/I/T/H=2/8/12/0 d=3 scr=   0 | OPP: cr=  257 b=2( 5000hp) E/I/T/H=3/14/12/0 d=3 scr=   0
t= 600s | ME: cr=  160 b=2( 5000hp) E/I/T/H=0/6/2/0 d=3 scr= 200 | OPP: cr=  401 b=2( 5000hp) E/I/T/H=3/9/13/0 d=3 scr=1200
t= 668s | ME: cr=  376 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr= 200 | OPP: cr=  160 b=2( 5000hp) E/I/T/H=3/12/16/0 d=3 scr=2000
```

- **vs `opus_med`** (seed=11403, map=farmland, size=256x256, swapped=false, dur=664s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("190s"), opp_fac=Some("147s"), my_scrap=200 vs opp=1600, my_derr=3/5526cr vs opp=3/5901cr)
```text
t=  60s | ME: cr=  480 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1383 b=1( 2000hp) E/I/T/H=2/4/0/0 d=1 scr=   0 | OPP: cr= 2060 b=1( 2000hp) E/I/T/H=3/3/0/0 d=3 scr=   0
t= 180s | ME: cr=  649 b=2( 3819hp) E/I/T/H=2/4/0/0 d=3 scr=   0 | OPP: cr=   40 b=2( 5000hp) E/I/T/H=3/5/1/0 d=3 scr=   0
t= 300s | ME: cr=  209 b=2( 5000hp) E/I/T/H=2/8/5/0 d=3 scr=   0 | OPP: cr=   80 b=2( 5000hp) E/I/T/H=3/8/6/0 d=3 scr=   0
t= 450s | ME: cr=  259 b=2( 5000hp) E/I/T/H=2/8/13/0 d=3 scr=   0 | OPP: cr=  130 b=2( 5000hp) E/I/T/H=3/8/13/0 d=3 scr=   0
t= 600s | ME: cr=  278 b=2( 5000hp) E/I/T/H=2/7/2/0 d=3 scr=   0 | OPP: cr=  339 b=2( 5000hp) E/I/T/H=1/8/9/0 d=3 scr=1200
t= 664s | ME: cr=   17 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr= 200 | OPP: cr=  377 b=2( 5000hp) E/I/T/H=2/8/10/0 d=3 scr=1600
```

### `carbon_med`

- **vs `neon_high`** (seed=11483, map=farmland, size=320x320, swapped=false, dur=934s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("167s"), opp_fac=Some("211s"), my_scrap=2800 vs opp=1200, my_derr=5/9971cr vs opp=7/11329cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1749 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr=  960 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 180s | ME: cr=   16 b=2( 5000hp) E/I/T/H=3/3/1/0 d=3 scr=   0 | OPP: cr= 1955 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 300s | ME: cr=   30 b=2( 5000hp) E/I/T/H=3/9/7/0 d=4 scr=   0 | OPP: cr=  264 b=2( 5000hp) E/I/T/H=3/7/4/0 d=4 scr=   0
t= 450s | ME: cr=  270 b=2( 5000hp) E/I/T/H=4/5/4/0 d=4 scr=   0 | OPP: cr=  133 b=2( 5000hp) E/I/T/H=2/4/9/0 d=4 scr=   0
t= 600s | ME: cr=  205 b=2( 5000hp) E/I/T/H=4/11/9/0 d=3 scr= 800 | OPP: cr=  374 b=2( 5000hp) E/I/T/H=3/7/10/0 d=5 scr=   0
t= 900s | ME: cr=  287 b=2( 3318hp) E/I/T/H=1/2/1/0 d=2 scr=2800 | OPP: cr=  204 b=2( 5000hp) E/I/T/H=3/6/7/0 d=6 scr= 600
t= 934s | ME: cr=  165 b=0(    0hp) E/I/T/H=0/2/1/0 d=2 scr=2800 | OPP: cr=  130 b=2( 5000hp) E/I/T/H=3/10/10/0 d=6 scr=1200
```

- **vs `opus_med`** (seed=11403, map=farmland, size=256x256, swapped=true, dur=810s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("172s"), opp_fac=Some("152s"), my_scrap=200 vs opp=3800, my_derr=3/7011cr vs opp=3/7206cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1738 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1960 b=1( 2000hp) E/I/T/H=2/3/0/0 d=3 scr=   0
t= 180s | ME: cr=    7 b=2( 5000hp) E/I/T/H=3/3/0/0 d=3 scr=   0 | OPP: cr=  340 b=2( 5000hp) E/I/T/H=3/5/1/0 d=3 scr=   0
t= 300s | ME: cr=   47 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0 | OPP: cr=  380 b=2( 5000hp) E/I/T/H=3/8/6/0 d=3 scr=   0
t= 450s | ME: cr=  257 b=2( 5000hp) E/I/T/H=3/14/12/0 d=3 scr=   0 | OPP: cr=   30 b=2( 5000hp) E/I/T/H=3/8/13/0 d=3 scr=   0
t= 600s | ME: cr=  307 b=2( 5000hp) E/I/T/H=3/14/19/0 d=3 scr=   0 | OPP: cr=   80 b=2( 5000hp) E/I/T/H=3/8/20/0 d=3 scr=   0
t= 809s | ME: cr=  248 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr= 200 | OPP: cr=  487 b=2( 5000hp) E/I/T/H=2/9/14/0 d=3 scr=3800
```

### `hof_r12_carbon`

- **vs `neon_high`** (seed=11403, map=farmland, size=256x256, swapped=true, dur=539s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("184s"), opp_fac=Some("202s"), my_scrap=600 vs opp=1200, my_derr=3/4224cr vs opp=4/4849cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1664 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1236 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr=  592 b=2( 4528hp) E/I/T/H=3/3/0/0 d=3 scr=   0 | OPP: cr=  419 b=2( 2904hp) E/I/T/H=3/3/0/0 d=3 scr=   0
t= 300s | ME: cr=  312 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0 | OPP: cr=   59 b=2( 5000hp) E/I/T/H=3/6/5/0 d=3 scr=   0
t= 450s | ME: cr=  216 b=2( 5000hp) E/I/T/H=1/2/2/0 d=3 scr= 400 | OPP: cr=  109 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0
t= 538s | ME: cr=  136 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr= 600 | OPP: cr=  151 b=2( 5000hp) E/I/T/H=3/9/11/0 d=4 scr=1200
```

- **vs `neon_high`** (seed=11419, map=alpine_village, size=192x192, swapped=false, dur=866s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("169s"), opp_fac=Some("172s"), my_scrap=2600 vs opp=1000, my_derr=2/5096cr vs opp=2/5048cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1682 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1387 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr=   42 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr=  317 b=2( 5000hp) E/I/T/H=3/4/0/0 d=2 scr=   0
t= 300s | ME: cr=  202 b=2( 5000hp) E/I/T/H=3/5/5/0 d=2 scr=   0 | OPP: cr=  157 b=2( 5000hp) E/I/T/H=3/5/4/0 d=2 scr=   0
t= 450s | ME: cr=  394 b=2( 4964hp) E/I/T/H=3/4/3/0 d=2 scr= 400 | OPP: cr=  397 b=2( 5000hp) E/I/T/H=3/4/5/0 d=2 scr=   0
t= 600s | ME: cr=  305 b=2( 5000hp) E/I/T/H=4/8/10/0 d=2 scr=2200 | OPP: cr=  123 b=2( 5000hp) E/I/T/H=3/5/7/0 d=2 scr=   0
t= 865s | ME: cr=   26 b=0(    0hp) E/I/T/H=1/0/0/0 d=2 scr=2600 | OPP: cr=  371 b=2( 5000hp) E/I/T/H=3/4/9/0 d=2 scr=1000
```

### `sonnet_high`

- **vs `neon_high`** (seed=11419, map=alpine_village, size=192x192, swapped=true, dur=764s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("179s"), opp_fac=Some("213s"), my_scrap=1000 vs opp=400, my_derr=2/4409cr vs opp=2/4220cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1405 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1358 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr=   47 b=2( 5000hp) E/I/T/H=3/5/0/0 d=2 scr=   0 | OPP: cr= 1978 b=1( 2000hp) E/I/T/H=3/4/0/0 d=1 scr=   0
t= 300s | ME: cr=  367 b=2( 5000hp) E/I/T/H=3/6/4/0 d=2 scr=   0 | OPP: cr=  262 b=2( 5000hp) E/I/T/H=3/5/4/0 d=2 scr=   0
t= 450s | ME: cr=  287 b=2( 5000hp) E/I/T/H=3/4/7/0 d=2 scr=   0 | OPP: cr=  102 b=2( 5000hp) E/I/T/H=3/1/9/0 d=2 scr=   0
t= 600s | ME: cr=   29 b=2( 5000hp) E/I/T/H=2/4/6/0 d=2 scr=1000 | OPP: cr=  246 b=2( 5000hp) E/I/T/H=3/5/7/0 d=2 scr= 400
t= 763s | ME: cr=  143 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1000 | OPP: cr=  206 b=2( 5000hp) E/I/T/H=2/5/10/0 d=2 scr= 400
```

- **vs `neon_high`** (seed=11483, map=farmland, size=320x320, swapped=false, dur=990s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("191s"), opp_fac=Some("207s"), my_scrap=2000 vs opp=2600, my_derr=4/11215cr vs opp=4/10303cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1431 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1060 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 180s | ME: cr=  768 b=2( 4190hp) E/I/T/H=3/3/0/0 d=3 scr=   0 | OPP: cr= 2270 b=1( 2000hp) E/I/T/H=3/2/0/0 d=2 scr=   0
t= 300s | ME: cr=  244 b=2( 5000hp) E/I/T/H=3/4/7/0 d=4 scr=   0 | OPP: cr=  138 b=2( 5000hp) E/I/T/H=2/5/4/0 d=3 scr=   0
t= 450s | ME: cr=  491 b=2( 5000hp) E/I/T/H=3/4/13/0 d=4 scr=   0 | OPP: cr=   30 b=2( 5000hp) E/I/T/H=3/4/10/0 d=4 scr=   0
t= 600s | ME: cr=   90 b=1( 2484hp) E/I/T/H=1/1/9/0 d=4 scr= 800 | OPP: cr=  145 b=2( 5000hp) E/I/T/H=2/4/7/0 d=4 scr=   0
t= 900s | ME: cr=   49 b=1( 2768hp) E/I/T/H=1/0/11/0 d=4 scr=1800 | OPP: cr=  307 b=2( 5000hp) E/I/T/H=2/9/20/0 d=4 scr=2600
t= 989s | ME: cr=   96 b=0(    0hp) E/I/T/H=0/0/6/0 d=4 scr=2000 | OPP: cr=  161 b=2( 5000hp) E/I/T/H=2/5/18/0 d=4 scr=2600
```

### `neon_high`

- **vs `carbon_med`** (seed=11403, map=farmland, size=256x256, swapped=false, dur=731s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("209s"), opp_fac=Some("202s"), my_scrap=0 vs opp=800, my_derr=3/5694cr vs opp=3/5871cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1227 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1244 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr= 2267 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr=   91 b=2( 2548hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=  141 b=2( 5000hp) E/I/T/H=3/6/4/0 d=3 scr=   0 | OPP: cr=  297 b=2( 5000hp) E/I/T/H=3/5/5/0 d=3 scr=   0
t= 450s | ME: cr=  222 b=2( 5000hp) E/I/T/H=3/4/4/0 d=3 scr=   0 | OPP: cr=  173 b=2( 5000hp) E/I/T/H=2/7/9/0 d=3 scr= 400
t= 600s | ME: cr=  362 b=2( 5000hp) E/I/T/H=3/1/6/0 d=3 scr=   0 | OPP: cr=   67 b=2( 5000hp) E/I/T/H=3/4/13/0 d=3 scr= 600
t= 730s | ME: cr=  127 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr=   0 | OPP: cr=  238 b=2( 5000hp) E/I/T/H=2/3/17/0 d=3 scr= 800
```

- **vs `carbon_med`** (seed=11403, map=farmland, size=256x256, swapped=true, dur=690s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("201s"), opp_fac=Some("187s"), my_scrap=0 vs opp=1400, my_derr=3/5622cr vs opp=4/6040cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1236 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1682 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr=  419 b=2( 2900hp) E/I/T/H=3/3/0/0 d=3 scr=   0 | OPP: cr=  262 b=2( 4139hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=   59 b=2( 5000hp) E/I/T/H=3/6/5/0 d=3 scr=   0 | OPP: cr=   85 b=2( 5000hp) E/I/T/H=3/5/5/0 d=3 scr=   0
t= 450s | ME: cr=  389 b=2( 5000hp) E/I/T/H=2/4/5/0 d=3 scr=   0 | OPP: cr=  395 b=2( 5000hp) E/I/T/H=3/9/9/0 d=3 scr= 400
t= 600s | ME: cr=   55 b=2( 5000hp) E/I/T/H=3/2/7/0 d=3 scr=   0 | OPP: cr=  273 b=2( 5000hp) E/I/T/H=3/14/13/0 d=3 scr= 800
t= 690s | ME: cr=  265 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=   0 | OPP: cr=  426 b=2( 5000hp) E/I/T/H=4/15/14/0 d=4 scr=1400
```

