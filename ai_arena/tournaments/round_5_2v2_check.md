# Competitive RTS AI Tournament (`mode=2v2`, `suite=check`)

## Standings (Anchored at `hof_r5_opus = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `carbon_med` | **1974.5** | 62.5% | 5-1-6 | 74.4 / 120.0 | 0 | 236.5s | 2052 cr | 2.0 / 2939 cr | 91.9 |
| **#2** | `hof_r5_opus` | **1900.0** | 48.4% | 1-2-9 | 89.5 / 120.0 | 0 | 240.8s | 2494 cr | 2.0 / 3576 cr | 103.5 |
| **#3** | `sonnet_high` | **1892.7** | 46.9% | 4-4-4 | 56.3 / 120.0 | 0 | 254.2s | 1890 cr | 1.8 / 2638 cr | 113.2 |
| **#4** | `helium_high` | **1867.7** | 42.3% | 0-3-9 | 77.2 / 120.0 | 0 | 247.1s | 2127 cr | 1.2 / 2033 cr | 102.8 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `carbon_med` | `hof_r5_opus` | `sonnet_high` | `helium_high` |
| :--- | :---: | :---: | :---: | :---: |
| `carbon_med` | — | 59.5% | 75.0% | 53.0% |
| `hof_r5_opus` | 40.5% | — | 54.3% | 50.4% |
| `sonnet_high` | 25.0% | 45.7% | — | 69.9% |
| `helium_high` | 47.0% | 49.6% | 30.1% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `carbon_med`

- **vs `sonnet_high`** (seed=101, biome=TemperateTown, dur=915s, my_score=0.0%, my_bldg_hp=0 vs opp=20000, my_fac=Some("238s"), opp_fac=Some("238s"), my_scrap=1000 vs opp=1000, my_derr=2/2844cr vs opp=2/3132cr)
```text
t=  60s | ME: cr= 1120 b=2( 8000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 8000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2353 b=2( 8000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 2345 b=2( 8000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 180s | ME: cr= 3673 b=2( 8000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 3555 b=2( 8000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  153 b=4(20000hp) E/I/T/H=4/8/4/0 d=1 scr=   0 | OPP: cr=  115 b=4(20000hp) E/I/T/H=4/9/3/0 d=2 scr=   0
t= 450s | ME: cr=   66 b=4(20000hp) E/I/T/H=6/10/4/0 d=2 scr= 200 | OPP: cr=  355 b=4(20000hp) E/I/T/H=4/11/5/0 d=2 scr=   0
t= 600s | ME: cr=  146 b=4(20000hp) E/I/T/H=6/8/6/0 d=2 scr= 400 | OPP: cr=  395 b=4(20000hp) E/I/T/H=4/10/6/0 d=2 scr= 200
t= 900s | ME: cr=  266 b=1( 4536hp) E/I/T/H=0/0/0/0 d=2 scr=1000 | OPP: cr=  315 b=4(20000hp) E/I/T/H=4/11/11/0 d=2 scr=1000
t= 914s | ME: cr=  619 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1000 | OPP: cr=  588 b=4(20000hp) E/I/T/H=4/12/11/0 d=2 scr=1000
```

