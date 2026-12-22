# Competitive RTS AI Tournament (`mode=1v1`, `suite=round:7`)

## Standings (Anchored at `hof_r5_opus = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `neon_high` | **2159.3** | 84.4% | 33-5-2 | 74.4 / 120.0 | 0 | 229.2s | 600 cr | 2.3 / 3176 cr | 40.0 |
| **#2** | `opus_med` | **1960.5** | 58.9% | 13-9-18 | 98.5 / 120.0 | 0 | 324.4s | 1499 cr | 2.0 / 3818 cr | 65.2 |
| **#3** | `sonnet_high` | **1952.8** | 57.9% | 20-12-8 | 68.3 / 120.0 | 0 | 279.2s | 809 cr | 2.0 / 3472 cr | 51.7 |
| **#4** | `hof_r5_opus` | **1900.0** | 50.6% | 12-12-16 | 96.4 / 120.0 | 0 | 325.1s | 1200 cr | 1.8 / 3614 cr | 64.8 |
| **#5** | `carbon_med` | **1844.8** | 43.0% | 11-15-14 | 71.6 / 120.0 | 0 | 235.8s | 1122 cr | 2.0 / 3917 cr | 52.2 |
| **#6** | `current` | **1456.2** | 5.2% | 1-37-2 | 46.6 / 120.0 | 0 | 301.4s | 301 cr | 0.6 / 516 cr | 35.4 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `neon_high` | `opus_med` | `sonnet_high` | `hof_r5_opus` | `carbon_med` | `current` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `neon_high` | — | 79.3% | 62.5% | 80.0% | 100.0% | 100.0% |
| `opus_med` | 20.7% | — | 50.5% | 61.9% | 68.4% | 93.2% |
| `sonnet_high` | 37.5% | 49.5% | — | 58.5% | 56.6% | 87.5% |
| `hof_r5_opus` | 20.0% | 38.1% | 41.5% | — | 60.2% | 93.2% |
| `carbon_med` | 0.0% | 31.6% | 43.4% | 39.8% | — | 100.0% |
| `current` | 0.0% | 6.8% | 12.5% | 6.8% | 0.0% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `neon_high`

- **vs `opus_med`** (seed=10703, biome=TemperateTown, dur=225s, my_score=0.0%, my_bldg_hp=0 vs opp=2000, my_fac=None, opp_fac=None, my_scrap=0 vs opp=0, my_derr=2/1058cr vs opp=2/974cr)
```text
t=  60s | ME: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=  100 b=1( 2000hp) E/I/T/H=1/8/0/0 d=0 scr=   0
t= 120s | ME: cr= 1372 b=1( 2000hp) E/I/T/H=2/3/0/0 d=1 scr=   0 | OPP: cr=  162 b=1( 2000hp) E/I/T/H=2/16/0/0 d=1 scr=   0
t= 180s | ME: cr= 2150 b=1( 2000hp) E/I/T/H=2/5/0/0 d=2 scr=   0 | OPP: cr=   62 b=1( 2000hp) E/I/T/H=2/29/0/0 d=1 scr=   0
t= 224s | ME: cr= 2023 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=   0 | OPP: cr=  140 b=1( 2000hp) E/I/T/H=2/29/0/0 d=2 scr=   0
```

