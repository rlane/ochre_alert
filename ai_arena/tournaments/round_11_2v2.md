# Competitive Model League — Round 11 (`mode=2v2`, `suite=round:12`)

## Standings (Anchored at `hof_r10_sonnet = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `opus_med` | **2063.0** | 70.2% | 13-1-26 | 48.7 / 80.0 | 0 | 204.7s | 4045 cr | 4.0 / 12328 cr | 111.7 |
| **#2** | `carbon_med` | **1983.6** | 57.9% | 11-7-22 | 58.8 / 80.0 | 0 | 200.6s | 3605 cr | 4.0 / 11766 cr | 111.8 |
| **#3** | `sonnet_high` | **1977.9** | 56.8% | 14-7-19 | 55.5 / 80.0 | 0 | 198.9s | 3115 cr | 3.7 / 11125 cr | 119.1 |
| **#4** | `neon_high` | **1904.1** | 44.8% | 9-13-18 | 61.2 / 80.0 | 0 | 192.5s | 1860 cr | 4.2 / 11980 cr | 107.2 |
| **#5** | `hof_r10_sonnet` | **1900.0** | 44.5% | 8-11-21 | 54.1 / 80.0 | 0 | 200.1s | 3165 cr | 3.5 / 11370 cr | 123.8 |
| **#6** | `hof_r9_neon` | **1778.9** | 25.9% | 5-21-14 | 56.8 / 80.0 | 0 | 198.7s | 1655 cr | 3.4 / 9464 cr | 142.0 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `opus_med` | `carbon_med` | `sonnet_high` | `neon_high` | `hof_r10_sonnet` | `hof_r9_neon` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | — | 72.0% | 57.9% | 76.5% | 63.4% | 81.1% |
| `carbon_med` | 28.0% | — | 56.3% | 72.5% | 59.9% | 72.8% |
| `sonnet_high` | 42.1% | 43.7% | — | 55.4% | 72.7% | 70.2% |
| `neon_high` | 23.5% | 27.5% | 44.6% | — | 42.0% | 86.3% |
| `hof_r10_sonnet` | 36.6% | 40.1% | 27.3% | 58.0% | — | 60.3% |
| `hof_r9_neon` | 18.9% | 27.2% | 29.8% | 13.7% | 39.7% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `opus_med`

- **vs `sonnet_high`** (seed=11219, map=urban_desert, size=192x192, swapped=false, dur=857s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("234s"), opp_fac=Some("203s"), my_scrap=2600 vs opp=5400, my_derr=3/7090cr vs opp=4/11356cr)
```text
t=  60s | ME: cr=  800 b=2( 4000hp) E/I/T/H=4/10/0/0 d=0 scr=   0 | OPP: cr=  960 b=2( 4000hp) E/I/T/H=4/8/0/0 d=0 scr=   0
t= 120s | ME: cr= 2117 b=2( 4000hp) E/I/T/H=6/8/0/0 d=1 scr=   0 | OPP: cr= 2555 b=2( 4000hp) E/I/T/H=4/8/0/0 d=2 scr=   0
t= 180s | ME: cr= 3557 b=2( 4000hp) E/I/T/H=4/8/0/0 d=1 scr=   0 | OPP: cr= 2330 b=3( 4150hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  473 b=4(10000hp) E/I/T/H=6/15/3/0 d=2 scr=   0 | OPP: cr=  290 b=4(10000hp) E/I/T/H=4/7/6/0 d=3 scr=   0
t= 450s | ME: cr=  194 b=4(10000hp) E/I/T/H=6/7/12/0 d=3 scr=   0 | OPP: cr=  450 b=4(10000hp) E/I/T/H=6/4/16/0 d=3 scr= 200
t= 600s | ME: cr=  315 b=4(10000hp) E/I/T/H=2/16/9/0 d=2 scr=1400 | OPP: cr=  573 b=4(10000hp) E/I/T/H=3/7/9/0 d=4 scr=1400
t= 856s | ME: cr=  599 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=2600 | OPP: cr=  490 b=4(10000hp) E/I/T/H=5/7/21/0 d=4 scr=5400
```

