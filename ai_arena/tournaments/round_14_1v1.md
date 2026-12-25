# Competitive Model League — Round 14 (`mode=1v1`, `suite=round:15`)

## Standings (Anchored at `hof_r13_opus = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `hof_r13_opus` | **1900.0** | 75.4% | 20-0-20 | 31.8 / 80.0 | 0 | 164.9s | 2575 cr | 3.5 / 8865 cr | 50.4 |
| **#2** | `opus_med` | **1865.2** | 70.6% | 17-1-22 | 31.3 / 80.0 | 0 | 164.9s | 2300 cr | 3.4 / 8806 cr | 51.9 |
| **#3** | `carbon_med` | **1804.2** | 62.1% | 16-6-18 | 59.8 / 80.0 | 0 | 171.5s | 2200 cr | 3.6 / 9023 cr | 53.3 |
| **#4** | `hof_r12_carbon` | **1640.2** | 38.5% | 8-15-17 | 56.6 / 80.0 | 0 | 162.9s | 1480 cr | 3.5 / 8602 cr | 60.5 |
| **#5** | `neon_high` | **1618.6** | 35.5% | 7-18-15 | 58.3 / 80.0 | 0 | 179.3s | 975 cr | 3.3 / 7066 cr | 50.9 |
| **#6** | `sonnet_high` | **1481.1** | 17.9% | 0-28-12 | 34.9 / 80.0 | 0 | 175.0s | 1300 cr | 3.3 / 8026 cr | 57.6 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `hof_r13_opus` | `opus_med` | `carbon_med` | `hof_r12_carbon` | `neon_high` | `sonnet_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_r13_opus` | — | 55.4% | 65.2% | 75.9% | 80.4% | 100.0% |
| `opus_med` | 44.6% | — | 56.6% | 77.4% | 81.0% | 93.3% |
| `carbon_med` | 34.8% | 43.4% | — | 71.4% | 68.0% | 93.0% |
| `hof_r12_carbon` | 24.1% | 22.6% | 28.6% | — | 59.8% | 57.4% |
| `neon_high` | 19.6% | 19.0% | 32.0% | 40.2% | — | 66.8% |
| `sonnet_high` | 0.0% | 6.7% | 7.0% | 42.6% | 33.2% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `hof_r13_opus`

