# Competitive RTS AI Tournament (`mode=1v1`, `suite=round:8`)

## Standings (Anchored at `hof_r5_opus = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `neon_high` | **2152.1** | 82.7% | 32-5-3 | 75.8 / 120.0 | 0 | 242.8s | 665 cr | 2.4 / 3712 cr | 47.0 |
| **#2** | `sonnet_high` | **2010.1** | 65.0% | 23-10-7 | 68.5 / 120.0 | 0 | 267.6s | 860 cr | 2.0 / 3871 cr | 53.9 |
| **#3** | `opus_med` | **1905.0** | 50.5% | 11-13-16 | 96.6 / 120.0 | 0 | 316.5s | 1555 cr | 2.0 / 3893 cr | 71.3 |
| **#4** | `hof_r5_opus` | **1900.0** | 50.0% | 12-13-15 | 95.3 / 120.0 | 0 | 316.5s | 1490 cr | 1.8 / 3586 cr | 66.2 |
| **#5** | `carbon_med` | **1870.0** | 45.8% | 14-16-10 | 80.7 / 120.0 | 0 | 233.4s | 805 cr | 2.2 / 4017 cr | 49.2 |
| **#6** | `current` | **1491.9** | 6.0% | 2-37-1 | 48.1 / 120.0 | 0 | 292.4s | 240 cr | 0.8 / 810 cr | 34.6 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `neon_high` | `sonnet_high` | `opus_med` | `hof_r5_opus` | `carbon_med` | `current` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `neon_high` | — | 75.0% | 71.8% | 75.0% | 91.9% | 100.0% |
| `sonnet_high` | 25.0% | — | 65.5% | 77.9% | 81.5% | 75.0% |
| `opus_med` | 28.2% | 34.5% | — | 47.9% | 46.8% | 94.9% |
| `hof_r5_opus` | 25.0% | 22.1% | 52.1% | — | 51.0% | 100.0% |
| `carbon_med` | 8.1% | 18.5% | 53.2% | 49.0% | — | 100.0% |
| `current` | 0.0% | 25.0% | 5.1% | 0.0% | 0.0% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `neon_high`

- **vs `opus_med`** (seed=10847, biome=SnowyAlpine, dur=484s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=None, opp_fac=Some("331s"), my_scrap=0 vs opp=0, my_derr=2/2600cr vs opp=2/2489cr)
```text
t=  60s | ME: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=  100 b=1( 2000hp) E/I/T/H=1/8/0/0 d=0 scr=   0
t= 120s | ME: cr= 1047 b=1( 2000hp) E/I/T/H=2/5/0/0 d=1 scr=   0 | OPP: cr=  162 b=1( 2000hp) E/I/T/H=2/17/0/0 d=1 scr=   0
t= 180s | ME: cr= 1899 b=1( 2000hp) E/I/T/H=1/8/0/0 d=2 scr=   0 | OPP: cr=   62 b=1( 2000hp) E/I/T/H=2/27/0/0 d=1 scr=   0
t= 300s | ME: cr= 1123 b=1( 1473hp) E/I/T/H=1/4/0/0 d=2 scr=   0 | OPP: cr= 2110 b=1( 2000hp) E/I/T/H=2/16/0/0 d=2 scr=   0
t= 450s | ME: cr=   52 b=1(  467hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr=   90 b=2( 5000hp) E/I/T/H=3/20/2/0 d=2 scr=   0
t= 483s | ME: cr=   40 b=0(    0hp) E/I/T/H=2/6/0/0 d=2 scr=   0 | OPP: cr=   71 b=2( 5000hp) E/I/T/H=3/22/3/0 d=2 scr=   0
```

