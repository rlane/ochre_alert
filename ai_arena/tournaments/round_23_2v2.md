# Competitive Model League — Round 23 (`mode=2v2`, `suite=round:24`)

## Standings (Anchored at `hof_r22_neon = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `hof_boss` | **2135.3** | 79.5% | 46-10-8 | 53.1 / 80.0 | 0 | 146.5s | 3782 cr | 3.8 / 13925 cr | 72.7 |
| **#2** | `neon_high` | **2027.9** | 66.1% | 37-18-9 | 53.9 / 80.0 | 0 | 160.9s | 3225 cr | 3.7 / 14890 cr | 88.5 |
| **#3** | `hof_r21_carbon` | **1950.8** | 54.8% | 25-19-20 | 65.9 / 80.0 | 0 | 156.2s | 3880 cr | 3.8 / 17994 cr | 134.7 |
| **#4** | `opus_med` | **1936.8** | 53.0% | 19-15-30 | 42.1 / 80.0 | 0 | 157.3s | 3793 cr | 3.8 / 20297 cr | 156.6 |
| **#5** | `exp_flanker` | **1916.3** | 50.0% | 14-12-38 | 43.9 / 80.0 | 0 | 152.2s | 4583 cr | 3.8 / 20491 cr | 187.0 |
| **#6** | `hof_r22_neon` | **1900.0** | 47.4% | 27-31-6 | 51.7 / 80.0 | 0 | 161.7s | 2787 cr | 3.6 / 14483 cr | 88.3 |
| **#7** | `carbon_med` | **1864.7** | 42.0% | 14-25-25 | 66.7 / 80.0 | 0 | 158.2s | 3793 cr | 3.8 / 17609 cr | 143.9 |
| **#8** | `exp_ambush` | **1790.5** | 31.8% | 1-21-42 | 41.6 / 80.0 | 0 | 152.2s | 4154 cr | 3.5 / 21741 cr | 195.0 |
| **#9** | `sonnet_high` | **1741.6** | 25.5% | 6-38-20 | 48.4 / 80.0 | 0 | 176.1s | 3084 cr | 3.4 / 16836 cr | 188.9 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `hof_boss` | `neon_high` | `hof_r21_carbon` | `opus_med` | `exp_flanker` | `hof_r22_neon` | `carbon_med` | `exp_ambush` | `sonnet_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_boss` | — | 87.5% | 82.2% | 57.1% | 56.3% | 100.0% | 75.0% | 90.1% | 87.5% |
| `neon_high` | 12.5% | — | 62.5% | 65.1% | 69.8% | 62.5% | 87.5% | 81.0% | 87.5% |
| `hof_r21_carbon` | 17.8% | 37.5% | — | 56.0% | 62.9% | 50.0% | 40.7% | 77.5% | 96.2% |
| `opus_med` | 42.9% | 34.9% | 44.0% | — | 49.5% | 43.8% | 79.2% | 57.7% | 72.4% |
| `exp_flanker` | 43.7% | 30.2% | 37.1% | 50.5% | — | 62.5% | 55.8% | 46.0% | 73.7% |
| `hof_r22_neon` | 0.0% | 37.5% | 50.0% | 56.2% | 37.5% | — | 62.5% | 80.4% | 54.7% |
| `carbon_med` | 25.0% | 12.5% | 59.3% | 20.8% | 44.2% | 37.5% | — | 60.2% | 76.9% |
| `exp_ambush` | 9.9% | 19.0% | 22.5% | 42.3% | 54.0% | 19.6% | 39.8% | — | 47.3% |
| `sonnet_high` | 12.5% | 12.5% | 3.8% | 27.6% | 26.3% | 45.3% | 23.1% | 52.7% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `hof_boss`