- **vs `hof_r10_sonnet`** (seed=11219, map=urban_desert, size=192x192, swapped=true, dur=1080s, my_score=39.8%, my_bldg_hp=9999 vs opp=9928, my_fac=Some("235s"), opp_fac=Some("205s"), my_scrap=3200 vs opp=7000, my_derr=3/12034cr vs opp=4/12636cr)
```text
t=  60s | ME: cr=  800 b=2( 4000hp) E/I/T/H=4/10/0/0 d=0 scr=   0 | OPP: cr=  880 b=2( 4000hp) E/I/T/H=4/9/0/0 d=0 scr=   0
t= 120s | ME: cr= 2009 b=2( 3961hp) E/I/T/H=4/11/0/0 d=1 scr=   0 | OPP: cr= 2472 b=2( 4000hp) E/I/T/H=4/7/0/0 d=2 scr=   0
t= 180s | ME: cr= 3893 b=2( 4000hp) E/I/T/H=4/12/0/0 d=2 scr=   0 | OPP: cr= 4373 b=2( 4000hp) E/I/T/H=4/8/0/0 d=3 scr=   0
t= 300s | ME: cr=  534 b=4( 9999hp) E/I/T/H=6/16/5/0 d=3 scr=   0 | OPP: cr=  293 b=4(10000hp) E/I/T/H=4/12/6/0 d=3 scr=   0
t= 450s | ME: cr=  527 b=4( 9999hp) E/I/T/H=5/9/11/0 d=3 scr= 200 | OPP: cr=  531 b=4(10000hp) E/I/T/H=6/6/13/0 d=3 scr=   0
t= 600s | ME: cr=  481 b=4( 9999hp) E/I/T/H=5/15/12/0 d=3 scr=1400 | OPP: cr=  348 b=4(10000hp) E/I/T/H=4/7/13/0 d=3 scr=1600
t= 900s | ME: cr=  201 b=4( 9999hp) E/I/T/H=4/14/9/0 d=3 scr=3200 | OPP: cr=  265 b=4( 9928hp) E/I/T/H=3/5/8/0 d=3 scr=3600
t=1080s | ME: cr=  410 b=4( 9999hp) E/I/T/H=2/14/4/0 d=2 scr=3200 | OPP: cr=  351 b=4( 9928hp) E/I/T/H=4/5/15/0 d=4 scr=7000
```

### `carbon_med`

- **vs `neon_high`** (seed=11203, map=alpine_village, size=256x256, swapped=false, dur=666s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("165s"), opp_fac=Some("157s"), my_scrap=1000 vs opp=400, my_derr=3/6682cr vs opp=5/9194cr)
```text
t=  60s | ME: cr= 1385 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3428 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 3471 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  548 b=4( 9982hp) E/I/T/H=4/6/1/0 d=3 scr=   0 | OPP: cr=  591 b=4(10000hp) E/I/T/H=4/6/1/0 d=3 scr=   0
t= 300s | ME: cr=  748 b=4(10000hp) E/I/T/H=6/14/8/0 d=3 scr=   0 | OPP: cr=  431 b=4(10000hp) E/I/T/H=4/6/10/0 d=3 scr=   0
t= 450s | ME: cr=  308 b=3( 6936hp) E/I/T/H=2/7/5/0 d=3 scr=   0 | OPP: cr=  634 b=4(10000hp) E/I/T/H=4/6/11/0 d=3 scr=   0
t= 600s | ME: cr=  959 b=3( 7000hp) E/I/T/H=1/6/1/0 d=2 scr=1000 | OPP: cr=  677 b=4(10000hp) E/I/T/H=4/6/19/0 d=4 scr= 200
t= 666s | ME: cr= 1015 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr=1000 | OPP: cr=  723 b=4(10000hp) E/I/T/H=4/6/24/0 d=5 scr= 400
```