- **vs `sonnet_high`** (seed=10847, biome=SnowyAlpine, dur=798s, my_score=0.0%, my_bldg_hp=0 vs opp=4732, my_fac=Some("205s"), opp_fac=Some("273s"), my_scrap=200 vs opp=1600, my_derr=2/4601cr vs opp=2/4280cr)
```text
t=  60s | ME: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0
t= 120s | ME: cr= 1026 b=1( 2000hp) E/I/T/H=2/6/0/0 d=1 scr=   0 | OPP: cr= 1000 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0
t= 180s | ME: cr= 2172 b=1( 2000hp) E/I/T/H=2/8/0/0 d=2 scr=   0 | OPP: cr=  844 b=1( 2000hp) E/I/T/H=4/15/0/0 d=1 scr=   0
t= 300s | ME: cr=  112 b=2( 5000hp) E/I/T/H=3/9/3/0 d=2 scr=   0 | OPP: cr=  250 b=2( 5000hp) E/I/T/H=4/14/1/0 d=2 scr=   0
t= 450s | ME: cr=   32 b=2( 5000hp) E/I/T/H=3/9/2/0 d=2 scr=   0 | OPP: cr=   58 b=2( 4784hp) E/I/T/H=1/3/2/0 d=2 scr=   0
t= 600s | ME: cr=   72 b=2( 5000hp) E/I/T/H=3/7/3/0 d=2 scr= 200 | OPP: cr=  198 b=2( 4732hp) E/I/T/H=2/5/4/0 d=2 scr=1000
t= 798s | ME: cr=  196 b=0(    0hp) E/I/T/H=0/0/1/0 d=2 scr= 200 | OPP: cr=  396 b=2( 4732hp) E/I/T/H=2/6/7/0 d=2 scr=1600
```

### `sonnet_high`

- **vs `neon_high`** (seed=10803, biome=TemperateTown, dur=616s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("273s"), opp_fac=Some("205s"), my_scrap=400 vs opp=200, my_derr=2/3188cr vs opp=2/3509cr)
```text
t=  60s | ME: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1000 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr= 1026 b=1( 2000hp) E/I/T/H=2/6/0/0 d=1 scr=   0
t= 180s | ME: cr=  844 b=1( 2000hp) E/I/T/H=4/15/0/0 d=1 scr=   0 | OPP: cr= 2172 b=1( 2000hp) E/I/T/H=2/8/0/0 d=2 scr=   0
t= 300s | ME: cr=  250 b=2( 5000hp) E/I/T/H=4/14/1/0 d=2 scr=   0 | OPP: cr=  112 b=2( 5000hp) E/I/T/H=3/9/3/0 d=2 scr=   0
t= 450s | ME: cr=    6 b=2( 5000hp) E/I/T/H=4/6/1/0 d=2 scr=   0 | OPP: cr=   99 b=2( 5000hp) E/I/T/H=2/9/7/0 d=2 scr=   0
t= 600s | ME: cr=  213 b=1( 2810hp) E/I/T/H=0/0/0/0 d=2 scr= 400 | OPP: cr=  754 b=2( 5000hp) E/I/T/H=3/7/5/0 d=2 scr= 200
t= 616s | ME: cr=   71 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr= 400 | OPP: cr= 1012 b=2( 5000hp) E/I/T/H=3/7/5/0 d=2 scr= 200
```

- **vs `neon_high`** (seed=10803, biome=TemperateTown, dur=719s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("302s"), opp_fac=Some("246s"), my_scrap=0 vs opp=1400, my_derr=1/2005cr vs opp=2/3410cr)
```text
t=  60s | ME: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  660 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  967 b=1( 2000hp) E/I/T/H=2/8/0/0 d=1 scr=   0
t= 180s | ME: cr=  927 b=1( 2000hp) E/I/T/H=3/16/0/0 d=1 scr=   0 | OPP: cr= 1647 b=1( 2000hp) E/I/T/H=2/8/0/0 d=1 scr=   0
t= 300s | ME: cr=  207 b=2( 4837hp) E/I/T/H=3/12/0/0 d=1 scr=   0 | OPP: cr=  107 b=2( 5000hp) E/I/T/H=3/8/2/0 d=1 scr=   0
t= 450s | ME: cr=  392 b=2( 5000hp) E/I/T/H=3/6/2/0 d=1 scr=   0 | OPP: cr=   13 b=2( 5000hp) E/I/T/H=3/6/2/0 d=2 scr=   0
t= 600s | ME: cr=  123 b=2( 5000hp) E/I/T/H=3/5/2/0 d=1 scr=   0 | OPP: cr=  124 b=2( 5000hp) E/I/T/H=3/8/5/0 d=2 scr=1400
t= 719s | ME: cr=   58 b=0(    0hp) E/I/T/H=0/0/1/0 d=1 scr=   0 | OPP: cr=  257 b=2( 5000hp) E/I/T/H=3/8/4/0 d=2 scr=1400
```

