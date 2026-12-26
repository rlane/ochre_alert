# Competitive Model League — Round 16 (`mode=2v2`, `suite=round:17`)

## Standings (Anchored at `hof_r15_opus = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `opus_med` | **2000.0** | 78.2% | 24-1-15 | 28.3 / 80.0 | 0 | 186.2s | 4560 cr | 4.6 / 15515 cr | 98.7 |
| **#2** | `hof_r15_opus` | **1900.0** | 64.8% | 17-3-20 | 28.4 / 80.0 | 0 | 186.2s | 4310 cr | 4.0 / 15575 cr | 114.4 |
| **#3** | `carbon_med` | **1858.7** | 59.0% | 17-10-13 | 54.7 / 80.0 | 0 | 184.7s | 4300 cr | 3.6 / 14446 cr | 123.3 |
| **#4** | `neon_high` | **1733.1** | 40.2% | 5-16-19 | 55.5 / 80.0 | 0 | 193.3s | 2910 cr | 4.0 / 14971 cr | 139.9 |
| **#5** | `hof_r12_carbon` | **1691.5** | 34.2% | 7-19-14 | 51.9 / 80.0 | 0 | 179.4s | 2290 cr | 3.6 / 14209 cr | 137.4 |
| **#6** | `sonnet_high` | **1614.4** | 23.6% | 2-23-15 | 37.2 / 80.0 | 0 | 199.7s | 3405 cr | 3.6 / 15981 cr | 137.9 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `opus_med` | `hof_r15_opus` | `carbon_med` | `neon_high` | `hof_r12_carbon` | `sonnet_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | — | 58.7% | 86.3% | 65.3% | 92.7% | 88.1% |
| `hof_r15_opus` | 41.3% | — | 38.6% | 70.3% | 87.0% | 87.1% |
| `carbon_med` | 13.7% | 61.4% | — | 77.8% | 63.3% | 78.9% |
| `neon_high` | 34.7% | 29.7% | 22.2% | — | 43.1% | 71.0% |
| `hof_r12_carbon` | 7.3% | 13.0% | 36.7% | 56.9% | — | 57.0% |
| `sonnet_high` | 11.9% | 12.9% | 21.1% | 29.0% | 43.0% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `opus_med`

