# Competitive Model League — Round 10 (`mode=2v2`, `suite=round:11`)

## Standings (Anchored at `hof_r9_neon = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `sonnet_high` | **2046.3** | 72.7% | 23-7-10 | 53.6 / 80.0 | 0 | 234.0s | 2525 cr | 2.0 / 6031 cr | 105.3 |
| **#2** | `carbon_med` | **1987.4** | 64.6% | 15-5-20 | 60.8 / 80.0 | 0 | 205.6s | 1763 cr | 2.3 / 7156 cr | 98.9 |
| **#3** | `neon_high` | **1965.3** | 61.4% | 16-7-17 | 59.5 / 80.0 | 0 | 200.9s | 1460 cr | 2.6 / 7419 cr | 96.5 |
| **#4** | `hof_r9_neon` | **1900.0** | 51.5% | 13-13-14 | 56.8 / 80.0 | 0 | 222.1s | 1757 cr | 2.6 / 6735 cr | 115.3 |
| **#5** | `hof_r8_neon` | **1745.2** | 29.3% | 6-20-14 | 62.3 / 80.0 | 0 | 242.3s | 1671 cr | 2.3 / 6572 cr | 157.5 |
| **#6** | `opus_med` | **1675.3** | 20.6% | 4-25-11 | 37.2 / 80.0 | 0 | 210.5s | 2425 cr | 2.0 / 5547 cr | 145.7 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `sonnet_high` | `carbon_med` | `neon_high` | `hof_r9_neon` | `hof_r8_neon` | `opus_med` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `sonnet_high` | — | 32.2% | 58.7% | 94.6% | 89.9% | 88.1% |
| `carbon_med` | 67.8% | — | 60.2% | 64.0% | 76.0% | 54.7% |
| `neon_high` | 41.3% | 39.8% | — | 61.2% | 71.5% | 93.1% |
| `hof_r9_neon` | 5.4% | 36.0% | 38.8% | — | 91.6% | 85.5% |
| `hof_r8_neon` | 10.1% | 24.0% | 28.5% | 8.4% | — | 75.6% |
| `opus_med` | 11.9% | 45.3% | 6.9% | 14.5% | 24.4% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `sonnet_high`

- **vs `neon_high`** (seed=11103, biome=TemperateTown, size=256x256, swapped=true, dur=470s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("212s"), opp_fac=Some("193s"), my_scrap=0 vs opp=0, my_derr=2/3280cr vs opp=2/3480cr)
```text
t=  60s | ME: cr=  800 b=2( 4000hp) E/I/T/H=4/10/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2169 b=2( 4000hp) E/I/T/H=3/9/0/0 d=1 scr=   0 | OPP: cr= 2914 b=2( 4000hp) E/I/T/H=4/7/0/0 d=2 scr=   0
t= 180s | ME: cr= 3955 b=2( 4000hp) E/I/T/H=4/8/0/0 d=2 scr=   0 | OPP: cr=  193 b=4( 5692hp) E/I/T/H=4/7/0/0 d=2 scr=   0
t= 300s | ME: cr= 3595 b=3( 7000hp) E/I/T/H=4/7/2/0 d=2 scr=   0 | OPP: cr=  109 b=4(10000hp) E/I/T/H=4/5/6/0 d=2 scr=   0
t= 450s | ME: cr=  819 b=2( 2753hp) E/I/T/H=0/0/2/0 d=2 scr=   0 | OPP: cr=  271 b=4(10000hp) E/I/T/H=6/8/14/0 d=2 scr=   0
t= 470s | ME: cr=  926 b=0(    0hp) E/I/T/H=0/0/1/0 d=2 scr=   0 | OPP: cr=  359 b=4(10000hp) E/I/T/H=6/8/15/0 d=2 scr=   0
```

