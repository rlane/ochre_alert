# Competitive Model League — Round 14 (`mode=2v2`, `suite=round:15`)

## Standings (Anchored at `hof_r13_opus = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `opus_med` | **1935.2** | 60.4% | 9-1-30 | 27.0 / 80.0 | 0 | 176.7s | 4130 cr | 3.5 / 13140 cr | 83.4 |
| **#2** | `carbon_med` | **1923.8** | 58.7% | 9-5-26 | 55.4 / 80.0 | 0 | 176.0s | 3735 cr | 3.8 / 13280 cr | 94.0 |
| **#3** | `hof_r13_opus` | **1900.0** | 54.6% | 7-1-32 | 27.1 / 80.0 | 0 | 176.7s | 3545 cr | 3.6 / 13322 cr | 88.9 |
| **#4** | `hof_r12_carbon` | **1897.4** | 54.4% | 10-5-25 | 54.1 / 80.0 | 0 | 173.6s | 2910 cr | 3.6 / 12917 cr | 106.4 |
| **#5** | `sonnet_high` | **1799.8** | 38.2% | 0-13-27 | 34.6 / 80.0 | 0 | 186.4s | 2840 cr | 3.5 / 12836 cr | 104.8 |
| **#6** | `neon_high` | **1771.3** | 33.7% | 0-10-30 | 62.0 / 80.0 | 0 | 180.3s | 2315 cr | 3.9 / 12356 cr | 124.2 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `opus_med` | `carbon_med` | `hof_r13_opus` | `hof_r12_carbon` | `sonnet_high` | `neon_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | — | 59.0% | 57.5% | 57.4% | 68.3% | 60.0% |
| `carbon_med` | 41.0% | — | 51.1% | 55.1% | 69.3% | 77.1% |
| `hof_r13_opus` | 42.5% | 48.9% | — | 52.0% | 71.7% | 58.0% |
| `hof_r12_carbon` | 42.6% | 44.9% | 48.0% | — | 62.4% | 73.9% |
| `sonnet_high` | 31.7% | 30.7% | 28.3% | 37.6% | — | 62.7% |
| `neon_high` | 40.0% | 22.9% | 42.0% | 26.1% | 37.3% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `opus_med`

- **vs `hof_r12_carbon`** (seed=11519, map=urban_desert, size=192x192, swapped=true, dur=970s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("172s"), opp_fac=Some("165s"), my_scrap=1000 vs opp=6200, my_derr=3/11254cr vs opp=3/11314cr)
```text
t=  60s | ME: cr= 1378 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3001 b=2( 4000hp) E/I/T/H=4/7/0/0 d=2 scr=   0 | OPP: cr= 3439 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  320 b=4( 9266hp) E/I/T/H=4/7/0/0 d=3 scr=   0 | OPP: cr=  559 b=4(10000hp) E/I/T/H=4/6/1/0 d=3 scr=   0
t= 300s | ME: cr=  440 b=4(10000hp) E/I/T/H=6/16/7/0 d=3 scr=   0 | OPP: cr=  559 b=4(10000hp) E/I/T/H=4/10/9/0 d=3 scr=   0
t= 450s | ME: cr=  440 b=4(10000hp) E/I/T/H=6/16/19/0 d=3 scr=   0 | OPP: cr=  279 b=4(10000hp) E/I/T/H=5/16/19/0 d=3 scr=   0
t= 600s | ME: cr=  440 b=4(10000hp) E/I/T/H=6/16/31/0 d=3 scr=   0 | OPP: cr=  279 b=4(10000hp) E/I/T/H=6/16/31/0 d=3 scr=   0
t= 900s | ME: cr=  150 b=4(10000hp) E/I/T/H=3/6/3/0 d=3 scr=1000 | OPP: cr=  468 b=4(10000hp) E/I/T/H=8/16/18/0 d=3 scr=5800
t= 969s | ME: cr=  392 b=0(    0hp) E/I/T/H=1/0/0/0 d=3 scr=1000 | OPP: cr=  339 b=4(10000hp) E/I/T/H=7/15/23/0 d=3 scr=6200
```

