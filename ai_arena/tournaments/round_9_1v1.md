# Competitive RTS AI Tournament (`mode=1v1`, `suite=round:10`)

## Standings (Anchored at `hof_r5_opus = 1900.0` Elo)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `neon_high` | **2152.5** | 79.3% | 28-5-7 | 62.3 / 100.0 | 0 | 239.9s | 560 cr | 2.3 / 3728 cr | 42.8 |
| **#2** | `carbon_med` | **2051.1** | 66.3% | 20-7-13 | 72.8 / 100.0 | 0 | 233.3s | 1045 cr | 2.2 / 4250 cr | 42.6 |
| **#3** | `sonnet_high` | **1985.8** | 56.8% | 17-11-12 | 58.6 / 100.0 | 0 | 262.9s | 805 cr | 1.9 / 3609 cr | 53.6 |
| **#4** | `hof_r5_opus` | **1900.0** | 44.4% | 9-15-16 | 83.0 / 100.0 | 0 | 327.2s | 1410 cr | 1.8 / 3352 cr | 66.1 |
| **#5** | `opus_med` | **1894.8** | 43.6% | 9-13-18 | 80.2 / 100.0 | 0 | 343.2s | 1330 cr | 2.0 / 4088 cr | 78.8 |
| **#6** | `current` | **1600.4** | 9.7% | 3-35-2 | 55.4 / 100.0 | 0 | 294.6s | 145 cr | 0.7 / 859 cr | 35.2 |

## Head-to-Head Cross-Table (Row Score% vs Column)

| Competitor | `neon_high` | `carbon_med` | `sonnet_high` | `hof_r5_opus` | `opus_med` | `current` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `neon_high` | — | 45.7% | 87.5% | 79.7% | 83.4% | 100.0% |
| `carbon_med` | 54.3% | — | 39.3% | 74.8% | 63.1% | 100.0% |
| `sonnet_high` | 12.5% | 60.7% | — | 58.4% | 77.2% | 75.0% |
| `hof_r5_opus` | 20.3% | 25.2% | 41.6% | — | 47.3% | 87.5% |
| `opus_med` | 16.6% | 36.9% | 22.8% | 52.7% | — | 89.2% |
| `current` | 0.0% | 0.0% | 25.0% | 12.5% | 10.8% | — |

## Per-Competitor Worst Losses (Actionable Post-Mortems)

### `neon_high`

- **vs `opus_med`** (seed=11019, biome=DesertIndustrial, size=192x192, swapped=false, dur=769s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("306s"), opp_fac=Some("369s"), my_scrap=0 vs opp=200, my_derr=1/2185cr vs opp=2/2663cr)
```text
t=  60s | ME: cr=  480 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0 | OPP: cr=  100 b=1( 2000hp) E/I/T/H=1/8/0/0 d=0 scr=   0
t= 120s | ME: cr= 1063 b=1( 2000hp) E/I/T/H=2/9/0/0 d=1 scr=   0 | OPP: cr=   42 b=1( 2000hp) E/I/T/H=2/18/0/0 d=1 scr=   0
t= 180s | ME: cr= 1023 b=1( 2000hp) E/I/T/H=3/12/0/0 d=1 scr=   0 | OPP: cr=  262 b=1( 2000hp) E/I/T/H=2/16/0/0 d=1 scr=   0
t= 300s | ME: cr=   63 b=2( 4085hp) E/I/T/H=3/15/0/0 d=1 scr=   0 | OPP: cr= 1822 b=1( 2000hp) E/I/T/H=2/16/0/0 d=1 scr=   0
t= 450s | ME: cr=  261 b=2( 5000hp) E/I/T/H=3/10/4/0 d=1 scr=   0 | OPP: cr=   32 b=2( 5000hp) E/I/T/H=3/11/2/0 d=1 scr=   0
t= 600s | ME: cr= 1410 b=2( 5000hp) E/I/T/H=3/1/4/0 d=1 scr=   0 | OPP: cr=  182 b=2( 5000hp) E/I/T/H=3/14/6/0 d=1 scr= 200
t= 768s | ME: cr= 3370 b=0(    0hp) E/I/T/H=0/0/4/0 d=0 scr=   0 | OPP: cr=   54 b=2( 5000hp) E/I/T/H=3/23/10/0 d=2 scr= 200
```

