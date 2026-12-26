# Competitive Model League — Round 17 (`mode=2v2`, `suite=round:18`)

## Standings (Anchored at `hof_r16_opus = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `hof_boss` | **2013.7** | 71.7% | 22-2-24 | 31.5 / 80.0 | 0 | 159.1s | 4638 cr | 4.5 / 15844 cr | 112.9 |
| **#2** | `opus_med` | **1992.0** | 68.4% | 22-3-23 | 29.9 / 80.0 | 0 | 174.7s | 4783 cr | 4.3 / 16554 cr | 123.2 |
| **#3** | `hof_r16_opus` | **1900.0** | 55.2% | 14-8-26 | 31.0 / 80.0 | 0 | 174.7s | 4983 cr | 4.2 / 16404 cr | 126.8 |
| **#4** | `carbon_med` | **1890.5** | 53.5% | 16-12-20 | 57.0 / 80.0 | 0 | 174.2s | 4179 cr | 4.8 / 16014 cr | 140.6 |
| **#5** | `sonnet_high` | **1859.5** | 48.8% | 12-17-19 | 38.9 / 80.0 | 0 | 180.9s | 2383 cr | 3.7 / 16089 cr | 118.7 |
| **#6** | `hof_r12_carbon` | **1722.4** | 29.4% | 8-25-15 | 52.6 / 80.0 | 0 | 179.9s | 2908 cr | 4.2 / 13682 cr | 137.6 |
| **#7** | `neon_high` | **1673.6** | 23.0% | 7-34-7 | 60.2 / 80.0 | 0 | 175.8s | 2158 cr | 4.1 / 12048 cr | 133.9 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `hof_boss` | `opus_med` | `hof_r16_opus` | `carbon_med` | `sonnet_high` | `hof_r12_carbon` | `neon_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_boss` | — | 55.4% | 60.6% | 55.0% | 64.5% | 94.8% | 100.0% |
| `opus_med` | 44.6% | — | 61.4% | 56.6% | 79.7% | 87.7% | 80.6% |
| `hof_r16_opus` | 39.4% | 38.6% | — | 34.9% | 60.1% | 66.1% | 92.0% |
| `carbon_med` | 45.0% | 43.4% | 65.1% | — | 30.5% | 69.4% | 67.5% |
| `sonnet_high` | 35.5% | 20.3% | 39.9% | 69.5% | — | 77.6% | 50.0% |
| `hof_r12_carbon` | 5.2% | 12.3% | 33.9% | 30.6% | 22.4% | — | 71.8% |
| `neon_high` | 0.0% | 19.4% | 8.0% | 32.5% | 50.0% | 28.2% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `hof_boss`

- **vs `carbon_med`** (seed=11847, map=farmland, size=256x256, swapped=false, dur=1182s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("154s"), opp_fac=Some("173s"), my_scrap=2200 vs opp=5800, my_derr=3/13594cr vs opp=4/14336cr)
```text
t=  60s | ME: cr= 1360 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3843 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3455 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  203 b=4(10000hp) E/I/T/H=5/11/2/0 d=3 scr=   0 | OPP: cr=  175 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  443 b=4(10000hp) E/I/T/H=6/12/11/0 d=3 scr=   0 | OPP: cr=  655 b=4(10000hp) E/I/T/H=4/8/10/0 d=3 scr=   0
t= 450s | ME: cr=  243 b=4(10000hp) E/I/T/H=6/10/24/0 d=3 scr=   0 | OPP: cr=  135 b=4(10000hp) E/I/T/H=6/12/20/0 d=3 scr=   0
t= 600s | ME: cr= 1243 b=4(10000hp) E/I/T/H=6/9/35/0 d=3 scr=   0 | OPP: cr=  615 b=4(10000hp) E/I/T/H=6/16/32/0 d=3 scr=   0
t= 900s | ME: cr=  376 b=4(10000hp) E/I/T/H=4/12/22/0 d=3 scr= 600 | OPP: cr=  347 b=4(10000hp) E/I/T/H=8/13/35/0 d=3 scr=1400
t=1182s | ME: cr=  459 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=2200 | OPP: cr=  986 b=4(10000hp) E/I/T/H=11/18/42/0 d=4 scr=5800
```