- **vs `helium_high`** (seed=105, biome=DesertIndustrial, dur=1080s, my_score=20.6%, my_bldg_hp=5405 vs opp=19000, my_fac=Some("262s"), opp_fac=Some("251s"), my_scrap=2725 vs opp=2300, my_derr=2/3864cr vs opp=2/3902cr)
```text
t=  60s | ME: cr= 1120 b=2( 8000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr=  960 b=2( 8000hp) E/I/T/H=4/8/0/0 d=0 scr=   0
t= 120s | ME: cr= 1739 b=2( 8000hp) E/I/T/H=4/9/0/0 d=1 scr=   0 | OPP: cr= 1977 b=2( 8000hp) E/I/T/H=4/10/0/0 d=1 scr=   0
t= 180s | ME: cr= 2983 b=2( 8000hp) E/I/T/H=4/14/0/0 d=2 scr=   0 | OPP: cr= 3401 b=2( 8000hp) E/I/T/H=4/10/0/0 d=2 scr=   0
t= 300s | ME: cr=  263 b=4(20000hp) E/I/T/H=4/15/2/0 d=2 scr=   0 | OPP: cr=  391 b=4(19000hp) E/I/T/H=4/12/2/1 d=2 scr=   0
t= 450s | ME: cr=  223 b=4(20000hp) E/I/T/H=5/11/1/0 d=2 scr=1000 | OPP: cr=  571 b=4(19000hp) E/I/T/H=4/10/2/2 d=2 scr= 200
t= 600s | ME: cr=   43 b=4(20000hp) E/I/T/H=6/11/0/0 d=2 scr=1600 | OPP: cr=  611 b=4(19000hp) E/I/T/H=4/7/2/4 d=2 scr= 600
t= 900s | ME: cr=  128 b=4(18971hp) E/I/T/H=0/4/0/0 d=2 scr=2725 | OPP: cr=  811 b=4(19000hp) E/I/T/H=5/10/2/6 d=2 scr=1650
t=1080s | ME: cr= 1088 b=1( 5405hp) E/I/T/H=0/0/0/0 d=2 scr=2725 | OPP: cr=  311 b=4(19000hp) E/I/T/H=5/23/6/6 d=2 scr=2300
```

### `hof_r5_opus`

- **vs `sonnet_high`** (seed=101, biome=TemperateTown, dur=1065s, my_score=0.0%, my_bldg_hp=0 vs opp=20000, my_fac=Some("240s"), opp_fac=Some("291s"), my_scrap=1000 vs opp=2800, my_derr=2/3694cr vs opp=2/3674cr)
```text
t=  60s | ME: cr=  960 b=2( 8000hp) E/I/T/H=4/8/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 8000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2160 b=2( 8000hp) E/I/T/H=4/8/0/0 d=0 scr=   0 | OPP: cr= 1280 b=2( 8000hp) E/I/T/H=8/10/0/0 d=0 scr=   0
t= 180s | ME: cr= 3517 b=2( 8000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 2374 b=2( 8000hp) E/I/T/H=8/14/0/0 d=2 scr=   0
t= 300s | ME: cr=  277 b=4(20000hp) E/I/T/H=6/9/2/0 d=2 scr=   0 | OPP: cr=  374 b=4(20000hp) E/I/T/H=8/16/0/0 d=2 scr=   0
t= 450s | ME: cr=  717 b=4(20000hp) E/I/T/H=8/10/3/0 d=2 scr=   0 | OPP: cr=  574 b=4(20000hp) E/I/T/H=8/12/3/0 d=2 scr= 200
t= 600s | ME: cr=  717 b=4(20000hp) E/I/T/H=8/13/6/0 d=2 scr=   0 | OPP: cr=  454 b=4(20000hp) E/I/T/H=8/12/9/0 d=2 scr= 800
t= 900s | ME: cr=  437 b=4(20000hp) E/I/T/H=8/11/6/0 d=2 scr=1000 | OPP: cr=  295 b=4(20000hp) E/I/T/H=8/11/15/0 d=2 scr=2000
t=1064s | ME: cr= 1190 b=0(    0hp) E/I/T/H=0/1/0/0 d=2 scr=1000 | OPP: cr=  567 b=4(20000hp) E/I/T/H=8/12/17/0 d=2 scr=2800
```