- **vs `neon_high`** (seed=11119, biome=DesertIndustrial, size=192x192, swapped=false, dur=596s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("241s"), opp_fac=Some("206s"), my_scrap=600 vs opp=600, my_derr=1/1526cr vs opp=2/3352cr)
```text
t=  60s | ME: cr=  880 b=2( 4000hp) E/I/T/H=4/9/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2145 b=2( 4000hp) E/I/T/H=4/7/0/0 d=1 scr=   0 | OPP: cr= 2472 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 180s | ME: cr= 3425 b=2( 4000hp) E/I/T/H=4/9/0/0 d=1 scr=   0 | OPP: cr= 3912 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 300s | ME: cr=  305 b=4(10000hp) E/I/T/H=4/5/2/0 d=1 scr=   0 | OPP: cr=  452 b=4(10000hp) E/I/T/H=5/6/4/0 d=1 scr=   0
t= 450s | ME: cr=  321 b=4(10000hp) E/I/T/H=4/2/3/0 d=0 scr= 400 | OPP: cr=  650 b=4(10000hp) E/I/T/H=6/7/6/0 d=2 scr= 200
t= 596s | ME: cr=  494 b=0(    0hp) E/I/T/H=0/0/1/0 d=0 scr= 600 | OPP: cr=  964 b=4(10000hp) E/I/T/H=6/6/12/0 d=2 scr= 600
```

### `carbon_med`