- **vs `carbon_med`** (seed=11019, biome=DesertIndustrial, size=192x192, swapped=false, dur=539s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("231s"), opp_fac=Some("205s"), my_scrap=0 vs opp=200, my_derr=1/1540cr vs opp=2/1835cr)
```text
t=  60s | ME: cr=  480 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1062 b=1( 2000hp) E/I/T/H=2/6/0/0 d=1 scr=   0 | OPP: cr= 1160 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 180s | ME: cr= 1842 b=1( 2000hp) E/I/T/H=2/7/0/0 d=1 scr=   0 | OPP: cr= 2173 b=1( 2000hp) E/I/T/H=2/3/0/0 d=1 scr=   0
t= 300s | ME: cr=  242 b=2( 5000hp) E/I/T/H=2/9/2/0 d=1 scr=   0 | OPP: cr=  173 b=2( 5000hp) E/I/T/H=2/5/3/0 d=1 scr=   0
t= 450s | ME: cr=  419 b=2( 5000hp) E/I/T/H=0/4/3/0 d=1 scr=   0 | OPP: cr=  134 b=2( 5000hp) E/I/T/H=3/5/7/0 d=1 scr=   0
t= 538s | ME: cr=  351 b=0(    0hp) E/I/T/H=0/0/3/0 d=0 scr=   0 | OPP: cr=  756 b=2( 5000hp) E/I/T/H=3/5/9/0 d=2 scr= 200
```

### `carbon_med`

- **vs `neon_high`** (seed=11003, biome=TemperateTown, size=256x256, swapped=false, dur=732s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("189s"), opp_fac=Some("193s"), my_scrap=400 vs opp=0, my_derr=2/3521cr vs opp=3/5088cr)
```text
t=  60s | ME: cr=  460 b=1( 2000hp) E/I/T/H=3/3/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1278 b=1( 2000hp) E/I/T/H=3/3/0/0 d=1 scr=   0 | OPP: cr= 1346 b=1( 2000hp) E/I/T/H=2/5/0/0 d=1 scr=   0
t= 180s | ME: cr=  147 b=2( 3473hp) E/I/T/H=3/3/0/0 d=2 scr=   0 | OPP: cr=  277 b=2( 3404hp) E/I/T/H=2/5/0/0 d=2 scr=   0
t= 300s | ME: cr=  147 b=2( 5000hp) E/I/T/H=3/5/4/0 d=2 scr=   0 | OPP: cr=   37 b=2( 5000hp) E/I/T/H=2/12/3/0 d=2 scr=   0
t= 450s | ME: cr=  264 b=2( 5000hp) E/I/T/H=3/0/5/0 d=2 scr=   0 | OPP: cr=  120 b=2( 5000hp) E/I/T/H=3/4/6/0 d=2 scr=   0
t= 600s | ME: cr=  106 b=2( 5000hp) E/I/T/H=2/0/3/0 d=1 scr= 200 | OPP: cr=  292 b=2( 5000hp) E/I/T/H=3/7/4/0 d=3 scr=   0
t= 731s | ME: cr=  341 b=0(    0hp) E/I/T/H=0/0/0/0 d=1 scr= 400 | OPP: cr=  395 b=2( 5000hp) E/I/T/H=3/6/5/0 d=3 scr=   0
```

- **vs `neon_high`** (seed=11019, biome=DesertIndustrial, size=192x192, swapped=true, dur=1002s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("207s"), opp_fac=Some("233s"), my_scrap=1000 vs opp=3000, my_derr=1/2611cr vs opp=2/3527cr)
```text
t=  60s | ME: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0 | OPP: cr=  480 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0
t= 120s | ME: cr= 1363 b=1( 2000hp) E/I/T/H=2/3/0/0 d=1 scr=   0 | OPP: cr= 1031 b=1( 2000hp) E/I/T/H=1/5/0/0 d=1 scr=   0
t= 180s | ME: cr= 2143 b=1( 2000hp) E/I/T/H=2/3/0/0 d=1 scr=   0 | OPP: cr= 1811 b=1( 2000hp) E/I/T/H=2/5/0/0 d=1 scr=   0
t= 300s | ME: cr=  143 b=2( 5000hp) E/I/T/H=2/5/3/0 d=1 scr=   0 | OPP: cr=  211 b=2( 5000hp) E/I/T/H=2/7/2/0 d=1 scr=   0
t= 450s | ME: cr=  142 b=2( 5000hp) E/I/T/H=2/5/4/0 d=1 scr= 200 | OPP: cr=   36 b=2( 5000hp) E/I/T/H=3/7/3/0 d=1 scr= 800
t= 600s | ME: cr=  358 b=2( 5000hp) E/I/T/H=3/2/5/0 d=1 scr= 200 | OPP: cr=  161 b=2( 5000hp) E/I/T/H=3/5/2/0 d=1 scr=1400
t= 900s | ME: cr=  159 b=2( 3262hp) E/I/T/H=0/2/1/0 d=0 scr= 800 | OPP: cr=  731 b=2( 5000hp) E/I/T/H=3/3/5/0 d=2 scr=3000
t=1002s | ME: cr=   88 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr=1000 | OPP: cr=  209 b=2( 5000hp) E/I/T/H=3/15/7/0 d=2 scr=3000
```