### `opus_med`

- **vs `neon_high`** (seed=10803, biome=TemperateTown, dur=802s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("323s"), opp_fac=Some("306s"), my_scrap=1600 vs opp=600, my_derr=2/4436cr vs opp=2/4508cr)
```text
t=  60s | ME: cr=  100 b=1( 2000hp) E/I/T/H=1/8/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  162 b=1( 2000hp) E/I/T/H=2/17/0/0 d=1 scr=   0 | OPP: cr= 1207 b=1( 2000hp) E/I/T/H=2/3/0/0 d=1 scr=   0
t= 180s | ME: cr=   62 b=1( 2000hp) E/I/T/H=2/27/0/0 d=1 scr=   0 | OPP: cr= 1479 b=1( 2000hp) E/I/T/H=3/10/0/0 d=2 scr=   0
t= 300s | ME: cr=   26 b=2( 2199hp) E/I/T/H=2/14/0/0 d=2 scr=   0 | OPP: cr=  159 b=2( 3923hp) E/I/T/H=3/10/0/0 d=2 scr=   0
t= 450s | ME: cr=   86 b=2( 5000hp) E/I/T/H=3/13/3/0 d=2 scr=   0 | OPP: cr=  219 b=2( 5000hp) E/I/T/H=3/7/2/0 d=2 scr=   0
t= 600s | ME: cr=  237 b=2( 5000hp) E/I/T/H=1/7/2/0 d=2 scr= 800 | OPP: cr=  262 b=2( 5000hp) E/I/T/H=3/7/1/0 d=2 scr=   0
t= 801s | ME: cr=   72 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1600 | OPP: cr=  611 b=2( 5000hp) E/I/T/H=3/6/5/0 d=2 scr= 600
```

- **vs `neon_high`** (seed=10819, biome=DesertIndustrial, dur=588s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("300s"), opp_fac=Some("237s"), my_scrap=800 vs opp=200, my_derr=1/1651cr vs opp=2/2117cr)
```text
t=  60s | ME: cr=  100 b=1( 2000hp) E/I/T/H=1/8/0/0 d=0 scr=   0 | OPP: cr=  480 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0
t= 120s | ME: cr=  202 b=1( 2000hp) E/I/T/H=2/17/0/0 d=1 scr=   0 | OPP: cr=  983 b=1( 2000hp) E/I/T/H=2/10/0/0 d=1 scr=   0
t= 180s | ME: cr=  982 b=1( 2000hp) E/I/T/H=2/17/0/0 d=1 scr=   0 | OPP: cr= 1763 b=1( 2000hp) E/I/T/H=2/10/0/0 d=1 scr=   0
t= 300s | ME: cr=  342 b=2( 5000hp) E/I/T/H=2/17/0/0 d=1 scr=   0 | OPP: cr=   63 b=2( 5000hp) E/I/T/H=2/12/2/0 d=1 scr=   0
t= 450s | ME: cr=   72 b=2( 5000hp) E/I/T/H=3/6/4/0 d=1 scr= 200 | OPP: cr=  188 b=2( 5000hp) E/I/T/H=3/4/3/0 d=1 scr=   0
t= 588s | ME: cr=  193 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr= 800 | OPP: cr=  820 b=2( 5000hp) E/I/T/H=3/8/6/0 d=2 scr= 200
```

### `hof_r5_opus`

