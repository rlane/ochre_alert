# Competitive Model League — Round 10 (`mode=1v1`, `suite=round:11`)

## Standings (Anchored at `hof_r9_neon = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `hof_r9_neon` | **1900.0** | 65.0% | 19-7-14 | 57.3 / 80.0 | 0 | 227.7s | 1245 cr | 2.3 / 4898 cr | 66.7 |
| **#2** | `carbon_med` | **1857.8** | 58.4% | 17-10-13 | 61.0 / 80.0 | 0 | 195.3s | 1315 cr | 2.2 / 5063 cr | 54.4 |
| **#3** | `sonnet_high` | **1830.3** | 54.5% | 17-14-9 | 56.4 / 80.0 | 0 | 233.2s | 1425 cr | 2.1 / 4467 cr | 64.4 |
| **#4** | `opus_med` | **1796.2** | 48.5% | 7-10-23 | 47.1 / 80.0 | 0 | 209.8s | 1880 cr | 2.7 / 6037 cr | 93.8 |
| **#5** | `neon_high` | **1789.9** | 47.2% | 10-12-18 | 58.4 / 80.0 | 0 | 222.4s | 1050 cr | 2.3 / 5121 cr | 64.4 |
| **#6** | `hof_r8_neon` | **1655.6** | 26.4% | 5-22-13 | 61.3 / 80.0 | 0 | 230.4s | 955 cr | 2.3 / 4798 cr | 82.2 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `hof_r9_neon` | `carbon_med` | `sonnet_high` | `opus_med` | `neon_high` | `hof_r8_neon` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_r9_neon` | — | 52.8% | 69.0% | 56.3% | 52.5% | 94.3% |
| `carbon_med` | 47.2% | — | 40.6% | 53.5% | 61.7% | 89.0% |
| `sonnet_high` | 31.0% | 59.4% | — | 62.4% | 76.2% | 43.7% |
| `opus_med` | 43.7% | 46.5% | 37.6% | — | 56.7% | 58.0% |
| `neon_high` | 47.5% | 38.3% | 23.8% | 43.3% | — | 83.0% |
| `hof_r8_neon` | 5.7% | 11.0% | 56.3% | 42.0% | 17.0% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `hof_r9_neon`

- **vs `neon_high`** (seed=11119, biome=DesertIndustrial, size=192x192, swapped=false, dur=792s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("242s"), opp_fac=Some("225s"), my_scrap=600 vs opp=200, my_derr=1/943cr vs opp=2/3698cr)
```text
t=  60s | ME: cr=  480 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  760 b=1( 2000hp) E/I/T/H=2/7/0/0 d=0 scr=   0 | OPP: cr=  920 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0
t= 180s | ME: cr= 1690 b=1( 2000hp) E/I/T/H=2/7/0/0 d=1 scr=   0 | OPP: cr= 1911 b=1( 2000hp) E/I/T/H=2/5/0/0 d=1 scr=   0
t= 300s | ME: cr=   89 b=2( 5000hp) E/I/T/H=2/9/2/0 d=1 scr=   0 | OPP: cr=   71 b=2( 5000hp) E/I/T/H=2/5/2/0 d=1 scr=   0
t= 450s | ME: cr=   81 b=2( 5000hp) E/I/T/H=3/4/1/0 d=0 scr=   0 | OPP: cr=  231 b=2( 5000hp) E/I/T/H=3/4/5/0 d=2 scr= 200
t= 600s | ME: cr=   46 b=2( 5000hp) E/I/T/H=2/5/0/0 d=0 scr= 200 | OPP: cr=  462 b=2( 5000hp) E/I/T/H=3/3/8/0 d=2 scr= 200
t= 791s | ME: cr=  170 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr= 600 | OPP: cr=  298 b=2( 5000hp) E/I/T/H=3/5/10/0 d=2 scr= 200
```