- **vs `sonnet_high`** (seed=10703, biome=TemperateTown, dur=621s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("237s"), opp_fac=Some("301s"), my_scrap=0 vs opp=600, my_derr=1/1798cr vs opp=2/2930cr)
```text
t=  60s | ME: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=  160 b=1( 2000hp) E/I/T/H=2/7/0/0 d=0 scr=   0
t= 120s | ME: cr=  972 b=1( 2000hp) E/I/T/H=2/8/0/0 d=1 scr=   0 | OPP: cr=  760 b=1( 2000hp) E/I/T/H=2/8/0/0 d=0 scr=   0
t= 180s | ME: cr= 1752 b=1( 2000hp) E/I/T/H=2/8/0/0 d=1 scr=   0 | OPP: cr=  920 b=1( 2000hp) E/I/T/H=4/6/0/0 d=0 scr=   0
t= 300s | ME: cr=  152 b=2( 5000hp) E/I/T/H=2/10/2/0 d=1 scr=   0 | OPP: cr=  282 b=2( 4999hp) E/I/T/H=4/14/0/0 d=2 scr=   0
t= 450s | ME: cr=   62 b=2( 5000hp) E/I/T/H=1/5/2/0 d=1 scr=   0 | OPP: cr=  122 b=2( 5000hp) E/I/T/H=3/6/4/0 d=2 scr=   0
t= 600s | ME: cr=   12 b=2( 3153hp) E/I/T/H=0/0/0/0 d=1 scr=   0 | OPP: cr=   82 b=2( 5000hp) E/I/T/H=3/6/7/0 d=2 scr= 600
t= 621s | ME: cr=  287 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr=   0 | OPP: cr=   22 b=2( 5000hp) E/I/T/H=3/6/8/0 d=2 scr= 600
```

### `opus_med`

- **vs `neon_high`** (seed=10703, biome=TemperateTown, dur=752s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("274s"), opp_fac=Some("225s"), my_scrap=1400 vs opp=0, my_derr=2/4145cr vs opp=2/4328cr)
```text
t=  60s | ME: cr=  100 b=1( 2000hp) E/I/T/H=1/8/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  322 b=1( 2000hp) E/I/T/H=2/17/0/0 d=1 scr=   0 | OPP: cr=  706 b=1( 2000hp) E/I/T/H=2/10/0/0 d=1 scr=   0
t= 180s | ME: cr= 1102 b=1( 2000hp) E/I/T/H=2/17/0/0 d=1 scr=   0 | OPP: cr= 1855 b=1( 2000hp) E/I/T/H=2/12/0/0 d=2 scr=   0
t= 300s | ME: cr=  329 b=2( 5000hp) E/I/T/H=3/19/1/0 d=2 scr=   0 | OPP: cr=  322 b=2( 5000hp) E/I/T/H=3/15/2/0 d=2 scr=   0
t= 450s | ME: cr=   31 b=2( 5000hp) E/I/T/H=2/9/2/0 d=2 scr= 400 | OPP: cr=   21 b=2( 5000hp) E/I/T/H=3/6/2/0 d=2 scr=   0
t= 600s | ME: cr=  151 b=2( 5000hp) E/I/T/H=2/12/3/0 d=2 scr=1000 | OPP: cr=   93 b=2( 5000hp) E/I/T/H=3/8/3/0 d=2 scr=   0
t= 752s | ME: cr=  357 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1400 | OPP: cr=    9 b=2( 5000hp) E/I/T/H=3/10/4/0 d=2 scr=   0
```

- **vs `neon_high`** (seed=10719, biome=DesertIndustrial, dur=555s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("313s"), opp_fac=Some("245s"), my_scrap=600 vs opp=0, my_derr=1/1363cr vs opp=2/2168cr)
```text
t=  60s | ME: cr=  100 b=1( 2000hp) E/I/T/H=1/8/0/0 d=0 scr=   0 | OPP: cr=  480 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0
t= 120s | ME: cr=   42 b=1( 2000hp) E/I/T/H=2/17/0/0 d=1 scr=   0 | OPP: cr=  871 b=1( 2000hp) E/I/T/H=2/10/0/0 d=1 scr=   0
t= 180s | ME: cr=  822 b=1( 2000hp) E/I/T/H=2/19/0/0 d=1 scr=   0 | OPP: cr= 1651 b=1( 2000hp) E/I/T/H=2/10/0/0 d=1 scr=   0
t= 300s | ME: cr=  182 b=2( 3464hp) E/I/T/H=2/19/0/0 d=1 scr=   0 | OPP: cr=   51 b=2( 5000hp) E/I/T/H=2/11/1/0 d=1 scr=   0
t= 450s | ME: cr=  160 b=2( 5000hp) E/I/T/H=3/1/1/0 d=1 scr= 600 | OPP: cr=   61 b=2( 5000hp) E/I/T/H=3/8/3/0 d=1 scr=   0
t= 554s | ME: cr=   52 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr= 600 | OPP: cr=    4 b=2( 5000hp) E/I/T/H=3/10/5/0 d=2 scr=   0
```

