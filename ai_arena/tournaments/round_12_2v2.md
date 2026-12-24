# Competitive Model League — Round 12 (`mode=2v2`, `suite=round:13`)

## Standings (Anchored at `hof_r11_opus = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `opus_med` | **1997.6** | 71.3% | 17-2-21 | 41.0 / 80.0 | 0 | 206.8s | 3536 cr | 3.5 / 11660 cr | 93.8 |
| **#2** | `carbon_med` | **1974.6** | 68.1% | 23-8-9 | 54.6 / 80.0 | 0 | 211.9s | 2505 cr | 3.7 / 11142 cr | 87.6 |
| **#3** | `hof_r11_opus` | **1900.0** | 56.8% | 12-7-21 | 41.3 / 80.0 | 0 | 206.8s | 3050 cr | 3.6 / 12517 cr | 109.6 |
| **#4** | `sonnet_high` | **1845.8** | 48.4% | 15-15-10 | 55.5 / 80.0 | 0 | 222.9s | 2935 cr | 3.2 / 9844 cr | 117.2 |
| **#5** | `hof_r10_sonnet` | **1738.4** | 32.4% | 6-19-15 | 50.3 / 80.0 | 0 | 213.2s | 2370 cr | 3.3 / 10187 cr | 119.2 |
| **#6** | `neon_high` | **1668.8** | 23.0% | 4-26-10 | 53.3 / 80.0 | 0 | 195.9s | 1945 cr | 3.5 / 10007 cr | 126.0 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `opus_med` | `carbon_med` | `hof_r11_opus` | `sonnet_high` | `hof_r10_sonnet` | `neon_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | — | 53.5% | 58.5% | 76.1% | 73.2% | 95.5% |
| `carbon_med` | 46.5% | — | 62.9% | 62.5% | 75.0% | 93.4% |
| `hof_r11_opus` | 41.5% | 37.1% | — | 67.3% | 64.1% | 74.2% |
| `sonnet_high` | 23.9% | 37.5% | 32.7% | — | 79.0% | 68.9% |
| `hof_r10_sonnet` | 26.8% | 25.0% | 35.9% | 21.0% | — | 53.2% |
| `neon_high` | 4.5% | 6.6% | 25.8% | 31.1% | 46.8% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `opus_med`

- **vs `carbon_med`** (seed=11319, map=farmland, size=192x192, swapped=true, dur=1057s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("207s"), opp_fac=Some("188s"), my_scrap=1200 vs opp=2200, my_derr=2/8140cr vs opp=2/8324cr)
```text
t=  60s | ME: cr=  800 b=2( 4000hp) E/I/T/H=4/10/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2638 b=2( 4000hp) E/I/T/H=4/10/0/0 d=2 scr=   0 | OPP: cr= 3143 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr= 4318 b=2( 4000hp) E/I/T/H=4/10/0/0 d=2 scr=   0 | OPP: cr=  422 b=4( 7883hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  198 b=4(10000hp) E/I/T/H=6/16/4/0 d=2 scr=   0 | OPP: cr=  262 b=4(10000hp) E/I/T/H=4/10/6/0 d=2 scr=   0
t= 450s | ME: cr=  398 b=4(10000hp) E/I/T/H=6/16/16/0 d=2 scr=   0 | OPP: cr=  782 b=4(10000hp) E/I/T/H=4/16/16/0 d=2 scr=   0
t= 600s | ME: cr=  598 b=4(10000hp) E/I/T/H=6/16/26/0 d=2 scr=   0 | OPP: cr=  782 b=4(10000hp) E/I/T/H=6/16/26/0 d=2 scr=   0
t= 900s | ME: cr=  247 b=4(10000hp) E/I/T/H=1/5/10/0 d=2 scr=1000 | OPP: cr=  254 b=4(10000hp) E/I/T/H=4/8/26/0 d=2 scr=1400
t=1057s | ME: cr=  276 b=0(    0hp) E/I/T/H=1/0/0/0 d=2 scr=1200 | OPP: cr=  509 b=4(10000hp) E/I/T/H=4/11/29/0 d=2 scr=2200
```