- **vs `neon_high`** (seed=10803, biome=TemperateTown, dur=491s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("264s"), opp_fac=Some("225s"), my_scrap=200 vs opp=0, my_derr=2/2573cr vs opp=2/2753cr)
```text
t=  60s | ME: cr=  100 b=1( 2000hp) E/I/T/H=1/8/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  242 b=1( 2000hp) E/I/T/H=2/17/0/0 d=1 scr=   0 | OPP: cr=  786 b=1( 2000hp) E/I/T/H=2/9/0/0 d=1 scr=   0
t= 180s | ME: cr= 1022 b=1( 2000hp) E/I/T/H=2/18/0/0 d=1 scr=   0 | OPP: cr= 1852 b=1( 2000hp) E/I/T/H=2/12/0/0 d=2 scr=   0
t= 300s | ME: cr=  329 b=2( 5000hp) E/I/T/H=3/19/1/0 d=2 scr=   0 | OPP: cr=  112 b=2( 5000hp) E/I/T/H=3/13/3/0 d=2 scr=   0
t= 450s | ME: cr=   46 b=2( 5000hp) E/I/T/H=2/1/0/0 d=2 scr= 200 | OPP: cr=  112 b=2( 5000hp) E/I/T/H=3/13/5/0 d=2 scr=   0
t= 490s | ME: cr=  296 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr= 200 | OPP: cr=  202 b=2( 5000hp) E/I/T/H=3/14/5/0 d=2 scr=   0
```

- **vs `neon_high`** (seed=10803, biome=TemperateTown, dur=800s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("323s"), opp_fac=Some("306s"), my_scrap=800 vs opp=1000, my_derr=2/4424cr vs opp=2/4496cr)
```text
t=  60s | ME: cr=  100 b=1( 2000hp) E/I/T/H=1/8/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  162 b=1( 2000hp) E/I/T/H=2/17/0/0 d=1 scr=   0 | OPP: cr= 1207 b=1( 2000hp) E/I/T/H=2/3/0/0 d=1 scr=   0
t= 180s | ME: cr=   62 b=1( 2000hp) E/I/T/H=2/27/0/0 d=1 scr=   0 | OPP: cr= 1479 b=1( 2000hp) E/I/T/H=3/10/0/0 d=2 scr=   0
t= 300s | ME: cr=   26 b=2( 2199hp) E/I/T/H=2/14/0/0 d=2 scr=   0 | OPP: cr=  159 b=2( 3923hp) E/I/T/H=3/10/0/0 d=2 scr=   0
t= 450s | ME: cr=  215 b=2( 5000hp) E/I/T/H=3/14/1/0 d=2 scr= 400 | OPP: cr=  368 b=2( 5000hp) E/I/T/H=3/9/2/0 d=2 scr=   0
t= 600s | ME: cr=  175 b=2( 5000hp) E/I/T/H=4/14/1/0 d=2 scr= 400 | OPP: cr=  288 b=2( 5000hp) E/I/T/H=3/12/4/0 d=2 scr= 400
t= 799s | ME: cr=   45 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr= 800 | OPP: cr=   76 b=2( 5000hp) E/I/T/H=3/8/4/0 d=2 scr=1000
```

### `carbon_med`