- **vs `neon_high`** (seed=11119, biome=DesertIndustrial, size=192x192, swapped=false, dur=902s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("212s"), opp_fac=Some("219s"), my_scrap=1400 vs opp=2000, my_derr=1/1982cr vs opp=2/5376cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2664 b=2( 4000hp) E/I/T/H=4/5/0/0 d=1 scr=   0 | OPP: cr= 2745 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 180s | ME: cr= 4104 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 4025 b=2( 4000hp) E/I/T/H=4/8/0/0 d=1 scr=   0
t= 300s | ME: cr=  424 b=4(10000hp) E/I/T/H=4/8/4/0 d=1 scr=   0 | OPP: cr=  105 b=4(10000hp) E/I/T/H=4/8/4/0 d=1 scr=   0
t= 450s | ME: cr=  390 b=4(10000hp) E/I/T/H=3/3/6/0 d=1 scr=   0 | OPP: cr=  510 b=4(10000hp) E/I/T/H=6/6/9/0 d=1 scr= 800
t= 600s | ME: cr=  124 b=4(10000hp) E/I/T/H=2/4/4/0 d=0 scr= 400 | OPP: cr=  723 b=4(10000hp) E/I/T/H=5/5/4/0 d=2 scr=1800
t= 900s | ME: cr=  921 b=1(  243hp) E/I/T/H=0/0/0/0 d=0 scr=1400 | OPP: cr=  530 b=4(10000hp) E/I/T/H=6/6/13/0 d=2 scr=2000
t= 902s | ME: cr=  567 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr=1400 | OPP: cr=  515 b=4(10000hp) E/I/T/H=6/8/13/0 d=2 scr=2000
```

- **vs `opus_med`** (seed=11103, biome=TemperateTown, size=256x256, swapped=false, dur=771s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("194s"), opp_fac=Some("204s"), my_scrap=600 vs opp=3000, my_derr=2/4472cr vs opp=4/7684cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr=  960 b=2( 4000hp) E/I/T/H=4/8/0/0 d=0 scr=   0
t= 120s | ME: cr= 2973 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 2496 b=2( 4000hp) E/I/T/H=4/8/0/0 d=1 scr=   0
t= 180s | ME: cr=  253 b=4( 6239hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 4418 b=2( 4000hp) E/I/T/H=4/7/0/0 d=2 scr=   0
t= 300s | ME: cr=  733 b=4(10000hp) E/I/T/H=4/12/6/0 d=2 scr=   0 | OPP: cr=  458 b=4(10000hp) E/I/T/H=6/16/4/0 d=2 scr=   0
t= 450s | ME: cr=  315 b=4(10000hp) E/I/T/H=5/7/6/0 d=2 scr= 200 | OPP: cr=  336 b=4(10000hp) E/I/T/H=8/5/9/0 d=2 scr= 800
t= 600s | ME: cr=  687 b=4(10000hp) E/I/T/H=2/5/0/0 d=1 scr= 200 | OPP: cr=  543 b=4(10000hp) E/I/T/H=8/8/10/0 d=3 scr=2000
t= 771s | ME: cr=  661 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr= 600 | OPP: cr=  541 b=4(10000hp) E/I/T/H=8/7/17/0 d=4 scr=3000
```

### `neon_high`

- **vs `carbon_med`** (seed=11147, biome=SnowyAlpine, size=256x256, swapped=true, dur=661s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("205s"), opp_fac=Some("196s"), my_scrap=400 vs opp=1800, my_derr=2/5008cr vs opp=2/4924cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2834 b=2( 4000hp) E/I/T/H=4/8/0/0 d=2 scr=   0 | OPP: cr= 2914 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr= 4253 b=2( 4000hp) E/I/T/H=4/8/0/0 d=2 scr=   0 | OPP: cr=  194 b=4( 5803hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  413 b=4(10000hp) E/I/T/H=4/8/6/0 d=2 scr=   0 | OPP: cr=  674 b=4(10000hp) E/I/T/H=4/12/6/0 d=2 scr=   0
t= 450s | ME: cr=  381 b=4(10000hp) E/I/T/H=4/6/3/0 d=2 scr=   0 | OPP: cr=  409 b=4(10000hp) E/I/T/H=6/20/14/0 d=2 scr=1400
t= 600s | ME: cr=  101 b=4(10000hp) E/I/T/H=1/1/0/0 d=2 scr= 400 | OPP: cr=  276 b=4(10000hp) E/I/T/H=6/20/21/0 d=2 scr=1800
t= 661s | ME: cr= 1073 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr= 400 | OPP: cr=  311 b=4(10000hp) E/I/T/H=6/20/25/0 d=2 scr=1800
```

- **vs `carbon_med`** (seed=11183, biome=UrbanRiver, size=320x320, swapped=true, dur=952s, my_score=0.0%, my_bldg_hp=0 vs opp=13908, my_fac=Some("184s"), opp_fac=Some("190s"), my_scrap=1600 vs opp=4200, my_derr=3/9958cr vs opp=4/11684cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2775 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 3021 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr= 2484 b=3( 6509hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr=  708 b=4( 6932hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  505 b=4(10000hp) E/I/T/H=5/5/8/0 d=3 scr=   0 | OPP: cr=  428 b=4(10000hp) E/I/T/H=6/9/6/0 d=3 scr=   0
t= 450s | ME: cr=  432 b=4(10000hp) E/I/T/H=6/7/8/0 d=3 scr=   0 | OPP: cr=  561 b=4(10000hp) E/I/T/H=7/8/8/0 d=3 scr= 200
t= 600s | ME: cr=  897 b=4(10000hp) E/I/T/H=6/1/5/0 d=3 scr=1000 | OPP: cr= 1233 b=4(10000hp) E/I/T/H=6/10/12/0 d=3 scr=1800
t= 900s | ME: cr=  492 b=2( 5005hp) E/I/T/H=0/1/1/0 d=2 scr=1600 | OPP: cr= 1567 b=5(13000hp) E/I/T/H=5/16/13/0 d=4 scr=4000
t= 952s | ME: cr=  715 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1600 | OPP: cr=  249 b=6(13908hp) E/I/T/H=5/14/16/0 d=4 scr=4200
```

### `hof_r9_neon`

- **vs `neon_high`** (seed=11103, biome=TemperateTown, size=256x256, swapped=true, dur=709s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("203s"), opp_fac=Some("195s"), my_scrap=800 vs opp=1800, my_derr=2/4472cr vs opp=3/6274cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2244 b=2( 4000hp) E/I/T/H=4/10/0/0 d=1 scr=   0 | OPP: cr= 2835 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr= 4049 b=2( 4000hp) E/I/T/H=4/10/0/0 d=2 scr=   0 | OPP: cr= 2315 b=3( 5100hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  369 b=4(10000hp) E/I/T/H=4/18/4/0 d=2 scr=   0 | OPP: cr=  115 b=4(10000hp) E/I/T/H=4/8/6/0 d=2 scr=   0
t= 450s | ME: cr=  159 b=4(10000hp) E/I/T/H=6/10/2/0 d=2 scr= 600 | OPP: cr=  714 b=4(10000hp) E/I/T/H=6/8/11/0 d=2 scr= 600
t= 600s | ME: cr=  219 b=4( 9996hp) E/I/T/H=1/7/0/0 d=1 scr= 800 | OPP: cr= 1550 b=4(10000hp) E/I/T/H=6/3/18/0 d=3 scr=1800
t= 709s | ME: cr=  667 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr= 800 | OPP: cr= 1377 b=4(10000hp) E/I/T/H=6/8/21/0 d=3 scr=1800
```

- **vs `neon_high`** (seed=11147, biome=SnowyAlpine, size=256x256, swapped=false, dur=1046s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("214s"), opp_fac=Some("196s"), my_scrap=1600 vs opp=1000, my_derr=2/6264cr vs opp=3/9798cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2379 b=2( 4000hp) E/I/T/H=4/8/0/0 d=1 scr=   0 | OPP: cr= 2608 b=2( 4000hp) E/I/T/H=4/7/0/0 d=1 scr=   0
t= 180s | ME: cr= 4081 b=2( 4000hp) E/I/T/H=4/10/0/0 d=2 scr=   0 | OPP: cr=  121 b=4( 5233hp) E/I/T/H=4/7/0/0 d=2 scr=   0
t= 300s | ME: cr=  801 b=4(10000hp) E/I/T/H=4/18/4/0 d=2 scr=   0 | OPP: cr=  201 b=4(10000hp) E/I/T/H=4/8/6/0 d=2 scr=   0
t= 450s | ME: cr=  374 b=4(10000hp) E/I/T/H=6/13/6/0 d=2 scr= 400 | OPP: cr=  169 b=4(10000hp) E/I/T/H=6/7/8/0 d=2 scr=   0
t= 600s | ME: cr=  203 b=4(10000hp) E/I/T/H=4/9/4/0 d=2 scr=1000 | OPP: cr=  484 b=4(10000hp) E/I/T/H=6/8/12/0 d=2 scr=1000
t= 900s | ME: cr=  133 b=4(10000hp) E/I/T/H=1/3/2/0 d=1 scr=1400 | OPP: cr= 1320 b=4(10000hp) E/I/T/H=6/4/9/0 d=3 scr=1000
t=1045s | ME: cr=  808 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr=1600 | OPP: cr=  330 b=4(10000hp) E/I/T/H=6/9/16/0 d=3 scr=1000
```

### `hof_r8_neon`

- **vs `neon_high`** (seed=11103, biome=TemperateTown, size=256x256, swapped=true, dur=985s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("225s"), opp_fac=Some("193s"), my_scrap=3200 vs opp=2000, my_derr=2/7276cr vs opp=3/8086cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 1937 b=2( 4000hp) E/I/T/H=4/16/0/0 d=1 scr=   0 | OPP: cr= 2913 b=2( 4000hp) E/I/T/H=4/7/0/0 d=2 scr=   0
t= 180s | ME: cr= 3789 b=2( 4000hp) E/I/T/H=4/16/0/0 d=2 scr=   0 | OPP: cr=  193 b=4( 5705hp) E/I/T/H=4/7/0/0 d=2 scr=   0
t= 300s | ME: cr=  309 b=4(10000hp) E/I/T/H=4/24/4/0 d=2 scr=   0 | OPP: cr=  273 b=4(10000hp) E/I/T/H=4/8/5/0 d=2 scr=   0
t= 450s | ME: cr=  409 b=4(10000hp) E/I/T/H=5/10/7/0 d=2 scr=1600 | OPP: cr=  259 b=4(10000hp) E/I/T/H=6/7/5/0 d=2 scr= 600
t= 600s | ME: cr=  266 b=4(10000hp) E/I/T/H=6/8/4/0 d=2 scr=1800 | OPP: cr=  685 b=4(10000hp) E/I/T/H=6/5/9/0 d=2 scr=1200
t= 900s | ME: cr=   99 b=4( 9573hp) E/I/T/H=0/6/0/0 d=2 scr=3200 | OPP: cr=  732 b=4(10000hp) E/I/T/H=6/7/14/0 d=2 scr=2000
t= 985s | ME: cr=  734 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr=3200 | OPP: cr=  953 b=4(10000hp) E/I/T/H=6/7/20/0 d=3 scr=2000
```

- **vs `neon_high`** (seed=11119, biome=DesertIndustrial, size=192x192, swapped=true, dur=902s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("255s"), opp_fac=Some("220s"), my_scrap=1200 vs opp=1200, my_derr=1/1438cr vs opp=2/5848cr)
```text
t=  60s | ME: cr=  960 b=2( 4000hp) E/I/T/H=4/8/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2063 b=2( 4000hp) E/I/T/H=4/13/0/0 d=1 scr=   0 | OPP: cr= 2719 b=2( 4000hp) E/I/T/H=4/5/0/0 d=1 scr=   0
t= 180s | ME: cr= 2863 b=2( 4000hp) E/I/T/H=4/20/0/0 d=1 scr=   0 | OPP: cr= 3919 b=2( 4000hp) E/I/T/H=4/8/0/0 d=1 scr=   0
t= 300s | ME: cr=  383 b=4(10000hp) E/I/T/H=4/22/2/0 d=1 scr=   0 | OPP: cr=  399 b=4(10000hp) E/I/T/H=4/8/4/0 d=1 scr=   0
t= 450s | ME: cr=   79 b=4(10000hp) E/I/T/H=2/14/4/0 d=0 scr= 600 | OPP: cr=  891 b=4(10000hp) E/I/T/H=6/4/8/0 d=2 scr=   0
t= 600s | ME: cr=  161 b=4(10000hp) E/I/T/H=5/13/5/0 d=0 scr=1000 | OPP: cr=  500 b=4(10000hp) E/I/T/H=6/8/9/0 d=2 scr= 200
t= 900s | ME: cr=  573 b=1(   15hp) E/I/T/H=0/0/0/0 d=0 scr=1200 | OPP: cr=  139 b=4(10000hp) E/I/T/H=4/8/11/0 d=2 scr=1200
t= 901s | ME: cr=  603 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr=1200 | OPP: cr=  167 b=4(10000hp) E/I/T/H=4/8/11/0 d=2 scr=1200
```

### `opus_med`

- **vs `neon_high`** (seed=11103, biome=TemperateTown, size=256x256, swapped=false, dur=1010s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("204s"), opp_fac=Some("196s"), my_scrap=3000 vs opp=2400, my_derr=2/7704cr vs opp=2/7724cr)
```text
t=  60s | ME: cr=  960 b=2( 4000hp) E/I/T/H=4/8/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2496 b=2( 4000hp) E/I/T/H=4/8/0/0 d=1 scr=   0 | OPP: cr= 2609 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 180s | ME: cr= 4418 b=2( 4000hp) E/I/T/H=4/8/0/0 d=2 scr=   0 | OPP: cr=  122 b=4( 5301hp) E/I/T/H=4/5/0/0 d=2 scr=   0
t= 300s | ME: cr=  138 b=4(10000hp) E/I/T/H=6/16/4/0 d=2 scr=   0 | OPP: cr=  442 b=4(10000hp) E/I/T/H=4/8/6/0 d=2 scr=   0
t= 450s | ME: cr=  696 b=4(10000hp) E/I/T/H=8/7/11/0 d=2 scr=1200 | OPP: cr=  385 b=4(10000hp) E/I/T/H=6/8/4/0 d=2 scr=   0
t= 600s | ME: cr=  296 b=4(10000hp) E/I/T/H=5/8/8/0 d=2 scr=1600 | OPP: cr= 1763 b=4(10000hp) E/I/T/H=5/5/4/0 d=2 scr= 400
t= 900s | ME: cr=   40 b=4(10000hp) E/I/T/H=2/3/1/0 d=2 scr=3000 | OPP: cr=  555 b=4(10000hp) E/I/T/H=6/8/13/0 d=2 scr=2400
t=1010s | ME: cr=  525 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=3000 | OPP: cr=  866 b=4(10000hp) E/I/T/H=6/4/15/0 d=2 scr=2400
```

- **vs `neon_high`** (seed=11119, biome=DesertIndustrial, size=192x192, swapped=false, dur=797s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("212s"), opp_fac=Some("226s"), my_scrap=1000 vs opp=1200, my_derr=1/2334cr vs opp=2/4076cr)
```text
t=  60s | ME: cr=  800 b=2( 4000hp) E/I/T/H=4/10/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2318 b=2( 4000hp) E/I/T/H=4/10/0/0 d=1 scr=   0 | OPP: cr= 2352 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 180s | ME: cr= 3758 b=2( 4000hp) E/I/T/H=4/10/0/0 d=1 scr=   0 | OPP: cr= 3632 b=2( 4000hp) E/I/T/H=4/12/0/0 d=1 scr=   0
t= 300s | ME: cr=  438 b=4(10000hp) E/I/T/H=6/15/3/0 d=1 scr=   0 | OPP: cr=  512 b=4(10000hp) E/I/T/H=4/12/4/0 d=1 scr=   0
t= 450s | ME: cr=   99 b=4(10000hp) E/I/T/H=4/7/4/0 d=1 scr= 200 | OPP: cr=  651 b=4(10000hp) E/I/T/H=4/7/7/0 d=1 scr=   0
t= 600s | ME: cr=   87 b=4(10000hp) E/I/T/H=2/7/2/0 d=1 scr= 400 | OPP: cr=  300 b=4(10000hp) E/I/T/H=6/6/12/0 d=1 scr= 800
t= 796s | ME: cr=  413 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr=1000 | OPP: cr=  655 b=4(10000hp) E/I/T/H=6/8/19/0 d=2 scr=1200
```