- **vs `sonnet_high`** (seed=11319, map=farmland, size=192x192, swapped=true, dur=936s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("245s"), opp_fac=Some("217s"), my_scrap=1600 vs opp=4400, my_derr=2/6676cr vs opp=2/7156cr)
```text
t=  60s | ME: cr=  800 b=2( 4000hp) E/I/T/H=4/10/0/0 d=0 scr=   0 | OPP: cr=  620 b=2( 4000hp) E/I/T/H=5/9/0/0 d=0 scr=   0
t= 120s | ME: cr= 1740 b=2( 4000hp) E/I/T/H=4/9/0/0 d=0 scr=   0 | OPP: cr= 1642 b=2( 4000hp) E/I/T/H=5/12/0/0 d=2 scr=   0
t= 180s | ME: cr= 3144 b=2( 4000hp) E/I/T/H=4/12/0/0 d=2 scr=   0 | OPP: cr= 3082 b=2( 4000hp) E/I/T/H=5/14/0/0 d=2 scr=   0
t= 300s | ME: cr=  463 b=4(10000hp) E/I/T/H=5/16/2/0 d=2 scr=   0 | OPP: cr=  442 b=4(10000hp) E/I/T/H=5/9/3/0 d=2 scr=   0
t= 450s | ME: cr=  334 b=4(10000hp) E/I/T/H=4/15/4/0 d=2 scr= 400 | OPP: cr=  322 b=4(10000hp) E/I/T/H=5/7/5/0 d=2 scr=1000
t= 600s | ME: cr=  269 b=4(10000hp) E/I/T/H=2/16/5/0 d=2 scr= 600 | OPP: cr=  328 b=4(10000hp) E/I/T/H=4/7/9/0 d=2 scr=1600
t= 900s | ME: cr=  247 b=3( 5381hp) E/I/T/H=2/0/2/0 d=2 scr=1600 | OPP: cr=  581 b=4(10000hp) E/I/T/H=4/8/14/0 d=2 scr=4000
t= 936s | ME: cr=  886 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1600 | OPP: cr=  302 b=4(10000hp) E/I/T/H=4/8/14/0 d=2 scr=4400
```

### `carbon_med`