- **vs `neon_high`** (seed=11119, biome=DesertIndustrial, size=192x192, swapped=true, dur=648s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("221s"), opp_fac=Some("218s"), my_scrap=600 vs opp=0, my_derr=1/1132cr vs opp=2/2864cr)
```text
t=  60s | ME: cr=  480 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1191 b=1( 2000hp) E/I/T/H=2/7/0/0 d=1 scr=   0 | OPP: cr= 1160 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 180s | ME: cr= 1971 b=1( 2000hp) E/I/T/H=2/7/0/0 d=1 scr=   0 | OPP: cr= 2005 b=1( 2000hp) E/I/T/H=2/4/0/0 d=1 scr=   0
t= 300s | ME: cr=  371 b=2( 5000hp) E/I/T/H=2/9/2/0 d=1 scr=   0 | OPP: cr=   85 b=2( 5000hp) E/I/T/H=2/5/3/0 d=1 scr=   0
t= 450s | ME: cr=   64 b=2( 5000hp) E/I/T/H=3/6/2/0 d=0 scr= 600 | OPP: cr=  103 b=2( 5000hp) E/I/T/H=2/4/6/0 d=2 scr=   0
t= 600s | ME: cr=   43 b=2( 3767hp) E/I/T/H=0/4/0/0 d=0 scr= 600 | OPP: cr=  691 b=2( 5000hp) E/I/T/H=3/3/7/0 d=2 scr=   0
t= 648s | ME: cr=   25 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr= 600 | OPP: cr=  367 b=2( 5000hp) E/I/T/H=3/5/8/0 d=2 scr=   0
```

### `carbon_med`

- **vs `neon_high`** (seed=11119, biome=DesertIndustrial, size=192x192, swapped=false, dur=984s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("199s"), opp_fac=Some("224s"), my_scrap=1400 vs opp=1600, my_derr=1/2611cr vs opp=2/3491cr)
```text
t=  60s | ME: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1485 b=1( 2000hp) E/I/T/H=2/3/0/0 d=1 scr=   0 | OPP: cr= 1146 b=1( 2000hp) E/I/T/H=2/4/0/0 d=1 scr=   0
t= 180s | ME: cr=   65 b=2( 2689hp) E/I/T/H=2/3/0/0 d=1 scr=   0 | OPP: cr= 1926 b=1( 2000hp) E/I/T/H=2/4/0/0 d=1 scr=   0
t= 300s | ME: cr=  265 b=2( 5000hp) E/I/T/H=2/5/3/0 d=1 scr=   0 | OPP: cr=    6 b=2( 5000hp) E/I/T/H=2/4/2/0 d=1 scr=   0
t= 450s | ME: cr=  386 b=2( 5000hp) E/I/T/H=3/2/5/0 d=1 scr= 200 | OPP: cr=   22 b=2( 5000hp) E/I/T/H=2/3/3/0 d=1 scr=   0
t= 600s | ME: cr=  282 b=2( 5000hp) E/I/T/H=3/3/4/0 d=1 scr=1200 | OPP: cr=   12 b=2( 5000hp) E/I/T/H=2/4/3/0 d=1 scr= 200
t= 900s | ME: cr=   73 b=2( 4939hp) E/I/T/H=1/2/2/0 d=0 scr=1400 | OPP: cr=  680 b=2( 5000hp) E/I/T/H=3/3/6/0 d=2 scr=1400
t= 983s | ME: cr=  151 b=0(    0hp) E/I/T/H=0/0/1/0 d=0 scr=1400 | OPP: cr=  678 b=2( 5000hp) E/I/T/H=2/5/9/0 d=2 scr=1600
```

