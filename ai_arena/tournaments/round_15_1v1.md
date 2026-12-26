# Competitive Model League — Round 15 (`mode=1v1`, `suite=round:16`)

## Standings (Anchored at `hof_r14_opus = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `hof_r14_opus` | **1900.0** | 74.1% | 23-4-13 | 33.1 / 80.0 | 0 | 178.3s | 3785 cr | 3.7 / 11433 cr | 74.8 |
| **#2** | `opus_med` | **1878.5** | 71.3% | 23-6-11 | 32.1 / 80.0 | 0 | 178.3s | 3645 cr | 3.9 / 10816 cr | 67.7 |
| **#3** | `neon_high` | **1739.8** | 51.2% | 18-17-5 | 58.1 / 80.0 | 0 | 175.7s | 1885 cr | 3.5 / 9356 cr | 64.3 |
| **#4** | `carbon_med` | **1726.4** | 49.2% | 14-14-12 | 58.6 / 80.0 | 0 | 180.4s | 3140 cr | 4.0 / 11490 cr | 80.7 |
| **#5** | `hof_r12_carbon` | **1645.3** | 37.3% | 14-24-2 | 56.3 / 80.0 | 0 | 176.8s | 1930 cr | 3.7 / 9742 cr | 70.8 |
| **#6** | `sonnet_high` | **1483.2** | 16.9% | 3-30-7 | 37.7 / 80.0 | 0 | 183.3s | 1760 cr | 3.6 / 10242 cr | 85.8 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `hof_r14_opus` | `opus_med` | `neon_high` | `carbon_med` | `hof_r12_carbon` | `sonnet_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_r14_opus` | — | 63.9% | 62.3% | 75.5% | 75.0% | 93.9% |
| `opus_med` | 36.1% | — | 69.3% | 69.4% | 87.5% | 94.2% |
| `neon_high` | 37.7% | 30.7% | — | 50.1% | 62.5% | 75.0% |
| `carbon_med` | 24.5% | 30.6% | 49.9% | — | 62.5% | 78.6% |
| `hof_r12_carbon` | 25.0% | 12.5% | 37.5% | 37.5% | — | 73.8% |
| `sonnet_high` | 6.1% | 5.8% | 25.0% | 21.4% | 26.2% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `hof_r14_opus`