### `sonnet_high`

- **vs `carbon_med`** (seed=10703, biome=TemperateTown, dur=848s, my_score=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=Some("288s"), opp_fac=Some("212s"), my_scrap=1600 vs opp=2325, my_derr=2/4268cr vs opp=2/4790cr)
```text
t=  60s | ME: cr=  160 b=1( 2000hp) E/I/T/H=2/7/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  760 b=1( 2000hp) E/I/T/H=2/8/0/0 d=0 scr=   0 | OPP: cr= 1375 b=1( 1605hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr= 1280 b=1( 2000hp) E/I/T/H=2/6/0/0 d=0 scr=   0 | OPP: cr= 2184 b=1( 2000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=  143 b=2( 5000hp) E/I/T/H=2/11/0/0 d=2 scr=   0 | OPP: cr=   64 b=2( 5000hp) E/I/T/H=3/6/3/0 d=2 scr=   0
t= 450s | ME: cr=   83 b=2( 5000hp) E/I/T/H=2/4/1/0 d=2 scr= 600 | OPP: cr= 1446 b=2( 5000hp) E/I/T/H=3/7/3/0 d=2 scr= 200
t= 600s | ME: cr=  323 b=2( 5000hp) E/I/T/H=2/6/6/0 d=2 scr=1400 | OPP: cr=  626 b=3( 7500hp) E/I/T/H=3/5/2/0 d=2 scr= 200
t= 847s | ME: cr=  303 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1600 | OPP: cr=   12 b=3( 7500hp) E/I/T/H=4/6/7/1 d=2 scr=2325
```

- **vs `carbon_med`** (seed=10719, biome=DesertIndustrial, dur=581s, my_score=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=Some("234s"), opp_fac=Some("257s"), my_scrap=400 vs opp=600, my_derr=1/1588cr vs opp=2/1742cr)
```text
t=  60s | ME: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1103 b=1( 2000hp) E/I/T/H=2/8/0/0 d=1 scr=   0 | OPP: cr=  860 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 180s | ME: cr= 1803 b=1( 2000hp) E/I/T/H=2/6/0/0 d=1 scr=   0 | OPP: cr= 1260 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 300s | ME: cr=   43 b=2( 5000hp) E/I/T/H=2/4/2/0 d=1 scr=   0 | OPP: cr=  375 b=2( 5000hp) E/I/T/H=3/3/1/0 d=1 scr=   0
t= 450s | ME: cr=  113 b=2( 5000hp) E/I/T/H=2/5/1/0 d=1 scr= 200 | OPP: cr=  225 b=2( 5000hp) E/I/T/H=4/7/4/0 d=1 scr=   0
t= 580s | ME: cr=  158 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr= 400 | OPP: cr=  232 b=3( 7500hp) E/I/T/H=4/6/5/0 d=2 scr= 600
```

### `hof_r5_opus`