### `sonnet_high`

- **vs `neon_high`** (seed=11003, biome=TemperateTown, size=256x256, swapped=false, dur=525s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("231s"), opp_fac=Some("193s"), my_scrap=200 vs opp=0, my_derr=2/2249cr vs opp=3/3447cr)
```text
t=  60s | ME: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1000 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr= 1346 b=1( 2000hp) E/I/T/H=2/5/0/0 d=1 scr=   0
t= 180s | ME: cr= 1924 b=1( 2000hp) E/I/T/H=2/4/0/0 d=1 scr=   0 | OPP: cr=  277 b=2( 3405hp) E/I/T/H=2/5/0/0 d=2 scr=   0
t= 300s | ME: cr=  293 b=2( 5000hp) E/I/T/H=3/5/2/0 d=2 scr=   0 | OPP: cr=   37 b=2( 5000hp) E/I/T/H=2/12/3/0 d=2 scr=   0
t= 450s | ME: cr=  134 b=2( 4630hp) E/I/T/H=2/1/1/0 d=1 scr= 200 | OPP: cr=   55 b=2( 5000hp) E/I/T/H=3/8/5/0 d=3 scr=   0
t= 524s | ME: cr=  197 b=0(    0hp) E/I/T/H=1/0/1/0 d=1 scr= 200 | OPP: cr=  712 b=2( 5000hp) E/I/T/H=3/6/6/0 d=3 scr=   0
```

- **vs `neon_high`** (seed=11003, biome=TemperateTown, size=256x256, swapped=true, dur=562s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("244s"), opp_fac=Some("253s"), my_scrap=0 vs opp=600, my_derr=1/1534cr vs opp=2/2870cr)
```text
t=  60s | ME: cr=  400 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr= 1000 b=1( 2000hp) E/I/T/H=2/5/0/0 d=0 scr=   0 | OPP: cr= 1210 b=1( 2000hp) E/I/T/H=2/5/0/0 d=1 scr=   0
t= 180s | ME: cr= 1669 b=1( 2000hp) E/I/T/H=2/8/0/0 d=1 scr=   0 | OPP: cr= 1990 b=1( 2000hp) E/I/T/H=2/5/0/0 d=1 scr=   0
t= 300s | ME: cr=  149 b=2( 5000hp) E/I/T/H=2/6/1/0 d=1 scr=   0 | OPP: cr=  141 b=2( 5000hp) E/I/T/H=2/10/3/0 d=2 scr=   0
t= 450s | ME: cr=  259 b=2( 5000hp) E/I/T/H=2/6/2/0 d=1 scr=   0 | OPP: cr=   97 b=2( 5000hp) E/I/T/H=1/6/5/0 d=2 scr= 200
t= 561s | ME: cr=  163 b=0(    0hp) E/I/T/H=0/0/1/0 d=1 scr=   0 | OPP: cr= 1003 b=2( 5000hp) E/I/T/H=3/5/6/0 d=2 scr= 600
```

### `hof_r5_opus`

- **vs `neon_high`** (seed=11003, biome=TemperateTown, size=256x256, swapped=false, dur=485s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("275s"), opp_fac=Some("220s"), my_scrap=800 vs opp=0, my_derr=2/2438cr vs opp=2/2726cr)
```text
t=  60s | ME: cr=  100 b=1( 2000hp) E/I/T/H=1/8/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  162 b=1( 2000hp) E/I/T/H=2/17/0/0 d=1 scr=   0 | OPP: cr=  786 b=1( 2000hp) E/I/T/H=2/10/0/0 d=1 scr=   0
t= 180s | ME: cr=  942 b=1( 2000hp) E/I/T/H=2/19/0/0 d=1 scr=   0 | OPP: cr= 1933 b=1( 2000hp) E/I/T/H=2/11/0/0 d=2 scr=   0
t= 300s | ME: cr=  247 b=2( 5000hp) E/I/T/H=2/20/1/0 d=2 scr=   0 | OPP: cr=   29 b=2( 5000hp) E/I/T/H=2/12/2/0 d=2 scr=   0
t= 450s | ME: cr=  147 b=2( 5000hp) E/I/T/H=0/1/0/0 d=2 scr= 800 | OPP: cr=  125 b=2( 5000hp) E/I/T/H=2/9/5/0 d=2 scr=   0
t= 485s | ME: cr=  347 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr= 800 | OPP: cr=   69 b=2( 5000hp) E/I/T/H=3/9/5/0 d=2 scr=   0
```