- **vs `neon_high`** (seed=11603, map=urban_desert, size=256x256, swapped=true, dur=1099s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("173s"), opp_fac=Some("176s"), my_scrap=2400 vs opp=4000, my_derr=4/12451cr vs opp=4/12076cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1750 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1653 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr=  124 b=2( 5000hp) E/I/T/H=3/5/0/0 d=3 scr=   0 | OPP: cr=   13 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=  330 b=2( 5000hp) E/I/T/H=3/8/7/0 d=4 scr=   0 | OPP: cr=   32 b=2( 5000hp) E/I/T/H=3/7/6/0 d=4 scr=   0
t= 450s | ME: cr=   30 b=2( 5000hp) E/I/T/H=3/8/15/0 d=4 scr=   0 | OPP: cr=  132 b=2( 5000hp) E/I/T/H=3/7/14/0 d=4 scr=   0
t= 600s | ME: cr=  385 b=2( 5000hp) E/I/T/H=1/8/7/0 d=4 scr=   0 | OPP: cr=  918 b=2( 5000hp) E/I/T/H=3/9/10/0 d=4 scr=2000
t= 900s | ME: cr=  190 b=2( 5000hp) E/I/T/H=3/8/4/0 d=4 scr=1000 | OPP: cr=   56 b=2( 5000hp) E/I/T/H=3/6/14/0 d=4 scr=3200
t=1098s | ME: cr=   98 b=0(    0hp) E/I/T/H=1/3/2/0 d=4 scr=2400 | OPP: cr=  193 b=2( 5000hp) E/I/T/H=3/5/12/0 d=4 scr=4000
```

- **vs `neon_high`** (seed=11619, map=farmland, size=192x192, swapped=true, dur=1272s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("178s"), opp_fac=Some("172s"), my_scrap=3000 vs opp=3400, my_derr=2/7475cr vs opp=2/7481cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1418 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1624 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr=  379 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr=  384 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=  299 b=2( 5000hp) E/I/T/H=3/8/4/0 d=2 scr=   0 | OPP: cr=  144 b=2( 5000hp) E/I/T/H=3/5/4/0 d=2 scr=   0
t= 450s | ME: cr=  299 b=2( 5000hp) E/I/T/H=3/8/10/0 d=2 scr=   0 | OPP: cr=  144 b=2( 5000hp) E/I/T/H=3/5/10/0 d=2 scr=   0
t= 600s | ME: cr=  174 b=2( 5000hp) E/I/T/H=1/7/7/0 d=2 scr= 200 | OPP: cr=  384 b=2( 5000hp) E/I/T/H=3/3/4/0 d=2 scr=   0
t= 900s | ME: cr=   36 b=2( 5000hp) E/I/T/H=3/8/10/0 d=2 scr= 800 | OPP: cr=   19 b=2( 5000hp) E/I/T/H=3/5/12/0 d=2 scr=1600
t=1272s | ME: cr=  404 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=3000 | OPP: cr=  277 b=2( 5000hp) E/I/T/H=3/5/12/0 d=2 scr=3400
```

### `opus_med`

- **vs `neon_high`** (seed=11603, map=urban_desert, size=256x256, swapped=true, dur=783s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("173s"), opp_fac=Some("176s"), my_scrap=0 vs opp=3400, my_derr=4/8659cr vs opp=4/8284cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1750 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1653 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr=  124 b=2( 5000hp) E/I/T/H=3/5/0/0 d=3 scr=   0 | OPP: cr=   13 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=  330 b=2( 5000hp) E/I/T/H=3/8/7/0 d=4 scr=   0 | OPP: cr=   32 b=2( 5000hp) E/I/T/H=3/7/6/0 d=4 scr=   0
t= 450s | ME: cr=   30 b=2( 5000hp) E/I/T/H=3/8/15/0 d=4 scr=   0 | OPP: cr=  132 b=2( 5000hp) E/I/T/H=3/7/14/0 d=4 scr=   0
t= 600s | ME: cr=  113 b=2( 5000hp) E/I/T/H=2/8/8/0 d=4 scr=   0 | OPP: cr= 1251 b=2( 5000hp) E/I/T/H=3/9/13/0 d=4 scr=2400
t= 782s | ME: cr=  300 b=0(    0hp) E/I/T/H=0/0/1/0 d=4 scr=   0 | OPP: cr=  263 b=2( 5000hp) E/I/T/H=3/9/14/0 d=4 scr=3400
```

- **vs `neon_high`** (seed=11619, map=farmland, size=192x192, swapped=true, dur=1272s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("178s"), opp_fac=Some("172s"), my_scrap=3000 vs opp=3400, my_derr=2/7475cr vs opp=2/7481cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1418 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1624 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr=  379 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr=  384 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=  299 b=2( 5000hp) E/I/T/H=3/8/4/0 d=2 scr=   0 | OPP: cr=  144 b=2( 5000hp) E/I/T/H=3/5/4/0 d=2 scr=   0
t= 450s | ME: cr=  299 b=2( 5000hp) E/I/T/H=3/8/10/0 d=2 scr=   0 | OPP: cr=  144 b=2( 5000hp) E/I/T/H=3/5/10/0 d=2 scr=   0
t= 600s | ME: cr=  174 b=2( 5000hp) E/I/T/H=1/7/7/0 d=2 scr= 200 | OPP: cr=  384 b=2( 5000hp) E/I/T/H=3/3/4/0 d=2 scr=   0
t= 900s | ME: cr=   36 b=2( 5000hp) E/I/T/H=3/8/10/0 d=2 scr= 800 | OPP: cr=   19 b=2( 5000hp) E/I/T/H=3/5/12/0 d=2 scr=1600
t=1272s | ME: cr=  404 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=3000 | OPP: cr=  277 b=2( 5000hp) E/I/T/H=3/5/12/0 d=2 scr=3400
```

### `neon_high`

- **vs `carbon_med`** (seed=11603, map=urban_desert, size=256x256, swapped=true, dur=678s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("176s"), opp_fac=Some("177s"), my_scrap=400 vs opp=1800, my_derr=4/6859cr vs opp=5/7859cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1653 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1436 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr=   13 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr=  328 b=2( 5000hp) E/I/T/H=3/3/0/0 d=3 scr=   0
t= 300s | ME: cr=   32 b=2( 5000hp) E/I/T/H=3/7/6/0 d=4 scr=   0 | OPP: cr=  192 b=2( 5000hp) E/I/T/H=3/5/7/0 d=4 scr=   0
t= 450s | ME: cr=  132 b=2( 5000hp) E/I/T/H=3/7/14/0 d=4 scr=   0 | OPP: cr=  292 b=2( 5000hp) E/I/T/H=3/5/16/0 d=4 scr=   0
t= 600s | ME: cr=   90 b=2( 5000hp) E/I/T/H=0/4/1/0 d=4 scr= 400 | OPP: cr=  175 b=2( 5000hp) E/I/T/H=4/5/14/0 d=4 scr=1400
t= 678s | ME: cr=  325 b=0(    0hp) E/I/T/H=1/0/1/0 d=3 scr= 400 | OPP: cr=  241 b=2( 5000hp) E/I/T/H=3/8/18/0 d=5 scr=1800
```

- **vs `carbon_med`** (seed=11619, map=farmland, size=192x192, swapped=false, dur=711s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("174s"), opp_fac=Some("175s"), my_scrap=0 vs opp=1000, my_derr=2/4088cr vs opp=2/4091cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1363 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1420 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr=  359 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr=  364 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=  119 b=2( 5000hp) E/I/T/H=3/5/4/0 d=2 scr=   0 | OPP: cr=  124 b=2( 5000hp) E/I/T/H=3/5/4/0 d=2 scr=   0
t= 450s | ME: cr=  119 b=2( 5000hp) E/I/T/H=3/5/10/0 d=2 scr=   0 | OPP: cr=  124 b=2( 5000hp) E/I/T/H=3/5/10/0 d=2 scr=   0
t= 600s | ME: cr=  192 b=2( 5000hp) E/I/T/H=3/3/7/0 d=2 scr=   0 | OPP: cr=  195 b=2( 5000hp) E/I/T/H=3/0/10/0 d=2 scr=   0
t= 711s | ME: cr=  148 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=   0 | OPP: cr=  108 b=2( 5000hp) E/I/T/H=3/5/12/0 d=2 scr=1000
```

### `carbon_med`

- **vs `neon_high`** (seed=11647, map=alpine_village, size=256x256, swapped=false, dur=1385s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("175s"), opp_fac=Some("165s"), my_scrap=4200 vs opp=2600, my_derr=3/12177cr vs opp=3/12282cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1457 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1733 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr=  386 b=2( 5000hp) E/I/T/H=3/3/0/0 d=3 scr=   0 | OPP: cr=   13 b=2( 5000hp) E/I/T/H=3/3/1/0 d=3 scr=   0
t= 300s | ME: cr=  106 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0 | OPP: cr=  213 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0
t= 450s | ME: cr=  156 b=2( 5000hp) E/I/T/H=3/5/13/0 d=3 scr=   0 | OPP: cr=  263 b=2( 5000hp) E/I/T/H=3/5/14/0 d=3 scr=   0
t= 600s | ME: cr=  352 b=2( 5000hp) E/I/T/H=3/4/9/0 d=3 scr= 400 | OPP: cr=   49 b=2( 5000hp) E/I/T/H=2/3/11/0 d=3 scr= 200
t= 900s | ME: cr=  229 b=2( 5000hp) E/I/T/H=3/7/8/0 d=3 scr=2800 | OPP: cr=  120 b=2( 5000hp) E/I/T/H=2/5/10/0 d=3 scr=1000
t=1385s | ME: cr=  348 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=4200 | OPP: cr=  491 b=2( 5000hp) E/I/T/H=3/7/13/0 d=4 scr=2600
```

- **vs `neon_high`** (seed=11647, map=alpine_village, size=256x256, swapped=true, dur=990s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("175s"), opp_fac=Some("161s"), my_scrap=1200 vs opp=1800, my_derr=3/8433cr vs opp=3/8715cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1449 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1730 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr=   51 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr=   84 b=2( 5000hp) E/I/T/H=3/3/1/0 d=3 scr=   0
t= 300s | ME: cr=  318 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0 | OPP: cr=  204 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0
t= 450s | ME: cr=  368 b=2( 5000hp) E/I/T/H=3/5/13/0 d=3 scr=   0 | OPP: cr=  254 b=2( 5000hp) E/I/T/H=3/5/14/0 d=3 scr=   0
t= 600s | ME: cr=   50 b=2( 5000hp) E/I/T/H=3/6/10/0 d=3 scr= 800 | OPP: cr=  256 b=2( 5000hp) E/I/T/H=2/5/8/0 d=3 scr=   0
t= 900s | ME: cr=  392 b=2( 5000hp) E/I/T/H=3/5/10/0 d=3 scr=1200 | OPP: cr=  165 b=2( 5000hp) E/I/T/H=3/6/14/0 d=3 scr=1000
t= 990s | ME: cr=  207 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr=1200 | OPP: cr=  565 b=2( 5000hp) E/I/T/H=3/7/13/0 d=3 scr=1800
```

### `hof_r12_carbon`

- **vs `neon_high`** (seed=11603, map=urban_desert, size=256x256, swapped=false, dur=1049s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("175s"), opp_fac=Some("173s"), my_scrap=2600 vs opp=2200, my_derr=4/10930cr vs opp=5/12395cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1729 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1677 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr=    9 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr=   37 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=   22 b=2( 5000hp) E/I/T/H=3/7/6/0 d=4 scr=   0 | OPP: cr=  386 b=2( 5000hp) E/I/T/H=3/7/5/0 d=4 scr=   0
t= 450s | ME: cr=  122 b=2( 5000hp) E/I/T/H=3/8/14/0 d=4 scr=   0 | OPP: cr=   86 b=2( 5000hp) E/I/T/H=3/7/14/0 d=4 scr=   0
t= 600s | ME: cr=  105 b=2( 5000hp) E/I/T/H=0/5/8/0 d=4 scr= 200 | OPP: cr=   94 b=2( 5000hp) E/I/T/H=2/4/10/0 d=4 scr=   0
t= 900s | ME: cr=  154 b=2( 5000hp) E/I/T/H=3/7/8/0 d=3 scr=2600 | OPP: cr=  220 b=2( 5000hp) E/I/T/H=3/2/13/0 d=5 scr=1600
t=1049s | ME: cr=   79 b=0(    0hp) E/I/T/H=1/1/0/0 d=3 scr=2600 | OPP: cr=  398 b=2( 5000hp) E/I/T/H=3/5/11/0 d=5 scr=2200
```

- **vs `neon_high`** (seed=11647, map=alpine_village, size=256x256, swapped=false, dur=1247s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("182s"), opp_fac=Some("172s"), my_scrap=4600 vs opp=2200, my_derr=3/10887cr vs opp=4/11278cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1606 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1733 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 180s | ME: cr=  671 b=2( 4792hp) E/I/T/H=3/3/0/0 d=3 scr=   0 | OPP: cr=   68 b=2( 5000hp) E/I/T/H=3/3/0/0 d=3 scr=   0
t= 300s | ME: cr=  391 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0 | OPP: cr=  188 b=2( 5000hp) E/I/T/H=3/5/6/0 d=3 scr=   0
t= 450s | ME: cr=  201 b=2( 5000hp) E/I/T/H=3/8/12/0 d=3 scr=   0 | OPP: cr=  238 b=2( 5000hp) E/I/T/H=3/5/14/0 d=3 scr=   0
t= 600s | ME: cr=  402 b=2( 5000hp) E/I/T/H=4/6/7/0 d=3 scr=2000 | OPP: cr=   45 b=2( 5000hp) E/I/T/H=3/4/7/0 d=3 scr=   0
t= 900s | ME: cr=  123 b=2( 5000hp) E/I/T/H=3/8/12/0 d=3 scr=3000 | OPP: cr=  186 b=2( 5000hp) E/I/T/H=2/5/15/0 d=3 scr= 400
t=1247s | ME: cr=  258 b=0(    0hp) E/I/T/H=0/0/1/0 d=2 scr=4600 | OPP: cr=  594 b=2( 5000hp) E/I/T/H=3/5/15/0 d=4 scr=2200
```

### `sonnet_high`

- **vs `neon_high`** (seed=11603, map=urban_desert, size=256x256, swapped=false, dur=935s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("181s"), opp_fac=Some("171s"), my_scrap=2000 vs opp=2200, my_derr=4/10459cr vs opp=4/9976cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1436 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1649 b=1( 2000hp) E/I/T/H=3/2/0/0 d=2 scr=   0
t= 180s | ME: cr=  598 b=2( 4949hp) E/I/T/H=4/3/0/0 d=3 scr=   0 | OPP: cr=  329 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=  366 b=2( 5000hp) E/I/T/H=4/8/5/0 d=4 scr=   0 | OPP: cr=  425 b=2( 5000hp) E/I/T/H=2/4/4/0 d=4 scr=   0
t= 450s | ME: cr=  205 b=2( 5000hp) E/I/T/H=4/8/8/0 d=4 scr= 600 | OPP: cr=  195 b=2( 5000hp) E/I/T/H=3/5/10/0 d=4 scr= 200
t= 600s | ME: cr=  255 b=2( 5000hp) E/I/T/H=3/2/7/0 d=4 scr= 800 | OPP: cr=   95 b=2( 5000hp) E/I/T/H=3/5/10/0 d=4 scr= 800
t= 900s | ME: cr=  124 b=2( 4374hp) E/I/T/H=2/5/0/0 d=4 scr=2000 | OPP: cr=  143 b=2( 5000hp) E/I/T/H=2/6/15/0 d=4 scr=2200
t= 934s | ME: cr=  246 b=0(    0hp) E/I/T/H=0/0/0/0 d=4 scr=2000 | OPP: cr=  205 b=2( 5000hp) E/I/T/H=2/5/16/0 d=4 scr=2200
```

- **vs `neon_high`** (seed=11603, map=urban_desert, size=256x256, swapped=true, dur=687s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("181s"), opp_fac=Some("169s"), my_scrap=200 vs opp=2000, my_derr=4/7408cr vs opp=5/7502cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1433 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1680 b=1( 2000hp) E/I/T/H=3/2/0/0 d=2 scr=   0
t= 180s | ME: cr=  438 b=2( 4917hp) E/I/T/H=4/4/0/0 d=3 scr=   0 | OPP: cr=  360 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=  132 b=2( 5000hp) E/I/T/H=4/8/5/0 d=4 scr=   0 | OPP: cr=  287 b=2( 5000hp) E/I/T/H=3/6/6/0 d=4 scr=   0
t= 450s | ME: cr=  324 b=2( 5000hp) E/I/T/H=4/7/4/0 d=4 scr=   0 | OPP: cr=  282 b=2( 5000hp) E/I/T/H=2/6/9/0 d=4 scr=1400
t= 600s | ME: cr=   49 b=2( 5000hp) E/I/T/H=3/7/4/0 d=4 scr= 200 | OPP: cr=   45 b=2( 5000hp) E/I/T/H=3/6/15/0 d=4 scr=1800
t= 687s | ME: cr=   77 b=0(    0hp) E/I/T/H=1/0/1/0 d=3 scr= 200 | OPP: cr=  331 b=2( 5000hp) E/I/T/H=3/5/16/0 d=5 scr=2000
```