- **vs `neon_high`** (seed=12447, map=farmland, size=256x256, swapped=true, dur=1116s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("148s"), opp_fac=Some("161s"), my_scrap=3000 vs opp=3800, my_derr=3/15295cr vs opp=4/17745cr)
```text
t=  60s | ME: cr= 1619 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 1400 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 120s | ME: cr= 4247 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3801 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  427 b=4(10000hp) E/I/T/H=4/8/2/0 d=3 scr=   0 | OPP: cr=  461 b=4(10000hp) E/I/T/H=4/4/2/0 d=3 scr=   0
t= 300s | ME: cr=  312 b=4(10000hp) E/I/T/H=3/11/9/0 d=3 scr= 600 | OPP: cr=  281 b=4(10000hp) E/I/T/H=4/6/9/0 d=3 scr= 200
t= 450s | ME: cr=  497 b=4(10000hp) E/I/T/H=4/8/8/0 d=3 scr=1000 | OPP: cr=  485 b=4(10000hp) E/I/T/H=4/7/8/0 d=3 scr= 400
t= 600s | ME: cr=  454 b=4(10000hp) E/I/T/H=4/8/8/0 d=3 scr=1600 | OPP: cr=  624 b=4(10000hp) E/I/T/H=4/13/13/0 d=3 scr=2200
t= 900s | ME: cr=  359 b=4(10000hp) E/I/T/H=4/3/3/0 d=2 scr=2600 | OPP: cr=  471 b=4(10000hp) E/I/T/H=4/9/26/0 d=4 scr=3400
t=1115s | ME: cr=  504 b=0(    0hp) E/I/T/H=0/2/0/0 d=2 scr=3000 | OPP: cr=  385 b=4(10000hp) E/I/T/H=4/14/44/0 d=4 scr=3800
```

- **vs `carbon_med`** (seed=12403, map=alpine_village, size=256x256, swapped=false, dur=721s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("208s"), opp_fac=Some("154s"), my_scrap=1800 vs opp=4400, my_derr=3/10190cr vs opp=4/10945cr)
```text
t=  60s | ME: cr= 1360 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 4011 b=2( 4000hp) E/I/T/H=3/6/0/0 d=3 scr=   0 | OPP: cr= 3775 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  129 b=4( 4374hp) E/I/T/H=1/13/0/0 d=3 scr=   0 | OPP: cr=  275 b=4(10000hp) E/I/T/H=4/9/1/0 d=3 scr=   0
t= 300s | ME: cr=  468 b=4(10000hp) E/I/T/H=4/9/9/0 d=3 scr=   0 | OPP: cr=  215 b=4(10000hp) E/I/T/H=5/12/8/0 d=3 scr=   0
t= 450s | ME: cr=  319 b=4(10000hp) E/I/T/H=3/12/7/0 d=3 scr=1400 | OPP: cr=  152 b=4(10000hp) E/I/T/H=6/13/10/0 d=3 scr= 600
t= 600s | ME: cr=  503 b=4(10000hp) E/I/T/H=4/6/5/0 d=3 scr=1800 | OPP: cr= 1022 b=4(10000hp) E/I/T/H=6/14/17/0 d=3 scr=1600
t= 720s | ME: cr= 1107 b=0(    0hp) E/I/T/H=0/2/0/0 d=2 scr=1800 | OPP: cr=  976 b=4(10000hp) E/I/T/H=8/15/20/0 d=4 scr=4400
```

### `neon_high`