- **vs `carbon_med`** (seed=11503, map=alpine_village, size=256x256, swapped=false, dur=1080s, my_score=38.3%, my_bldg_hp=10000 vs opp=13000, my_fac=Some("172s"), opp_fac=Some("165s"), my_scrap=2200 vs opp=5600, my_derr=3/12750cr vs opp=3/12658cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3544 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3450 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  104 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  570 b=4(10000hp) E/I/T/H=4/6/1/0 d=3 scr=   0
t= 300s | ME: cr=  704 b=4(10000hp) E/I/T/H=6/16/8/0 d=3 scr=   0 | OPP: cr=  250 b=4(10000hp) E/I/T/H=4/8/10/0 d=3 scr=   0
t= 450s | ME: cr=  704 b=4(10000hp) E/I/T/H=6/16/20/0 d=3 scr=   0 | OPP: cr=  450 b=4(10000hp) E/I/T/H=6/8/21/0 d=3 scr=   0
t= 600s | ME: cr=  704 b=4(10000hp) E/I/T/H=6/16/32/0 d=3 scr=   0 | OPP: cr=  450 b=4(10000hp) E/I/T/H=6/8/33/0 d=3 scr=   0
t= 900s | ME: cr=  544 b=4(10000hp) E/I/T/H=6/16/8/0 d=3 scr= 200 | OPP: cr=  434 b=4(10000hp) E/I/T/H=6/8/13/0 d=3 scr= 400
t=1080s | ME: cr=  165 b=4(10000hp) E/I/T/H=5/14/6/0 d=3 scr=2200 | OPP: cr=  656 b=5(13000hp) E/I/T/H=10/6/18/0 d=3 scr=5600
```

### `carbon_med`

- **vs `opus_med`** (seed=11519, map=urban_desert, size=192x192, swapped=false, dur=885s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("164s"), opp_fac=Some("171s"), my_scrap=800 vs opp=2200, my_derr=3/10310cr vs opp=3/10238cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1378 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 120s | ME: cr= 3378 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3001 b=2( 4000hp) E/I/T/H=4/7/0/0 d=2 scr=   0
t= 180s | ME: cr=  498 b=4(10000hp) E/I/T/H=4/6/1/0 d=3 scr=   0 | OPP: cr=  323 b=4( 9356hp) E/I/T/H=4/7/0/0 d=3 scr=   0
t= 300s | ME: cr=  338 b=4(10000hp) E/I/T/H=4/8/9/0 d=3 scr=   0 | OPP: cr=  443 b=4(10000hp) E/I/T/H=6/16/7/0 d=3 scr=   0
t= 450s | ME: cr=  538 b=4(10000hp) E/I/T/H=6/8/20/0 d=3 scr=   0 | OPP: cr=  443 b=4(10000hp) E/I/T/H=6/16/19/0 d=3 scr=   0
t= 600s | ME: cr=  538 b=4(10000hp) E/I/T/H=6/8/32/0 d=3 scr=   0 | OPP: cr=  443 b=4(10000hp) E/I/T/H=6/16/31/0 d=3 scr=   0
t= 884s | ME: cr=  425 b=0(    0hp) E/I/T/H=0/1/0/0 d=3 scr= 800 | OPP: cr= 1355 b=4(10000hp) E/I/T/H=8/15/25/0 d=3 scr=2200
```

- **vs `opus_med`** (seed=11547, map=farmland, size=256x256, swapped=true, dur=1003s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("175s"), opp_fac=Some("176s"), my_scrap=0 vs opp=5200, my_derr=3/11118cr vs opp=4/12480cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3409 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3131 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=  129 b=4( 9960hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=   97 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  609 b=4(10000hp) E/I/T/H=4/8/10/0 d=3 scr=   0 | OPP: cr=  537 b=4(10000hp) E/I/T/H=6/16/8/0 d=3 scr=   0
t= 450s | ME: cr=  409 b=4(10000hp) E/I/T/H=6/8/22/0 d=3 scr=   0 | OPP: cr=  537 b=4(10000hp) E/I/T/H=6/16/20/0 d=3 scr=   0
t= 600s | ME: cr=  409 b=4(10000hp) E/I/T/H=6/8/34/0 d=3 scr=   0 | OPP: cr=  537 b=4(10000hp) E/I/T/H=6/16/32/0 d=3 scr=   0
t= 900s | ME: cr=  591 b=4(10000hp) E/I/T/H=2/5/0/0 d=2 scr=   0 | OPP: cr= 3152 b=4(10000hp) E/I/T/H=8/9/21/0 d=4 scr=3400
t=1003s | ME: cr=  868 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=   0 | OPP: cr= 1550 b=4(10000hp) E/I/T/H=7/9/30/0 d=4 scr=5200
```

### `hof_r13_opus`

- **vs `opus_med`** (seed=11519, map=urban_desert, size=192x192, swapped=false, dur=910s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("176s"), opp_fac=Some("173s"), my_scrap=400 vs opp=3800, my_derr=3/10558cr vs opp=3/10634cr)
```text
t=  60s | ME: cr= 1378 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3207 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3481 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  127 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=   41 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  567 b=4(10000hp) E/I/T/H=6/16/8/0 d=3 scr=   0 | OPP: cr=  641 b=4(10000hp) E/I/T/H=6/16/8/0 d=3 scr=   0
t= 450s | ME: cr=  566 b=4(10000hp) E/I/T/H=6/16/20/0 d=3 scr=   0 | OPP: cr=  641 b=4(10000hp) E/I/T/H=6/16/20/0 d=3 scr=   0
t= 600s | ME: cr=  566 b=4(10000hp) E/I/T/H=6/16/32/0 d=3 scr=   0 | OPP: cr=  641 b=4(10000hp) E/I/T/H=6/16/32/0 d=3 scr=   0
t= 900s | ME: cr=  514 b=1( 3000hp) E/I/T/H=1/0/2/0 d=3 scr= 400 | OPP: cr=  469 b=4(10000hp) E/I/T/H=4/16/19/0 d=3 scr=3200
t= 909s | ME: cr=  420 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr= 400 | OPP: cr=  478 b=4(10000hp) E/I/T/H=5/16/21/0 d=3 scr=3800
```

- **vs `carbon_med`** (seed=11503, map=alpine_village, size=256x256, swapped=true, dur=1080s, my_score=27.5%, my_bldg_hp=10000 vs opp=10000, my_fac=Some("173s"), opp_fac=Some("172s"), my_scrap=2200 vs opp=7000, my_derr=3/12682cr vs opp=3/12682cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3227 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3477 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=   34 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  197 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  634 b=4(10000hp) E/I/T/H=6/16/8/0 d=3 scr=   0 | OPP: cr=  677 b=4(10000hp) E/I/T/H=4/8/10/0 d=3 scr=   0
t= 450s | ME: cr=  634 b=4(10000hp) E/I/T/H=6/16/20/0 d=3 scr=   0 | OPP: cr=  477 b=4(10000hp) E/I/T/H=6/8/22/0 d=3 scr=   0
t= 600s | ME: cr=  634 b=4(10000hp) E/I/T/H=6/16/32/0 d=3 scr=   0 | OPP: cr=  477 b=4(10000hp) E/I/T/H=6/8/34/0 d=3 scr=   0
t= 900s | ME: cr=  509 b=4(10000hp) E/I/T/H=2/10/16/0 d=3 scr= 600 | OPP: cr=  436 b=4(10000hp) E/I/T/H=6/8/30/0 d=3 scr=1400
t=1080s | ME: cr=  461 b=4(10000hp) E/I/T/H=2/8/1/0 d=3 scr=2200 | OPP: cr=  407 b=4(10000hp) E/I/T/H=7/8/29/0 d=3 scr=7000
```

### `hof_r12_carbon`

- **vs `carbon_med`** (seed=11503, map=alpine_village, size=256x256, swapped=true, dur=1053s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("170s"), opp_fac=Some("172s"), my_scrap=2000 vs opp=3800, my_derr=3/11718cr vs opp=5/13538cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3431 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3386 b=2( 4000hp) E/I/T/H=2/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  151 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  406 b=4( 9531hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  471 b=4(10000hp) E/I/T/H=4/10/9/0 d=3 scr=   0 | OPP: cr=  486 b=4(10000hp) E/I/T/H=4/8/9/0 d=3 scr=   0
t= 450s | ME: cr=  591 b=4(10000hp) E/I/T/H=6/16/20/0 d=3 scr=   0 | OPP: cr=  286 b=4(10000hp) E/I/T/H=6/8/21/0 d=3 scr=   0
t= 600s | ME: cr=  591 b=4(10000hp) E/I/T/H=6/16/32/0 d=3 scr=   0 | OPP: cr=  286 b=4(10000hp) E/I/T/H=6/8/33/0 d=3 scr=   0
t= 900s | ME: cr=  399 b=4(10000hp) E/I/T/H=3/5/8/0 d=3 scr=1400 | OPP: cr=  382 b=4(10000hp) E/I/T/H=8/5/22/0 d=3 scr=2200
t=1052s | ME: cr=  512 b=0(    0hp) E/I/T/H=1/0/1/0 d=1 scr=2000 | OPP: cr=  496 b=4(10000hp) E/I/T/H=7/11/25/0 d=5 scr=3800
```

- **vs `carbon_med`** (seed=11547, map=farmland, size=256x256, swapped=true, dur=1027s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("175s"), opp_fac=Some("189s"), my_scrap=2000 vs opp=2400, my_derr=3/11170cr vs opp=4/12592cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3363 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 2826 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=   83 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 2206 b=3( 5910hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  403 b=4(10000hp) E/I/T/H=4/10/10/0 d=3 scr=   0 | OPP: cr=  333 b=4(10000hp) E/I/T/H=4/8/8/0 d=3 scr=   0
t= 450s | ME: cr=  523 b=4(10000hp) E/I/T/H=6/16/20/0 d=3 scr=   0 | OPP: cr=  533 b=4(10000hp) E/I/T/H=6/8/20/0 d=3 scr=   0
t= 600s | ME: cr=  523 b=4(10000hp) E/I/T/H=6/16/32/0 d=3 scr=   0 | OPP: cr=  533 b=4(10000hp) E/I/T/H=6/8/32/0 d=3 scr=   0
t= 900s | ME: cr=  272 b=4( 9930hp) E/I/T/H=2/5/6/0 d=2 scr=1600 | OPP: cr=  585 b=4(10000hp) E/I/T/H=7/8/15/0 d=4 scr=2200
t=1026s | ME: cr=  787 b=0(    0hp) E/I/T/H=2/0/0/0 d=2 scr=2000 | OPP: cr=  422 b=4(10000hp) E/I/T/H=8/8/22/0 d=4 scr=2400
```

### `sonnet_high`

- **vs `carbon_med`** (seed=11519, map=urban_desert, size=192x192, swapped=true, dur=974s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("195s"), opp_fac=Some("210s"), my_scrap=2000 vs opp=2200, my_derr=3/11198cr vs opp=3/10754cr)
```text
t=  60s | ME: cr=  960 b=2( 4000hp) E/I/T/H=4/8/0/0 d=0 scr=   0 | OPP: cr= 1381 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 120s | ME: cr= 2664 b=2( 4000hp) E/I/T/H=6/7/0/0 d=2 scr=   0 | OPP: cr= 2320 b=2( 4000hp) E/I/T/H=3/6/0/0 d=1 scr=   0
t= 180s | ME: cr=  103 b=4( 5702hp) E/I/T/H=6/6/0/0 d=3 scr=   0 | OPP: cr= 4045 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  423 b=4(10000hp) E/I/T/H=6/11/8/0 d=3 scr=   0 | OPP: cr=  322 b=4(10000hp) E/I/T/H=4/8/7/0 d=3 scr=   0
t= 450s | ME: cr=  423 b=4(10000hp) E/I/T/H=6/11/20/0 d=3 scr=   0 | OPP: cr=  122 b=4(10000hp) E/I/T/H=5/8/19/0 d=3 scr=   0
t= 600s | ME: cr=  423 b=4(10000hp) E/I/T/H=6/11/32/0 d=3 scr=   0 | OPP: cr=  122 b=4(10000hp) E/I/T/H=6/8/30/0 d=3 scr=   0
t= 900s | ME: cr=   56 b=4( 9858hp) E/I/T/H=2/0/3/0 d=3 scr=1600 | OPP: cr=  247 b=4(10000hp) E/I/T/H=6/7/13/0 d=3 scr=1400
t= 974s | ME: cr=  542 b=0(    0hp) E/I/T/H=0/0/1/0 d=3 scr=2000 | OPP: cr=  312 b=4(10000hp) E/I/T/H=7/10/15/0 d=3 scr=2200
```

- **vs `carbon_med`** (seed=11547, map=farmland, size=256x256, swapped=false, dur=1010s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("172s"), opp_fac=Some("193s"), my_scrap=1200 vs opp=2400, my_derr=3/11290cr vs opp=4/11804cr)
```text
t=  60s | ME: cr=  760 b=2( 4000hp) E/I/T/H=6/8/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3020 b=2( 4000hp) E/I/T/H=6/8/0/0 d=3 scr=   0 | OPP: cr= 2897 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=  220 b=4( 8063hp) E/I/T/H=6/8/0/0 d=3 scr=   0 | OPP: cr= 2277 b=3( 5328hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  220 b=4(10000hp) E/I/T/H=6/11/7/0 d=3 scr=   0 | OPP: cr=  331 b=4(10000hp) E/I/T/H=6/8/7/0 d=3 scr=   0
t= 450s | ME: cr=  220 b=4(10000hp) E/I/T/H=6/11/19/0 d=3 scr=   0 | OPP: cr=  331 b=4(10000hp) E/I/T/H=6/8/19/0 d=3 scr=   0
t= 600s | ME: cr=  220 b=4(10000hp) E/I/T/H=6/11/31/0 d=3 scr=   0 | OPP: cr=  331 b=4(10000hp) E/I/T/H=6/8/31/0 d=3 scr=   0
t= 900s | ME: cr=  294 b=4(10000hp) E/I/T/H=4/3/3/0 d=2 scr=1200 | OPP: cr=  442 b=4(10000hp) E/I/T/H=8/10/15/0 d=4 scr=1800
t=1010s | ME: cr=  360 b=0(    0hp) E/I/T/H=1/0/0/0 d=2 scr=1200 | OPP: cr=  291 b=4(10000hp) E/I/T/H=7/9/23/0 d=4 scr=2400
```

### `neon_high`

- **vs `carbon_med`** (seed=11519, map=urban_desert, size=192x192, swapped=false, dur=1012s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("171s"), opp_fac=Some("174s"), my_scrap=3000 vs opp=3800, my_derr=3/11894cr vs opp=3/11786cr)
```text
t=  60s | ME: cr= 1389 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 1381 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 120s | ME: cr= 3517 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3164 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=  237 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  129 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  557 b=4(10000hp) E/I/T/H=4/10/10/0 d=3 scr=   0 | OPP: cr=  609 b=4(10000hp) E/I/T/H=4/8/10/0 d=3 scr=   0
t= 450s | ME: cr=  628 b=4(10000hp) E/I/T/H=5/6/13/0 d=3 scr=   0 | OPP: cr=  627 b=4(10000hp) E/I/T/H=5/9/13/0 d=3 scr=1200
t= 600s | ME: cr=  329 b=4(10000hp) E/I/T/H=1/4/7/0 d=3 scr= 800 | OPP: cr=  210 b=4(10000hp) E/I/T/H=6/7/8/0 d=3 scr=1400
t= 900s | ME: cr=  174 b=4(10000hp) E/I/T/H=2/4/6/0 d=3 scr=2400 | OPP: cr=  127 b=4(10000hp) E/I/T/H=6/7/19/0 d=3 scr=3200
t=1011s | ME: cr= 1182 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr=3000 | OPP: cr=  483 b=4(10000hp) E/I/T/H=5/7/20/0 d=3 scr=3800
```

- **vs `carbon_med`** (seed=11519, map=urban_desert, size=192x192, swapped=true, dur=676s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("171s"), opp_fac=Some("166s"), my_scrap=400 vs opp=3200, my_derr=3/7874cr vs opp=3/7774cr)
```text
t=  60s | ME: cr= 1389 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3517 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3417 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  237 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  537 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  557 b=4(10000hp) E/I/T/H=4/10/10/0 d=3 scr=   0 | OPP: cr=  217 b=4(10000hp) E/I/T/H=4/8/9/0 d=3 scr=   0
t= 450s | ME: cr=  653 b=4(10000hp) E/I/T/H=6/6/17/0 d=3 scr=   0 | OPP: cr=  264 b=4(10000hp) E/I/T/H=4/8/19/0 d=3 scr= 600
t= 600s | ME: cr=  307 b=3( 7227hp) E/I/T/H=2/4/0/0 d=3 scr= 400 | OPP: cr=  127 b=4(10000hp) E/I/T/H=5/8/12/0 d=3 scr=2000
t= 676s | ME: cr=  801 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr= 400 | OPP: cr=  210 b=4(10000hp) E/I/T/H=8/6/16/0 d=3 scr=3200
```

