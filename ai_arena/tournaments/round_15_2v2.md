# Competitive Model League — Round 15 (`mode=2v2`, `suite=round:16`)

## Standings (Anchored at `hof_r14_opus = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `carbon_med` | **1989.4** | 69.0% | 22-7-11 | 56.4 / 80.0 | 0 | 186.0s | 5150 cr | 4.7 / 16630 cr | 124.4 |
| **#2** | `opus_med` | **1939.1** | 61.0% | 13-4-23 | 28.3 / 80.0 | 0 | 184.8s | 5340 cr | 5.2 / 18127 cr | 131.4 |
| **#3** | `hof_r14_opus` | **1900.0** | 54.8% | 11-7-22 | 28.2 / 80.0 | 0 | 184.8s | 5440 cr | 4.4 / 17586 cr | 131.5 |
| **#4** | `hof_r12_carbon` | **1854.2** | 47.8% | 13-14-13 | 54.0 / 80.0 | 0 | 185.9s | 3435 cr | 4.4 / 15738 cr | 138.4 |
| **#5** | `neon_high` | **1766.7** | 33.8% | 1-13-26 | 57.9 / 80.0 | 0 | 192.6s | 3605 cr | 4.6 / 17396 cr | 164.6 |
| **#6** | `sonnet_high` | **1765.1** | 33.6% | 1-16-23 | 37.2 / 80.0 | 0 | 199.3s | 4485 cr | 3.8 / 17662 cr | 153.2 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `carbon_med` | `opus_med` | `hof_r14_opus` | `hof_r12_carbon` | `neon_high` | `sonnet_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `carbon_med` | — | 58.3% | 68.2% | 63.3% | 75.5% | 79.9% |
| `opus_med` | 41.7% | — | 56.8% | 76.6% | 56.1% | 73.8% |
| `hof_r14_opus` | 31.8% | 43.2% | — | 73.7% | 56.5% | 68.6% |
| `hof_r12_carbon` | 36.7% | 23.4% | 26.3% | — | 80.2% | 72.4% |
| `neon_high` | 24.5% | 43.9% | 43.5% | 19.8% | — | 37.4% |
| `sonnet_high` | 20.1% | 26.2% | 31.4% | 27.6% | 62.6% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `carbon_med`