- **vs `carbon_med`** (seed=12403, map=alpine_village, size=256x256, swapped=false, dur=817s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("163s"), opp_fac=Some("154s"), my_scrap=2400 vs opp=4400, my_derr=3/11575cr vs opp=4/12425cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3720 b=2( 4000hp) E/I/T/H=4/5/0/0 d=3 scr=   0 | OPP: cr= 3750 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  260 b=4(10000hp) E/I/T/H=3/7/1/0 d=3 scr=   0 | OPP: cr=  250 b=4(10000hp) E/I/T/H=4/10/1/0 d=3 scr=   0
t= 300s | ME: cr=  220 b=4(10000hp) E/I/T/H=4/8/6/0 d=3 scr=   0 | OPP: cr=  403 b=4(10000hp) E/I/T/H=5/11/10/0 d=3 scr=   0
t= 450s | ME: cr=  253 b=4(10000hp) E/I/T/H=4/9/7/0 d=3 scr=1000 | OPP: cr=  628 b=4(10000hp) E/I/T/H=8/13/11/0 d=3 scr=   0
t= 600s | ME: cr=  394 b=4(10000hp) E/I/T/H=3/6/8/0 d=3 scr=2000 | OPP: cr= 1078 b=4(10000hp) E/I/T/H=5/13/16/0 d=3 scr=1600
t= 817s | ME: cr=  325 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=2400 | OPP: cr=  738 b=4(10000hp) E/I/T/H=8/15/31/0 d=4 scr=4400
```

- **vs `opus_med`** (seed=12403, map=alpine_village, size=256x256, swapped=true, dur=1002s, my_score=0.0%, my_bldg_hp=0 vs opp=12500, my_fac=Some("163s"), opp_fac=Some("168s"), my_scrap=2225 vs opp=4550, my_derr=3/14635cr vs opp=3/14490cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3731 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3587 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  471 b=4(10000hp) E/I/T/H=4/8/1/0 d=3 scr=   0 | OPP: cr=  167 b=4(10000hp) E/I/T/H=4/10/0/0 d=3 scr=   0
t= 300s | ME: cr=  191 b=4(10000hp) E/I/T/H=4/10/10/0 d=3 scr=   0 | OPP: cr=  807 b=4(10000hp) E/I/T/H=4/21/7/0 d=3 scr=   0
t= 450s | ME: cr=  435 b=4(10000hp) E/I/T/H=4/18/22/0 d=3 scr=   0 | OPP: cr=  817 b=5(12500hp) E/I/T/H=2/25/12/2 d=3 scr=   0
t= 600s | ME: cr=  580 b=4(10000hp) E/I/T/H=5/20/28/0 d=3 scr=1625 | OPP: cr=  593 b=5(12500hp) E/I/T/H=2/22/18/0 d=3 scr=   0
t= 900s | ME: cr=  142 b=4(10000hp) E/I/T/H=3/12/6/0 d=3 scr=2225 | OPP: cr=  527 b=5(12500hp) E/I/T/H=3/28/10/2 d=3 scr=2350
t=1001s | ME: cr= 1089 b=0(    0hp) E/I/T/H=2/2/0/0 d=3 scr=2225 | OPP: cr= 1055 b=5(12500hp) E/I/T/H=3/24/13/2 d=3 scr=4550
```

### `hof_r21_carbon`

- **vs `neon_high`** (seed=12403, map=alpine_village, size=256x256, swapped=true, dur=1055s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("155s"), opp_fac=Some("173s"), my_scrap=1400 vs opp=4000, my_derr=3/15440cr vs opp=3/15430cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3742 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3631 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  242 b=4(10000hp) E/I/T/H=4/10/1/0 d=3 scr=   0 | OPP: cr=  451 b=4(10000hp) E/I/T/H=4/12/0/0 d=3 scr=   0
t= 300s | ME: cr=  124 b=4(10000hp) E/I/T/H=5/12/8/0 d=3 scr=   0 | OPP: cr=  591 b=4(10000hp) E/I/T/H=4/7/8/0 d=3 scr= 200
t= 450s | ME: cr=  623 b=4(10000hp) E/I/T/H=5/12/6/0 d=3 scr=   0 | OPP: cr=  652 b=4(10000hp) E/I/T/H=4/14/15/0 d=3 scr=1000
t= 600s | ME: cr= 1373 b=4(10000hp) E/I/T/H=5/14/10/0 d=3 scr=   0 | OPP: cr=  405 b=4(10000hp) E/I/T/H=5/14/28/0 d=3 scr=2000
t= 900s | ME: cr=  133 b=4(10000hp) E/I/T/H=3/11/5/0 d=3 scr=1000 | OPP: cr=  407 b=4(10000hp) E/I/T/H=2/14/39/0 d=3 scr=3000
t=1054s | ME: cr=  584 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr=1400 | OPP: cr= 1158 b=4(10000hp) E/I/T/H=4/14/33/0 d=3 scr=4000
```

- **vs `neon_high`** (seed=12419, map=urban_desert, size=192x192, swapped=false, dur=663s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("150s"), opp_fac=Some("157s"), my_scrap=1200 vs opp=600, my_derr=3/9445cr vs opp=4/10035cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1440 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 120s | ME: cr= 3667 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3907 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  327 b=4(10000hp) E/I/T/H=4/13/1/0 d=3 scr=   0 | OPP: cr=  647 b=4(10000hp) E/I/T/H=4/8/2/0 d=3 scr=   0
t= 300s | ME: cr=  322 b=4(10000hp) E/I/T/H=2/12/3/0 d=3 scr= 400 | OPP: cr=  395 b=4(10000hp) E/I/T/H=4/6/10/0 d=3 scr=   0
t= 450s | ME: cr=  310 b=3( 6979hp) E/I/T/H=1/0/0/0 d=3 scr= 600 | OPP: cr=  623 b=4(10000hp) E/I/T/H=4/14/20/0 d=3 scr= 200
t= 600s | ME: cr=  460 b=2( 6000hp) E/I/T/H=0/0/1/0 d=3 scr=1200 | OPP: cr=  428 b=4(10000hp) E/I/T/H=4/14/31/0 d=3 scr= 400
t= 663s | ME: cr=  566 b=0(    0hp) E/I/T/H=1/0/0/0 d=2 scr=1200 | OPP: cr= 1278 b=4(10000hp) E/I/T/H=3/14/36/0 d=4 scr= 600
```

### `opus_med`

- **vs `neon_high`** (seed=12419, map=urban_desert, size=192x192, swapped=false, dur=996s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("152s"), opp_fac=Some("157s"), my_scrap=1000 vs opp=3600, my_derr=3/14790cr vs opp=3/14715cr)
```text
t=  60s | ME: cr= 1444 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 1440 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 120s | ME: cr= 3818 b=2( 4000hp) E/I/T/H=4/7/0/0 d=3 scr=   0 | OPP: cr= 3907 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  238 b=4(10000hp) E/I/T/H=4/11/1/0 d=3 scr=   0 | OPP: cr=  567 b=4(10000hp) E/I/T/H=4/7/2/0 d=3 scr=   0
t= 300s | ME: cr= 1238 b=4(10000hp) E/I/T/H=4/13/7/0 d=3 scr=   0 | OPP: cr=  385 b=4(10000hp) E/I/T/H=4/8/10/0 d=3 scr=   0
t= 450s | ME: cr=  207 b=5(12500hp) E/I/T/H=1/7/1/1 d=3 scr= 600 | OPP: cr=  437 b=4(10000hp) E/I/T/H=3/19/14/0 d=3 scr=1400
t= 600s | ME: cr= 1038 b=2( 5046hp) E/I/T/H=2/0/1/1 d=3 scr= 800 | OPP: cr=  345 b=4(10000hp) E/I/T/H=3/20/27/0 d=3 scr=2400
t= 900s | ME: cr= 3030 b=3( 6500hp) E/I/T/H=4/12/0/1 d=3 scr=1000 | OPP: cr=  317 b=4(10000hp) E/I/T/H=4/20/43/0 d=3 scr=2800
t= 995s | ME: cr=  358 b=0(    0hp) E/I/T/H=0/0/0/1 d=3 scr=1000 | OPP: cr=  590 b=4(10000hp) E/I/T/H=4/18/26/0 d=3 scr=3600
```

- **vs `neon_high`** (seed=12419, map=urban_desert, size=192x192, swapped=true, dur=821s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("153s"), opp_fac=Some("157s"), my_scrap=1800 vs opp=1400, my_derr=3/12060cr vs opp=3/12115cr)
```text
t=  60s | ME: cr= 1650 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 1443 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 120s | ME: cr= 3698 b=2( 4000hp) E/I/T/H=4/7/0/0 d=3 scr=   0 | OPP: cr= 3914 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  118 b=4(10000hp) E/I/T/H=4/10/0/0 d=3 scr=   0 | OPP: cr=  494 b=4(10000hp) E/I/T/H=4/7/2/0 d=3 scr=   0
t= 300s | ME: cr=  958 b=4(10000hp) E/I/T/H=4/10/7/0 d=3 scr=   0 | OPP: cr=  500 b=4(10000hp) E/I/T/H=4/9/9/0 d=3 scr= 200
t= 450s | ME: cr=   78 b=4(10000hp) E/I/T/H=1/14/3/0 d=3 scr= 800 | OPP: cr=  528 b=4(10000hp) E/I/T/H=4/10/13/0 d=3 scr= 600
t= 600s | ME: cr=  488 b=2( 6000hp) E/I/T/H=0/0/0/0 d=3 scr=1000 | OPP: cr=  535 b=4(10000hp) E/I/T/H=4/12/23/0 d=3 scr= 800
t= 821s | ME: cr= 1260 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr=1800 | OPP: cr=  407 b=4(10000hp) E/I/T/H=3/14/41/0 d=3 scr=1400
```

### `exp_flanker`

- **vs `neon_high`** (seed=12419, map=urban_desert, size=192x192, swapped=false, dur=934s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("149s"), opp_fac=Some("157s"), my_scrap=1200 vs opp=2800, my_derr=3/13860cr vs opp=3/13785cr)
```text
t=  60s | ME: cr= 1564 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 1440 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 120s | ME: cr= 2418 b=3( 6500hp) E/I/T/H=4/10/0/0 d=3 scr=   0 | OPP: cr= 3907 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr= 1088 b=4( 9500hp) E/I/T/H=4/14/1/1 d=3 scr=   0 | OPP: cr=  567 b=4(10000hp) E/I/T/H=4/8/2/0 d=3 scr=   0
t= 300s | ME: cr=  485 b=5(12500hp) E/I/T/H=3/15/3/1 d=3 scr= 200 | OPP: cr=   87 b=4(10000hp) E/I/T/H=3/14/7/0 d=3 scr= 200
t= 450s | ME: cr=  454 b=5( 9509hp) E/I/T/H=1/7/1/1 d=3 scr= 400 | OPP: cr= 1238 b=4(10000hp) E/I/T/H=3/14/14/0 d=3 scr=1000
t= 600s | ME: cr=  751 b=3( 5939hp) E/I/T/H=2/0/0/1 d=3 scr= 800 | OPP: cr=  339 b=4(10000hp) E/I/T/H=4/18/22/0 d=3 scr=1800
t= 900s | ME: cr=  521 b=5(12131hp) E/I/T/H=1/2/0/1 d=3 scr=1200 | OPP: cr=  505 b=4(10000hp) E/I/T/H=4/18/43/0 d=3 scr=2000
t= 933s | ME: cr=  910 b=0(    0hp) E/I/T/H=0/0/0/1 d=3 scr=1200 | OPP: cr=  445 b=4(10000hp) E/I/T/H=4/19/42/0 d=3 scr=2800
```

- **vs `neon_high`** (seed=12419, map=urban_desert, size=192x192, swapped=true, dur=606s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("156s"), opp_fac=Some("157s"), my_scrap=1800 vs opp=1600, my_derr=3/8835cr vs opp=3/8890cr)
```text
t=  60s | ME: cr= 1769 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 1443 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 120s | ME: cr= 2218 b=3( 6500hp) E/I/T/H=4/11/0/0 d=3 scr=   0 | OPP: cr= 3914 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  728 b=4( 9500hp) E/I/T/H=4/17/1/1 d=3 scr=   0 | OPP: cr=  414 b=4(10000hp) E/I/T/H=4/10/2/0 d=3 scr=   0
t= 300s | ME: cr=  343 b=5(12500hp) E/I/T/H=5/17/3/1 d=3 scr= 200 | OPP: cr=  267 b=4(10000hp) E/I/T/H=4/16/8/0 d=3 scr=   0
t= 450s | ME: cr=  324 b=4( 9070hp) E/I/T/H=1/9/2/1 d=3 scr=1000 | OPP: cr=  323 b=4(10000hp) E/I/T/H=4/16/12/0 d=3 scr=   0
t= 600s | ME: cr=  651 b=1( 2482hp) E/I/T/H=0/0/1/1 d=3 scr=1800 | OPP: cr=  903 b=4(10000hp) E/I/T/H=4/18/18/0 d=3 scr=1400
t= 606s | ME: cr=  819 b=0(    0hp) E/I/T/H=1/0/2/0 d=3 scr=1800 | OPP: cr=  918 b=4(10000hp) E/I/T/H=4/18/19/0 d=3 scr=1600
```

### `hof_r22_neon`

- **vs `neon_high`** (seed=12419, map=urban_desert, size=192x192, swapped=false, dur=465s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("158s"), opp_fac=Some("157s"), my_scrap=1000 vs opp=2400, my_derr=3/6775cr vs opp=3/6765cr)
```text
t=  60s | ME: cr= 1443 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 1440 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 120s | ME: cr= 3914 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3907 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  494 b=4(10000hp) E/I/T/H=4/5/2/0 d=3 scr=   0 | OPP: cr=  647 b=4(10000hp) E/I/T/H=4/6/2/0 d=3 scr=   0
t= 300s | ME: cr=  611 b=4(10000hp) E/I/T/H=3/6/5/0 d=3 scr= 800 | OPP: cr=  243 b=4(10000hp) E/I/T/H=4/9/7/0 d=3 scr= 600
t= 450s | ME: cr= 1670 b=2( 1891hp) E/I/T/H=4/2/0/0 d=3 scr=1000 | OPP: cr=  737 b=4(10000hp) E/I/T/H=4/13/15/0 d=3 scr=2400
t= 465s | ME: cr= 2160 b=0(    0hp) E/I/T/H=4/2/0/0 d=3 scr=1000 | OPP: cr=  303 b=4(10000hp) E/I/T/H=4/12/17/0 d=3 scr=2400
```

- **vs `neon_high`** (seed=12419, map=urban_desert, size=192x192, swapped=true, dur=519s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("157s"), opp_fac=Some("157s"), my_scrap=600 vs opp=2400, my_derr=3/7575cr vs opp=3/7585cr)
```text
t=  60s | ME: cr= 1440 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 1443 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 120s | ME: cr= 3907 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3914 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  487 b=4(10000hp) E/I/T/H=4/4/2/0 d=3 scr=   0 | OPP: cr=  574 b=4(10000hp) E/I/T/H=4/6/2/0 d=3 scr=   0
t= 300s | ME: cr=  118 b=4(10000hp) E/I/T/H=3/7/3/0 d=3 scr= 400 | OPP: cr=  299 b=4(10000hp) E/I/T/H=3/7/7/0 d=3 scr= 200
t= 450s | ME: cr=  353 b=4( 8823hp) E/I/T/H=4/2/0/0 d=3 scr= 600 | OPP: cr=  581 b=4(10000hp) E/I/T/H=2/14/15/0 d=3 scr=2200
t= 519s | ME: cr= 1006 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr= 600 | OPP: cr=  369 b=4(10000hp) E/I/T/H=4/14/22/0 d=3 scr=2400
```

### `carbon_med`

- **vs `neon_high`** (seed=12403, map=alpine_village, size=256x256, swapped=true, dur=1025s, my_score=0.0%, my_bldg_hp=0 vs opp=9999, my_fac=Some("154s"), opp_fac=Some("173s"), my_scrap=2000 vs opp=5200, my_derr=3/15040cr vs opp=3/14995cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3775 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3431 b=2( 4000hp) E/I/T/H=3/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  275 b=4(10000hp) E/I/T/H=4/10/1/0 d=3 scr=   0 | OPP: cr=  170 b=4( 9513hp) E/I/T/H=3/8/0/0 d=3 scr=   0
t= 300s | ME: cr=  195 b=4(10000hp) E/I/T/H=5/12/7/0 d=3 scr=   0 | OPP: cr=  430 b=4( 9999hp) E/I/T/H=4/7/7/0 d=3 scr=   0
t= 450s | ME: cr=  985 b=4(10000hp) E/I/T/H=6/12/10/0 d=3 scr= 600 | OPP: cr=  152 b=4( 9999hp) E/I/T/H=4/7/10/0 d=3 scr= 600
t= 600s | ME: cr=  386 b=4(10000hp) E/I/T/H=6/10/7/0 d=3 scr=1800 | OPP: cr=  341 b=4( 9999hp) E/I/T/H=4/14/15/0 d=3 scr=2600
t= 900s | ME: cr=  452 b=4(10000hp) E/I/T/H=4/11/3/0 d=3 scr=2000 | OPP: cr=  146 b=4( 9999hp) E/I/T/H=3/14/37/0 d=3 scr=4800
t=1025s | ME: cr=  178 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr=2000 | OPP: cr=  583 b=4( 9999hp) E/I/T/H=4/14/42/0 d=3 scr=5200
```

- **vs `neon_high`** (seed=12419, map=urban_desert, size=192x192, swapped=false, dur=677s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("153s"), opp_fac=Some("157s"), my_scrap=1000 vs opp=600, my_derr=3/9645cr vs opp=4/10250cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1440 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 120s | ME: cr= 3658 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3907 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  238 b=4(10000hp) E/I/T/H=4/10/1/0 d=3 scr=   0 | OPP: cr=  487 b=4(10000hp) E/I/T/H=4/8/2/0 d=3 scr=   0
t= 300s | ME: cr=  137 b=4(10000hp) E/I/T/H=5/11/2/0 d=3 scr= 400 | OPP: cr=  373 b=4(10000hp) E/I/T/H=4/7/10/0 d=3 scr=   0
t= 450s | ME: cr=  369 b=4(10000hp) E/I/T/H=1/6/0/0 d=3 scr=1000 | OPP: cr=  422 b=4(10000hp) E/I/T/H=4/13/18/0 d=3 scr= 200
t= 600s | ME: cr=  395 b=3( 6983hp) E/I/T/H=3/2/0/0 d=3 scr=1000 | OPP: cr=  340 b=4(10000hp) E/I/T/H=4/14/31/0 d=3 scr= 600
t= 677s | ME: cr=  248 b=0(    0hp) E/I/T/H=0/1/0/0 d=2 scr=1000 | OPP: cr=  192 b=4(10000hp) E/I/T/H=4/14/37/0 d=4 scr= 600
```

### `exp_ambush`

- **vs `neon_high`** (seed=12419, map=urban_desert, size=192x192, swapped=false, dur=824s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("149s"), opp_fac=Some("157s"), my_scrap=400 vs opp=675, my_derr=3/12040cr vs opp=4/12555cr)
```text
t=  60s | ME: cr= 1564 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 1440 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 120s | ME: cr= 2418 b=3( 6500hp) E/I/T/H=4/10/0/0 d=3 scr=   0 | OPP: cr= 3907 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr= 1088 b=4( 9500hp) E/I/T/H=4/14/1/1 d=3 scr=   0 | OPP: cr=  567 b=4(10000hp) E/I/T/H=4/8/2/0 d=3 scr=   0
t= 300s | ME: cr=  288 b=5(12500hp) E/I/T/H=4/13/4/1 d=3 scr=   0 | OPP: cr=  145 b=4(10000hp) E/I/T/H=4/7/10/0 d=3 scr=   0
t= 450s | ME: cr=  165 b=4( 9500hp) E/I/T/H=2/5/0/1 d=3 scr= 400 | OPP: cr=  321 b=4(10000hp) E/I/T/H=4/17/19/0 d=3 scr=   0
t= 600s | ME: cr= 1659 b=2( 5500hp) E/I/T/H=2/0/0/1 d=3 scr= 400 | OPP: cr=  117 b=4(10000hp) E/I/T/H=4/17/25/0 d=3 scr=   0
t= 823s | ME: cr= 1911 b=0(    0hp) E/I/T/H=1/1/0/0 d=2 scr= 400 | OPP: cr=  421 b=4(10000hp) E/I/T/H=4/21/44/0 d=4 scr= 675
```

- **vs `neon_high`** (seed=12419, map=urban_desert, size=192x192, swapped=true, dur=758s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("156s"), opp_fac=Some("157s"), my_scrap=2275 vs opp=1800, my_derr=3/11115cr vs opp=3/11170cr)
```text
t=  60s | ME: cr= 1769 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 1443 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 120s | ME: cr= 2218 b=3( 6500hp) E/I/T/H=4/11/0/0 d=3 scr=   0 | OPP: cr= 3914 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  728 b=4( 9500hp) E/I/T/H=4/17/1/1 d=3 scr=   0 | OPP: cr=  414 b=4(10000hp) E/I/T/H=4/10/2/0 d=3 scr=   0
t= 300s | ME: cr=  434 b=5(12500hp) E/I/T/H=4/16/4/1 d=3 scr=   0 | OPP: cr=   54 b=4(10000hp) E/I/T/H=4/15/8/0 d=3 scr=   0
t= 450s | ME: cr=  194 b=5(10163hp) E/I/T/H=1/9/3/1 d=3 scr= 200 | OPP: cr=  538 b=4(10000hp) E/I/T/H=4/14/10/0 d=3 scr= 800
t= 600s | ME: cr=  193 b=3( 7289hp) E/I/T/H=2/8/2/0 d=3 scr=1475 | OPP: cr=  698 b=4(10000hp) E/I/T/H=4/18/17/0 d=3 scr=1400
t= 758s | ME: cr=  596 b=0(    0hp) E/I/T/H=0/0/1/0 d=3 scr=2275 | OPP: cr=  256 b=4(10000hp) E/I/T/H=4/16/27/0 d=3 scr=1800
```

### `sonnet_high`

- **vs `neon_high`** (seed=12403, map=alpine_village, size=256x256, swapped=false, dur=670s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("179s"), opp_fac=Some("182s"), my_scrap=600 vs opp=3000, my_derr=3/8615cr vs opp=5/11155cr)
```text
t=  60s | ME: cr=  760 b=2( 4000hp) E/I/T/H=6/8/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3318 b=2( 4000hp) E/I/T/H=6/8/0/0 d=3 scr=   0 | OPP: cr= 3160 b=2( 2640hp) E/I/T/H=4/7/0/0 d=3 scr=   0
t= 180s | ME: cr=  538 b=4(10000hp) E/I/T/H=6/11/0/0 d=3 scr=   0 | OPP: cr=  538 b=4( 7672hp) E/I/T/H=4/12/0/0 d=3 scr=   0
t= 300s | ME: cr=  338 b=4(10000hp) E/I/T/H=6/12/9/0 d=3 scr=   0 | OPP: cr=  306 b=4(10000hp) E/I/T/H=4/7/9/0 d=3 scr=   0
t= 450s | ME: cr=  278 b=4(10000hp) E/I/T/H=4/12/7/0 d=3 scr= 600 | OPP: cr=  365 b=4(10000hp) E/I/T/H=4/14/19/0 d=3 scr= 800
t= 600s | ME: cr=  264 b=3( 7435hp) E/I/T/H=2/0/2/0 d=2 scr= 600 | OPP: cr=  515 b=4(10000hp) E/I/T/H=3/14/14/0 d=4 scr=2400
t= 670s | ME: cr=  581 b=0(    0hp) E/I/T/H=1/0/0/0 d=1 scr= 600 | OPP: cr=  969 b=4(10000hp) E/I/T/H=6/14/19/0 d=5 scr=3000
```

- **vs `neon_high`** (seed=12403, map=alpine_village, size=256x256, swapped=true, dur=901s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("168s"), opp_fac=Some("169s"), my_scrap=1200 vs opp=3400, my_derr=3/13075cr vs opp=3/13135cr)
```text
t=  60s | ME: cr=  760 b=2( 4000hp) E/I/T/H=6/8/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3311 b=2( 4000hp) E/I/T/H=6/7/0/0 d=3 scr=   0 | OPP: cr= 3238 b=2( 3711hp) E/I/T/H=4/11/0/0 d=3 scr=   0
t= 180s | ME: cr=  611 b=4(10000hp) E/I/T/H=6/11/0/0 d=3 scr=   0 | OPP: cr=  107 b=4( 9933hp) E/I/T/H=4/11/0/0 d=3 scr=   0
t= 300s | ME: cr=  491 b=4(10000hp) E/I/T/H=6/12/9/0 d=3 scr=   0 | OPP: cr=  193 b=4(10000hp) E/I/T/H=4/7/10/0 d=3 scr=   0
t= 450s | ME: cr=  229 b=4(10000hp) E/I/T/H=4/6/5/0 d=3 scr= 600 | OPP: cr=  501 b=4(10000hp) E/I/T/H=4/14/15/0 d=3 scr=1200
t= 600s | ME: cr=  240 b=4(10000hp) E/I/T/H=4/11/2/0 d=3 scr=1000 | OPP: cr=  406 b=4(10000hp) E/I/T/H=4/14/26/0 d=3 scr=2200
t= 900s | ME: cr=  719 b=1( 1437hp) E/I/T/H=0/0/0/0 d=3 scr=1200 | OPP: cr=  563 b=4(10000hp) E/I/T/H=4/14/41/0 d=3 scr=3400
t= 901s | ME: cr=  761 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr=1200 | OPP: cr=  605 b=4(10000hp) E/I/T/H=4/14/41/0 d=3 scr=3400
```