- **vs `opus_med`** (seed=11203, map=alpine_village, size=256x256, swapped=true, dur=899s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("174s"), opp_fac=Some("187s"), my_scrap=1000 vs opp=6400, my_derr=3/10458cr vs opp=4/10656cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr=  960 b=2( 4000hp) E/I/T/H=4/8/0/0 d=0 scr=   0
t= 120s | ME: cr= 3478 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 2850 b=2( 4000hp) E/I/T/H=4/10/0/0 d=2 scr=   0
t= 180s | ME: cr=  118 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 2564 b=3( 6037hp) E/I/T/H=4/10/0/0 d=3 scr=   0
t= 300s | ME: cr=  718 b=4(10000hp) E/I/T/H=6/14/8/0 d=3 scr=   0 | OPP: cr=  724 b=4(10000hp) E/I/T/H=6/16/7/0 d=3 scr=   0
t= 450s | ME: cr=  680 b=4(10000hp) E/I/T/H=8/20/16/0 d=3 scr= 200 | OPP: cr=  404 b=4(10000hp) E/I/T/H=6/8/17/0 d=3 scr=   0
t= 600s | ME: cr=  719 b=4(10000hp) E/I/T/H=8/9/11/0 d=3 scr= 600 | OPP: cr=  284 b=4(10000hp) E/I/T/H=3/9/20/0 d=3 scr=2000
t= 898s | ME: cr=  904 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1000 | OPP: cr=  363 b=4(10000hp) E/I/T/H=6/8/27/0 d=4 scr=6400
```

### `sonnet_high`

- **vs `neon_high`** (seed=11247, map=farmland, size=256x256, swapped=true, dur=1044s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("199s"), opp_fac=Some("188s"), my_scrap=3400 vs opp=2800, my_derr=3/9946cr vs opp=5/14590cr)
```text
t=  60s | ME: cr= 1187 b=2( 4000hp) E/I/T/H=6/6/0/0 d=1 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2706 b=2( 4000hp) E/I/T/H=3/5/0/0 d=2 scr=   0 | OPP: cr= 3043 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0
t= 180s | ME: cr=  185 b=4( 5159hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr= 2523 b=3( 6329hp) E/I/T/H=4/8/0/0 d=3 scr=   0
t= 300s | ME: cr=  345 b=4(10000hp) E/I/T/H=4/6/6/0 d=3 scr=   0 | OPP: cr=  403 b=4(10000hp) E/I/T/H=4/7/8/0 d=3 scr=   0
t= 450s | ME: cr=  397 b=4(10000hp) E/I/T/H=4/7/11/0 d=3 scr= 600 | OPP: cr=  264 b=4(10000hp) E/I/T/H=4/6/12/0 d=3 scr=   0
t= 600s | ME: cr=  475 b=4(10000hp) E/I/T/H=5/7/10/0 d=3 scr=3400 | OPP: cr=  659 b=4(10000hp) E/I/T/H=4/6/10/0 d=3 scr=   0
t= 900s | ME: cr=  206 b=3( 5635hp) E/I/T/H=2/1/0/0 d=1 scr=3400 | OPP: cr=  723 b=4(10000hp) E/I/T/H=4/6/26/0 d=5 scr=2400
t=1043s | ME: cr= 1868 b=0(    0hp) E/I/T/H=2/1/0/0 d=1 scr=3400 | OPP: cr=  181 b=4(10000hp) E/I/T/H=5/10/42/0 d=5 scr=2800
```

- **vs `neon_high`** (seed=11283, map=alpine_village, size=320x320, swapped=true, dur=1067s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("216s"), opp_fac=Some("209s"), my_scrap=2800 vs opp=1000, my_derr=4/12656cr vs opp=6/18896cr)
```text
t=  60s | ME: cr=  960 b=2( 4000hp) E/I/T/H=4/8/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2447 b=2( 4000hp) E/I/T/H=4/8/0/0 d=1 scr=   0 | OPP: cr= 2877 b=2( 4000hp) E/I/T/H=4/5/0/0 d=2 scr=   0
t= 180s | ME: cr= 4243 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 4011 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  355 b=4(10000hp) E/I/T/H=8/7/8/0 d=4 scr=   0 | OPP: cr=  110 b=4(10000hp) E/I/T/H=5/9/7/0 d=4 scr=   0
t= 450s | ME: cr=  168 b=4( 8871hp) E/I/T/H=5/6/9/0 d=4 scr= 200 | OPP: cr=  223 b=4(10000hp) E/I/T/H=5/6/12/0 d=4 scr=   0
t= 600s | ME: cr=  379 b=4( 9791hp) E/I/T/H=4/5/6/0 d=3 scr=1800 | OPP: cr=  682 b=4(10000hp) E/I/T/H=4/6/15/0 d=5 scr=   0
t= 900s | ME: cr=  112 b=4( 9889hp) E/I/T/H=5/6/8/0 d=3 scr=2600 | OPP: cr=  521 b=4(10000hp) E/I/T/H=4/6/17/0 d=5 scr= 600
t=1067s | ME: cr=  694 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=2800 | OPP: cr=  277 b=4(10000hp) E/I/T/H=4/6/21/0 d=6 scr=1000
```

### `neon_high`

- **vs `carbon_med`** (seed=11203, map=alpine_village, size=256x256, swapped=true, dur=1020s, my_score=0.0%, my_bldg_hp=0 vs opp=16000, my_fac=Some("164s"), opp_fac=Some("165s"), my_scrap=1200 vs opp=6000, my_derr=3/11986cr vs opp=3/11930cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3499 b=2( 4000hp) E/I/T/H=4/5/0/0 d=3 scr=   0 | OPP: cr= 3446 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  379 b=4(10000hp) E/I/T/H=4/7/0/0 d=3 scr=   0 | OPP: cr=  566 b=4( 9904hp) E/I/T/H=4/6/1/0 d=3 scr=   0
t= 300s | ME: cr=  619 b=4(10000hp) E/I/T/H=4/7/10/0 d=3 scr=   0 | OPP: cr=  666 b=4(10000hp) E/I/T/H=6/14/8/0 d=3 scr=   0
t= 450s | ME: cr=  379 b=4(10000hp) E/I/T/H=3/6/7/0 d=3 scr=   0 | OPP: cr=  507 b=4(10000hp) E/I/T/H=6/16/10/0 d=3 scr=1400
t= 600s | ME: cr=  107 b=4(10000hp) E/I/T/H=4/5/12/0 d=3 scr=   0 | OPP: cr=  499 b=5(13000hp) E/I/T/H=8/19/18/0 d=3 scr=2600
t= 900s | ME: cr=  195 b=4(10000hp) E/I/T/H=4/4/5/0 d=3 scr=1000 | OPP: cr=  439 b=6(16000hp) E/I/T/H=8/20/21/0 d=3 scr=5600
t=1020s | ME: cr= 1041 b=0(    0hp) E/I/T/H=0/0/1/0 d=3 scr=1200 | OPP: cr=  546 b=6(16000hp) E/I/T/H=8/19/23/0 d=3 scr=6000
```

- **vs `carbon_med`** (seed=11219, map=urban_desert, size=192x192, swapped=false, dur=887s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("203s"), opp_fac=Some("183s"), my_scrap=1000 vs opp=5400, my_derr=2/5660cr vs opp=4/10816cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 2801 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 2780 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 180s | ME: cr= 4241 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr=  629 b=4( 7907hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  568 b=4(10000hp) E/I/T/H=4/7/6/0 d=2 scr=   0 | OPP: cr=  429 b=4(10000hp) E/I/T/H=6/14/8/0 d=3 scr=   0
t= 450s | ME: cr=  228 b=4(10000hp) E/I/T/H=5/6/10/0 d=2 scr= 200 | OPP: cr=  188 b=4(10000hp) E/I/T/H=8/15/10/0 d=3 scr= 200
t= 600s | ME: cr=  587 b=4(10000hp) E/I/T/H=4/5/7/0 d=2 scr= 800 | OPP: cr=  812 b=4(10000hp) E/I/T/H=8/19/20/0 d=3 scr=2200
t= 887s | ME: cr=  690 b=0(    0hp) E/I/T/H=0/3/0/0 d=1 scr=1000 | OPP: cr= 1874 b=4(10000hp) E/I/T/H=8/17/29/0 d=4 scr=5400
```

### `hof_r10_sonnet`

- **vs `neon_high`** (seed=11247, map=farmland, size=256x256, swapped=false, dur=1035s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("188s"), opp_fac=Some("208s"), my_scrap=3400 vs opp=4400, my_derr=3/11170cr vs opp=5/11918cr)
```text
t=  60s | ME: cr=  960 b=2( 4000hp) E/I/T/H=4/8/0/0 d=0 scr=   0 | OPP: cr= 1382 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 120s | ME: cr= 2985 b=2( 4000hp) E/I/T/H=4/8/0/0 d=2 scr=   0 | OPP: cr= 2562 b=2( 4000hp) E/I/T/H=4/8/0/0 d=1 scr=   0
t= 180s | ME: cr= 2442 b=3( 6081hp) E/I/T/H=4/12/0/0 d=3 scr=   0 | OPP: cr= 4001 b=2( 4000hp) E/I/T/H=4/8/0/0 d=1 scr=   0
t= 300s | ME: cr=  162 b=4(10000hp) E/I/T/H=4/7/7/0 d=3 scr=   0 | OPP: cr=  322 b=4(10000hp) E/I/T/H=4/6/4/0 d=3 scr=   0
t= 450s | ME: cr=  576 b=4(10000hp) E/I/T/H=4/6/13/0 d=3 scr= 800 | OPP: cr=  382 b=4(10000hp) E/I/T/H=4/6/6/0 d=3 scr=   0
t= 600s | ME: cr=  656 b=4(10000hp) E/I/T/H=4/6/9/0 d=3 scr=1800 | OPP: cr=  219 b=4(10000hp) E/I/T/H=3/5/4/0 d=3 scr= 600
t= 900s | ME: cr=  380 b=4( 9708hp) E/I/T/H=3/3/3/0 d=2 scr=3400 | OPP: cr=  268 b=4(10000hp) E/I/T/H=4/5/11/0 d=4 scr=3600
t=1034s | ME: cr=  736 b=0(    0hp) E/I/T/H=0/0/1/0 d=1 scr=3400 | OPP: cr=  280 b=4(10000hp) E/I/T/H=6/6/24/0 d=5 scr=4400
```

- **vs `carbon_med`** (seed=11203, map=alpine_village, size=256x256, swapped=false, dur=976s, my_score=0.0%, my_bldg_hp=0 vs opp=10439, my_fac=Some("192s"), opp_fac=Some("170s"), my_scrap=1800 vs opp=6200, my_derr=3/11406cr vs opp=4/11716cr)
```text
t=  60s | ME: cr=  920 b=2( 4000hp) E/I/T/H=6/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3173 b=2( 4000hp) E/I/T/H=6/8/0/0 d=3 scr=   0 | OPP: cr= 3446 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  373 b=4( 6528hp) E/I/T/H=6/9/0/0 d=3 scr=   0 | OPP: cr=  486 b=4( 9511hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  693 b=4(10000hp) E/I/T/H=6/7/8/0 d=3 scr=   0 | OPP: cr=  686 b=4(10000hp) E/I/T/H=6/14/8/0 d=3 scr=   0
t= 450s | ME: cr=  213 b=4(10000hp) E/I/T/H=6/6/10/0 d=3 scr=   0 | OPP: cr= 1340 b=4(10000hp) E/I/T/H=7/15/13/0 d=3 scr= 400
t= 600s | ME: cr=  373 b=4(10000hp) E/I/T/H=4/5/9/0 d=3 scr=   0 | OPP: cr=  108 b=4(10000hp) E/I/T/H=8/15/22/0 d=3 scr=1800
t= 900s | ME: cr=  428 b=4( 9846hp) E/I/T/H=1/1/1/0 d=3 scr=1600 | OPP: cr= 1283 b=4(10000hp) E/I/T/H=8/13/21/0 d=3 scr=4800
t= 975s | ME: cr=  974 b=0(    0hp) E/I/T/H=0/0/1/0 d=2 scr=1800 | OPP: cr=  146 b=5(10439hp) E/I/T/H=8/14/26/0 d=4 scr=6200
```

### `hof_r9_neon`

- **vs `neon_high`** (seed=11203, map=alpine_village, size=256x256, swapped=false, dur=951s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("184s"), opp_fac=Some("156s"), my_scrap=3000 vs opp=2200, my_derr=2/7240cr vs opp=5/11994cr)
```text
t=  60s | ME: cr= 1381 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0 | OPP: cr= 1380 b=2( 4000hp) E/I/T/H=4/6/0/0 d=1 scr=   0
t= 120s | ME: cr= 3247 b=2( 4000hp) E/I/T/H=4/5/0/0 d=2 scr=   0 | OPP: cr= 3515 b=2( 4000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 180s | ME: cr=  367 b=4( 9030hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr=  555 b=4(10000hp) E/I/T/H=4/6/0/0 d=3 scr=   0
t= 300s | ME: cr=  207 b=4(10000hp) E/I/T/H=4/20/6/0 d=2 scr=   0 | OPP: cr=  395 b=4(10000hp) E/I/T/H=4/6/10/0 d=3 scr=   0
t= 450s | ME: cr=  291 b=4(10000hp) E/I/T/H=6/8/7/0 d=2 scr= 400 | OPP: cr=  395 b=4(10000hp) E/I/T/H=4/4/10/0 d=3 scr= 400
t= 600s | ME: cr=  453 b=4(10000hp) E/I/T/H=6/11/9/0 d=2 scr=2200 | OPP: cr=  383 b=4(10000hp) E/I/T/H=4/6/11/0 d=3 scr= 800
t= 900s | ME: cr=  552 b=2( 3741hp) E/I/T/H=2/2/1/0 d=1 scr=3000 | OPP: cr=  692 b=4(10000hp) E/I/T/H=4/6/22/0 d=4 scr=2000
t= 950s | ME: cr= 1377 b=0(    0hp) E/I/T/H=1/0/0/0 d=0 scr=3000 | OPP: cr=  312 b=4(10000hp) E/I/T/H=5/6/26/0 d=5 scr=2200
```

- **vs `neon_high`** (seed=11219, map=urban_desert, size=192x192, swapped=true, dur=1003s, my_score=0.0%, my_bldg_hp=0 vs opp=10000, my_fac=Some("204s"), opp_fac=Some("190s"), my_scrap=800 vs opp=5400, my_derr=4/10464cr vs opp=6/13272cr)
```text
t=  60s | ME: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0 | OPP: cr= 1120 b=2( 4000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 120s | ME: cr= 3116 b=2( 4000hp) E/I/T/H=4/6/0/0 d=2 scr=   0 | OPP: cr= 2510 b=2( 4000hp) E/I/T/H=4/7/0/0 d=1 scr=   0
t= 180s | ME: cr=  666 b=4( 5811hp) E/I/T/H=4/6/0/0 d=3 scr=   0 | OPP: cr=  411 b=4( 7353hp) E/I/T/H=4/7/0/0 d=3 scr=   0
t= 300s | ME: cr=  186 b=4(10000hp) E/I/T/H=4/16/4/0 d=3 scr=   0 | OPP: cr=   71 b=4(10000hp) E/I/T/H=3/5/8/0 d=3 scr=   0
t= 450s | ME: cr=  357 b=4(10000hp) E/I/T/H=4/16/3/0 d=3 scr= 200 | OPP: cr=  493 b=4(10000hp) E/I/T/H=5/13/14/0 d=3 scr=2600
t= 600s | ME: cr=  517 b=4(10000hp) E/I/T/H=4/5/2/0 d=3 scr= 800 | OPP: cr=  667 b=4(10000hp) E/I/T/H=4/5/23/0 d=3 scr=3400
t= 900s | ME: cr= 1320 b=2( 3942hp) E/I/T/H=4/4/0/0 d=2 scr= 800 | OPP: cr=  709 b=4(10000hp) E/I/T/H=6/22/44/0 d=4 scr=5400
t=1002s | ME: cr=  427 b=0(    0hp) E/I/T/H=2/5/0/0 d=1 scr= 800 | OPP: cr= 1192 b=4(10000hp) E/I/T/H=6/34/44/0 d=5 scr=5400
```