- **vs `neon_high`** (seed=11747, map=urban_desert, size=256x256, swapped=true, dur=1500s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("206s"), opp_fac=Some("179s"), my_scrap=7000 vs opp=5800, my_derr=11/25466cr vs opp=12/23876cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3131 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 2694 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 180s | ME: cr= 3105 b=3( 4300hp) E/I/T/H=4/8/0/0 d=4 scr=   0 | OPP: cr=  513 b=4( 7356hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  270 b=4(10000hp) E/I/T/H=6/12/11/0 d=5 scr=   0 | OPP: cr=  315 b=4(10000hp) E/I/T/H=4/6/10/0 d=3 scr=   0
t= 450s | ME: cr=   76 b=4(10000hp) E/I/T/H=7/8/25/0 d=4 scr=   0 | OPP: cr=  257 b=4(10000hp) E/I/T/H=4/6/23/0 d=4 scr=   0
t= 600s | ME: cr=  360 b=4(10000hp) E/I/T/H=8/9/10/0 d=4 scr=1000 | OPP: cr=  520 b=4(10000hp) E/I/T/H=5/6/11/0 d=4 scr=   0
t= 900s | ME: cr=  341 b=4(10000hp) E/I/T/H=2/11/6/0 d=5 scr=1600 | OPP: cr=  425 b=4(10000hp) E/I/T/H=4/7/22/0 d=3 scr=3200
t=1500s | ME: cr=  610 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr=7000 | OPP: cr=  425 b=4(10000hp) E/I/T/H=6/7/23/0 d=5 scr=5800
```

- **vs `carbon_med`** (seed=11719, map=alpine_village, size=192x192, swapped=false, dur=1500s, my_score=34.7%, my_bldg_hp=10000 vs opp=10000, my_fac=Some("181s"), opp_fac=Some("186s"), my_scrap=1400 vs opp=7600, my_derr=2/11940cr vs opp=2/11908cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3058 b=2( 4000hp) E/I/T/H=4/8/0/0 d=2 scr=   0 | OPP: cr= 3185 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=  338 b=4( 7506hp) E/I/T/H=4/8/0/0 d=2 scr=   0 | OPP: cr=  465 b=4( 8380hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  778 b=4(10000hp) E/I/T/H=6/12/6/0 d=2 scr=   0 | OPP: cr=  465 b=4(10000hp) E/I/T/H=4/8/8/0 d=2 scr=   0
t= 450s | ME: cr=  178 b=4(10000hp) E/I/T/H=6/11/16/0 d=2 scr=   0 | OPP: cr=  588 b=4(10000hp) E/I/T/H=4/8/18/0 d=2 scr=   0
t= 600s | ME: cr=  298 b=4(10000hp) E/I/T/H=6/7/27/0 d=2 scr=   0 | OPP: cr=  588 b=4(10000hp) E/I/T/H=6/8/28/0 d=2 scr=   0
t= 900s | ME: cr=  618 b=4(10000hp) E/I/T/H=6/5/41/0 d=2 scr=   0 | OPP: cr=  429 b=4(10000hp) E/I/T/H=6/5/44/0 d=2 scr=   0
t=1500s | ME: cr=  245 b=4(10000hp) E/I/T/H=2/6/1/0 d=2 scr=1400 | OPP: cr=  365 b=4(10000hp) E/I/T/H=6/6/18/0 d=2 scr=7600
```

### `hof_r15_opus`

- **vs `carbon_med`** (seed=11703, map=farmland, size=256x256, swapped=false, dur=1250s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("180s"), opp_fac=Some("183s"), my_scrap=2000 vs opp=6600, my_derr=3/14522cr vs opp=3/14626cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3275 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3383 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  795 b=4( 9961hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  503 b=4( 9025hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  435 b=4(10000hp) E/I/T/H=6/16/8/0 d=3 scr=   0 | OPP: cr=  583 b=4(10000hp) E/I/T/H=4/8/10/0 d=3 scr=   0
t= 450s | ME: cr=  435 b=4(10000hp) E/I/T/H=6/16/20/0 d=3 scr=   0 | OPP: cr=  383 b=4(10000hp) E/I/T/H=6/8/20/0 d=3 scr=   0
t= 600s | ME: cr=  435 b=4(10000hp) E/I/T/H=6/16/32/0 d=3 scr=   0 | OPP: cr=  383 b=4(10000hp) E/I/T/H=6/8/32/0 d=3 scr=   0
t= 900s | ME: cr=  403 b=4(10000hp) E/I/T/H=6/10/13/0 d=3 scr=   0 | OPP: cr=  454 b=4(10000hp) E/I/T/H=7/6/25/0 d=3 scr=1000
t=1250s | ME: cr=  318 b=0(    0hp) E/I/T/H=1/0/0/0 d=3 scr=2000 | OPP: cr=  409 b=4(10000hp) E/I/T/H=10/9/21/0 d=3 scr=6600
```

- **vs `carbon_med`** (seed=11783, map=farmland, size=320x320, swapped=true, dur=1350s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("178s"), opp_fac=Some("172s"), my_scrap=2000 vs opp=7200, my_derr=4/20700cr vs opp=4/20816cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3498 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3035 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=   58 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  409 b=4(10000hp) E/I/T/H=4/6/0/0 d=4 scr=   0
t= 300s | ME: cr=  409 b=4(10000hp) E/I/T/H=6/16/8/0 d=4 scr=   0 | OPP: cr=  569 b=4(10000hp) E/I/T/H=4/8/12/0 d=4 scr=   0
t= 450s | ME: cr=  209 b=4(10000hp) E/I/T/H=6/16/22/0 d=4 scr=   0 | OPP: cr=  169 b=4(10000hp) E/I/T/H=6/8/24/0 d=4 scr=   0
t= 600s | ME: cr=  809 b=4(10000hp) E/I/T/H=6/16/36/0 d=4 scr=   0 | OPP: cr=  769 b=4(10000hp) E/I/T/H=6/8/38/0 d=4 scr=   0
t= 900s | ME: cr=  429 b=4(10000hp) E/I/T/H=2/10/12/0 d=4 scr= 800 | OPP: cr=  304 b=4(10000hp) E/I/T/H=9/11/19/0 d=4 scr=3600
t=1350s | ME: cr=  531 b=0(    0hp) E/I/T/H=0/0/0/0 d=4 scr=2000 | OPP: cr=  408 b=4(10000hp) E/I/T/H=9/10/22/0 d=4 scr=7200
```

### `carbon_med`

- **vs `opus_med`** (seed=11703, map=farmland, size=256x256, swapped=false, dur=1067s, my_score=0.0%, my_bldg_hp=0 vs opp=13000, my_fac=Some("183s"), opp_fac=Some("180s"), my_scrap=1000 vs opp=5200, my_derr=3/11314cr vs opp=6/14168cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3383 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3275 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  503 b=4( 9025hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  795 b=4( 9961hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  583 b=4(10000hp) E/I/T/H=4/8/10/0 d=3 scr=   0 | OPP: cr=  755 b=4(10000hp) E/I/T/H=6/12/8/0 d=3 scr=   0
t= 450s | ME: cr=  383 b=4(10000hp) E/I/T/H=6/8/20/0 d=3 scr=   0 | OPP: cr=  755 b=4(10000hp) E/I/T/H=6/12/20/0 d=3 scr=   0
t= 600s | ME: cr=  383 b=4(10000hp) E/I/T/H=6/8/32/0 d=3 scr=   0 | OPP: cr=  755 b=4(10000hp) E/I/T/H=6/12/32/0 d=3 scr=   0
t= 900s | ME: cr=   60 b=4(10000hp) E/I/T/H=6/5/29/0 d=3 scr=   0 | OPP: cr=  555 b=4(10000hp) E/I/T/H=10/8/36/0 d=3 scr=   0
t=1066s | ME: cr=  496 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr=1000 | OPP: cr= 1778 b=5(13000hp) E/I/T/H=12/10/21/0 d=6 scr=5200
```

- **vs `opus_med`** (seed=11703, map=farmland, size=256x256, swapped=true, dur=1066s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("179s"), opp_fac=Some("174s"), my_scrap=200 vs opp=4000, my_derr=4/11644cr vs opp=6/14192cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3261 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3500 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  781 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=   60 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  181 b=4(10000hp) E/I/T/H=6/8/10/0 d=2 scr=   0 | OPP: cr=  510 b=4(10000hp) E/I/T/H=6/12/10/0 d=4 scr=   0
t= 450s | ME: cr=  197 b=4(10000hp) E/I/T/H=6/10/20/0 d=3 scr=   0 | OPP: cr=  384 b=4(10000hp) E/I/T/H=6/12/21/0 d=3 scr=   0
t= 600s | ME: cr=  197 b=4(10000hp) E/I/T/H=6/10/32/0 d=3 scr=   0 | OPP: cr=  584 b=4(10000hp) E/I/T/H=6/12/32/0 d=3 scr=   0
t= 900s | ME: cr=  677 b=4(10000hp) E/I/T/H=6/2/28/0 d=3 scr=   0 | OPP: cr=  385 b=4(10000hp) E/I/T/H=8/8/34/0 d=3 scr=   0
t=1066s | ME: cr=  409 b=0(    0hp) E/I/T/H=1/0/0/0 d=0 scr= 200 | OPP: cr= 2680 b=4(10000hp) E/I/T/H=10/8/33/0 d=6 scr=4000
```

### `neon_high`

- **vs `carbon_med`** (seed=11719, map=alpine_village, size=192x192, swapped=false, dur=1310s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("187s"), opp_fac=Some("187s"), my_scrap=1000 vs opp=3400, my_derr=2/10372cr vs opp=2/10376cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3178 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3179 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=  458 b=4( 8418hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr=  459 b=4( 8307hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  618 b=4(10000hp) E/I/T/H=4/6/8/0 d=2 scr=   0 | OPP: cr=  299 b=4(10000hp) E/I/T/H=4/8/8/0 d=2 scr=   0
t= 450s | ME: cr=   18 b=4(10000hp) E/I/T/H=4/6/18/0 d=2 scr=   0 | OPP: cr=  499 b=4(10000hp) E/I/T/H=4/8/18/0 d=2 scr=   0
t= 600s | ME: cr=  497 b=4(10000hp) E/I/T/H=6/6/15/0 d=2 scr= 200 | OPP: cr=  311 b=4(10000hp) E/I/T/H=4/4/14/0 d=2 scr= 400
t= 900s | ME: cr=  394 b=4(10000hp) E/I/T/H=5/7/12/0 d=2 scr= 600 | OPP: cr=  584 b=4(10000hp) E/I/T/H=8/8/15/0 d=2 scr=1400
t=1309s | ME: cr=  710 b=0(    0hp) E/I/T/H=0/0/1/0 d=2 scr=1000 | OPP: cr=  521 b=4(10000hp) E/I/T/H=8/8/24/0 d=2 scr=3400
```

- **vs `carbon_med`** (seed=11719, map=alpine_village, size=192x192, swapped=true, dur=806s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("186s"), opp_fac=Some("186s"), my_scrap=1400 vs opp=2000, my_derr=2/6336cr vs opp=3/6626cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3186 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3185 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=  466 b=4( 8495hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr=  465 b=4( 8374hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  626 b=4(10000hp) E/I/T/H=4/6/8/0 d=2 scr=   0 | OPP: cr=  305 b=4(10000hp) E/I/T/H=4/8/8/0 d=2 scr=   0
t= 450s | ME: cr=   26 b=4(10000hp) E/I/T/H=4/6/18/0 d=2 scr=   0 | OPP: cr=  505 b=4(10000hp) E/I/T/H=4/8/18/0 d=2 scr=   0
t= 600s | ME: cr=  478 b=4(10000hp) E/I/T/H=4/4/8/0 d=2 scr= 400 | OPP: cr=  104 b=4(10000hp) E/I/T/H=4/8/14/0 d=2 scr= 600
t= 806s | ME: cr=  311 b=0(    0hp) E/I/T/H=1/0/1/0 d=1 scr=1400 | OPP: cr=  705 b=4(10000hp) E/I/T/H=6/8/17/0 d=3 scr=2000
```

### `hof_r12_carbon`

- **vs `neon_high`** (seed=11719, map=alpine_village, size=192x192, swapped=true, dur=1294s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("186s"), opp_fac=Some("186s"), my_scrap=5200 vs opp=3800, my_derr=2/9616cr vs opp=4/11420cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3198 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3186 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=  478 b=4( 8489hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr=  466 b=4( 8495hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  158 b=4(10000hp) E/I/T/H=4/10/6/0 d=2 scr=   0 | OPP: cr=  626 b=4(10000hp) E/I/T/H=4/6/8/0 d=2 scr=   0
t= 450s | ME: cr=  678 b=4(10000hp) E/I/T/H=4/16/16/0 d=2 scr=   0 | OPP: cr=   26 b=4(10000hp) E/I/T/H=4/6/18/0 d=2 scr=   0
t= 600s | ME: cr=  288 b=4(10000hp) E/I/T/H=5/10/13/0 d=2 scr= 600 | OPP: cr=  190 b=4(10000hp) E/I/T/H=6/5/16/0 d=2 scr=   0
t= 900s | ME: cr=  387 b=4(10000hp) E/I/T/H=4/11/10/0 d=2 scr=3000 | OPP: cr=  692 b=4(10000hp) E/I/T/H=6/7/14/0 d=2 scr=2000
t=1294s | ME: cr=  825 b=0(    0hp) E/I/T/H=1/0/0/0 d=0 scr=5200 | OPP: cr=  216 b=4(10000hp) E/I/T/H=6/6/20/0 d=4 scr=3800
```

- **vs `carbon_med`** (seed=11703, map=farmland, size=256x256, swapped=false, dur=1002s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("173s"), opp_fac=Some("178s"), my_scrap=1000 vs opp=4400, my_derr=3/11606cr vs opp=3/11638cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3271 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3383 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  311 b=4( 8617hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  103 b=4( 9856hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  631 b=4(10000hp) E/I/T/H=4/10/9/0 d=3 scr=   0 | OPP: cr=  583 b=4(10000hp) E/I/T/H=4/8/10/0 d=3 scr=   0
t= 450s | ME: cr=  351 b=4(10000hp) E/I/T/H=5/16/19/0 d=3 scr=   0 | OPP: cr=  383 b=4(10000hp) E/I/T/H=6/8/20/0 d=3 scr=   0
t= 600s | ME: cr=  351 b=4(10000hp) E/I/T/H=6/16/31/0 d=3 scr=   0 | OPP: cr=  383 b=4(10000hp) E/I/T/H=6/8/32/0 d=3 scr=   0
t= 900s | ME: cr=  134 b=4(10000hp) E/I/T/H=2/4/5/0 d=3 scr=1000 | OPP: cr=  172 b=4(10000hp) E/I/T/H=7/7/26/0 d=3 scr=2800
t=1001s | ME: cr=  722 b=0(    0hp) E/I/T/H=0/0/1/0 d=3 scr=1000 | OPP: cr=  676 b=4(10000hp) E/I/T/H=7/9/28/0 d=3 scr=4400
```

### `sonnet_high`

- **vs `neon_high`** (seed=11703, map=farmland, size=256x256, swapped=true, dur=1194s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("203s"), opp_fac=Some("210s"), my_scrap=3200 vs opp=1200, my_derr=3/11626cr vs opp=4/14512cr)
```text
t=  60s | ME: cr=  920 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2483 b=2( 4000hp) E/I/T/H=6/6/0/0 d=1 scr=   0 | OPP: cr= 2782 b=2( 4000hp) E/I/T/H=4/5/0/0 d=1 scr=   0
t= 180s | ME: cr= 2290 b=3( 4341hp) E/I/T/H=6/6/0/0 d=3 scr=   0 | OPP: cr= 4142 b=2( 4000hp) E/I/T/H=4/4/0/0 d=1 scr=   0
t= 300s | ME: cr=  490 b=4(10000hp) E/I/T/H=6/6/8/0 d=3 scr=   0 | OPP: cr=  102 b=4( 9909hp) E/I/T/H=4/6/4/0 d=2 scr=   0
t= 450s | ME: cr=  250 b=4(10000hp) E/I/T/H=6/7/19/0 d=3 scr=   0 | OPP: cr=  295 b=4(10000hp) E/I/T/H=4/6/17/0 d=3 scr=   0
t= 600s | ME: cr= 1091 b=4(10000hp) E/I/T/H=6/7/23/0 d=3 scr=1200 | OPP: cr=  524 b=4(10000hp) E/I/T/H=6/6/18/0 d=3 scr=   0
t= 900s | ME: cr=  211 b=4(10000hp) E/I/T/H=4/6/28/0 d=2 scr=2200 | OPP: cr=  323 b=4(10000hp) E/I/T/H=6/6/29/0 d=4 scr=   0
t=1193s | ME: cr= 1412 b=0(    0hp) E/I/T/H=0/1/0/0 d=2 scr=3200 | OPP: cr=  469 b=4(10000hp) E/I/T/H=6/6/23/0 d=4 scr=1200
```

- **vs `neon_high`** (seed=11719, map=alpine_village, size=192x192, swapped=false, dur=878s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("186s"), opp_fac=Some("208s"), my_scrap=2000 vs opp=1400, my_derr=2/6960cr vs opp=2/6916cr)
```text
t=  60s | ME: cr=  920 b=2( 4000hp) E/I/T/H=6/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3024 b=2( 4000hp) E/I/T/H=6/6/0/0 d=2 scr=   0 | OPP: cr= 3016 b=2( 4000hp) E/I/T/H=4/3/0/0 d=2 scr=   0
t= 180s | ME: cr= 2264 b=3( 6059hp) E/I/T/H=6/7/0/0 d=2 scr=   0 | OPP: cr= 4071 b=2( 4000hp) E/I/T/H=4/4/0/0 d=2 scr=   0
t= 300s | ME: cr=  304 b=4(10000hp) E/I/T/H=6/11/6/0 d=2 scr=   0 | OPP: cr=  471 b=4(10000hp) E/I/T/H=4/6/6/0 d=2 scr=   0
t= 450s | ME: cr=  504 b=4(10000hp) E/I/T/H=6/11/17/0 d=2 scr=   0 | OPP: cr=  671 b=4(10000hp) E/I/T/H=4/6/16/0 d=2 scr=   0
t= 600s | ME: cr=  208 b=4(10000hp) E/I/T/H=4/4/10/0 d=2 scr=   0 | OPP: cr=  348 b=4(10000hp) E/I/T/H=5/6/15/0 d=2 scr=   0
t= 877s | ME: cr=  979 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=2000 | OPP: cr=  119 b=4(10000hp) E/I/T/H=6/7/22/0 d=2 scr=1400
```