- **vs `neon_high`** (seed=10803, biome=TemperateTown, dur=729s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("204s"), opp_fac=Some("200s"), my_scrap=1600 vs opp=2000, my_derr=2/4175cr vs opp=2/4157cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1378 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1506 b=1( 2000hp) E/I/T/H=2/3/0/0 d=1 scr=   0
t= 180s | ME: cr=  344 b=2( 3234hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr=  187 b=2( 2521hp) E/I/T/H=2/5/0/0 d=2 scr=   0
t= 300s | ME: cr=  344 b=2( 5000hp) E/I/T/H=3/7/4/0 d=2 scr=   0 | OPP: cr=  247 b=2( 5000hp) E/I/T/H=3/12/3/0 d=2 scr=   0
t= 450s | ME: cr=   84 b=2( 5000hp) E/I/T/H=4/11/4/0 d=2 scr= 800 | OPP: cr=  147 b=2( 5000hp) E/I/T/H=2/3/4/0 d=2 scr= 600
t= 600s | ME: cr=   71 b=2( 5000hp) E/I/T/H=4/12/1/0 d=2 scr=1600 | OPP: cr=  207 b=2( 5000hp) E/I/T/H=3/7/4/0 d=2 scr=1400
t= 728s | ME: cr=  172 b=0(    0hp) E/I/T/H=0/1/0/0 d=2 scr=1600 | OPP: cr=  501 b=2( 5000hp) E/I/T/H=3/7/6/0 d=2 scr=2000
```

- **vs `neon_high`** (seed=10803, biome=TemperateTown, dur=820s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("177s"), opp_fac=Some("232s"), my_scrap=1000 vs opp=2200, my_derr=2/4688cr vs opp=2/4574cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1060 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr= 1446 b=1( 2000hp) E/I/T/H=2/3/0/0 d=1 scr=   0
t= 180s | ME: cr=  304 b=2( 5000hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr= 1990 b=1( 2000hp) E/I/T/H=2/7/0/0 d=2 scr=   0
t= 300s | ME: cr=  304 b=2( 5000hp) E/I/T/H=3/7/4/0 d=2 scr=   0 | OPP: cr=   10 b=2( 5000hp) E/I/T/H=3/12/2/0 d=2 scr=   0
t= 450s | ME: cr=  361 b=2( 5000hp) E/I/T/H=4/11/6/0 d=2 scr= 800 | OPP: cr=  302 b=2( 5000hp) E/I/T/H=3/4/2/0 d=2 scr= 200
t= 600s | ME: cr=  261 b=2( 5000hp) E/I/T/H=4/5/2/0 d=2 scr=1000 | OPP: cr=  151 b=2( 5000hp) E/I/T/H=3/10/4/0 d=2 scr=2000
t= 820s | ME: cr=  216 b=0(    0hp) E/I/T/H=0/1/1/0 d=2 scr=1000 | OPP: cr=  190 b=2( 5000hp) E/I/T/H=3/7/5/0 d=2 scr=2200
```

### `current`

- **vs `neon_high`** (seed=10803, biome=TemperateTown, dur=590s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("280s"), opp_fac=Some("205s"), my_scrap=400 vs opp=800, my_derr=1/949cr vs opp=2/3353cr)
```text
t=  60s | ME: cr=  300 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  900 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr= 1026 b=1( 2000hp) E/I/T/H=2/8/0/0 d=1 scr=   0
t= 180s | ME: cr= 1500 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr= 2171 b=1( 2000hp) E/I/T/H=2/8/0/0 d=2 scr=   0
t= 300s | ME: cr=   20 b=2( 5000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=   31 b=2( 5000hp) E/I/T/H=3/5/3/0 d=2 scr=   0
t= 450s | ME: cr=  178 b=2( 5000hp) E/I/T/H=3/7/2/0 d=1 scr= 400 | OPP: cr=  254 b=2( 5000hp) E/I/T/H=3/8/4/0 d=2 scr= 400
t= 590s | ME: cr=   25 b=0(    0hp) E/I/T/H=0/1/0/0 d=1 scr= 400 | OPP: cr=  603 b=2( 5000hp) E/I/T/H=3/3/6/0 d=2 scr= 800
```

- **vs `neon_high`** (seed=10803, biome=TemperateTown, dur=487s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("277s"), opp_fac=Some("239s"), my_scrap=0 vs opp=400, my_derr=0/0cr vs opp=2/2546cr)
```text
t=  60s | ME: cr=  300 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  900 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  966 b=1( 2000hp) E/I/T/H=2/7/0/0 d=1 scr=   0
t= 180s | ME: cr= 1500 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr= 1646 b=1( 2000hp) E/I/T/H=2/8/0/0 d=1 scr=   0
t= 300s | ME: cr=   20 b=2( 5000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  305 b=2( 5000hp) E/I/T/H=3/13/2/0 d=2 scr=   0
t= 450s | ME: cr=  160 b=2( 5000hp) E/I/T/H=2/1/0/0 d=0 scr=   0 | OPP: cr=  375 b=2( 5000hp) E/I/T/H=3/7/6/0 d=2 scr= 400
t= 486s | ME: cr=   79 b=0(    0hp) E/I/T/H=0/2/0/0 d=0 scr=   0 | OPP: cr=  406 b=2( 5000hp) E/I/T/H=3/7/7/0 d=2 scr= 400
```