- **vs `neon_high`** (seed=10703, biome=TemperateTown, dur=664s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("274s"), opp_fac=Some("225s"), my_scrap=1000 vs opp=600, my_derr=2/3611cr vs opp=2/3794cr)
```text
t=  60s | ME: cr=  100 b=1( 2000hp) E/I/T/H=1/8/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  322 b=1( 2000hp) E/I/T/H=2/17/0/0 d=1 scr=   0 | OPP: cr=  706 b=1( 2000hp) E/I/T/H=2/10/0/0 d=1 scr=   0
t= 180s | ME: cr= 1102 b=1( 2000hp) E/I/T/H=2/17/0/0 d=1 scr=   0 | OPP: cr= 1855 b=1( 2000hp) E/I/T/H=2/12/0/0 d=2 scr=   0
t= 300s | ME: cr=  329 b=2( 5000hp) E/I/T/H=3/19/1/0 d=2 scr=   0 | OPP: cr=  322 b=2( 5000hp) E/I/T/H=3/15/2/0 d=2 scr=   0
t= 450s | ME: cr=  269 b=2( 5000hp) E/I/T/H=4/8/5/0 d=2 scr= 600 | OPP: cr=  195 b=2( 4985hp) E/I/T/H=3/4/1/0 d=2 scr=   0
t= 600s | ME: cr=   49 b=2( 5000hp) E/I/T/H=1/2/0/0 d=2 scr=1000 | OPP: cr=  322 b=2( 5000hp) E/I/T/H=3/8/4/0 d=2 scr= 600
t= 663s | ME: cr=   39 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1000 | OPP: cr=  134 b=2( 5000hp) E/I/T/H=3/11/5/0 d=2 scr= 600
```

- **vs `neon_high`** (seed=10719, biome=DesertIndustrial, dur=555s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("313s"), opp_fac=Some("245s"), my_scrap=600 vs opp=0, my_derr=1/1363cr vs opp=2/2168cr)
```text
t=  60s | ME: cr=  100 b=1( 2000hp) E/I/T/H=1/8/0/0 d=0 scr=   0 | OPP: cr=  480 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0
t= 120s | ME: cr=   42 b=1( 2000hp) E/I/T/H=2/17/0/0 d=1 scr=   0 | OPP: cr=  871 b=1( 2000hp) E/I/T/H=2/10/0/0 d=1 scr=   0
t= 180s | ME: cr=  822 b=1( 2000hp) E/I/T/H=2/19/0/0 d=1 scr=   0 | OPP: cr= 1651 b=1( 2000hp) E/I/T/H=2/10/0/0 d=1 scr=   0
t= 300s | ME: cr=  182 b=2( 3464hp) E/I/T/H=2/19/0/0 d=1 scr=   0 | OPP: cr=   51 b=2( 5000hp) E/I/T/H=2/11/1/0 d=1 scr=   0
t= 450s | ME: cr=  160 b=2( 5000hp) E/I/T/H=3/1/1/0 d=1 scr= 600 | OPP: cr=   61 b=2( 5000hp) E/I/T/H=3/8/3/0 d=1 scr=   0
t= 554s | ME: cr=   52 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr= 600 | OPP: cr=    4 b=2( 5000hp) E/I/T/H=3/10/5/0 d=2 scr=   0
```

### `carbon_med`