- **vs `neon_high`** (seed=11147, biome=SnowyAlpine, size=256x256, swapped=false, dur=731s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("192s"), opp_fac=Some("223s"), my_scrap=800 vs opp=400, my_derr=2/4181cr vs opp=2/4025cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1378 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1207 b=1( 2000hp) E/I/T/H=3/5/0/0 d=1 scr=   0
t= 180s | ME: cr=  332 b=2( 3478hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1907 b=1( 2000hp) E/I/T/H=3/5/0/0 d=1 scr=   0
t= 300s | ME: cr=  332 b=2( 5000hp) E/I/T/H=3/5/4/0 d=2 scr=   0 | OPP: cr=  175 b=2( 5000hp) E/I/T/H=3/5/3/0 d=2 scr=   0
t= 450s | ME: cr=   12 b=2( 5000hp) E/I/T/H=3/6/3/0 d=2 scr= 400 | OPP: cr=   39 b=2( 5000hp) E/I/T/H=2/3/8/0 d=2 scr= 400
t= 600s | ME: cr=  140 b=2( 5000hp) E/I/T/H=1/2/2/0 d=2 scr= 800 | OPP: cr=  232 b=2( 5000hp) E/I/T/H=3/4/6/0 d=2 scr= 400
t= 731s | ME: cr=  315 b=0(    0hp) E/I/T/H=0/0/1/0 d=2 scr= 800 | OPP: cr=  495 b=2( 5000hp) E/I/T/H=3/3/8/0 d=2 scr= 400
```

### `sonnet_high`

- **vs `neon_high`** (seed=11119, biome=DesertIndustrial, size=192x192, swapped=false, dur=613s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("236s"), opp_fac=Some("221s"), my_scrap=0 vs opp=600, my_derr=1/1039cr vs opp=2/2750cr)
```text
t=  60s | ME: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1000 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0 | OPP: cr= 1346 b=1( 2000hp) E/I/T/H=2/4/0/0 d=1 scr=   0
t= 180s | ME: cr= 1777 b=1( 2000hp) E/I/T/H=2/6/0/0 d=1 scr=   0 | OPP: cr= 1966 b=1( 2000hp) E/I/T/H=2/5/0/0 d=1 scr=   0
t= 300s | ME: cr=   17 b=2( 5000hp) E/I/T/H=2/4/1/0 d=1 scr=   0 | OPP: cr=  126 b=2( 5000hp) E/I/T/H=2/5/2/0 d=1 scr=   0
t= 450s | ME: cr=  149 b=2( 5000hp) E/I/T/H=3/5/2/0 d=0 scr=   0 | OPP: cr=  284 b=2( 5000hp) E/I/T/H=3/5/4/0 d=2 scr= 200
t= 600s | ME: cr=   36 b=1( 1357hp) E/I/T/H=0/0/0/0 d=0 scr=   0 | OPP: cr=   48 b=2( 5000hp) E/I/T/H=3/5/6/0 d=2 scr= 600
t= 612s | ME: cr=   62 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr=   0 | OPP: cr=  249 b=2( 5000hp) E/I/T/H=3/5/6/0 d=2 scr= 600
```

- **vs `carbon_med`** (seed=11103, biome=TemperateTown, size=256x256, swapped=false, dur=645s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("203s"), opp_fac=Some("182s"), my_scrap=400 vs opp=400, my_derr=2/3626cr vs opp=2/3641cr)
```text
t=  60s | ME: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1313 b=1( 2000hp) E/I/T/H=2/5/0/0 d=1 scr=   0 | OPP: cr= 1060 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 180s | ME: cr=  231 b=2( 2188hp) E/I/T/H=2/5/0/0 d=2 scr=   0 | OPP: cr=  228 b=2( 4679hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=  151 b=2( 5000hp) E/I/T/H=2/5/4/0 d=2 scr=   0 | OPP: cr=  228 b=2( 5000hp) E/I/T/H=3/7/4/0 d=2 scr=   0
t= 450s | ME: cr=  162 b=2( 5000hp) E/I/T/H=2/3/3/0 d=2 scr=   0 | OPP: cr=  405 b=2( 5000hp) E/I/T/H=2/3/6/0 d=2 scr=   0
t= 600s | ME: cr=   95 b=2( 5000hp) E/I/T/H=0/1/1/0 d=2 scr= 200 | OPP: cr=  332 b=2( 5000hp) E/I/T/H=2/5/7/0 d=2 scr=   0
t= 645s | ME: cr=  435 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr= 400 | OPP: cr=   72 b=2( 5000hp) E/I/T/H=2/7/9/0 d=2 scr= 400
```

### `opus_med`

- **vs `carbon_med`** (seed=11103, biome=TemperateTown, size=256x256, swapped=true, dur=956s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("194s"), opp_fac=Some("193s"), my_scrap=200 vs opp=3000, my_derr=2/5438cr vs opp=2/5510cr)
```text
t=  60s | ME: cr=  480 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1338 b=1( 2000hp) E/I/T/H=2/4/0/0 d=1 scr=   0 | OPP: cr= 1298 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr=  261 b=2( 3320hp) E/I/T/H=2/4/0/0 d=2 scr=   0 | OPP: cr=  231 b=2( 2664hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=   21 b=2( 5000hp) E/I/T/H=2/10/3/0 d=2 scr=   0 | OPP: cr=  231 b=2( 5000hp) E/I/T/H=3/6/4/0 d=2 scr=   0
t= 450s | ME: cr=   58 b=2( 5000hp) E/I/T/H=0/2/2/0 d=2 scr=   0 | OPP: cr=  251 b=2( 5000hp) E/I/T/H=3/9/6/0 d=2 scr= 600
t= 600s | ME: cr=   76 b=2( 4456hp) E/I/T/H=0/2/1/0 d=2 scr=   0 | OPP: cr=  292 b=2( 5000hp) E/I/T/H=3/7/7/0 d=2 scr=1200
t= 900s | ME: cr=    8 b=2( 3825hp) E/I/T/H=0/3/1/0 d=2 scr= 200 | OPP: cr=  255 b=2( 5000hp) E/I/T/H=2/4/8/0 d=2 scr=2400
t= 956s | ME: cr=    7 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr= 200 | OPP: cr= 1130 b=2( 5000hp) E/I/T/H=2/4/9/0 d=2 scr=3000
```

- **vs `carbon_med`** (seed=11119, biome=DesertIndustrial, size=192x192, swapped=false, dur=897s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("229s"), opp_fac=Some("206s"), my_scrap=1200 vs opp=2000, my_derr=2/3428cr vs opp=2/2351cr)
```text
t=  60s | ME: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1304 b=1( 2000hp) E/I/T/H=2/5/0/0 d=1 scr=   0 | OPP: cr= 1469 b=1( 2000hp) E/I/T/H=2/3/0/0 d=1 scr=   0
t= 180s | ME: cr= 2084 b=1( 2000hp) E/I/T/H=2/4/0/0 d=1 scr=   0 | OPP: cr= 2169 b=1( 2000hp) E/I/T/H=2/3/0/0 d=1 scr=   0
t= 300s | ME: cr=  324 b=2( 5000hp) E/I/T/H=2/8/2/0 d=1 scr=   0 | OPP: cr=  169 b=2( 5000hp) E/I/T/H=2/5/3/0 d=1 scr=   0
t= 450s | ME: cr=  317 b=2( 5000hp) E/I/T/H=2/6/3/0 d=1 scr= 200 | OPP: cr=  207 b=2( 5000hp) E/I/T/H=3/2/7/0 d=1 scr= 200
t= 600s | ME: cr=  147 b=2( 5000hp) E/I/T/H=2/7/4/0 d=1 scr=1000 | OPP: cr=  258 b=2( 5000hp) E/I/T/H=2/2/3/0 d=1 scr= 200
t= 897s | ME: cr=   15 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr=1200 | OPP: cr=   68 b=2( 5000hp) E/I/T/H=4/10/9/0 d=1 scr=2000
```

### `neon_high`

- **vs `carbon_med`** (seed=11103, biome=TemperateTown, size=256x256, swapped=true, dur=641s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("250s"), opp_fac=Some("182s"), my_scrap=600 vs opp=1600, my_derr=2/3278cr vs opp=3/3897cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1232 b=1( 2000hp) E/I/T/H=3/4/0/0 d=1 scr=   0 | OPP: cr= 1060 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 180s | ME: cr= 1932 b=1( 2000hp) E/I/T/H=3/4/0/0 d=1 scr=   0 | OPP: cr=  272 b=2( 4649hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=   34 b=2( 5000hp) E/I/T/H=3/5/3/0 d=2 scr=   0 | OPP: cr=  272 b=2( 5000hp) E/I/T/H=3/7/4/0 d=2 scr=   0
t= 450s | ME: cr=  169 b=2( 5000hp) E/I/T/H=3/3/5/0 d=2 scr= 400 | OPP: cr=  347 b=2( 5000hp) E/I/T/H=3/2/6/0 d=2 scr=   0
t= 600s | ME: cr=  145 b=2( 5000hp) E/I/T/H=2/2/0/0 d=2 scr= 600 | OPP: cr=  356 b=2( 5000hp) E/I/T/H=3/10/10/0 d=2 scr=1600
t= 641s | ME: cr=  294 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr= 600 | OPP: cr=  871 b=2( 5000hp) E/I/T/H=3/10/11/0 d=3 scr=1600
```

- **vs `carbon_med`** (seed=11119, biome=DesertIndustrial, size=192x192, swapped=true, dur=543s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("227s"), opp_fac=Some("206s"), my_scrap=400 vs opp=600, my_derr=1/1354cr vs opp=2/1844cr)
```text
t=  60s | ME: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1000 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr= 1389 b=1( 2000hp) E/I/T/H=2/3/0/0 d=1 scr=   0
t= 180s | ME: cr= 1886 b=1( 2000hp) E/I/T/H=2/5/0/0 d=1 scr=   0 | OPP: cr= 2169 b=1( 2000hp) E/I/T/H=2/3/0/0 d=1 scr=   0
t= 300s | ME: cr=   46 b=2( 5000hp) E/I/T/H=2/5/2/0 d=1 scr=   0 | OPP: cr=  169 b=2( 5000hp) E/I/T/H=2/5/3/0 d=1 scr=   0
t= 450s | ME: cr=  374 b=2( 5000hp) E/I/T/H=2/4/1/0 d=1 scr=   0 | OPP: cr=   57 b=2( 5000hp) E/I/T/H=3/8/7/0 d=1 scr= 600
t= 542s | ME: cr=  379 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr= 400 | OPP: cr=  616 b=2( 5000hp) E/I/T/H=3/4/9/0 d=2 scr= 600
```

### `hof_r8_neon`

- **vs `neon_high`** (seed=11103, biome=TemperateTown, size=256x256, swapped=false, dur=927s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("249s"), opp_fac=Some("196s"), my_scrap=1600 vs opp=800, my_derr=2/5168cr vs opp=2/5297cr)
```text
t=  60s | ME: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1292 b=1( 2000hp) E/I/T/H=2/3/0/0 d=1 scr=   0 | OPP: cr= 1286 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr= 1592 b=1( 2000hp) E/I/T/H=2/10/0/0 d=1 scr=   0 | OPP: cr=  113 b=2( 2664hp) E/I/T/H=3/5/0/0 d=2 scr=   0
t= 300s | ME: cr=  224 b=2( 5000hp) E/I/T/H=3/13/2/0 d=2 scr=   0 | OPP: cr=   33 b=2( 5000hp) E/I/T/H=3/5/4/0 d=2 scr=   0
t= 450s | ME: cr=  213 b=2( 5000hp) E/I/T/H=3/5/4/0 d=2 scr= 400 | OPP: cr=   88 b=2( 5000hp) E/I/T/H=3/6/5/0 d=2 scr=   0
t= 600s | ME: cr=  405 b=2( 5000hp) E/I/T/H=3/7/3/0 d=2 scr=1000 | OPP: cr=   97 b=2( 5000hp) E/I/T/H=3/5/2/0 d=2 scr=   0
t= 900s | ME: cr=  165 b=2( 3862hp) E/I/T/H=0/0/1/0 d=2 scr=1600 | OPP: cr=  493 b=2( 5000hp) E/I/T/H=3/6/10/0 d=2 scr= 800
t= 927s | ME: cr=   93 b=0(    0hp) E/I/T/H=1/0/1/0 d=2 scr=1600 | OPP: cr=  861 b=2( 5000hp) E/I/T/H=3/6/10/0 d=2 scr= 800
```

- **vs `neon_high`** (seed=11119, biome=DesertIndustrial, size=192x192, swapped=false, dur=852s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("248s"), opp_fac=Some("250s"), my_scrap=0 vs opp=1400, my_derr=1/1954cr vs opp=2/3215cr)
```text
t=  60s | ME: cr=  480 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  837 b=1( 2000hp) E/I/T/H=2/10/0/0 d=1 scr=   0 | OPP: cr=  600 b=1( 2000hp) E/I/T/H=2/9/0/0 d=0 scr=   0
t= 180s | ME: cr= 1617 b=1( 2000hp) E/I/T/H=2/10/0/0 d=1 scr=   0 | OPP: cr= 1591 b=1( 2000hp) E/I/T/H=2/9/0/0 d=1 scr=   0
t= 300s | ME: cr=   17 b=2( 5000hp) E/I/T/H=2/11/1/0 d=1 scr=   0 | OPP: cr=  151 b=2( 5000hp) E/I/T/H=2/9/1/0 d=1 scr=   0
t= 450s | ME: cr=  285 b=2( 5000hp) E/I/T/H=3/7/3/0 d=1 scr=   0 | OPP: cr=  510 b=2( 5000hp) E/I/T/H=3/4/3/0 d=1 scr=   0
t= 600s | ME: cr=  365 b=2( 5000hp) E/I/T/H=3/5/0/0 d=1 scr=   0 | OPP: cr=  396 b=2( 5000hp) E/I/T/H=3/5/6/0 d=1 scr= 600
t= 851s | ME: cr=   14 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr=   0 | OPP: cr=   83 b=2( 5000hp) E/I/T/H=3/2/9/0 d=2 scr=1400
```