- **vs `neon_high`** (seed=11683, map=urban_desert, size=320x320, swapped=false, dur=992s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("189s"), opp_fac=Some("204s"), my_scrap=4000 vs opp=5800, my_derr=5/13326cr vs opp=7/20774cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3156 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 2806 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 180s | ME: cr=  436 b=4( 7356hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 2409 b=3( 4360hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  239 b=4(10000hp) E/I/T/H=9/9/7/0 d=4 scr=   0 | OPP: cr=  282 b=4(10000hp) E/I/T/H=4/10/7/0 d=4 scr=   0
t= 450s | ME: cr=  165 b=4(10000hp) E/I/T/H=7/8/20/0 d=4 scr=1000 | OPP: cr=  413 b=4(10000hp) E/I/T/H=6/6/19/0 d=6 scr=   0
t= 600s | ME: cr=  275 b=4(10000hp) E/I/T/H=5/10/9/0 d=4 scr=2200 | OPP: cr=  266 b=4(10000hp) E/I/T/H=6/9/15/0 d=6 scr=1000
t= 900s | ME: cr=  347 b=4(10000hp) E/I/T/H=3/6/1/0 d=3 scr=3800 | OPP: cr=  454 b=4(10000hp) E/I/T/H=4/8/16/0 d=7 scr=3600
t= 991s | ME: cr=  897 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr=4000 | OPP: cr=  591 b=4(10000hp) E/I/T/H=6/12/23/0 d=7 scr=5800
```

- **vs `opus_med`** (seed=11603, map=urban_desert, size=256x256, swapped=false, dur=906s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("187s"), opp_fac=Some("176s"), my_scrap=200 vs opp=2800, my_derr=4/13752cr vs opp=5/14278cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1384 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 120s | ME: cr= 3178 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3490 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr= 1302 b=4( 8414hp) E/I/T/H=4/6/0/0 d=4 scr=   0 | OPP: cr=  185 b=4(10000hp) E/I/T/H=4/9/0/0 d=4 scr=   0
t= 300s | ME: cr=  402 b=4(10000hp) E/I/T/H=5/10/11/0 d=4 scr=   0 | OPP: cr=  785 b=4(10000hp) E/I/T/H=6/16/10/0 d=4 scr=   0
t= 450s | ME: cr=  102 b=4(10000hp) E/I/T/H=6/10/24/0 d=4 scr=   0 | OPP: cr=  585 b=4(10000hp) E/I/T/H=6/16/24/0 d=4 scr=   0
t= 600s | ME: cr=  702 b=4(10000hp) E/I/T/H=6/10/38/0 d=4 scr=   0 | OPP: cr= 1185 b=4(10000hp) E/I/T/H=6/16/36/0 d=4 scr=   0
t= 900s | ME: cr=  450 b=1( 3000hp) E/I/T/H=0/0/0/0 d=3 scr= 200 | OPP: cr= 2721 b=4(10000hp) E/I/T/H=8/14/22/0 d=5 scr=2800
t= 906s | ME: cr=  619 b=0(    0hp) E/I/T/H=1/0/0/0 d=3 scr= 200 | OPP: cr= 2532 b=4(10000hp) E/I/T/H=8/14/23/0 d=5 scr=2800
```

### `opus_med`

- **vs `carbon_med`** (seed=11619, map=farmland, size=192x192, swapped=false, dur=1098s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("173s"), opp_fac=Some("190s"), my_scrap=1200 vs opp=6200, my_derr=2/8620cr vs opp=2/8592cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2939 b=2( 4000hp) E/I/T/H=4/7/0/0 d=2 scr=   0 | OPP: cr= 3013 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr= 2419 b=3( 7000hp) E/I/T/H=4/7/0/0 d=2 scr=   0 | OPP: cr=  293 b=4( 6651hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  659 b=4(10000hp) E/I/T/H=6/16/5/0 d=2 scr=   0 | OPP: cr=  293 b=4(10000hp) E/I/T/H=4/8/7/0 d=2 scr=   0
t= 450s | ME: cr=   59 b=4(10000hp) E/I/T/H=6/16/15/0 d=2 scr=   0 | OPP: cr=  493 b=4(10000hp) E/I/T/H=4/8/18/0 d=2 scr=   0
t= 600s | ME: cr=  259 b=4(10000hp) E/I/T/H=6/16/25/0 d=2 scr=   0 | OPP: cr=  493 b=4(10000hp) E/I/T/H=6/8/28/0 d=2 scr=   0
t= 900s | ME: cr=  882 b=4(10000hp) E/I/T/H=7/16/7/0 d=2 scr=1000 | OPP: cr=  506 b=4(10000hp) E/I/T/H=8/8/17/0 d=2 scr=2800
t=1097s | ME: cr=  697 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1200 | OPP: cr=  373 b=4(10000hp) E/I/T/H=7/11/22/0 d=2 scr=6200
```

- **vs `carbon_med`** (seed=11619, map=farmland, size=192x192, swapped=true, dur=1448s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("190s"), opp_fac=Some("194s"), my_scrap=3400 vs opp=6600, my_derr=2/11464cr vs opp=2/11316cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3156 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3010 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=  436 b=4( 7555hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr=  290 b=4( 6580hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  396 b=4(10000hp) E/I/T/H=6/16/6/0 d=2 scr=   0 | OPP: cr=  290 b=4(10000hp) E/I/T/H=4/8/6/0 d=2 scr=   0
t= 450s | ME: cr=  596 b=4(10000hp) E/I/T/H=6/16/16/0 d=2 scr=   0 | OPP: cr=  490 b=4(10000hp) E/I/T/H=4/8/18/0 d=2 scr=   0
t= 600s | ME: cr=  796 b=4(10000hp) E/I/T/H=6/16/26/0 d=2 scr=   0 | OPP: cr=  490 b=4(10000hp) E/I/T/H=6/8/28/0 d=2 scr=   0
t= 900s | ME: cr=  326 b=4(10000hp) E/I/T/H=2/16/7/0 d=2 scr= 400 | OPP: cr=  333 b=4(10000hp) E/I/T/H=6/9/22/0 d=2 scr=2600
t=1448s | ME: cr=  919 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=3400 | OPP: cr=  620 b=4(10000hp) E/I/T/H=8/8/30/0 d=2 scr=6600
```

### `hof_r14_opus`

- **vs `carbon_med`** (seed=11603, map=urban_desert, size=256x256, swapped=false, dur=1274s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("176s"), opp_fac=Some("187s"), my_scrap=3800 vs opp=5200, my_derr=4/19488cr vs opp=6/20536cr)
```text
t=  60s | ME: cr= 1384 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3490 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3178 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=  185 b=4(10000hp) E/I/T/H=4/9/0/0 d=4 scr=   0 | OPP: cr= 1302 b=4( 8414hp) E/I/T/H=4/6/0/0 d=4 scr=   0
t= 300s | ME: cr=  785 b=4(10000hp) E/I/T/H=6/16/10/0 d=4 scr=   0 | OPP: cr=  402 b=4(10000hp) E/I/T/H=5/10/11/0 d=4 scr=   0
t= 450s | ME: cr=  585 b=4(10000hp) E/I/T/H=6/16/24/0 d=4 scr=   0 | OPP: cr=  102 b=4(10000hp) E/I/T/H=6/10/24/0 d=4 scr=   0
t= 600s | ME: cr= 1185 b=4(10000hp) E/I/T/H=6/16/36/0 d=4 scr=   0 | OPP: cr=  702 b=4(10000hp) E/I/T/H=6/10/38/0 d=4 scr=   0
t= 900s | ME: cr=  434 b=6(16000hp) E/I/T/H=3/18/18/0 d=4 scr=1600 | OPP: cr=  701 b=4(10000hp) E/I/T/H=6/8/32/0 d=4 scr=1000
t=1273s | ME: cr=  455 b=0(    0hp) E/I/T/H=0/2/1/0 d=2 scr=3800 | OPP: cr=  652 b=4(10000hp) E/I/T/H=6/8/37/0 d=6 scr=5200
```

- **vs `carbon_med`** (seed=11619, map=farmland, size=192x192, swapped=false, dur=1098s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("173s"), opp_fac=Some("190s"), my_scrap=1200 vs opp=6200, my_derr=2/8620cr vs opp=2/8592cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2939 b=2( 4000hp) E/I/T/H=4/7/0/0 d=2 scr=   0 | OPP: cr= 3013 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr= 2419 b=3( 7000hp) E/I/T/H=4/7/0/0 d=2 scr=   0 | OPP: cr=  293 b=4( 6651hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  659 b=4(10000hp) E/I/T/H=6/16/5/0 d=2 scr=   0 | OPP: cr=  293 b=4(10000hp) E/I/T/H=4/8/7/0 d=2 scr=   0
t= 450s | ME: cr=   59 b=4(10000hp) E/I/T/H=6/16/15/0 d=2 scr=   0 | OPP: cr=  493 b=4(10000hp) E/I/T/H=4/8/18/0 d=2 scr=   0
t= 600s | ME: cr=  259 b=4(10000hp) E/I/T/H=6/16/25/0 d=2 scr=   0 | OPP: cr=  493 b=4(10000hp) E/I/T/H=6/8/28/0 d=2 scr=   0
t= 900s | ME: cr=  882 b=4(10000hp) E/I/T/H=7/16/7/0 d=2 scr=1000 | OPP: cr=  506 b=4(10000hp) E/I/T/H=8/8/17/0 d=2 scr=2800
t=1097s | ME: cr=  697 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1200 | OPP: cr=  373 b=4(10000hp) E/I/T/H=7/11/22/0 d=2 scr=6200
```

### `hof_r12_carbon`

- **vs `carbon_med`** (seed=11603, map=urban_desert, size=256x256, swapped=false, dur=1042s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("175s"), opp_fac=Some("196s"), my_scrap=1800 vs opp=5800, my_derr=5/15934cr vs opp=7/15786cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3157 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 2591 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 180s | ME: cr=  701 b=4( 8780hp) E/I/T/H=4/7/0/0 d=4 scr=   0 | OPP: cr= 2197 b=3( 5011hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  281 b=4(10000hp) E/I/T/H=5/10/10/0 d=4 scr=   0 | OPP: cr=  552 b=4(10000hp) E/I/T/H=7/9/8/0 d=4 scr=   0
t= 450s | ME: cr=  308 b=4(10000hp) E/I/T/H=6/16/24/0 d=4 scr=   0 | OPP: cr=  744 b=4(10000hp) E/I/T/H=8/9/21/0 d=4 scr=   0
t= 600s | ME: cr=  428 b=4(10000hp) E/I/T/H=6/9/36/0 d=4 scr=   0 | OPP: cr=  368 b=4(10000hp) E/I/T/H=8/6/33/0 d=4 scr=   0
t= 900s | ME: cr=  523 b=4(10000hp) E/I/T/H=5/7/2/0 d=4 scr=1600 | OPP: cr=  386 b=4(10000hp) E/I/T/H=8/7/15/0 d=4 scr=3400
t=1042s | ME: cr=  504 b=0(    0hp) E/I/T/H=1/0/1/0 d=2 scr=1800 | OPP: cr=  987 b=4(10000hp) E/I/T/H=9/11/26/0 d=6 scr=5800
```

- **vs `carbon_med`** (seed=11619, map=farmland, size=192x192, swapped=true, dur=988s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("191s"), opp_fac=Some("181s"), my_scrap=1600 vs opp=3600, my_derr=2/7680cr vs opp=2/7640cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3051 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 2912 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=  331 b=4( 7179hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 2392 b=3( 6930hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  171 b=4(10000hp) E/I/T/H=4/10/6/0 d=2 scr=   0 | OPP: cr=  592 b=4(10000hp) E/I/T/H=4/8/7/0 d=2 scr=   0
t= 450s | ME: cr=  611 b=4(10000hp) E/I/T/H=4/16/16/0 d=2 scr=   0 | OPP: cr=  392 b=4(10000hp) E/I/T/H=4/8/17/0 d=2 scr=   0
t= 600s | ME: cr=  611 b=4(10000hp) E/I/T/H=6/16/26/0 d=2 scr=   0 | OPP: cr=  392 b=4(10000hp) E/I/T/H=6/8/27/0 d=2 scr=   0
t= 900s | ME: cr=  134 b=4(10000hp) E/I/T/H=0/4/2/0 d=2 scr=1400 | OPP: cr=  746 b=4(10000hp) E/I/T/H=9/9/19/0 d=2 scr=2000
t= 988s | ME: cr=  650 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1600 | OPP: cr=  558 b=4(10000hp) E/I/T/H=10/8/27/0 d=2 scr=3600
```

### `neon_high`

- **vs `carbon_med`** (seed=11603, map=urban_desert, size=256x256, swapped=false, dur=1082s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("178s"), opp_fac=Some("174s"), my_scrap=1400 vs opp=6000, my_derr=5/15802cr vs opp=6/17664cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3041 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3479 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  722 b=4( 9917hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  465 b=4( 9483hp) E/I/T/H=4/6/0/0 d=4 scr=   0
t= 300s | ME: cr=  252 b=4(10000hp) E/I/T/H=4/9/10/0 d=3 scr=   0 | OPP: cr=  377 b=4(10000hp) E/I/T/H=5/10/12/0 d=5 scr=   0
t= 450s | ME: cr=  491 b=4(10000hp) E/I/T/H=5/6/17/0 d=4 scr=   0 | OPP: cr=  416 b=4(10000hp) E/I/T/H=8/8/22/0 d=4 scr= 600
t= 600s | ME: cr=  507 b=4(10000hp) E/I/T/H=6/5/13/0 d=4 scr=1000 | OPP: cr=  475 b=4(10000hp) E/I/T/H=7/6/11/0 d=4 scr= 800
t= 900s | ME: cr=  300 b=4(10000hp) E/I/T/H=2/8/4/0 d=4 scr=1000 | OPP: cr=  572 b=4(10000hp) E/I/T/H=10/8/17/0 d=4 scr=4400
t=1082s | ME: cr=  673 b=0(    0hp) E/I/T/H=1/0/1/0 d=3 scr=1400 | OPP: cr=  238 b=4(10000hp) E/I/T/H=7/7/27/0 d=5 scr=6000
```

- **vs `carbon_med`** (seed=11603, map=urban_desert, size=256x256, swapped=true, dur=1186s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("179s"), opp_fac=Some("170s"), my_scrap=3000 vs opp=6800, my_derr=4/17280cr vs opp=5/18734cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3063 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3177 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=  786 b=4( 9504hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  428 b=4( 9007hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  191 b=4(10000hp) E/I/T/H=4/8/10/0 d=4 scr=   0 | OPP: cr=  527 b=4(10000hp) E/I/T/H=6/8/10/0 d=4 scr=   0
t= 450s | ME: cr=   81 b=4(10000hp) E/I/T/H=4/7/14/0 d=4 scr=   0 | OPP: cr=  185 b=4(10000hp) E/I/T/H=6/8/14/0 d=4 scr=   0
t= 600s | ME: cr=  242 b=4(10000hp) E/I/T/H=1/7/13/0 d=4 scr= 600 | OPP: cr=  426 b=4(10000hp) E/I/T/H=7/8/15/0 d=4 scr=1200
t= 900s | ME: cr=  245 b=4(10000hp) E/I/T/H=4/5/10/0 d=4 scr=2000 | OPP: cr=  609 b=4(10000hp) E/I/T/H=9/7/16/0 d=4 scr=4000
t=1186s | ME: cr= 1042 b=0(    0hp) E/I/T/H=1/0/1/0 d=3 scr=3000 | OPP: cr=  129 b=4(10000hp) E/I/T/H=9/7/20/0 d=5 scr=6800
```

### `sonnet_high`

- **vs `carbon_med`** (seed=11603, map=urban_desert, size=256x256, swapped=false, dur=1088s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("189s"), opp_fac=Some("189s"), my_scrap=1600 vs opp=6200, my_derr=4/16640cr vs opp=4/15288cr)
```text
t=  60s | ME: cr=  920 b=2( 4000hp) E/I/T/H=6/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2926 b=2( 4000hp) E/I/T/H=6/6/0/0 d=2 scr=   0 | OPP: cr= 2702 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 180s | ME: cr=   67 b=4( 7735hp) E/I/T/H=6/14/0/0 d=4 scr=   0 | OPP: cr= 2281 b=3( 5927hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  227 b=4(10000hp) E/I/T/H=6/15/8/0 d=4 scr=   0 | OPP: cr=  130 b=4(10000hp) E/I/T/H=8/8/6/0 d=4 scr=   0
t= 450s | ME: cr=   27 b=4(10000hp) E/I/T/H=6/15/22/0 d=4 scr=   0 | OPP: cr=  730 b=4(10000hp) E/I/T/H=8/8/20/0 d=4 scr=   0
t= 600s | ME: cr=  627 b=4(10000hp) E/I/T/H=6/15/36/0 d=4 scr=   0 | OPP: cr=  530 b=4(10000hp) E/I/T/H=8/8/34/0 d=4 scr=   0
t= 900s | ME: cr=  467 b=4(10000hp) E/I/T/H=4/6/27/0 d=4 scr= 400 | OPP: cr=  758 b=4(10000hp) E/I/T/H=9/12/28/0 d=4 scr=3800
t=1088s | ME: cr=  855 b=0(    0hp) E/I/T/H=0/0/2/0 d=4 scr=1600 | OPP: cr=  909 b=4(10000hp) E/I/T/H=9/9/28/0 d=4 scr=6200
```

- **vs `carbon_med`** (seed=11619, map=farmland, size=192x192, swapped=true, dur=1121s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("209s"), opp_fac=Some("204s"), my_scrap=200 vs opp=2600, my_derr=2/8620cr vs opp=2/8584cr)
```text
t=  60s | ME: cr=  920 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1020 b=2( 4000hp) E/I/T/H=3/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2408 b=2( 4000hp) E/I/T/H=6/5/0/0 d=1 scr=   0 | OPP: cr= 2528 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 180s | ME: cr= 4254 b=2( 4000hp) E/I/T/H=6/6/0/0 d=2 scr=   0 | OPP: cr= 4379 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  574 b=4(10000hp) E/I/T/H=6/6/2/0 d=2 scr=   0 | OPP: cr=  699 b=4(10000hp) E/I/T/H=4/8/6/0 d=2 scr=   0
t= 450s | ME: cr=  534 b=4(10000hp) E/I/T/H=6/4/4/0 d=2 scr=   0 | OPP: cr=  659 b=4(10000hp) E/I/T/H=4/8/16/0 d=2 scr=   0
t= 600s | ME: cr=  654 b=4(10000hp) E/I/T/H=6/6/6/0 d=2 scr=   0 | OPP: cr=  679 b=4(10000hp) E/I/T/H=6/8/25/0 d=2 scr=   0
t= 900s | ME: cr=  334 b=4(10000hp) E/I/T/H=6/7/26/0 d=2 scr=   0 | OPP: cr=  258 b=4(10000hp) E/I/T/H=6/8/45/0 d=2 scr=   0
t=1120s | ME: cr=  694 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr= 200 | OPP: cr=  684 b=4(10000hp) E/I/T/H=10/10/38/0 d=2 scr=2600
```