- **vs `sonnet_high`** (seed=11819, map=urban_desert, size=192x192, swapped=false, dur=1051s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("178s"), opp_fac=Some("190s"), my_scrap=1000 vs opp=3400, my_derr=3/8602cr vs opp=5/16250cr)
```text
t=  60s | ME: cr= 1360 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr=  920 b=2( 4000hp) E/I/T/H=6/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3382 b=2( 4000hp) E/I/T/H=4/8/0/0 d=2 scr=   0 | OPP: cr= 2617 b=2( 4000hp) E/I/T/H=8/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  195 b=4( 7432hp) E/I/T/H=3/9/0/0 d=2 scr=   0 | OPP: cr=  321 b=4( 7614hp) E/I/T/H=8/8/0/0 d=4 scr=   0
t= 300s | ME: cr=  309 b=4(10000hp) E/I/T/H=4/11/7/0 d=2 scr=   0 | OPP: cr=  627 b=4(10000hp) E/I/T/H=8/7/8/0 d=4 scr=   0
t= 450s | ME: cr=  571 b=4(10000hp) E/I/T/H=1/9/4/0 d=2 scr= 600 | OPP: cr=  705 b=4(10000hp) E/I/T/H=5/6/10/0 d=4 scr=1200
t= 600s | ME: cr=  145 b=4(10000hp) E/I/T/H=2/4/3/0 d=2 scr=1000 | OPP: cr=  469 b=4(10000hp) E/I/T/H=4/6/16/0 d=4 scr=3000
t= 900s | ME: cr=  337 b=4( 9887hp) E/I/T/H=1/7/2/0 d=2 scr=1000 | OPP: cr=  208 b=4(10000hp) E/I/T/H=4/6/38/0 d=4 scr=3400
t=1050s | ME: cr=  496 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1000 | OPP: cr=  602 b=4(10000hp) E/I/T/H=4/6/47/0 d=4 scr=3400
```

### `opus_med`

- **vs `neon_high`** (seed=11803, map=alpine_village, size=256x256, swapped=false, dur=1164s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("163s"), opp_fac=Some("159s"), my_scrap=1600 vs opp=6200, my_derr=4/13744cr vs opp=4/14192cr)
```text
t=  60s | ME: cr= 1372 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3574 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3431 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  134 b=4(10000hp) E/I/T/H=4/7/0/0 d=3 scr=   0 | OPP: cr=  551 b=4(10000hp) E/I/T/H=4/6/1/0 d=3 scr=   0
t= 300s | ME: cr=  334 b=4(10000hp) E/I/T/H=6/19/8/0 d=3 scr=   0 | OPP: cr=  645 b=4(10000hp) E/I/T/H=4/6/10/0 d=3 scr=   0
t= 450s | ME: cr=  334 b=4(10000hp) E/I/T/H=6/14/19/0 d=3 scr=   0 | OPP: cr=  551 b=4(10000hp) E/I/T/H=4/6/22/0 d=3 scr=   0
t= 600s | ME: cr=  955 b=4(10000hp) E/I/T/H=8/8/23/0 d=3 scr= 800 | OPP: cr=  683 b=4(10000hp) E/I/T/H=6/6/18/0 d=3 scr=   0
t= 900s | ME: cr=  608 b=4(10000hp) E/I/T/H=1/11/4/0 d=3 scr= 800 | OPP: cr=  445 b=4(10000hp) E/I/T/H=4/6/18/0 d=3 scr=2400
t=1164s | ME: cr= 1556 b=0(    0hp) E/I/T/H=1/0/1/0 d=3 scr=1600 | OPP: cr=  410 b=4(10000hp) E/I/T/H=6/6/32/0 d=3 scr=6200
```