- **vs `carbon_med`** (seed=105, biome=DesertIndustrial, dur=748s, my_score=0.0%, my_bldg_hp=0 vs opp=20000, my_fac=Some("244s"), opp_fac=Some("221s"), my_scrap=400 vs opp=2000, my_derr=2/2486cr vs opp=2/2572cr)
```text
t=  60s | ME: cr=  800 b=2( 8000hp) E/I/T/H=4/10/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 8000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2000 b=2( 8000hp) E/I/T/H=4/9/0/0 d=0 scr=   0 | OPP: cr= 2328 b=2( 8000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 180s | ME: cr= 3416 b=2( 8000hp) E/I/T/H=4/9/0/0 d=2 scr=   0 | OPP: cr= 3740 b=2( 8000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  496 b=4(20000hp) E/I/T/H=6/14/2/0 d=2 scr=   0 | OPP: cr= 3461 b=3(14000hp) E/I/T/H=4/8/2/0 d=2 scr=   0
t= 450s | ME: cr=  336 b=4(20000hp) E/I/T/H=8/12/2/0 d=2 scr= 200 | OPP: cr=  461 b=4(20000hp) E/I/T/H=6/20/5/0 d=2 scr=1000
t= 600s | ME: cr=   36 b=4(20000hp) E/I/T/H=0/6/2/0 d=2 scr= 200 | OPP: cr=  621 b=4(20000hp) E/I/T/H=6/20/5/0 d=2 scr=1800
t= 747s | ME: cr=  899 b=0(    0hp) E/I/T/H=0/1/0/0 d=2 scr= 400 | OPP: cr=  684 b=4(20000hp) E/I/T/H=6/13/9/0 d=2 scr=2000
```

### `sonnet_high`

- **vs `hof_r5_opus`** (seed=105, biome=DesertIndustrial, dur=840s, my_score=0.0%, my_bldg_hp=0 vs opp=20000, my_fac=Some("250s"), opp_fac=Some("244s"), my_scrap=1400 vs opp=1600, my_derr=2/2720cr vs opp=2/2742cr)
```text
t=  60s | ME: cr= 1020 b=2( 8000hp) E/I/T/H=5/6/0/0 d=0 scr=   0 | OPP: cr=  800 b=2( 8000hp) E/I/T/H=4/10/0/0 d=0 scr=   0
t= 120s | ME: cr= 2123 b=2( 8000hp) E/I/T/H=5/6/0/0 d=1 scr=   0 | OPP: cr= 2000 b=2( 8000hp) E/I/T/H=4/10/0/0 d=0 scr=   0
t= 180s | ME: cr= 3444 b=2( 8000hp) E/I/T/H=5/6/0/0 d=1 scr=   0 | OPP: cr= 3313 b=2( 8000hp) E/I/T/H=4/10/0/0 d=1 scr=   0
t= 300s | ME: cr=  283 b=4(20000hp) E/I/T/H=6/7/1/0 d=2 scr=   0 | OPP: cr=  465 b=4(20000hp) E/I/T/H=6/14/2/0 d=2 scr=   0
t= 450s | ME: cr=  243 b=4(20000hp) E/I/T/H=6/12/4/0 d=2 scr= 600 | OPP: cr=  145 b=4(20000hp) E/I/T/H=6/15/4/0 d=2 scr=   0
t= 600s | ME: cr=  283 b=4(20000hp) E/I/T/H=6/10/2/0 d=2 scr= 800 | OPP: cr=  305 b=4(20000hp) E/I/T/H=7/11/6/0 d=2 scr= 800
t= 839s | ME: cr= 1239 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1400 | OPP: cr=  521 b=4(20000hp) E/I/T/H=8/9/12/0 d=2 scr=1600
```

- **vs `carbon_med`** (seed=101, biome=TemperateTown, dur=652s, my_score=0.0%, my_bldg_hp=0 vs opp=20000, my_fac=Some("259s"), opp_fac=Some("237s"), my_scrap=0 vs opp=600, my_derr=2/1950cr vs opp=2/1630cr)
```text
t=  60s | ME: cr= 1120 b=2( 8000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 8000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2241 b=2( 8000hp) E/I/T/H=4/5/0/0 d=1 scr=   0 | OPP: cr= 2351 b=2( 8000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 180s | ME: cr= 3402 b=2( 8000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 3671 b=2( 8000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 300s | ME: cr=  621 b=4(20000hp) E/I/T/H=4/8/2/0 d=2 scr=   0 | OPP: cr=  151 b=4(20000hp) E/I/T/H=4/8/4/0 d=1 scr=   0
t= 450s | ME: cr=   61 b=4(20000hp) E/I/T/H=4/9/3/0 d=2 scr=   0 | OPP: cr=  400 b=4(20000hp) E/I/T/H=6/13/10/0 d=2 scr=   0
t= 600s | ME: cr=  561 b=2( 8969hp) E/I/T/H=0/0/0/0 d=2 scr=   0 | OPP: cr=  600 b=4(20000hp) E/I/T/H=6/12/9/0 d=2 scr= 600
t= 652s | ME: cr= 1817 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=   0 | OPP: cr=   95 b=4(20000hp) E/I/T/H=6/11/12/0 d=2 scr= 600
```