- **vs `neon_high`** (seed=11019, biome=DesertIndustrial, size=192x192, swapped=false, dur=993s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("369s"), opp_fac=Some("312s"), my_scrap=1000 vs opp=1000, my_derr=1/2809cr vs opp=2/3383cr)
```text
t=  60s | ME: cr=  100 b=1( 2000hp) E/I/T/H=1/8/0/0 d=0 scr=   0 | OPP: cr=  480 b=1( 2000hp) E/I/T/H=2/4/0/0 d=0 scr=   0
t= 120s | ME: cr=   42 b=1( 2000hp) E/I/T/H=2/18/0/0 d=1 scr=   0 | OPP: cr= 1063 b=1( 2000hp) E/I/T/H=2/9/0/0 d=1 scr=   0
t= 180s | ME: cr=  262 b=1( 2000hp) E/I/T/H=2/16/0/0 d=1 scr=   0 | OPP: cr= 1023 b=1( 2000hp) E/I/T/H=3/11/0/0 d=1 scr=   0
t= 300s | ME: cr= 1822 b=1( 2000hp) E/I/T/H=2/16/0/0 d=1 scr=   0 | OPP: cr=   63 b=2( 3005hp) E/I/T/H=3/14/0/0 d=1 scr=   0
t= 450s | ME: cr=   32 b=2( 5000hp) E/I/T/H=3/13/2/0 d=1 scr=   0 | OPP: cr=  161 b=2( 5000hp) E/I/T/H=3/11/4/0 d=1 scr=   0
t= 600s | ME: cr=  224 b=2( 5000hp) E/I/T/H=3/11/4/0 d=1 scr= 600 | OPP: cr=   22 b=2( 5000hp) E/I/T/H=1/8/3/0 d=1 scr=   0
t= 900s | ME: cr=   53 b=2( 5000hp) E/I/T/H=4/4/2/0 d=1 scr= 800 | OPP: cr=  399 b=2( 5000hp) E/I/T/H=3/9/3/0 d=1 scr= 600
t= 992s | ME: cr=  286 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr=1000 | OPP: cr=  297 b=2( 5000hp) E/I/T/H=3/9/4/0 d=2 scr=1000
```

### `opus_med`

- **vs `neon_high`** (seed=11003, biome=TemperateTown, size=256x256, swapped=false, dur=651s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("306s"), opp_fac=Some("232s"), my_scrap=1000 vs opp=0, my_derr=2/3440cr vs opp=2/3722cr)
```text
t=  60s | ME: cr=  100 b=1( 2000hp) E/I/T/H=1/8/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  162 b=1( 2000hp) E/I/T/H=2/17/0/0 d=1 scr=   0 | OPP: cr=  786 b=1( 2000hp) E/I/T/H=2/10/0/0 d=1 scr=   0
t= 180s | ME: cr=  462 b=1( 2000hp) E/I/T/H=2/25/0/0 d=1 scr=   0 | OPP: cr= 1733 b=1( 2000hp) E/I/T/H=2/11/0/0 d=2 scr=   0
t= 300s | ME: cr=  331 b=2( 4362hp) E/I/T/H=2/24/0/0 d=2 scr=   0 | OPP: cr=   15 b=2( 5000hp) E/I/T/H=2/11/2/0 d=2 scr=   0
t= 450s | ME: cr=   91 b=2( 5000hp) E/I/T/H=1/8/2/0 d=2 scr= 800 | OPP: cr=  261 b=2( 5000hp) E/I/T/H=3/9/4/0 d=2 scr=   0
t= 600s | ME: cr=   61 b=2( 4800hp) E/I/T/H=2/3/1/0 d=2 scr=1000 | OPP: cr=   85 b=2( 5000hp) E/I/T/H=3/5/6/0 d=2 scr=   0
t= 651s | ME: cr=  107 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1000 | OPP: cr=   62 b=2( 5000hp) E/I/T/H=3/10/6/0 d=2 scr=   0
```