- **vs `carbon_med`** (seed=11803, map=alpine_village, size=256x256, swapped=false, dur=1421s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("163s"), opp_fac=Some("168s"), my_scrap=2200 vs opp=6600, my_derr=3/16874cr vs opp=3/16866cr)
```text
t=  60s | ME: cr= 1372 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3574 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3566 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  134 b=4(10000hp) E/I/T/H=4/7/0/0 d=3 scr=   0 | OPP: cr=  586 b=4( 9444hp) E/I/T/H=4/6/1/0 d=3 scr=   0
t= 300s | ME: cr=  414 b=4(10000hp) E/I/T/H=6/20/8/0 d=3 scr=   0 | OPP: cr=  186 b=4(10000hp) E/I/T/H=4/8/9/0 d=3 scr=   0
t= 450s | ME: cr=  414 b=4(10000hp) E/I/T/H=6/20/20/0 d=3 scr=   0 | OPP: cr=  586 b=4(10000hp) E/I/T/H=4/14/21/0 d=3 scr=   0
t= 600s | ME: cr=  414 b=4(10000hp) E/I/T/H=6/15/32/0 d=3 scr=   0 | OPP: cr=  405 b=4(10000hp) E/I/T/H=6/16/31/0 d=3 scr=   0
t= 900s | ME: cr= 1459 b=4(10000hp) E/I/T/H=8/10/25/0 d=3 scr=   0 | OPP: cr=  206 b=4(10000hp) E/I/T/H=8/8/38/0 d=3 scr=   0
t=1421s | ME: cr= 1276 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr=2200 | OPP: cr=  437 b=4(10000hp) E/I/T/H=7/16/27/0 d=3 scr=6600
```

### `hof_r16_opus`