- **vs `opus_med`** (seed=11519, map=urban_desert, size=192x192, swapped=true, dur=1080s, my_score=19.2%, my_bldg_hp=2716 vs opp=5000, my_fac=Some("175s"), opp_fac=Some("165s"), my_scrap=800 vs opp=5000, my_derr=3/9420cr vs opp=3/9303cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1679 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1798 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr=   58 b=2( 5000hp) E/I/T/H=3/6/0/0 d=3 scr=   0 | OPP: cr=   78 b=2( 5000hp) E/I/T/H=3/4/0/0 d=2 scr=   0
t= 300s | ME: cr=  258 b=2( 5000hp) E/I/T/H=3/8/6/0 d=3 scr=   0 | OPP: cr=  139 b=2( 5000hp) E/I/T/H=3/8/5/0 d=3 scr=   0
t= 450s | ME: cr=  308 b=2( 5000hp) E/I/T/H=3/8/13/0 d=3 scr=   0 | OPP: cr=  189 b=2( 5000hp) E/I/T/H=3/8/12/0 d=3 scr=   0
t= 600s | ME: cr=  358 b=2( 5000hp) E/I/T/H=3/8/20/0 d=3 scr=   0 | OPP: cr=  239 b=2( 5000hp) E/I/T/H=3/8/20/0 d=3 scr=   0
t= 900s | ME: cr=   19 b=2( 5000hp) E/I/T/H=2/31/11/0 d=3 scr= 600 | OPP: cr=  403 b=2( 5000hp) E/I/T/H=2/15/10/0 d=3 scr=2000
t=1080s | ME: cr=  384 b=1( 2716hp) E/I/T/H=0/0/0/0 d=3 scr= 800 | OPP: cr=  975 b=2( 5000hp) E/I/T/H=3/8/11/0 d=3 scr=5000
```

- **vs `opus_med`** (seed=11583, map=alpine_village, size=320x320, swapped=false, dur=1080s, my_score=40.7%, my_bldg_hp=3000 vs opp=3000, my_fac=Some("154s"), opp_fac=Some("155s"), my_scrap=600 vs opp=3600, my_derr=4/12742cr vs opp=4/12763cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 2075 b=1( 2000hp) E/I/T/H=3/3/0/0 d=3 scr=   0 | OPP: cr= 2095 b=1( 2000hp) E/I/T/H=3/3/0/0 d=3 scr=   0
t= 180s | ME: cr=  196 b=2( 5000hp) E/I/T/H=3/8/1/0 d=4 scr=   0 | OPP: cr=  219 b=2( 5000hp) E/I/T/H=3/8/1/0 d=4 scr=   0
t= 300s | ME: cr=   36 b=2( 5000hp) E/I/T/H=3/8/8/0 d=4 scr=   0 | OPP: cr=   59 b=2( 5000hp) E/I/T/H=3/8/8/0 d=4 scr=   0
t= 450s | ME: cr=  136 b=2( 5000hp) E/I/T/H=3/8/16/0 d=4 scr=   0 | OPP: cr=  159 b=2( 5000hp) E/I/T/H=3/8/16/0 d=4 scr=   0
t= 600s | ME: cr=  876 b=2( 5000hp) E/I/T/H=3/18/21/0 d=4 scr=   0 | OPP: cr=  899 b=2( 5000hp) E/I/T/H=3/18/21/0 d=4 scr=   0
t= 900s | ME: cr=  307 b=1( 3000hp) E/I/T/H=1/3/13/0 d=4 scr= 200 | OPP: cr=  126 b=1( 2620hp) E/I/T/H=1/6/9/0 d=4 scr=2400
t=1080s | ME: cr=  370 b=1( 3000hp) E/I/T/H=1/1/8/0 d=4 scr= 600 | OPP: cr=  303 b=1( 3000hp) E/I/T/H=1/2/13/0 d=4 scr=3600
```

### `opus_med`

- **vs `hof_r13_opus`** (seed=11583, map=alpine_village, size=320x320, swapped=true, dur=1070s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("154s"), opp_fac=Some("155s"), my_scrap=800 vs opp=4000, my_derr=4/12622cr vs opp=4/12643cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 2075 b=1( 2000hp) E/I/T/H=3/3/0/0 d=3 scr=   0 | OPP: cr= 2095 b=1( 2000hp) E/I/T/H=3/3/0/0 d=3 scr=   0
t= 180s | ME: cr=  196 b=2( 5000hp) E/I/T/H=3/8/1/0 d=4 scr=   0 | OPP: cr=  219 b=2( 5000hp) E/I/T/H=3/8/1/0 d=4 scr=   0
t= 300s | ME: cr=   36 b=2( 5000hp) E/I/T/H=3/8/8/0 d=4 scr=   0 | OPP: cr=   59 b=2( 5000hp) E/I/T/H=3/8/8/0 d=4 scr=   0
t= 450s | ME: cr=  136 b=2( 5000hp) E/I/T/H=3/8/16/0 d=4 scr=   0 | OPP: cr=  159 b=2( 5000hp) E/I/T/H=3/8/16/0 d=4 scr=   0
t= 600s | ME: cr=  876 b=2( 5000hp) E/I/T/H=3/18/21/0 d=4 scr=   0 | OPP: cr=  899 b=2( 5000hp) E/I/T/H=3/18/21/0 d=4 scr=   0
t= 900s | ME: cr=   74 b=1( 3000hp) E/I/T/H=1/2/14/0 d=4 scr= 800 | OPP: cr=   62 b=2( 5000hp) E/I/T/H=2/7/11/0 d=4 scr=3200
t=1070s | ME: cr=  152 b=0(    0hp) E/I/T/H=0/1/10/0 d=4 scr= 800 | OPP: cr=  312 b=2( 5000hp) E/I/T/H=2/8/18/0 d=4 scr=4000
```

- **vs `hof_r13_opus`** (seed=11519, map=urban_desert, size=192x192, swapped=false, dur=1080s, my_score=30.3%, my_bldg_hp=2895 vs opp=5000, my_fac=Some("175s"), opp_fac=Some("165s"), my_scrap=2200 vs opp=3200, my_derr=3/9420cr vs opp=3/9303cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1679 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1798 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr=   58 b=2( 5000hp) E/I/T/H=3/6/0/0 d=3 scr=   0 | OPP: cr=   78 b=2( 5000hp) E/I/T/H=3/4/0/0 d=2 scr=   0
t= 300s | ME: cr=  258 b=2( 5000hp) E/I/T/H=3/8/6/0 d=3 scr=   0 | OPP: cr=  139 b=2( 5000hp) E/I/T/H=3/8/5/0 d=3 scr=   0
t= 450s | ME: cr=  308 b=2( 5000hp) E/I/T/H=3/8/13/0 d=3 scr=   0 | OPP: cr=  189 b=2( 5000hp) E/I/T/H=3/8/12/0 d=3 scr=   0
t= 600s | ME: cr=  358 b=2( 5000hp) E/I/T/H=3/8/20/0 d=3 scr=   0 | OPP: cr=  239 b=2( 5000hp) E/I/T/H=3/8/20/0 d=3 scr=   0
t= 900s | ME: cr=  439 b=2( 5000hp) E/I/T/H=0/33/8/0 d=3 scr=1600 | OPP: cr=  848 b=2( 5000hp) E/I/T/H=0/22/12/0 d=3 scr=2200
t=1080s | ME: cr=  271 b=1( 2895hp) E/I/T/H=0/0/2/0 d=3 scr=2200 | OPP: cr=  253 b=2( 5000hp) E/I/T/H=2/15/7/0 d=3 scr=3200
```

### `carbon_med`

- **vs `neon_high`** (seed=11503, map=alpine_village, size=256x256, swapped=true, dur=715s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("147s"), opp_fac=Some("163s"), my_scrap=600 vs opp=1200, my_derr=3/6312cr vs opp=3/6204cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 2011 b=1( 2000hp) E/I/T/H=3/3/0/0 d=3 scr=   0 | OPP: cr= 1467 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr=   71 b=2( 5000hp) E/I/T/H=3/3/1/0 d=3 scr=   0 | OPP: cr=   44 b=2( 5000hp) E/I/T/H=3/3/1/0 d=3 scr=   0
t= 300s | ME: cr=  271 b=2( 5000hp) E/I/T/H=3/5/7/0 d=3 scr=   0 | OPP: cr=  164 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0
t= 450s | ME: cr=   72 b=2( 5000hp) E/I/T/H=3/5/9/0 d=3 scr= 600 | OPP: cr=  122 b=2( 5000hp) E/I/T/H=1/5/8/0 d=3 scr= 400
t= 600s | ME: cr=  273 b=2( 5000hp) E/I/T/H=2/5/6/0 d=3 scr= 600 | OPP: cr=   50 b=2( 5000hp) E/I/T/H=3/7/9/0 d=3 scr=1000
t= 715s | ME: cr=   51 b=0(    0hp) E/I/T/H=1/0/0/0 d=3 scr= 600 | OPP: cr=   82 b=2( 5000hp) E/I/T/H=1/5/10/0 d=3 scr=1200
```

- **vs `opus_med`** (seed=11503, map=alpine_village, size=256x256, swapped=false, dur=808s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("147s"), opp_fac=Some("155s"), my_scrap=200 vs opp=600, my_derr=3/7137cr vs opp=3/7044cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 2009 b=1( 2000hp) E/I/T/H=3/3/0/0 d=3 scr=   0 | OPP: cr= 1917 b=1( 2000hp) E/I/T/H=3/3/0/0 d=3 scr=   0
t= 180s | ME: cr=   69 b=2( 5000hp) E/I/T/H=3/3/1/0 d=3 scr=   0 | OPP: cr=  297 b=2( 5000hp) E/I/T/H=3/5/1/0 d=3 scr=   0
t= 300s | ME: cr=  269 b=2( 5000hp) E/I/T/H=3/5/7/0 d=3 scr=   0 | OPP: cr=  337 b=2( 5000hp) E/I/T/H=3/8/6/0 d=3 scr=   0
t= 450s | ME: cr=  319 b=2( 5000hp) E/I/T/H=3/5/14/0 d=3 scr=   0 | OPP: cr=  387 b=2( 5000hp) E/I/T/H=3/8/13/0 d=3 scr=   0
t= 600s | ME: cr=  209 b=2( 5000hp) E/I/T/H=3/7/20/0 d=3 scr=   0 | OPP: cr=   37 b=2( 5000hp) E/I/T/H=3/8/20/0 d=3 scr=   0
t= 807s | ME: cr=  220 b=0(    0hp) E/I/T/H=1/3/19/0 d=3 scr= 200 | OPP: cr=  260 b=2( 5000hp) E/I/T/H=3/21/21/0 d=3 scr= 600
```

### `hof_r12_carbon`

- **vs `neon_high`** (seed=11503, map=alpine_village, size=256x256, swapped=true, dur=633s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("157s"), opp_fac=Some("163s"), my_scrap=600 vs opp=1400, my_derr=3/5556cr vs opp=4/5719cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1794 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1467 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr=   57 b=2( 5000hp) E/I/T/H=3/4/1/0 d=3 scr=   0 | OPP: cr=  363 b=2( 5000hp) E/I/T/H=3/3/1/0 d=3 scr=   0
t= 300s | ME: cr=   97 b=2( 5000hp) E/I/T/H=3/7/7/0 d=3 scr=   0 | OPP: cr=   83 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0
t= 450s | ME: cr=  377 b=2( 5000hp) E/I/T/H=3/8/9/0 d=3 scr= 200 | OPP: cr=  249 b=2( 5000hp) E/I/T/H=2/5/9/0 d=3 scr=   0
t= 600s | ME: cr=  283 b=2( 4905hp) E/I/T/H=1/1/3/0 d=3 scr= 600 | OPP: cr=  111 b=2( 5000hp) E/I/T/H=3/5/11/0 d=3 scr=1000
t= 633s | ME: cr=  400 b=0(    0hp) E/I/T/H=0/0/1/0 d=2 scr= 600 | OPP: cr=  488 b=2( 5000hp) E/I/T/H=3/5/11/0 d=4 scr=1400
```

- **vs `neon_high`** (seed=11583, map=alpine_village, size=320x320, swapped=false, dur=695s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("162s"), opp_fac=Some("164s"), my_scrap=600 vs opp=1600, my_derr=4/7759cr vs opp=4/7441cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1681 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1759 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr=   58 b=2( 5000hp) E/I/T/H=3/3/1/0 d=3 scr=   0 | OPP: cr=  119 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=   75 b=2( 5000hp) E/I/T/H=3/8/7/0 d=4 scr=   0 | OPP: cr=  157 b=2( 5000hp) E/I/T/H=3/8/6/0 d=4 scr=   0
t= 450s | ME: cr=  206 b=2( 5000hp) E/I/T/H=3/4/12/0 d=4 scr= 600 | OPP: cr=   97 b=2( 5000hp) E/I/T/H=3/5/11/0 d=4 scr=   0
t= 600s | ME: cr=  342 b=2( 5000hp) E/I/T/H=3/4/5/0 d=4 scr= 600 | OPP: cr=  332 b=2( 5000hp) E/I/T/H=3/5/12/0 d=4 scr= 600
t= 695s | ME: cr=  161 b=0(    0hp) E/I/T/H=1/0/0/0 d=4 scr= 600 | OPP: cr=  302 b=2( 5000hp) E/I/T/H=3/6/15/0 d=4 scr=1600
```

### `neon_high`

- **vs `carbon_med`** (seed=11519, map=urban_desert, size=192x192, swapped=false, dur=630s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("192s"), opp_fac=Some("174s"), my_scrap=400 vs opp=1000, my_derr=3/4701cr vs opp=3/5358cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1479 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1484 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr=   59 b=2( 2951hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr=  375 b=2( 5000hp) E/I/T/H=3/3/0/0 d=3 scr=   0
t= 300s | ME: cr=  156 b=2( 5000hp) E/I/T/H=3/6/4/0 d=3 scr=   0 | OPP: cr=   95 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0
t= 450s | ME: cr=  277 b=2( 5000hp) E/I/T/H=2/3/7/0 d=3 scr=   0 | OPP: cr=   65 b=2( 5000hp) E/I/T/H=3/5/11/0 d=3 scr=   0
t= 600s | ME: cr=  128 b=1( 3000hp) E/I/T/H=0/0/1/0 d=3 scr= 400 | OPP: cr=  268 b=2( 5000hp) E/I/T/H=3/4/7/0 d=3 scr= 400
t= 629s | ME: cr=  269 b=0(    0hp) E/I/T/H=0/0/1/0 d=3 scr= 400 | OPP: cr=  632 b=2( 5000hp) E/I/T/H=3/3/8/0 d=3 scr=1000
```

- **vs `carbon_med`** (seed=11519, map=urban_desert, size=192x192, swapped=true, dur=1003s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("192s"), opp_fac=Some("159s"), my_scrap=2400 vs opp=3600, my_derr=3/8052cr vs opp=3/8805cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1480 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1675 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr=   60 b=2( 2951hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr=   56 b=2( 5000hp) E/I/T/H=3/3/1/0 d=3 scr=   0
t= 300s | ME: cr=  140 b=2( 5000hp) E/I/T/H=3/6/4/0 d=3 scr=   0 | OPP: cr=  176 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0
t= 450s | ME: cr=  287 b=2( 5000hp) E/I/T/H=1/3/3/0 d=3 scr=   0 | OPP: cr=  166 b=2( 5000hp) E/I/T/H=3/4/4/0 d=3 scr= 200
t= 600s | ME: cr=  191 b=2( 5000hp) E/I/T/H=2/6/10/0 d=3 scr=1200 | OPP: cr=  156 b=2( 5000hp) E/I/T/H=3/6/10/0 d=3 scr=1000
t= 900s | ME: cr=  188 b=2( 5000hp) E/I/T/H=0/2/4/0 d=3 scr=2200 | OPP: cr=  107 b=2( 5000hp) E/I/T/H=2/3/9/0 d=3 scr=2800
t=1003s | ME: cr=  291 b=0(    0hp) E/I/T/H=1/0/0/0 d=3 scr=2400 | OPP: cr=  298 b=2( 5000hp) E/I/T/H=3/5/13/0 d=3 scr=3600
```

### `sonnet_high`

- **vs `neon_high`** (seed=11503, map=alpine_village, size=256x256, swapped=false, dur=1020s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("183s"), opp_fac=Some("201s"), my_scrap=3000 vs opp=600, my_derr=3/8916cr vs opp=3/7941cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1733 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1365 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr=  660 b=2( 4626hp) E/I/T/H=3/4/0/0 d=3 scr=   0 | OPP: cr= 2145 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 300s | ME: cr=  380 b=2( 5000hp) E/I/T/H=3/4/6/0 d=3 scr=   0 | OPP: cr=  143 b=2( 5000hp) E/I/T/H=3/5/3/0 d=2 scr=   0
t= 450s | ME: cr=  110 b=2( 5000hp) E/I/T/H=3/4/12/0 d=3 scr=   0 | OPP: cr=  335 b=2( 5000hp) E/I/T/H=3/6/11/0 d=3 scr=   0
t= 600s | ME: cr=   12 b=2( 5000hp) E/I/T/H=2/4/14/0 d=3 scr=1400 | OPP: cr=  253 b=2( 5000hp) E/I/T/H=3/5/11/0 d=3 scr=   0
t= 900s | ME: cr=   92 b=2( 4858hp) E/I/T/H=2/4/4/0 d=3 scr=3000 | OPP: cr=   36 b=2( 5000hp) E/I/T/H=2/2/11/0 d=3 scr= 400
t=1019s | ME: cr=  421 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr=3000 | OPP: cr=  377 b=2( 5000hp) E/I/T/H=3/4/15/0 d=3 scr= 600
```

- **vs `neon_high`** (seed=11503, map=alpine_village, size=256x256, swapped=true, dur=568s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("156s"), opp_fac=Some("167s"), my_scrap=1000 vs opp=400, my_derr=3/4926cr vs opp=3/4560cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1734 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1467 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr=  338 b=2( 5000hp) E/I/T/H=3/4/1/0 d=3 scr=   0 | OPP: cr=  386 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=  218 b=2( 5000hp) E/I/T/H=3/4/6/0 d=3 scr=   0 | OPP: cr=  173 b=2( 5000hp) E/I/T/H=3/5/5/0 d=3 scr=   0
t= 450s | ME: cr=  165 b=2( 4842hp) E/I/T/H=1/1/4/0 d=3 scr= 600 | OPP: cr=   54 b=2( 5000hp) E/I/T/H=3/3/8/0 d=3 scr=   0
t= 567s | ME: cr=  207 b=0(    0hp) E/I/T/H=1/0/0/0 d=3 scr=1000 | OPP: cr=  226 b=2( 5000hp) E/I/T/H=3/5/12/0 d=3 scr= 400
```