- **vs `neon_high`** (seed=11003, biome=TemperateTown, size=256x256, swapped=true, dur=683s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("308s"), opp_fac=Some("291s"), my_scrap=1400 vs opp=1200, my_derr=2/3722cr vs opp=2/2888cr)
```text
t=  60s | ME: cr=  100 b=1( 2000hp) E/I/T/H=1/8/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  162 b=1( 2000hp) E/I/T/H=2/17/0/0 d=1 scr=   0 | OPP: cr=  440 b=1( 2000hp) E/I/T/H=2/10/0/0 d=0 scr=   0
t= 180s | ME: cr=  302 b=1( 2000hp) E/I/T/H=2/27/0/0 d=1 scr=   0 | OPP: cr= 1057 b=1( 2000hp) E/I/T/H=2/13/0/0 d=1 scr=   0
t= 300s | ME: cr=  266 b=2( 4012hp) E/I/T/H=2/27/0/0 d=2 scr=   0 | OPP: cr=   17 b=2( 5000hp) E/I/T/H=2/13/0/0 d=1 scr=   0
t= 450s | ME: cr=  326 b=2( 5000hp) E/I/T/H=3/15/3/0 d=2 scr=   0 | OPP: cr=   93 b=2( 5000hp) E/I/T/H=3/6/5/0 d=2 scr=   0
t= 600s | ME: cr=   66 b=2( 5000hp) E/I/T/H=2/7/2/0 d=2 scr= 800 | OPP: cr=  342 b=2( 5000hp) E/I/T/H=3/9/4/0 d=2 scr= 600
t= 682s | ME: cr=    9 b=0(    0hp) E/I/T/H=0/0/0/0 d=2 scr=1400 | OPP: cr=  367 b=2( 5000hp) E/I/T/H=3/9/5/0 d=2 scr=1200
```

### `current`

- **vs `neon_high`** (seed=11003, biome=TemperateTown, size=256x256, swapped=false, dur=354s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("316s"), opp_fac=Some("200s"), my_scrap=0 vs opp=0, my_derr=0/0cr vs opp=2/1931cr)
```text
t=  60s | ME: cr=  300 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  900 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr= 1106 b=1( 2000hp) E/I/T/H=2/8/0/0 d=1 scr=   0
t= 180s | ME: cr= 1500 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=   52 b=2( 2526hp) E/I/T/H=2/8/0/0 d=2 scr=   0
t= 300s | ME: cr=  100 b=2( 4398hp) E/I/T/H=1/0/0/0 d=0 scr=   0 | OPP: cr=  292 b=2( 5000hp) E/I/T/H=2/14/3/0 d=2 scr=   0
t= 353s | ME: cr=   79 b=0(    0hp) E/I/T/H=0/0/0/0 d=0 scr=   0 | OPP: cr=  112 b=2( 5000hp) E/I/T/H=2/10/5/0 d=2 scr=   0
```

- **vs `neon_high`** (seed=11003, biome=TemperateTown, size=256x256, swapped=true, dur=601s, my_score=0.0%, my_bldg_hp=0 vs opp=5000, my_fac=Some("277s"), opp_fac=Some("263s"), my_scrap=200 vs opp=400, my_derr=0/0cr vs opp=3/3126cr)
```text
t=  60s | ME: cr=  300 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  560 b=1( 2000hp) E/I/T/H=2/3/0/0 d=0 scr=   0
t= 120s | ME: cr=  900 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr=  760 b=1( 2000hp) E/I/T/H=2/8/0/0 d=0 scr=   0
t= 180s | ME: cr= 1500 b=1( 2000hp) E/I/T/H=3/5/0/0 d=0 scr=   0 | OPP: cr= 1679 b=1( 2000hp) E/I/T/H=2/8/0/0 d=1 scr=   0
t= 300s | ME: cr=   20 b=2( 5000hp) E/I/T/H=3/4/0/0 d=0 scr=   0 | OPP: cr=  132 b=2( 5000hp) E/I/T/H=2/13/2/0 d=2 scr=   0
t= 450s | ME: cr=  284 b=2( 5000hp) E/I/T/H=3/3/1/0 d=0 scr=   0 | OPP: cr=   68 b=2( 5000hp) E/I/T/H=3/9/5/0 d=2 scr= 200
t= 600s | ME: cr=   74 b=1(  105hp) E/I/T/H=0/1/0/0 d=0 scr= 200 | OPP: cr= 1253 b=2( 5000hp) E/I/T/H=3/4/9/0 d=3 scr= 400
t= 600s | ME: cr=    3 b=0(    0hp) E/I/T/H=0/1/0/0 d=0 scr= 200 | OPP: cr= 1190 b=2( 5000hp) E/I/T/H=3/4/9/0 d=3 scr= 400
```