- **vs `neon_high`** (seed=10703, biome=TemperateTown, dur=998s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("181s"), opp_fac=Some("221s"), my_scrap=1800 vs opp=1400, my_derr=3/5457cr vs opp=3/6411cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1060 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr= 1452 b=1( 2000hp) E/I/T/H=2/2/0/0 d=1 scr=   0
t= 180s | ME: cr=  279 b=2( 4943hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 2410 b=1( 2000hp) E/I/T/H=2/2/0/0 d=2 scr=   0
t= 300s | ME: cr=  279 b=2( 5000hp) E/I/T/H=3/7/4/0 d=2 scr=   0 | OPP: cr=  270 b=2( 5000hp) E/I/T/H=3/10/3/0 d=2 scr=   0
t= 450s | ME: cr= 1219 b=2( 5000hp) E/I/T/H=1/8/3/0 d=2 scr= 400 | OPP: cr=  334 b=2( 5000hp) E/I/T/H=3/4/3/0 d=2 scr= 400
t= 600s | ME: cr=  636 b=2( 5000hp) E/I/T/H=2/5/5/0 d=1 scr=1000 | OPP: cr=  255 b=2( 5000hp) E/I/T/H=3/7/2/0 d=3 scr= 400
t= 900s | ME: cr=   35 b=3( 7500hp) E/I/T/H=0/3/0/0 d=2 scr=1800 | OPP: cr=  264 b=2( 5000hp) E/I/T/H=3/6/4/0 d=2 scr=1400
t= 998s | ME: cr=  148 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1800 | OPP: cr=  238 b=2( 5000hp) E/I/T/H=3/6/7/0 d=2 scr=1400
```

- **vs `neon_high`** (seed=10703, biome=TemperateTown, dur=557s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("195s"), opp_fac=Some("192s"), my_scrap=400 vs opp=600, my_derr=2/3101cr vs opp=2/3155cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1278 b=1( 2000hp) E/I/T/H=2/3/0/0 d=1 scr=   0 | OPP: cr= 1506 b=1( 2000hp) E/I/T/H=2/3/0/0 d=1 scr=   0
t= 180s | ME: cr=  118 b=2( 2682hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr=  371 b=2( 3547hp) E/I/T/H=2/3/0/0 d=2 scr=   0
t= 300s | ME: cr=  118 b=2( 5000hp) E/I/T/H=3/6/4/0 d=2 scr=   0 | OPP: cr=   31 b=2( 5000hp) E/I/T/H=3/9/3/0 d=2 scr=   0
t= 450s | ME: cr=   10 b=2( 5000hp) E/I/T/H=1/5/0/0 d=2 scr= 400 | OPP: cr=   50 b=2( 5000hp) E/I/T/H=3/5/5/0 d=2 scr= 600
t= 557s | ME: cr=   97 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr= 400 | OPP: cr=  291 b=2( 5000hp) E/I/T/H=3/9/6/0 d=2 scr= 600
```

### `current`

- **vs `carbon_med`** (seed=10703, biome=TemperateTown, dur=499s, my_score=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=Some("280s"), opp_fac=Some("180s"), my_scrap=0 vs opp=0, my_derr=0/0cr vs opp=2/2798cr)
```text
t=  60s | ME: cr=  300 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  900 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr= 1280 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr= 1500 b=1( 2000hp) E/I/T/H=3/2/0/0 d=0 scr=   0 | OPP: cr=  260 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=  340 b=2( 5000hp) E/I/T/H=3/4/0/0 d=0 scr=   0 | OPP: cr=  260 b=2( 5000hp) E/I/T/H=3/7/4/0 d=2 scr=   0
t= 450s | ME: cr=   20 b=1( 1005hp) E/I/T/H=0/2/0/0 d=0 scr=   0 | OPP: cr=  420 b=3( 7500hp) E/I/T/H=3/5/2/0 d=2 scr=   0
t= 499s | ME: cr=   30 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr=   0 | OPP: cr=  225 b=3( 7500hp) E/I/T/H=4/6/2/0 d=2 scr=   0
```

- **vs `carbon_med`** (seed=10703, biome=TemperateTown, dur=430s, my_score=0.0%, my_bldg_hp=0 vs opp=7500, my_fac=Some("277s"), opp_fac=Some("190s"), my_scrap=0 vs opp=0, my_derr=0/0cr vs opp=2/2363cr)
```text
t=  60s | ME: cr=  300 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  900 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr= 1376 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0
t= 180s | ME: cr= 1500 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  244 b=2( 3360hp) E/I/T/H=3/3/0/0 d=2 scr=   0
t= 300s | ME: cr=   20 b=2( 5000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  244 b=2( 5000hp) E/I/T/H=3/7/4/0 d=2 scr=   0
t= 429s | ME: cr=   58 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr=   0 | OPP: cr=  240 b=3( 7500hp) E/I/T/H=3/5/4/0 d=2 scr=   0
```