- **vs `carbon_med`** (seed=11819, map=urban_desert, size=192x192, swapped=true, dur=1042s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("190s"), opp_fac=Some("179s"), my_scrap=2400 vs opp=5600, my_derr=6/13928cr vs opp=7/11762cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3135 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 2953 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=  218 b=4( 6907hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  602 b=4( 8473hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=   39 b=4(10000hp) E/I/T/H=6/11/8/0 d=4 scr=   0 | OPP: cr=  171 b=4(10000hp) E/I/T/H=6/8/7/0 d=2 scr=   0
t= 450s | ME: cr=  516 b=4(10000hp) E/I/T/H=4/12/15/0 d=3 scr=   0 | OPP: cr=  113 b=4(10000hp) E/I/T/H=4/13/17/0 d=3 scr= 600
t= 600s | ME: cr=  361 b=4(10000hp) E/I/T/H=5/11/22/0 d=3 scr= 200 | OPP: cr=  456 b=4(10000hp) E/I/T/H=4/13/24/0 d=3 scr= 800
t= 900s | ME: cr=  108 b=4(10000hp) E/I/T/H=1/7/5/0 d=4 scr=2400 | OPP: cr=  573 b=4(10000hp) E/I/T/H=5/13/18/0 d=2 scr=4800
t=1042s | ME: cr=  654 b=0(    0hp) E/I/T/H=1/0/0/0 d=2 scr=2400 | OPP: cr=  658 b=4(10000hp) E/I/T/H=6/15/25/0 d=4 scr=5600
```

- **vs `carbon_med`** (seed=11847, map=farmland, size=256x256, swapped=true, dur=908s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("175s"), opp_fac=Some("177s"), my_scrap=1400 vs opp=3200, my_derr=3/10178cr vs opp=4/11132cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3459 b=2( 4000hp) E/I/T/H=4/4/0/0 d=3 scr=   0 | OPP: cr= 3238 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=   19 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  358 b=4( 9580hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  779 b=4(10000hp) E/I/T/H=6/12/8/0 d=3 scr=   0 | OPP: cr=  358 b=4(10000hp) E/I/T/H=4/8/8/0 d=3 scr=   0
t= 450s | ME: cr=  779 b=4(10000hp) E/I/T/H=6/10/20/0 d=3 scr=   0 | OPP: cr=  338 b=4(10000hp) E/I/T/H=5/11/19/0 d=3 scr=   0
t= 600s | ME: cr=   39 b=4(10000hp) E/I/T/H=2/7/22/0 d=3 scr= 400 | OPP: cr=  418 b=4(10000hp) E/I/T/H=8/15/22/0 d=3 scr= 800
t= 900s | ME: cr=  483 b=1( 2442hp) E/I/T/H=1/0/0/0 d=2 scr=1400 | OPP: cr=  176 b=4(10000hp) E/I/T/H=8/17/29/0 d=4 scr=3200
t= 908s | ME: cr=  691 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1400 | OPP: cr=  465 b=4(10000hp) E/I/T/H=8/17/30/0 d=4 scr=3200
```

### `carbon_med`

- **vs `neon_high`** (seed=11803, map=alpine_village, size=256x256, swapped=false, dur=1178s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("176s"), opp_fac=Some("159s"), my_scrap=1200 vs opp=5200, my_derr=3/13402cr vs opp=6/14952cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3432 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3431 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  152 b=4( 9751hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  551 b=4(10000hp) E/I/T/H=4/6/1/0 d=3 scr=   0
t= 300s | ME: cr=  632 b=4(10000hp) E/I/T/H=4/8/10/0 d=3 scr=   0 | OPP: cr=  391 b=4(10000hp) E/I/T/H=4/6/10/0 d=3 scr=   0
t= 450s | ME: cr=  312 b=4(10000hp) E/I/T/H=4/12/19/0 d=3 scr=   0 | OPP: cr=  389 b=4(10000hp) E/I/T/H=4/6/21/0 d=3 scr=   0
t= 600s | ME: cr=  658 b=4(10000hp) E/I/T/H=4/8/19/0 d=3 scr= 600 | OPP: cr=  525 b=4(10000hp) E/I/T/H=6/7/20/0 d=3 scr= 600
t= 900s | ME: cr=  429 b=4(10000hp) E/I/T/H=4/10/11/0 d=3 scr=1200 | OPP: cr=  276 b=4(10000hp) E/I/T/H=6/7/20/0 d=3 scr=3000
t=1177s | ME: cr=  442 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr=1200 | OPP: cr=  220 b=4(10000hp) E/I/T/H=6/8/33/0 d=6 scr=5200
```

- **vs `neon_high`** (seed=11847, map=farmland, size=256x256, swapped=true, dur=776s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("174s"), opp_fac=Some("168s"), my_scrap=600 vs opp=3800, my_derr=3/8962cr vs opp=3/8898cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3404 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3339 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  124 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  459 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  604 b=4(10000hp) E/I/T/H=4/8/10/0 d=3 scr=   0 | OPP: cr=  299 b=4(10000hp) E/I/T/H=4/6/10/0 d=3 scr=   0
t= 450s | ME: cr=  562 b=4(10000hp) E/I/T/H=5/8/20/0 d=3 scr=   0 | OPP: cr=  273 b=4(10000hp) E/I/T/H=4/6/22/0 d=3 scr=   0
t= 600s | ME: cr=  398 b=4(10000hp) E/I/T/H=4/7/9/0 d=3 scr= 200 | OPP: cr=  366 b=4(10000hp) E/I/T/H=6/8/26/0 d=3 scr=1000
t= 776s | ME: cr=  714 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr= 600 | OPP: cr=  263 b=4(10000hp) E/I/T/H=6/10/23/0 d=3 scr=3800
```

### `sonnet_high`

- **vs `neon_high`** (seed=11803, map=alpine_village, size=256x256, swapped=false, dur=1152s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("182s"), opp_fac=Some("167s"), my_scrap=1600 vs opp=4800, my_derr=4/13556cr vs opp=5/14274cr)
```text
t=  60s | ME: cr=  920 b=2( 4000hp) E/I/T/H=6/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3306 b=2( 4000hp) E/I/T/H=6/6/0/0 d=3 scr=   0 | OPP: cr= 3433 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  186 b=4( 9533hp) E/I/T/H=6/10/0/0 d=3 scr=   0 | OPP: cr=  553 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=   26 b=4(10000hp) E/I/T/H=6/7/8/0 d=3 scr=   0 | OPP: cr=  547 b=4(10000hp) E/I/T/H=4/5/9/0 d=3 scr=   0
t= 450s | ME: cr=  356 b=4(10000hp) E/I/T/H=4/8/5/0 d=3 scr= 400 | OPP: cr=  310 b=4(10000hp) E/I/T/H=4/6/12/0 d=3 scr= 800
t= 600s | ME: cr=  609 b=4(10000hp) E/I/T/H=4/7/8/0 d=3 scr= 400 | OPP: cr=  138 b=4(10000hp) E/I/T/H=6/5/22/0 d=3 scr=2400
t= 900s | ME: cr=  326 b=4( 9858hp) E/I/T/H=4/3/2/0 d=3 scr=1400 | OPP: cr=  362 b=4(10000hp) E/I/T/H=6/6/19/0 d=3 scr=2800
t=1152s | ME: cr= 1379 b=0(    0hp) E/I/T/H=2/0/0/0 d=2 scr=1600 | OPP: cr=  419 b=4(10000hp) E/I/T/H=5/7/27/0 d=4 scr=4800
```

- **vs `neon_high`** (seed=11803, map=alpine_village, size=256x256, swapped=true, dur=944s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("182s"), opp_fac=Some("160s"), my_scrap=800 vs opp=4600, my_derr=3/11074cr vs opp=4/11272cr)
```text
t=  60s | ME: cr=  920 b=2( 4000hp) E/I/T/H=6/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3309 b=2( 4000hp) E/I/T/H=6/6/0/0 d=3 scr=   0 | OPP: cr= 3435 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  270 b=4( 9549hp) E/I/T/H=6/10/0/0 d=3 scr=   0 | OPP: cr=  395 b=4( 9974hp) E/I/T/H=4/5/0/0 d=3 scr=   0
t= 300s | ME: cr=  109 b=4(10000hp) E/I/T/H=6/9/8/0 d=3 scr=   0 | OPP: cr=  472 b=4(10000hp) E/I/T/H=4/6/10/0 d=3 scr=   0
t= 450s | ME: cr=  445 b=4(10000hp) E/I/T/H=3/3/8/0 d=3 scr=   0 | OPP: cr=  128 b=4(10000hp) E/I/T/H=3/6/15/0 d=3 scr=1200
t= 600s | ME: cr=  639 b=4(10000hp) E/I/T/H=3/5/7/0 d=3 scr=   0 | OPP: cr=  514 b=4(10000hp) E/I/T/H=5/6/21/0 d=3 scr=1800
t= 900s | ME: cr=  207 b=3( 7943hp) E/I/T/H=3/0/2/0 d=3 scr= 800 | OPP: cr=  220 b=4(10000hp) E/I/T/H=6/6/25/0 d=3 scr=4000
t= 944s | ME: cr=  774 b=0(    0hp) E/I/T/H=1/0/0/0 d=2 scr= 800 | OPP: cr=  301 b=4(10000hp) E/I/T/H=6/6/29/0 d=4 scr=4600
```

### `hof_r12_carbon`

- **vs `neon_high`** (seed=11847, map=farmland, size=256x256, swapped=true, dur=1358s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("178s"), opp_fac=Some("168s"), my_scrap=4800 vs opp=5000, my_derr=3/14618cr vs opp=4/17348cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3084 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3339 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  332 b=4( 9669hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  459 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  252 b=4(10000hp) E/I/T/H=4/10/8/0 d=3 scr=   0 | OPP: cr=  299 b=4(10000hp) E/I/T/H=4/6/10/0 d=3 scr=   0
t= 450s | ME: cr=  132 b=4(10000hp) E/I/T/H=3/4/8/0 d=3 scr=   0 | OPP: cr=  380 b=4(10000hp) E/I/T/H=5/4/14/0 d=3 scr=   0
t= 600s | ME: cr=  472 b=4(10000hp) E/I/T/H=4/10/9/0 d=3 scr= 400 | OPP: cr=  270 b=4(10000hp) E/I/T/H=6/6/22/0 d=3 scr= 800
t= 900s | ME: cr=  309 b=4(10000hp) E/I/T/H=5/10/8/0 d=3 scr=1800 | OPP: cr=  322 b=4(10000hp) E/I/T/H=6/6/25/0 d=3 scr=1400
t=1358s | ME: cr=  657 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=4800 | OPP: cr=  319 b=4(10000hp) E/I/T/H=6/9/23/0 d=4 scr=5000
```

- **vs `carbon_med`** (seed=11819, map=urban_desert, size=192x192, swapped=false, dur=1273s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("181s"), opp_fac=Some("176s"), my_scrap=1400 vs opp=5400, my_derr=12/18280cr vs opp=12/15768cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3035 b=2( 3905hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3158 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=  613 b=4( 7834hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  342 b=4( 8699hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  481 b=4(10000hp) E/I/T/H=5/10/9/0 d=3 scr=   0 | OPP: cr=   94 b=4(10000hp) E/I/T/H=5/8/8/0 d=3 scr=   0
t= 450s | ME: cr=  610 b=4(10000hp) E/I/T/H=6/13/20/0 d=4 scr=   0 | OPP: cr=  600 b=4(10000hp) E/I/T/H=6/7/18/0 d=2 scr= 200
t= 600s | ME: cr=  576 b=4(10000hp) E/I/T/H=4/8/5/0 d=4 scr=   0 | OPP: cr=  734 b=4(10000hp) E/I/T/H=5/7/8/0 d=2 scr=1600
t= 900s | ME: cr=  631 b=4(10000hp) E/I/T/H=2/4/5/0 d=3 scr= 200 | OPP: cr=  233 b=4(10000hp) E/I/T/H=3/11/20/0 d=3 scr=3200
t=1273s | ME: cr=  822 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr=1400 | OPP: cr=  390 b=4(10000hp) E/I/T/H=7/13/27/0 d=3 scr=5400
```

### `neon_high`

- **vs `carbon_med`** (seed=11803, map=alpine_village, size=256x256, swapped=true, dur=955s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("161s"), opp_fac=Some("171s"), my_scrap=1600 vs opp=5200, my_derr=3/10342cr vs opp=5/12466cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3438 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3481 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  478 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  601 b=4( 9403hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  318 b=4(10000hp) E/I/T/H=4/6/10/0 d=3 scr=   0 | OPP: cr=  281 b=4(10000hp) E/I/T/H=4/8/10/0 d=3 scr=   0
t= 450s | ME: cr=  318 b=4(10000hp) E/I/T/H=4/6/22/0 d=3 scr=   0 | OPP: cr=  341 b=4(10000hp) E/I/T/H=5/9/20/0 d=3 scr=   0
t= 600s | ME: cr=  510 b=4(10000hp) E/I/T/H=6/4/22/0 d=3 scr= 200 | OPP: cr=  771 b=4(10000hp) E/I/T/H=6/14/24/0 d=3 scr= 800
t= 900s | ME: cr=  271 b=4( 9962hp) E/I/T/H=2/4/1/0 d=2 scr=1600 | OPP: cr= 1460 b=4(10000hp) E/I/T/H=7/14/21/0 d=4 scr=5200
t= 954s | ME: cr=  783 b=0(    0hp) E/I/T/H=1/0/0/0 d=1 scr=1600 | OPP: cr=  870 b=4(10000hp) E/I/T/H=7/18/26/0 d=5 scr=5200
```

- **vs `carbon_med`** (seed=11819, map=urban_desert, size=192x192, swapped=false, dur=885s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("190s"), opp_fac=Some("189s"), my_scrap=1000 vs opp=1200, my_derr=10/10700cr vs opp=10/11964cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2925 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 3053 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr= 2405 b=3( 5303hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr=  733 b=4( 7769hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  200 b=4(10000hp) E/I/T/H=4/3/8/0 d=3 scr=   0 | OPP: cr=   48 b=4(10000hp) E/I/T/H=6/8/8/0 d=2 scr=   0
t= 450s | ME: cr=  337 b=4(10000hp) E/I/T/H=4/4/9/0 d=3 scr= 200 | OPP: cr=  299 b=4(10000hp) E/I/T/H=5/9/17/0 d=3 scr= 600
t= 600s | ME: cr=  614 b=4(10000hp) E/I/T/H=5/6/7/0 d=3 scr= 200 | OPP: cr=  481 b=4(10000hp) E/I/T/H=6/14/23/0 d=3 scr=1000
t= 884s | ME: cr=  862 b=0(    0hp) E/I/T/H=2/0/1/0 d=4 scr=1000 | OPP: cr=  505 b=4(10000hp) E/I/T/H=5/16/37/0 d=2 scr=1200
```