- **vs `opus_med`** (seed=11347, map=alpine_village, size=256x256, swapped=false, dur=1028s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("185s"), opp_fac=Some("200s"), my_scrap=600 vs opp=4000, my_derr=3/11730cr vs opp=3/11626cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr=  960 b=2( 4000hp) E/I/T/H=4/8/0/0 d=0 scr=   0
t= 120s | ME: cr= 2923 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 2851 b=2( 4000hp) E/I/T/H=4/8/0/0 d=2 scr=   0
t= 180s | ME: cr=  601 b=4( 8229hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  416 b=4( 5481hp) E/I/T/H=4/8/0/0 d=3 scr=   0
t= 300s | ME: cr=  121 b=4(10000hp) E/I/T/H=4/10/8/0 d=3 scr=   0 | OPP: cr=  216 b=4(10000hp) E/I/T/H=6/16/6/0 d=3 scr=   0
t= 450s | ME: cr=  241 b=4(10000hp) E/I/T/H=5/16/19/0 d=3 scr=   0 | OPP: cr=  216 b=4(10000hp) E/I/T/H=6/16/18/0 d=3 scr=   0
t= 600s | ME: cr=  241 b=4(10000hp) E/I/T/H=6/16/30/0 d=3 scr=   0 | OPP: cr=  216 b=4(10000hp) E/I/T/H=6/16/30/0 d=3 scr=   0
t= 900s | ME: cr=  151 b=4(10000hp) E/I/T/H=5/13/14/0 d=3 scr= 600 | OPP: cr=  563 b=4(10000hp) E/I/T/H=5/9/31/0 d=3 scr=3200
t=1027s | ME: cr= 1144 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr= 600 | OPP: cr=  888 b=4(10000hp) E/I/T/H=8/7/21/0 d=3 scr=4000
```

- **vs `sonnet_high`** (seed=11319, map=farmland, size=192x192, swapped=true, dur=654s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("226s"), opp_fac=Some("214s"), my_scrap=200 vs opp=1600, my_derr=2/4448cr vs opp=2/5028cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr=  620 b=2( 4000hp) E/I/T/H=5/9/0/0 d=0 scr=   0
t= 120s | ME: cr= 2505 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 2169 b=2( 4000hp) E/I/T/H=5/13/0/0 d=2 scr=   0
t= 180s | ME: cr= 3844 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 3689 b=2( 4000hp) E/I/T/H=5/12/0/0 d=2 scr=   0
t= 300s | ME: cr=  611 b=4(10000hp) E/I/T/H=6/10/4/0 d=2 scr=   0 | OPP: cr=  489 b=4(10000hp) E/I/T/H=5/14/5/0 d=2 scr=   0
t= 450s | ME: cr=  491 b=4(10000hp) E/I/T/H=6/14/14/0 d=2 scr=   0 | OPP: cr=  689 b=4(10000hp) E/I/T/H=5/14/15/0 d=2 scr=   0
t= 600s | ME: cr=  285 b=3( 6803hp) E/I/T/H=1/2/0/0 d=2 scr= 200 | OPP: cr=  360 b=4(10000hp) E/I/T/H=4/7/11/0 d=2 scr=1600
t= 654s | ME: cr=  597 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr= 200 | OPP: cr=  515 b=4(10000hp) E/I/T/H=4/7/15/0 d=2 scr=1600
```

### `hof_r11_opus`

- **vs `carbon_med`** (seed=11303, map=urban_desert, size=256x256, swapped=true, dur=1008s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("186s"), opp_fac=Some("193s"), my_scrap=2200 vs opp=4200, my_derr=4/14592cr vs opp=4/14848cr)
```text
t=  60s | ME: cr=  960 b=2( 4000hp) E/I/T/H=4/8/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2492 b=2( 4000hp) E/I/T/H=4/8/0/0 d=1 scr=   0 | OPP: cr= 2892 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr= 2552 b=3( 6299hp) E/I/T/H=4/8/0/0 d=3 scr=   0 | OPP: cr=  562 b=4( 7358hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  189 b=4(10000hp) E/I/T/H=6/16/7/0 d=4 scr=   0 | OPP: cr=  368 b=4(10000hp) E/I/T/H=6/10/9/0 d=4 scr=   0
t= 450s | ME: cr=  389 b=4(10000hp) E/I/T/H=6/16/21/0 d=4 scr=   0 | OPP: cr=  488 b=4(10000hp) E/I/T/H=6/16/21/0 d=4 scr=   0
t= 600s | ME: cr=  749 b=4(10000hp) E/I/T/H=3/16/18/0 d=4 scr= 200 | OPP: cr=  549 b=4(10000hp) E/I/T/H=6/13/23/0 d=4 scr=1200
t= 900s | ME: cr=  153 b=4( 9716hp) E/I/T/H=0/11/2/0 d=4 scr=2200 | OPP: cr=  376 b=4(10000hp) E/I/T/H=4/7/20/0 d=4 scr=3800
t=1007s | ME: cr=  593 b=0(    0hp) E/I/T/H=2/0/1/0 d=4 scr=2200 | OPP: cr=  633 b=4(10000hp) E/I/T/H=6/12/22/0 d=4 scr=4200
```

- **vs `carbon_med`** (seed=11319, map=farmland, size=192x192, swapped=false, dur=845s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("213s"), opp_fac=Some("191s"), my_scrap=1200 vs opp=3000, my_derr=2/6320cr vs opp=2/6532cr)
```text
t=  60s | ME: cr=  800 b=2( 4000hp) E/I/T/H=4/10/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2229 b=2( 4000hp) E/I/T/H=4/10/0/0 d=1 scr=   0 | OPP: cr= 2978 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr= 4123 b=2( 4000hp) E/I/T/H=4/10/0/0 d=2 scr=   0 | OPP: cr=  258 b=4( 6262hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  403 b=4(10000hp) E/I/T/H=6/16/4/0 d=2 scr=   0 | OPP: cr=  338 b=4(10000hp) E/I/T/H=4/10/6/0 d=2 scr=   0
t= 450s | ME: cr=  203 b=4(10000hp) E/I/T/H=6/16/14/0 d=2 scr=   0 | OPP: cr=  458 b=4(10000hp) E/I/T/H=4/16/16/0 d=2 scr=   0
t= 600s | ME: cr=  321 b=4(10000hp) E/I/T/H=7/16/6/0 d=2 scr= 200 | OPP: cr=  266 b=4(10000hp) E/I/T/H=6/14/13/0 d=2 scr=1400
t= 844s | ME: cr= 1319 b=0(    0hp) E/I/T/H=2/1/0/0 d=2 scr=1200 | OPP: cr=  240 b=4(10000hp) E/I/T/H=7/13/22/0 d=2 scr=3000
```

### `sonnet_high`

- **vs `neon_high`** (seed=11383, map=urban_desert, size=320x320, swapped=false, dur=567s, my_score=0.0%, my_bldg_hp=0 vs opp=9967, my_fac=Some("228s"), opp_fac=Some("185s"), my_scrap=0 vs opp=2000, my_derr=5/7314cr vs opp=6/9200cr)
```text
t=  60s | ME: cr=  480 b=2( 4000hp) E/I/T/H=4/14/0/0 d=0 scr=   0 | OPP: cr= 1020 b=2( 4000hp) E/I/T/H=5/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 1986 b=2( 4000hp) E/I/T/H=4/13/0/0 d=1 scr=   0 | OPP: cr= 2327 b=2( 4000hp) E/I/T/H=5/7/0/0 d=1 scr=   0
t= 180s | ME: cr= 3426 b=2( 4000hp) E/I/T/H=4/12/0/0 d=1 scr=   0 | OPP: cr= 2272 b=3( 6368hp) E/I/T/H=5/7/0/0 d=3 scr=   0
t= 300s | ME: cr=  624 b=4(10000hp) E/I/T/H=6/11/5/0 d=5 scr=   0 | OPP: cr=  587 b=4(10000hp) E/I/T/H=5/10/9/0 d=4 scr=   0
t= 450s | ME: cr=  347 b=4(10000hp) E/I/T/H=2/1/4/0 d=4 scr=   0 | OPP: cr=  178 b=4( 9967hp) E/I/T/H=5/9/11/0 d=5 scr= 800
t= 567s | ME: cr=  854 b=0(    0hp) E/I/T/H=1/0/1/0 d=4 scr=   0 | OPP: cr= 1057 b=4( 9967hp) E/I/T/H=6/12/18/0 d=6 scr=2000
```

- **vs `neon_high`** (seed=11383, map=urban_desert, size=320x320, swapped=true, dur=662s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("232s"), opp_fac=Some("189s"), my_scrap=1000 vs opp=2600, my_derr=4/8464cr vs opp=4/9508cr)
```text
t=  60s | ME: cr=  480 b=2( 4000hp) E/I/T/H=4/14/0/0 d=0 scr=   0 | OPP: cr= 1020 b=2( 4000hp) E/I/T/H=5/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 1985 b=2( 4000hp) E/I/T/H=4/14/0/0 d=1 scr=   0 | OPP: cr= 2871 b=2( 4000hp) E/I/T/H=5/4/0/0 d=2 scr=   0
t= 180s | ME: cr= 3772 b=2( 4000hp) E/I/T/H=4/12/0/0 d=2 scr=   0 | OPP: cr= 2477 b=3( 5903hp) E/I/T/H=5/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  345 b=4(10000hp) E/I/T/H=8/9/5/0 d=4 scr=   0 | OPP: cr=  413 b=4(10000hp) E/I/T/H=5/11/9/0 d=4 scr=   0
t= 450s | ME: cr=  456 b=4(10000hp) E/I/T/H=8/2/10/0 d=4 scr= 200 | OPP: cr=  433 b=4(10000hp) E/I/T/H=6/6/19/0 d=4 scr=   0
t= 600s | ME: cr=  147 b=3( 5287hp) E/I/T/H=2/3/1/0 d=4 scr=1000 | OPP: cr=  467 b=4(10000hp) E/I/T/H=6/5/14/0 d=4 scr=2000
t= 662s | ME: cr=  868 b=0(    0hp) E/I/T/H=0/0/1/0 d=4 scr=1000 | OPP: cr=  404 b=4(10000hp) E/I/T/H=5/10/16/0 d=4 scr=2600
```

### `hof_r10_sonnet`

- **vs `neon_high`** (seed=11347, map=alpine_village, size=256x256, swapped=false, dur=744s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("205s"), opp_fac=Some("181s"), my_scrap=800 vs opp=1800, my_derr=3/6802cr vs opp=5/10238cr)
```text
t=  60s | ME: cr=  880 b=2( 4000hp) E/I/T/H=4/9/0/0 d=0 scr=   0 | OPP: cr= 1020 b=2( 4000hp) E/I/T/H=5/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2483 b=2( 4000hp) E/I/T/H=4/8/0/0 d=1 scr=   0 | OPP: cr= 2904 b=2( 4000hp) E/I/T/H=5/6/0/0 d=2 scr=   0
t= 180s | ME: cr= 2152 b=3( 4461hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr=  271 b=4( 7970hp) E/I/T/H=5/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  496 b=4(10000hp) E/I/T/H=6/10/6/0 d=3 scr=   0 | OPP: cr=  350 b=4(10000hp) E/I/T/H=5/10/7/0 d=3 scr=   0
t= 450s | ME: cr=  416 b=4(10000hp) E/I/T/H=6/4/10/0 d=3 scr=   0 | OPP: cr=  490 b=4(10000hp) E/I/T/H=4/9/14/0 d=3 scr= 200
t= 600s | ME: cr=  332 b=4( 9811hp) E/I/T/H=3/1/1/0 d=2 scr= 800 | OPP: cr=  296 b=4(10000hp) E/I/T/H=4/10/19/0 d=4 scr=1400
t= 744s | ME: cr= 1334 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr= 800 | OPP: cr=  754 b=4(10000hp) E/I/T/H=5/10/30/0 d=5 scr=1800
```

- **vs `neon_high`** (seed=11383, map=urban_desert, size=320x320, swapped=false, dur=698s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("216s"), opp_fac=Some("185s"), my_scrap=1000 vs opp=2200, my_derr=6/11032cr vs opp=6/11752cr)
```text
t=  60s | ME: cr=  880 b=2( 4000hp) E/I/T/H=4/9/0/0 d=0 scr=   0 | OPP: cr= 1020 b=2( 4000hp) E/I/T/H=5/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2386 b=2( 4000hp) E/I/T/H=4/8/0/0 d=1 scr=   0 | OPP: cr= 2327 b=2( 4000hp) E/I/T/H=5/6/0/0 d=1 scr=   0
t= 180s | ME: cr= 3826 b=2( 4000hp) E/I/T/H=4/7/0/0 d=1 scr=   0 | OPP: cr= 2272 b=3( 6394hp) E/I/T/H=5/7/0/0 d=3 scr=   0
t= 300s | ME: cr=  647 b=4(10000hp) E/I/T/H=6/6/7/0 d=5 scr=   0 | OPP: cr=  507 b=4(10000hp) E/I/T/H=5/10/9/0 d=4 scr=   0
t= 450s | ME: cr=  577 b=4(10000hp) E/I/T/H=6/6/12/0 d=5 scr= 200 | OPP: cr=  170 b=4(10000hp) E/I/T/H=5/5/13/0 d=5 scr=   0
t= 600s | ME: cr=  297 b=4(10000hp) E/I/T/H=3/2/7/0 d=5 scr= 200 | OPP: cr=  475 b=4(10000hp) E/I/T/H=6/10/24/0 d=5 scr=1600
t= 698s | ME: cr=  613 b=0(    0hp) E/I/T/H=0/0/0/0 d=5 scr=1000 | OPP: cr=  516 b=4(10000hp) E/I/T/H=6/11/27/0 d=5 scr=2200
```

### `neon_high`

- **vs `carbon_med`** (seed=11303, map=urban_desert, size=256x256, swapped=false, dur=781s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("201s"), opp_fac=Some("190s"), my_scrap=1000 vs opp=2600, my_derr=3/8666cr vs opp=4/11260cr)
```text
t=  60s | ME: cr= 1020 b=2( 4000hp) E/I/T/H=5/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2858 b=2( 4000hp) E/I/T/H=5/6/0/0 d=2 scr=   0 | OPP: cr= 2989 b=2( 4000hp) E/I/T/H=4/5/0/0 d=2 scr=   0
t= 180s | ME: cr=  321 b=4( 5132hp) E/I/T/H=5/6/0/0 d=3 scr=   0 | OPP: cr=  593 b=4( 7278hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  641 b=4(10000hp) E/I/T/H=5/10/8/0 d=3 scr=   0 | OPP: cr=  414 b=4(10000hp) E/I/T/H=6/10/9/0 d=4 scr=   0
t= 450s | ME: cr=  381 b=4(10000hp) E/I/T/H=6/9/9/0 d=3 scr=   0 | OPP: cr=  527 b=4(10000hp) E/I/T/H=3/8/15/0 d=4 scr=   0
t= 600s | ME: cr=  176 b=4(10000hp) E/I/T/H=3/10/3/0 d=3 scr= 800 | OPP: cr=  686 b=4(10000hp) E/I/T/H=5/10/19/0 d=4 scr=1400
t= 780s | ME: cr=  916 b=0(    0hp) E/I/T/H=0/0/0/0 d=3 scr=1000 | OPP: cr=  308 b=4(10000hp) E/I/T/H=7/14/32/0 d=4 scr=2600
```

- **vs `carbon_med`** (seed=11303, map=urban_desert, size=256x256, swapped=true, dur=762s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("201s"), opp_fac=Some("198s"), my_scrap=1600 vs opp=2000, my_derr=2/5664cr vs opp=5/10738cr)
```text
t=  60s | ME: cr= 1020 b=2( 4000hp) E/I/T/H=5/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2582 b=2( 4000hp) E/I/T/H=5/6/0/0 d=1 scr=   0 | OPP: cr= 3018 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr= 2222 b=3( 4374hp) E/I/T/H=5/7/0/0 d=2 scr=   0 | OPP: cr=  138 b=4( 5422hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 300s | ME: cr=  342 b=4(10000hp) E/I/T/H=5/10/6/0 d=2 scr=   0 | OPP: cr=  650 b=4(10000hp) E/I/T/H=6/10/8/0 d=4 scr=   0
t= 450s | ME: cr=  142 b=4(10000hp) E/I/T/H=5/9/15/0 d=2 scr=   0 | OPP: cr=  770 b=4(10000hp) E/I/T/H=6/16/20/0 d=4 scr=   0
t= 600s | ME: cr=  256 b=4(10000hp) E/I/T/H=3/4/4/0 d=2 scr=1000 | OPP: cr=  552 b=4(10000hp) E/I/T/H=7/15/26/0 d=4 scr=1600
t= 762s | ME: cr=  316 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr=1600 | OPP: cr=  223 b=4(10000hp) E/I/T/H=7/16/35/0 d=5 scr=2000
```