### `helium_high`

- **vs `sonnet_high`** (seed=101, biome=TemperateTown, dur=900s, my_score=0.0%, my_bldg_hp=0 vs opp=20000, my_fac=Some("241s"), opp_fac=Some("245s"), my_scrap=800 vs opp=600, my_derr=1/1428cr vs opp=2/2312cr)
```text
t=  60s | ME: cr= 1120 b=2( 8000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 8000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 1840 b=2( 8000hp) E/I/T/H=4/12/0/0 d=0 scr=   0 | OPP: cr= 2241 b=2( 8000hp) E/I/T/H=4/5/0/0 d=1 scr=   0
t= 180s | ME: cr= 3040 b=2( 8000hp) E/I/T/H=4/11/0/0 d=0 scr=   0 | OPP: cr= 3482 b=2( 8000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 300s | ME: cr= 2990 b=3(14000hp) E/I/T/H=4/12/1/0 d=1 scr=   0 | OPP: cr=  762 b=4(20000hp) E/I/T/H=4/6/2/0 d=1 scr=   0
t= 450s | ME: cr=  370 b=4(20000hp) E/I/T/H=4/10/4/0 d=1 scr= 200 | OPP: cr=  542 b=4(20000hp) E/I/T/H=4/12/5/0 d=1 scr=   0
t= 600s | ME: cr=  470 b=4(20000hp) E/I/T/H=4/10/5/0 d=1 scr= 200 | OPP: cr=  234 b=4(20000hp) E/I/T/H=6/10/6/0 d=2 scr= 200
t= 899s | ME: cr=  666 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr= 800 | OPP: cr=  230 b=4(20000hp) E/I/T/H=6/12/12/0 d=2 scr= 600
```

- **vs `sonnet_high`** (seed=105, biome=DesertIndustrial, dur=941s, my_score=0.0%, my_bldg_hp=0 vs opp=20000, my_fac=Some("251s"), opp_fac=Some("250s"), my_scrap=1200 vs opp=1600, my_derr=1/1106cr vs opp=2/3128cr)
```text
t=  60s | ME: cr=  960 b=2( 8000hp) E/I/T/H=4/8/0/0 d=0 scr=   0 | OPP: cr= 1020 b=2( 8000hp) E/I/T/H=5/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 1920 b=2( 8000hp) E/I/T/H=4/10/0/0 d=0 scr=   0 | OPP: cr= 2204 b=2( 8000hp) E/I/T/H=5/6/0/0 d=1 scr=   0
t= 180s | ME: cr= 3120 b=2( 8000hp) E/I/T/H=4/9/0/0 d=0 scr=   0 | OPP: cr= 3444 b=2( 8000hp) E/I/T/H=5/6/0/0 d=1 scr=   0
t= 300s | ME: cr=  160 b=4(20000hp) E/I/T/H=4/11/0/0 d=0 scr=   0 | OPP: cr=  362 b=4(20000hp) E/I/T/H=6/8/1/0 d=2 scr=   0
t= 450s | ME: cr=  443 b=4(20000hp) E/I/T/H=6/9/3/0 d=1 scr=   0 | OPP: cr=   42 b=4(20000hp) E/I/T/H=6/8/6/0 d=2 scr= 400
t= 600s | ME: cr=  303 b=4(20000hp) E/I/T/H=4/11/2/0 d=1 scr= 400 | OPP: cr=   82 b=4(20000hp) E/I/T/H=6/12/6/0 d=2 scr=1000
t= 900s | ME: cr=  223 b=3(11628hp) E/I/T/H=1/0/0/0 d=1 scr=1200 | OPP: cr=  362 b=4(20000hp) E/I/T/H=6/11/9/0 d=2 scr=1600
t= 941s | ME: cr=  248 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr=1200 | OPP: cr=  550 b=4(20000hp) E/I/T/H=6/12/11/0 d=2 scr=1600
```

