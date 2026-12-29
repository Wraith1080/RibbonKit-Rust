# Work laptop graphics measurements

## Integrated graphics baseline, 18 December 2026

Use release builds on integrated graphics to evaluate the default RibbonKit experience. This laptop's Intel GPU is the first reference. Other integrated GPUs, older drivers and battery power still need coverage.

The ThinkPad P14s Gen 6 was on AC power with a 1920 × 1200 desktop at 60 Hz and 125% scale. It has an Intel Core Ultra 7 255H, 16 logical processors, 31.49 GiB of OS-visible RAM and Windows 11 Pro 26H2 build 26300.10248. The renderer reported hardware acceleration in all 24 runs.

- **Baseline** — Intel(R) Graphics, driver 32.0.101.8804.
- **Comparison** — NVIDIA RTX PRO 500 Blackwell Generation Laptop GPU, driver 32.0.16.2114.

Each value is the median of three runs of that workload, except **Longest**, which is the largest single interval across the three runs. The percentiles describe root-view render callbacks. They cannot establish displayed FPS or input latency.

| GPU | Workload | First callback ms | CPU % | Working set MiB | Private MiB | Renders in 6 s | P50 ms | P95 ms | P99 ms | Longest ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Intel | Idle | 189.78 | 0.059 | 108.7 | 77.6 | 0 | – | – | – | – |
| Intel | Motion | 209.12 | 0.779 | 100.8 | 69.6 | 358 | 16.66 | 18.38 | 20.64 | 56.06 |
| Intel | Scroll | 201.67 | 1.111 | 103.4 | 71.7 | 359 | 16.67 | 18.37 | 19.71 | 41.69 |
| Intel | Resize | 188.85 | 3.061 | 110.6 | 79.7 | 733 | 7.94 | 11.82 | 17.01 | 46.01 |
| NVIDIA | Idle | 371.43 | 0.117 | 105.8 | 167.2 | 0 | – | – | – | – |
| NVIDIA | Motion | 425.73 | 1.285 | 115.9 | 133.9 | 359 | 16.63 | 18.54 | 19.85 | 41.92 |
| NVIDIA | Scroll | 384.10 | 1.659 | 118.3 | 140.7 | 359 | 16.67 | 18.31 | 19.41 | 42.63 |
| NVIDIA | Resize | 364.64 | 3.585 | 113.8 | 470.8 | 652 | 8.50 | 14.12 | 18.92 | 52.12 |

Motion and two-axis scrolling typically rendered about once per 60 Hz refresh interval on both GPUs. All six idle samples recorded zero root renders. Intel reached its first callback earlier in these launches. Cache state, driver warm-up and background activity were uncontrolled. The occasional longer gaps warrant checking actual presentations as the ribbon grows.

### Resize and recovery

The probe requests the original window size after the six-second resize workload and stops requesting animation frames. The sampler checks the same process five seconds later. Values are medians across three launches, in MiB.

| GPU | Private at start | Private during resize | Private after 5 s idle | Working set after 5 s idle |
| --- | ---: | ---: | ---: | ---: |
| Intel | 78.1 | 79.7 | 78.6 | 109.5 |
| NVIDIA | 167.5 | 470.8 | 387.6 | 115.4 |

Intel finished within 1 MiB of its starting private bytes in every trial. NVIDIA still had 303.9–407.6 MiB of private bytes five seconds after resizing stopped. Its working set remained much smaller. These are process memory counters, separate from GPU memory.

For a separate diagnostic, a temporary release build repeated the existing resize probe five times without closing the window. Each cycle included two seconds of settling, six seconds of resize and six seconds of recovery. We kept the last window open longer to measure after 25 seconds of recovery. The two GPUs ran identical copies of that build. The regular script's `-Repeat` option starts fresh processes.

| GPU | Starting private MiB | Private MiB after 5 s of rest in cycles 1 through 5 | Private MiB after final 25 s rest |
| --- | ---: | --- | ---: |
| Intel | 78.4 | 76.8, 73.9, 76.1, 75.7, 77.1 | 64.1 |
| NVIDIA | 167.1 | 337.2, 337.5, 310.4, 403.5, 344.2 | 343.9 |

Neither sequence grew consistently across cycles. NVIDIA retained substantially more private memory. The measurements alone cannot distinguish driver caching from application allocations or rule out a slower leak.

### How we verified the adapter

On this laptop, three byte-identical copies of the original release executable produced different results in the same directory. `showcase.exe` selected NVIDIA. Both `ribbonkit-showcase.exe` and `ribbonkit-baseline.exe` selected Intel. GPUI 0.3.0's D3D11 backend tries DXGI adapters in enumeration order. The observed difference does not identify which system or driver rule was responsible.

The Cargo binary is now named `ribbonkit-showcase`. We ran the new release build on Intel, then a SHA-256-identical copy named `showcase.exe` on NVIDIA using the same measurement script with the executable path changed. Both sets ran without nvidia-smi or PresentMon. A deliberate Intel check on the NVIDIA copy rejected the run. No Windows settings or GPUI sources changed.

## Foundation idle check

On 18 December 2026 the M1-D release build ran on AC at 125% using Intel(R) Graphics, driver 32.0.101.8804. Each workload had a two-second warm-up and a six-second observation. These single checks with idle tracing enabled are separate from the M0 medians.

| Page | Root renders | Sample CPU % | Working set MiB | Private MiB |
| --- | ---: | ---: | ---: | ---: |
| Motion at rest | 0 | 0.195 | 108.9 | 77.6 |
| Foundations | 0 | 0.137 | 107.1 | 76.0 |

The [optional idle trace](../README.md#measure-integrated-graphics) compares window state only on existing callbacks. A separate debug run using `--native --probe=foundation` with deliberately injected pointer moves recorded two renders. Both showed a pointer change. A change between snapshots indicates correlation only. Input can also occur and revert between samples.

Earlier intermittent callbacks predate the trace. Concurrent video conferencing could affect frame timing through resource contention. The render count alone cannot show GPU saturation or identify the cause. For a comparison, repeat the same workload with and without the call under matching conditions and record GPU engine activity separately.

## M1 verification

On 18 December 2026 the ordinary release showcase from `6a79e1a` ran on the reference ThinkPad with AC power, a 1920 × 1200 display at 60 Hz and 125% scaling. Each of 15 launches reported hardware rendering on Intel(R) Graphics with driver 32.0.101.8804. The optional trace was enabled for idle callbacks. There were **zero root renders in all six idle samples**, including three runs of the new Foundations page. The earlier intermittent redraws remain unattributed. Window previews and meeting activity were not independently measured.

Each row gives the median of three trials except the longest interval, which is the maximum across trials. These are callback intervals. No display timing or input latency is inferred.

| Workload | First callback ms | CPU % | Working set MiB | Private MiB | Renders in 6 s | P50 ms | P95 ms | P99 ms | Longest ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Idle | 322.75 | 0.058 | 108.7 | 77.5 | 0 | - | - | - | - |
| Motion | 285.65 | 0.916 | 100.9 | 69.6 | 358 | 16.79 | 19.75 | 21.55 | 54.16 |
| Scroll | 312.08 | 1.343 | 103.3 | 71.6 | 355 | 16.87 | 20.05 | 22.55 | 81.48 |
| Resize | 328.01 | 3.413 | 108.8 | 77.5 | 589 | 9.69 | 14.73 | 19.22 | 22.80 |
| Foundations idle | 298.39 | 0.098 | 101.2 | 69.8 | 0 | - | - | - | - |

Median private memory during the resize test started at 78.4 MiB, reached 77.5 MiB at the sample and settled at 76.6 MiB after five seconds of rest. Every trial ended below its starting private bytes. Fresh processes cannot establish long-session memory stability.

Compared with the original M0 measurements, P95 increased by 1.37 ms for motion, 1.68 ms for scrolling and 2.91 ms for resize. The longest scroll intervals in trial order were 32.03, 76.99 and 81.48 ms. These results prompted a same-session comparison.

### Same-session comparison

The original release executable was still available in Cargo's build output. Its SHA-256 matched the M0 comparison recorded during M1-A. The hashes below identify the two files used throughout the comparison.

| Build | SHA-256 |
| --- | --- |
| M0 | `2508DED1277157500DC1B8FBFBC016B1434C79ED218748A034DBCAE4C54B414B` |
| M1 | `C66E02272FB0516E2E65D41E3D75988814FCD6F7420CE1D228C35711046CAB79` |

For each pass, the two executables used the same isolated path ending in `ribbonkit-showcase.exe`. Each copy was hash-checked before launch. The order was M0 then M1, M1 then M0, M0 then M1. Each build ran motion, scroll and resize in separate processes, giving 18 additional launches. All used Intel hardware with the same driver, AC power and 125% scale. Idle tracing was off. The table uses the same aggregation as the main run.

| Workload | Build | CPU % | Working set MiB | Private MiB | Renders | P50 ms | P95 ms | P99 ms | Longest ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Motion | M0 | 0.913 | 100.8 | 69.5 | 357 | 16.73 | 19.87 | 20.77 | 60.59 |
| Motion | M1 | 1.012 | 95.2 | 63.9 | 357 | 16.68 | 20.05 | 22.29 | 79.46 |
| Scroll | M0 | 1.441 | 103.2 | 71.7 | 359 | 16.77 | 20.06 | 22.63 | 67.60 |
| Scroll | M1 | 1.580 | 103.3 | 71.7 | 358 | 16.79 | 20.05 | 23.07 | 63.69 |
| Resize | M0 | 3.660 | 109.0 | 78.0 | 596 | 9.63 | 14.73 | 19.00 | 61.73 |
| Resize | M1 | 3.353 | 110.2 | 77.8 | 579 | 9.92 | 15.41 | 18.76 | 60.62 |

The old executable also ran slower than its original baseline. Relative to M0 in this session, M1 P95 changed by **+0.18 ms for motion**, **−0.01 ms for scrolling** and **+0.68 ms for resize**. Median private memory after resize recovery was 75.8 MiB on M0 and 76.9 MiB on M1. M1's motion P99 was 1.52 ms higher. The earlier 81.48 ms scroll gap did not recur in the matched M1 trials, though both builds had isolated gaps above 60 ms.

Three trials per build leave uncertainty about small differences. Carry forward the resize cost and long callback gaps for M2. Record actual presentation timing if a pause is visible. The active workloads exercise the original M0 pages with the new navigation present. The Foundations measurement covers idle behavior only. Benchmark active ribbon interactions when real controls exist.

The M2-B through M2-E commands below describe historical builds. From M2-F onward omit `-M2Preview`. The `foundation` workload uses the reusable ribbon by default. Choose a new run name to preserve earlier measurements.

## M2-B preview idle check

On 18 December 2026 the ordinary release build of the M2-B worktree based on `59e352f` ran on AC at 125% on the reference ThinkPad. All three fresh processes reported hardware Intel(R) Graphics, driver 32.0.101.8804. The release executable's SHA-256 was `134AB343265243ED733D0EB5480CBEBA85753D36884B2BF56394106C7B15D759`.

```powershell
$env:RIBBONKIT_TRACE_IDLE = '1'
.\scripts\Measure-Showcase.ps1 -Profile release -Workload foundation -ExpectedAdapter 'Intel(R) Graphics' -M2Preview -RunName m2b-preview-01 -Repeat 3
Remove-Item Env:RIBBONKIT_TRACE_IDLE
```

Use a new run name when repeating. On M2-B the preview switch added `--m2-preview` to the showcase arguments and a separate suffix to the logs. The default workload and M1 history stay intact.

| Trial | Observation (s) | Root renders | Sample time (s) | Process CPU | Working set (MiB) | Private (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 6.013 | 0 | 5.010 | 0.117% | 99.4 | 67.7 |
| 2 | 6.005 | 0 | 5.003 | 0.059% | 101.8 | 70.3 |
| 3 | 6.005 | 0 | 5.007 | 0.020% | 99.1 | 67.5 |

This checks the showcase root while the mounted ribbon is idle. The probe does not count child view renders separately, measure GPU utilization or establish long-term memory behavior. Retain the matched M0/M1 comparison above for motion, scrolling and resize until [M2-G](m2.md#integrated-gpu-acceptance).

## M2-C preview idle check

On 19 December 2026 the ordinary release build based on `751499a` ran on AC at 125% on the reference ThinkPad P14s Gen 6, before the final launcher glyph and group spacing adjustment. All three fresh processes reported Intel(R) Graphics, driver 32.0.101.8804, and `gpu_software=false`. The release executable's SHA-256 was `295AB26212C2D62245777735B0E0694F039665244AAE12DDF7659F85F8B06899`.

```powershell
$env:RIBBONKIT_TRACE_IDLE = '1'
.\scripts\Measure-Showcase.ps1 -Profile release -Workload foundation -ExpectedAdapter 'Intel(R) Graphics' -M2Preview -RunName m2c-preview-01 -Repeat 3
Remove-Item Env:RIBBONKIT_TRACE_IDLE
```

| Trial | Observation (s) | Root renders | Ribbon renders | Sample time (s) | Process CPU | Working set (MiB) | Private (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 6.012 | 0 | 0 | 5.019 | 0.214% | 99.8 | 68.0 |
| 2 | 6.003 | 0 | 0 | 5.004 | 0.059% | 99.9 | 68.1 |
| 3 | 6.000 | 0 | 0 | 5.009 | 0.156% | 99.8 | 68.0 |

Each observation recorded zero projection rebuilds, intrinsic requests, misses and viewport prepaints. The expanded Home preview retained 15 measurement entries and 13 focus handles at the end of each run. The two snapshots count work in the mounted RibbonKit view independently of showcase root renders. The memory columns are process samples, including GPUI and the host. Three short idle observations cannot establish long-term retention, active resize cost or GPU utilization. The matched M0/M1 results remain the active baseline until [M2-G](m2.md#integrated-gpu-acceptance).

## M2-D preview idle check

On 19 December 2026 the M2-D worktree based on `be5da3b` ran on the ThinkPad P14s Gen 6 on AC at 125% before the row, launcher and shadow adjustments. All three ordinary release processes reported Intel(R) Graphics, driver 32.0.101.8804 and `gpu_software=false`. The executable's SHA-256 was `8A0796A00AA1A93A4D74A6612FE0C98809721F8A29BEE80D1C58AFBB92E8BCB7`.

```powershell
.\scripts\Use-Workspace.ps1
$env:RIBBONKIT_TRACE_IDLE = '1'
.\scripts\Measure-Showcase.ps1 -Profile release -Workload foundation -ExpectedAdapter 'Intel(R) Graphics' -M2Preview -RunName m2d-preview-01 -Repeat 3
Remove-Item Env:RIBBONKIT_TRACE_IDLE
```

| Trial | Observation (s) | Root renders | Ribbon renders | Sample time (s) | Process CPU | Working set (MiB) | Private (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 6.009 | 0 | 0 | 5.023 | 0.058% | 100.0 | 68.2 |
| 2 | 6.002 | 0 | 0 | 5.032 | 0.039% | 108.2 | 76.4 |
| 3 | 6.009 | 0 | 0 | 5.006 | 0.098% | 99.8 | 68.0 |

All three recorded zero projection rebuilds, intrinsic requests, misses and viewport arrangements. Each retained 15 measurement entries and 13 focus handles. Trial 2 kept its starting working set and private memory through the process sample. The other two dropped by roughly 8 MiB. These short, independent runs do not establish long-term retention or the cost of repeated interaction. Matched active and resize comparisons remain scheduled for [M2-G](m2.md#integrated-gpu-acceptance).

## M2-E preview idle check

On 19 December 2026 the M2-E worktree based on `488f860` ran on the ThinkPad P14s Gen 6 on AC at 125%. Each ordinary release process reported Intel(R) Graphics, driver 32.0.101.8804 and `gpu_software=false`. The executable's SHA-256 was `D0A8E8FA4CF81E85DB061E34E3BF16C6A8735838AE21DE0479032C5D298510EF`.

```powershell
.\scripts\Use-Workspace.ps1
$env:RIBBONKIT_TRACE_IDLE = '1'
.\scripts\Measure-Showcase.ps1 -Profile release -Workload foundation -ExpectedAdapter 'Intel(R) Graphics' -M2Preview -RunName m2e-preview-01 -Repeat 3
Remove-Item Env:RIBBONKIT_TRACE_IDLE
```

| Trial | Observation (s) | Root renders | Ribbon renders | Sample time (s) | Process CPU | Working set (MiB) | Private (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 6.006 | 0 | 0 | 5.019 | 0.019% | 100.0 | 68.0 |
| 2 | 6.010 | 0 | 0 | 5.008 | 0.039% | 99.9 | 68.0 |
| 3 | 6.009 | 0 | 0 | 5.012 | 0.000% | 99.8 | 67.9 |

Each sample retained 15 measurement entries and 13 focus handles. All three recorded zero projection rebuilds, intrinsic requests, misses and viewport arrangements. Starting working sets were 108.2–109.0 MiB and private memory was 76.3–77.5 MiB. These short idle samples ran separately from the [UI Automation client](m2.md#m2-e-verification). They do not measure repeated language changes or assistive technology overhead. Matched active and resize comparisons remain in [M2-G](m2.md#integrated-gpu-acceptance).

## M2-F Foundations idle check

On 19 December 2026 the ordinary release build based on `ab75193` ran on the ThinkPad P14s Gen 6, on AC at 125%. All four processes reported Intel(R) Graphics, driver 32.0.101.8804 and `gpu_software=false`. SHA-256 was `9DAF339CF665C7CD6487FE795E53AC890F0CA0A683C584187DF3EF6ED466CBE4`.

```powershell
.\scripts\Use-Workspace.ps1
$env:RIBBONKIT_TRACE_IDLE = '1'
.\scripts\Measure-Showcase.ps1 -Profile release -Workload foundation -ExpectedAdapter 'Intel(R) Graphics' -RunName m2f-foundation-01 -Repeat 3
.\scripts\Measure-Showcase.ps1 -Profile release -Workload foundation -ExpectedAdapter 'Intel(R) Graphics' -RunName m2f-foundation-02 -Repeat 1
Remove-Item Env:RIBBONKIT_TRACE_IDLE
```

| Trial | Observation (s) | Root renders | Ribbon renders | Sample time (s) | Process CPU | Working set (MiB) | Private (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 6.011 | 0 | 0 | 5.023 | 0.117% | 108.1 | 76.4 |
| 2 (activation changed) | 6.001 | 1 | 1 | 5.005 | 0.078% | 100.0 | 68.1 |
| 3 | 6.008 | 0 | 0 | 4.999 | 0.059% | 100.1 | 68.3 |
| Repeat | 6.012 | 0 | 0 | 5.038 | 0.019% | 100.1 | 68.3 |

Trial 2 recorded a pointer and window activation change at 2,853 ms, one root and ribbon render and two viewport arrangements. The trace cannot identify which change caused the render. The other three samples recorded zero renders and zero arrangements. All four retained 15 measurement entries and 13 focus handles with zero new projections, intrinsic requests or misses. Trial 1 retained its starting working set and private memory. The other processes released about 8–10 MiB by the sample. These short idle observations do not measure active input, resize or long-term memory retention. Those checks remain in [M2-G](m2.md#integrated-gpu-acceptance).

## M2-G measurements

The tests use the normal Windows release executable built from the M2-G changes on `b23c9e2`. The [workload definitions](m2.md#integrated-gpu-acceptance) set the review thresholds before these trials. M1 is the unmodified binary preserved before M2-A. M0 historical results are available in the [previous comparison](#same-session-comparison).

| Build | SHA-256 |
| --- | --- |
| M1 | `C66E02272FB0516E2E65D41E3D75988814FCD6F7420CE1D228C35711046CAB79` |
| M2-G | `28D1BBD2D038268CC6F5B85F65AE09FF277E4FB439206FFEEB1B07531E2D6B2A` |

### Matched original workloads

On 19 December 2026 the ThinkPad P14s Gen 6 ran on AC, Windows 11 build 26300 with 125% scaling. The primary display reported 1920 × 1200 at 60 Hz. Rust 1.100.1 x64 MSVC, GPUI 0.3.0. All 18 launches reported Intel(R) Graphics, driver 32.0.101.8804 and `gpu_software=false`. The three passes used M1/M2, M2/M1, M1/M2 with motion, scroll and resize in separate processes for each build. The M2 runs here supply the active original workloads for the review. Idle runs used separate fresh processes with tracing enabled. No concurrent builds, captures or UI tests were scheduled during the measurements.

Values are medians of three independent runs, except the maximum which is the longest interval observed. Percentiles use each run's root render callbacks. CPU is process usage normalized over logical processors. Memory is sampled at approximately five seconds. Callback timing cannot establish presentation rate, GPU use or physical input latency.

| Workload | Build | First ms | CPU % | Working MiB | Private MiB | Renders | P50 ms | P95 ms | P99 ms | Max ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Motion | M1 | 157.93 | 0.428 | 101.4 | 70.1 | 359 | 16.65 | 17.75 | 18.66 | 46.84 |
| Motion | M2 | 157.82 | 0.488 | 100.9 | 69.5 | 359 | 16.69 | 17.69 | 18.43 | 50.58 |
| Scroll | M1 | 175.40 | 0.604 | 103.5 | 71.8 | 358 | 16.66 | 17.54 | 19.57 | 42.26 |
| Scroll | M2 | 177.68 | 0.722 | 103.4 | 71.6 | 361 | 16.69 | 17.65 | 18.42 | 20.51 |
| Resize | M1 | 165.19 | 2.422 | 110.9 | 79.6 | 812 | 7.12 | 10.52 | 16.78 | 51.87 |
| Resize | M2 | 162.27 | 2.572 | 111.3 | 79.6 | 813 | 7.08 | 10.74 | 16.89 | 52.37 |

P95 changed by **−0.06 ms, +0.11 ms and +0.22 ms** respectively. No median crossed the review threshold of the larger of 1 ms and 10%. M1 itself ran faster than during the M0/M1 comparison. Compare within this session. Resize P95 by pass was 9.86, 10.52, 13.92 ms for M1 and 11.03, 10.74, 10.46 ms for M2. Each CPU median increased slightly, by 0.060 to 0.150 percentage points. The direction reversed in at least one pair for every workload. Keep tracking CPU before drawing conclusions from three trials.

The third pass contained all the original-workload gaps above 50 ms. M2 recorded motion interval 104 at 50.58 ms and resize interval 36 at 52.37 ms. M1 reported a 51.87 ms resize maximum. The old binary reports only the maximum, so the number of such M1 gaps is unknown. No workload repeated the threshold breach in two passes. M1 motion P99 reached 33.74 ms in pass 3. The cause of the long intervals remains unknown.

After five seconds of resize recovery median working set and private memory were 109.5/78.5 MiB for M1 and 110.1/78.7 MiB for M2. M2 private memory ended 0.9, 1.1 and 0.7 MiB above each process's starting sample, within the 10 MiB review threshold.

### First active ribbon baseline

Three fresh M2 processes per workload, on the same Intel adapter, driver, AC power and scale. The active trials used ordinary builds with per-mount diagnostics enabled and idle tracing off. The idle trials enabled the separate change trace. Timing and memory use the same aggregation as above.

| Workload | First ms | CPU % | Working MiB | Private MiB | Root renders | Ribbon renders | P50 ms | P95 ms | P99 ms | Max ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Idle | 163.17 | 0.039 | 99.6 | 68.2 | 0 | Unmounted | — | — | — | — |
| Foundations idle | 166.10 | 0.039 | 99.9 | 68.0 | 0 | 0 | — | — | — | — |
| Ribbon | 176.88 | 0.526 | 101.7 | 69.7 | 359 | 359 | 16.68 | 17.74 | 18.35 | 51.79 |
| Ribbon resize | 166.40 | 2.650 | 108.2 | 76.1 | 808 | 808 | 7.05 | 10.26 | 16.90 | 45.00 |

Every idle trial had zero root renders. All three idle ribbons had zero renders, projections, text requests, arrangements and entity notifications. The active P95 values were below the 25 ms review level. The only active gap over 50 ms was ribbon interval 211 in trial 2 at 51.79 ms. The longest handler in that trial took 0.288 ms and the longest measured transition to render entry took 0.528 ms. These measurements do not explain the callback gap. Keep tracking isolated long intervals. No presentation timestamps were captured.

| Ribbon trial | Complete cycles + steps | Transitions | Clicks / executions | Selection events | Final tab | Entity notifications | Projections | Text requests / misses | Arrangements |
| --- | --- | ---: | --- | ---: | --- | ---: | ---: | --- | ---: |
| 1 | 44 + 7 | 359 | 180 / 180 | 89 | View | 179 | 89 | 795 / 1 | 718 |
| 2 | 45 + 0 | 360 | 180 / 180 | 90 | Home | 180 | 90 | 810 / 1 | 720 |
| 3 | 44 + 6 | 358 | 180 / 180 | 88 | Home | 178 | 88 | 792 / 1 | 716 |

All three ended with Bold unchecked. Each transition had a recorded ribbon render. Each fresh process missed once when View first appeared. The cache retained 16 entries after both tabs had been measured. The visible View tree used three focus handles and Home used thirteen. Entity notifications count GPUI observations of changes to the ribbon. A host update can cause a render without a ribbon notification.

| Elapsed time per transition | P50 µs | P95 µs | P99 µs | Max µs |
| --- | ---: | ---: | ---: | ---: |
| Synchronous call including direct delivery | 14.2 | 96.4 | 136.4 | 287.7 |
| Issue to ribbon render entry | 161.7 | 279.9 | 343.9 | 527.7 |

Both clocks start just before dispatch. The second includes the first. It uses the ribbon's most recent render timestamp before the next scheduled action. It excludes subsequent layout, paint and presentation. The action sequence uses the production dispatcher and direct focus, bypassing hardware input.

All three resize trials reached 820–1000 logical pixels and restored a fully fitting body at 1000. Clipped/fitting counts were 426/409, 392/411 and 402/406. Each callback observed the preceding arrangement. The two viewports arranged 1,670, 1,606 and 1,616 times in total per run. No resize rebuilt a projection or requested an intrinsic measurement. Each retained 15 entries and 13 handles on Home. Five seconds after restoration private memory was 74.3, 73.9 and 75.7 MiB, below the respective starting samples of 76.6, 76.3 and 76.5 MiB.

### Five cycles in one process

The separate `ribbon-retention` diagnostic ran one release process for about 100 seconds on the same Intel adapter. Each cycle includes two seconds to settle, six seconds of direct interaction, six seconds of resizing and six seconds of recovery. Both phases use the reduced host width. The probe restores Home and clears Bold between phases without remounting. Memory columns are samples five seconds after requesting restoration. The starting process used 107.8 MiB working set and 76.4 MiB private.

| Cycle | Transitions | Clicks / executions | Active P95 ms | Resize P95 ms | New text misses | Working MiB | Private MiB |
| --- | ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 357 | 179 / 179 | 17.82 | 10.62 | 1 | 106.3 | 74.3 |
| 2 | 358 | 180 / 180 | 17.75 | 10.70 | 0 | 105.3 | 73.4 |
| 3 | 361 | 180 / 180 | 17.87 | 10.56 | 0 | 105.7 | 73.7 |
| 4 | 358 | 180 / 180 | 17.75 | 10.06 | 0 | 105.2 | 73.2 |
| 5 | 361 | 180 / 180 | 17.80 | 10.34 | 0 | 107.3 | 75.3 |

Every cycle restored 1000 logical pixels, a fitting body, 16 cached measurements and 13 handles. Private memory fluctuated without consistent growth and ended 1.1 MiB below the first starting sample. This short run cannot establish long-term retention. The two intervals over 50 ms occurred during cycle 1 interaction (interval 212, 53.47 ms) and cycle 3 resize (interval 368, 58.61 ms).

### Long interval follow-up

Because the 51.79 and 53.47 ms interaction gaps occurred close together in the callback sequence (211 and 212), repeated the standalone `ribbon` workload in three fresh Intel processes with the same hash. P95 was 17.67, 17.74 and 18.00 ms. Maxima were 34.33, 33.23 and 45.49 ms. Each run delivered 180 clicks and 180 executions. No gap exceeded 50 ms on repeat. The evidence does not isolate a repeatable slow command or rule out future stalls. Keep these follow-up runs separate from the baseline. A deliberately incorrect expected executable hash was rejected before launch.

### Reproduce the comparison

Use the [workspace setup](../README.md#run-the-showcase-on-windows) and build the ordinary release executable. Choose fresh names for each run. The current M2 build hash can differ on another machine. Confirm the reference hash against the table before running it. The sampler verifies each executable before launch, then checks the renderer reported by the live GPUI window. Both binaries use the same isolated location with the same filename. Running two processes concurrently would invalidate this comparison.

```powershell
$ErrorActionPreference = 'Stop'
$base = 'target\m2g-comparison'
New-Item -ItemType Directory -Path $base | Out-Null
New-Item -ItemType Directory -Path "$base\scripts","$base\target\release" | Out-Null
Copy-Item -LiteralPath scripts\Measure-Showcase.ps1 -Destination "$base\scripts"
$files = @{ m1 = 'artifacts\m2a-m1-baseline\ribbonkit-showcase.exe'
            m2 = 'target\release\ribbonkit-showcase.exe' }
$hashes = @{ m1 = 'C66E02272FB0516E2E65D41E3D75988814FCD6F7420CE1D228C35711046CAB79'
             m2 = (Get-FileHash -LiteralPath $files.m2).Hash }
$env:RIBBONKIT_TRACE_IDLE = $null
foreach ($pass in 1..3) {
    $order = if ($pass -eq 2) { 'm2','m1' } else { 'm1','m2' }
    foreach ($version in $order) {
        Copy-Item -LiteralPath $files[$version] -Destination "$base\target\release\ribbonkit-showcase.exe" -Force
        & "$base\scripts\Measure-Showcase.ps1" -Profile release -ExpectedAdapter 'Intel(R) Graphics' -ExpectedHash $hashes[$version] -Workload motion,scroll,resize -RunName "$version-$pass"
    }
}
$params = @{ Profile='release'; ExpectedAdapter='Intel(R) Graphics'; ExpectedHash=$hashes.m2 }
$env:RIBBONKIT_TRACE_IDLE = '1'
.\scripts\Measure-Showcase.ps1 @params -Workload idle,foundation -RunName m2g-idle-01 -Repeat 3
Remove-Item Env:RIBBONKIT_TRACE_IDLE
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon,ribbon-resize -RunName m2g-controls-01 -Repeat 3
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon-retention -RunName m2g-retain-01
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon -Repeat 3 -RunName m2g-active-recheck
```

## M3-A fixed ribbon check

On 20 December 2026 the [M3-A worktree](m3.md#m3-a-verification) based on `20b4a50` ran on the ThinkPad P14s Gen 6, Windows 11 build 26300, on AC at 125%, Rust 1.100.1 x64 MSVC and GPUI 0.3.0. The ordinary release SHA-256 was `6F78D2CE964D32CB47727F48E1086DB543C4461712A6D55143557E5609CBF3AA`. The preserved [M2-G executable](#m2-g-measurements) matched its original hash before and after the builds. The sampler checked the executable hash and hardware Intel(R) Graphics on every launch. All samples reported driver 32.0.101.8804 and `gpu_software=false`.

These probes exercise the fixed M2 view. The new width solver has no runtime caller in A. No concurrent builds or captures ran. Use the [measurement method](#measurement-method) below for callback, CPU and memory definitions.

### Initial checks

One six-second sample each of idle and Foundations idle recorded zero root renders. Foundations had zero ribbon renders, projections, text requests, arrangements and notifications. It retained 15 entries and 13 handles. CPU was 0.058% and 0.039% respectively. Working set and private memory were 90.0/62.4 and 95.9/67.9 MiB.

In three standalone runs each, active and resize median P95 intervals were 17.67 and 10.55 ms. Maxima were 33.55 and 17.95 ms. Median CPU was 0.605% and 2.982%. Handler and issue-to-render P95 were 126.1 and 409.0 µs. These were higher than the historical M2-G values, so we repeated both workloads against the saved executable in the same session.

### Matched fixed workloads

Used the [M2 comparison procedure](#reproduce-the-comparison) with an isolated sampler under `artifacts/m3a-fixed-comparison`, the saved `artifacts/m3a-m2g-9c9bfe2/ribbonkit-showcase.exe` and the ordinary M3-A release. The three passes ran M2/M3, M3/M2 and M2/M3 at the same executable path. Each invocation used `-Profile release -ExpectedAdapter 'Intel(R) Graphics' -ExpectedHash $hashes[$version] -Workload ribbon,ribbon-resize -RunName "$version-$pass"` with keys `m2` and `m3`. Values are medians of the three fresh processes per row, except Max, which is the longest observed callback interval.

| Workload | Build | First ms | CPU % | Working MiB | Private MiB | Root / ribbon renders | P50 ms | P95 ms | P99 ms | Max ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Ribbon | M2-G | 209.90 | 0.975 | 99.9 | 71.9 | 360 / 360 | 16.65 | 17.76 | 18.88 | 36.75 |
| Ribbon | M3-A | 173.52 | 0.644 | 97.4 | 69.3 | 360 / 360 | 16.68 | 17.70 | 19.19 | 51.03 |
| Ribbon resize | M2-G | 192.97 | 2.788 | 103.9 | 76.0 | 810 / 810 | 7.15 | 10.57 | 16.53 | 17.95 |
| Ribbon resize | M3-A | 173.40 | 2.571 | 106.1 | 75.9 | 858 / 858 | 6.59 | 10.29 | 16.56 | 21.66 |

Median P95 changed by −0.06 ms for active callbacks and −0.28 ms for resize. Handler P95 was 131.4 µs on M2-G and 120.9 µs on M3-A. Issue-to-render P95 was 543.4 and 461.7 µs respectively. Both builds showed variation. This comparison does not establish a sustained CPU or dispatch cost increase.

All resize processes crossed the clipping threshold and restored a fitting 1000-unit body with 15 entries and 13 handles. No resize requested text or rebuilt a projection. M3-A private memory after five seconds of recovery was 63.7, 73.1 and 65.4 MiB, below the respective starts of 76.6, 75.9 and 76.9 MiB. These are separate processes. The five-cycle retention check and adaptive measurements remain for [M3-I](m3.md#intel-performance-review).

**Active outlier.** M3-A pass 1 recorded 180 transitions with 90 clicks and 90 executions in 6.008 seconds. P50 was 33.28 ms and P95 was 34.74 ms. Interval 2 reached 51.03 ms, the only matched gap over 50 ms. The maximum handler and issue-to-render times in that process were 407.9 and 787.5 µs. Passes 2 and 3 recorded 360 and 361 transitions with P95 of 17.70 and 17.53 ms. The table includes all three passes.

Repeated the active probe separately at the same isolated M3-A path with the same hash and adapter checks and `-Workload ribbon -Repeat 3 -RunName m3a-active-recheck`. The three processes completed 358, 359 and 359 transitions. P95 was 18.04, 18.06 and 17.85 ms with maxima of 34.89, 35.07 and 33.68 ms. The slower cadence did not recur. The cause remains open. These callback measurements cannot identify display presentation timing.

To reproduce the initial checks with the same binaries, choose unused run names.

```powershell
.\scripts\Use-Workspace.ps1
$params = @{ Profile='release'; ExpectedAdapter='Intel(R) Graphics'; ExpectedHash='6F78D2CE964D32CB47727F48E1086DB543C4461712A6D55143557E5609CBF3AA' }
$env:RIBBONKIT_TRACE_IDLE = '1'
.\scripts\Measure-Showcase.ps1 @params -Workload idle,foundation -RunName m3a-idle-01
Remove-Item Env:RIBBONKIT_TRACE_IDLE
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon,ribbon-resize -RunName m3a-controls-01
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon,ribbon-resize -Repeat 2 -RunName m3a-controls-02
```

## M3-B fixed ribbon check

On 20 December 2026 the [M3-B worktree](m3.md#m3-b-verification) based on `0c85ce2` ran on the ThinkPad P14s Gen 6, Windows 11 build 26300, on AC at 125%, Rust 1.100.1 x64 MSVC and GPUI 0.3.0. Every process matched the ordinary release hash below and reported Intel(R) Graphics, driver 32.0.101.8804, `gpu_software=false`. No builds or captures ran during sampling. The showcase still calls fixed layout. These are standalone regression checks. Adaptive rendering and matched comparisons remain for later slices.

Idle and Foundations idle each recorded zero root renders in one six-second probe. Foundations also recorded zero ribbon renders, projections, intrinsic requests, arrangements and notifications with 15 entries and 13 handles. CPU was 0.039% and 0.117% respectively. Working set and private memory were 90.0/62.2 and 104.9/76.9 MiB.

Three fresh processes per active workload produced the following medians. Max is the longest root callback interval across runs. CPU is normalized to the machine. See [measurement method](#measurement-method) for timing limits.

| Fixed workload | First callback ms | CPU % | Working set MiB | Private MiB | Root / ribbon renders | P50 ms | P95 ms | P99 ms | Max ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Ribbon | 143.19 | 0.585 | 98.1 | 70.0 | 360 / 360 | 16.66 | 17.39 | 18.26 | 34.51 |
| Ribbon resize | 145.45 | 2.694 | 102.7 | 74.6 | 827 / 827 | 7.04 | 10.33 | 16.83 | 27.88 |

Active P95 values were 17.57, 17.29 and 17.39 ms with 360, 359 and 360 transitions. All three delivered 180 clicks and 180 executions. Median per-run handler and issue-to-render P95 were 74.0 and 260.5 µs. Resize P95 was 12.88 ms on the first run and 10.33 and 9.89 ms on two repeats. The median was 0.07 ms above the historical M2-G value. The slower first run remains unexplained. All sweeps crossed the clip threshold with zero projections and zero intrinsic requests. Each returned to width 1000 with 15 entries and 13 handles. No timed interval exceeded 50 ms.

In one separate five-cycle process, each active and resize pair restored width 1000 without clipping, 16 entries and 13 handles. Only the first active phase missed the text cache once. Private memory started at 77.6 MiB. Five-second recovery readings were 75.0, 75.8, 64.5, 77.5 and 76.2 MiB. Active P95 ranged from 17.28 to 17.52 ms and resize P95 from 9.86 to 10.83 ms. The longest interval in these cycles was 19.70 ms.

To reproduce with the same binary, use fresh run names.

```powershell
.\scripts\Use-Workspace.ps1
$params = @{ Profile='release'; ExpectedAdapter='Intel(R) Graphics'; ExpectedHash='1155CBFFB42CC5B6B1788666B62FB5A170C1DC491E7ABDCB0134A87EF046D5CD' }
$env:RIBBONKIT_TRACE_IDLE = '1'
.\scripts\Measure-Showcase.ps1 @params -Workload idle,foundation -RunName m3b-idle-01
Remove-Item Env:RIBBONKIT_TRACE_IDLE
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon,ribbon-resize,ribbon-retention -RunName m3b-controls-01
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon,ribbon-resize -Repeat 2 -RunName m3b-controls-02
```

## M3-C fixed ribbon check

On 20 December 2026 the [M3-C worktree](m3.md#m3-c-verification) based on `15a09f6` ran on the ThinkPad P14s Gen 6 with Windows 11 build 26300, AC, 125%, Rust 1.100.1 x64 MSVC and GPUI 0.3.0. All processes used hardware Intel(R) Graphics, driver 32.0.101.8804. The sampler checked SHA-256 and rejected software rendering or a mismatched adapter. No builds or captures ran during sampling. These workloads use the default fixed definition. M3-C tests exercise adaptive layout but do not time its performance. The adaptive workloads remain in [M3-I](m3.md#intel-performance-review).

Idle and Foundations idle each recorded zero root renders over six seconds. Foundations recorded zero ribbon renders, notifications, projections, intrinsic requests and arrangements, with 15 entries and 13 handles. CPU was 0.058% and 0.039% respectively. Working set / private memory was 90.2 / 62.5 MiB and 96.6 / 68.4 MiB.

Three fresh release processes per workload produced these medians. Max is the longest root callback interval observed. See [measurement method](#measurement-method) for timing and CPU limits.

| Fixed workload | First callback ms | CPU % | Working set MiB | Private MiB | Root / ribbon renders | P50 ms | P95 ms | P99 ms | Max ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Ribbon | 157.38 | 0.547 | 100.2 | 72.0 | 360 / 360 | 16.66 | 17.28 | 18.43 | 34.76 |
| Ribbon resize | 158.56 | 2.968 | 104.5 | 76.3 | 766 / 766 | 7.55 | 11.31 | 16.45 | 18.19 |

Active P95 was 17.25, 17.28 and 17.28 ms. There were 360, 360 and 359 transitions with 180 clicks and executions each. Median handler and issue-to-render P95 were 86.1 and 276.0 µs. The third process finished on View with three handles. The first two finished on Home with 13. Resize P95 was 11.46, 11.31 and 11.14 ms. Every sweep crossed the clipping threshold, requested no text, rebuilt no projections and restored width 1000 with 15 entries and 13 handles.

**Same-process recovery.** After all five active/resize pairs, the ribbon returned to width 1000 without clipping, 16 entries and 13 handles. The only text cache miss was in the first active phase. Private memory started at 76.9 MiB and measured 75.2, 74.0, 73.3, 73.3 and 73.9 MiB after five seconds of recovery per pair. Active P95 ranged from 17.18 to 17.39 ms and resize P95 from 10.77 to 11.67 ms. The fifth active P99 rose to 34.25 ms after four cycles at 18.35–19.12 ms. The maximum over all five cycles was 35.88 ms. Keep tracking the occasional longer intervals.

To reproduce the standalone and retention samples, use fresh run names.

```powershell
.\scripts\Use-Workspace.ps1
$ErrorActionPreference = 'Stop'
$params = @{ Profile='release'; ExpectedAdapter='Intel(R) Graphics'; ExpectedHash='CDFE4B6A5FB448ECBE4CFE42E87536E164EA7B81DF64B185E12929DD3E7A8A87' }
$env:RIBBONKIT_TRACE_IDLE = '1'
.\scripts\Measure-Showcase.ps1 @params -Workload idle,foundation -RunName m3c-idle-01
Remove-Item Env:RIBBONKIT_TRACE_IDLE
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon,ribbon-resize -Repeat 3 -RunName m3c-controls-01
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon-retention -RunName m3c-retention-01
```

**Matched resize follow-up.** The standalone median exceeded the historical 10.26 ms M2-G P95 by 1.05 ms (10.2%). Repeated the [isolated comparison](#reproduce-the-comparison) in `artifacts/m3c-fixed-comparison` with the preserved [M2-G executable](m3.md#m3-a-verification) as `m2` and this ordinary release as `m3`. Each pass used the same path, checked the expected hash for each binary and ran only `-Workload ribbon-resize`. The order was M2/M3, M3/M2 and M2/M3. Each process swept both clipping states without any intrinsic requests or projection rebuilds. All restored width 1000, 15 entries and 13 handles.

| Build | First callback ms | CPU % | Working set MiB | Private MiB | Root / ribbon renders | P50 ms | P95 ms | P99 ms | Max ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| M2-G | 156.99 | 3.105 | 104.6 | 76.2 | 772 / 772 | 7.53 | 11.14 | 16.70 | 25.37 |
| M3-C | 155.50 | 3.281 | 104.5 | 76.2 | 765 / 765 | 7.60 | 10.60 | 16.54 | 17.48 |

M2-G P95 was 10.95, 11.14 and 11.32 ms. M3-C recorded 11.52, 10.60 and 10.46 ms. Matched median P95 was 0.54 ms lower in M3-C and CPU was 0.176 percentage points higher. Recovery private memory was 74.3 MiB at the median in both builds. The apparent resize slowdown did not repeat in the paired comparison. The spread and small sample warrant another CPU and resize comparison in M3-I. No timed interval exceeded 50 ms. These callback intervals cannot establish displayed frame times.

## M3-D fixed ribbon check

On 20 December 2026 the [M3-D worktree](m3.md#m3-d-verification) based on `00d2bb9` ran on the ThinkPad P14s Gen 6, Windows 11 build 26300, AC, 125%, Rust 1.100.1 x64 MSVC and GPUI 0.3.0. All nine original processes matched the release hash below and reported Intel(R) Graphics, driver 32.0.101.8804, `gpu_software=false`. The fixed resize sweep now shows and hides the body chevron as it crosses the clipping boundary. These standalone checks cover regression and recovery. The dedicated scroll workload is planned for M3-E.

Idle and Foundations idle each recorded zero root renders in six seconds. Foundations also recorded zero ribbon renders, projections, intrinsic requests, arrangements and notifications with 15 entries and 13 handles. Idle and Foundations CPU was 0.058% and 0.137%. Working set / private memory was 106.6 / 79.0 and 96.4 / 68.1 MiB respectively.

Medians of three fresh processes per workload follow. Max is the longest observed root callback interval. See [measurement method](#measurement-method) for timing limits.

| Fixed workload | First callback ms | CPU % | Working set MiB | Private MiB | Root / ribbon renders | P50 ms | P95 ms | P99 ms | Max ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Ribbon | 157.32 | 0.566 | 99.6 | 71.3 | 360 / 360 | 16.67 | 17.39 | 18.56 | 35.83 |
| Ribbon resize | 160.88 | 3.105 | 104.3 | 76.1 | 763 / 763 | 7.45 | 10.85 | 16.80 | 49.16 |

Active P95 was 17.37, 30.95 and 17.39 ms with 360, 342 and 360 transitions. The second process delivered 172 clicks and executions. The other two delivered 180 each. Median handler and issue-to-render P95 were 95.2 and 280.2 µs. In the slower trial their maxima were 185.7 and 430.9 µs. These timings do not establish the cause of the slowdown.

Resize P95 was 10.85, 12.56 and 10.68 ms. The median was 0.59 ms above the historical M2-G value. The first sweep reached 49.16 ms. All sweeps restored width 1000 without clipping, 15 entries and 13 handles after zero projection rebuilds or intrinsic requests. The standalone resize CPU was 0.137 percentage points above M3-C. Keep the matched comparison for M3-I.

**Same-process recovery.** Five cycles each restored 16 entries and 13 handles. Only the first active phase missed the text cache once. Private memory started at 78.2 MiB and measured 75.0, 74.0, 74.0, 73.5 and 73.4 MiB after the five-second recoveries. Active P95 ranged from 17.42 to 17.63 ms and resize P95 from 10.38 to 11.20 ms. The longest interval was 35.21 ms.

**Active recheck.** Three more processes with the same executable hash, hardware Intel adapter, driver, AC and scale produced P95 of 17.48, 17.63 and 17.58 ms. All completed 180 clicks and executions. The 30.95 ms P95 did not recur. No timed interval exceeded 50 ms across the original and follow-up samples.

Reproduce with fresh run names.

```powershell
.\scripts\Use-Workspace.ps1
$params = @{ Profile='release'; ExpectedAdapter='Intel(R) Graphics'; ExpectedHash='05D304AFF894A95DCA071B1E38D0A4A692F2DB431660462D26BDD9E57A2C33A2' }
$env:RIBBONKIT_TRACE_IDLE = '1'
.\scripts\Measure-Showcase.ps1 @params -Workload idle,foundation -RunName m3d-idle-01
Remove-Item Env:RIBBONKIT_TRACE_IDLE
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon,ribbon-resize -Repeat 3 -RunName m3d-controls-01
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon-retention -RunName m3d-retention-01
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon -Repeat 3 -RunName m3d-active-recheck
```

## M3-E scroll motion

On 20 December 2026 the [M3-E worktree](m3.md#m3-e-verification) based on `394f6fd` ran on the ThinkPad P14s Gen 6, Windows 11 build 26300, AC, 125%, Rust 1.100.1 x64 MSVC, GPUI 0.3.0. The sampler checked the ordinary executable hash and hardware Intel(R) Graphics. Logs report driver 32.0.101.8804 and `gpu_software=false`. These are standalone checks. The matched M2-G comparison is planned for M3-I.

The new [ribbon-scroll workload](../apps/showcase/src/probe/scroll.rs) opens Adaptive and Narrow on Home. After warm-up it dispatches GPUI mouse down and up at the actual chevrons, advances each row independently to 72, retargets both to 144 and reverses toward 72. A nine-unit pixel pan interrupts the body at its displayed offset. The strip finishes the reversal. Focus then reveals Help and Select all without changing tabs. Reset returns both offsets to zero. Four animated cycles and two immediate cycles take about 6.4 seconds. Input timers do not request frames.

Only the four continuous animated portions contribute callback intervals. The count restarts after each pause. Root and ribbon totals include focus, reset and instant input. CPU includes timed waits. Handler samples cover eight actions per cycle, including the two paired presses. The reversal timing is from the last direction change to the most recent ribbon render entry before the next check. On the immediate path the check precedes the pan. Other redraws could move that timestamp later. See [measurement limits](#measurement-method).

| Scroll run | First callback ms | CPU % | Working set MiB | Private MiB | Root / ribbon renders | P50 ms | P95 ms | P99 ms | Max ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Debug | 211.37 | 1.012 | 107.0 | 70.2 | 118 / 118 | 16.68 | 17.76 | 20.08 | 20.08 |
| Release, median of three | 184.30 | 0.527 | 97.6 | 69.2 | 119 / 119 | 16.69 | 17.76 | 18.55 | 35.14 |

Release P95 was 17.74, 17.76 and 17.84 ms. The first process recorded a 35.14 ms gap. The others peaked at 18.55 and 18.23 ms. Median handler P95 was 83.2 µs. Across 12 animated reversals the final render entry followed the reversal by 165.27–184.19 ms. The six immediate samples took 1.43–17.93 ms to render, with the offset already final during input. In the first trial, reversal started at strip/body 129.33/124.73. At interruption the strip was at 87.11 and the pan left the body at 94.91. The pair settled at 72/94.91.

Each release process requested 87 frames across the four animated cycles and zero during the two immediate cycles. Debug requested 86 and zero respectively. All four processes retained 29 text entries and 20 handles with zero projections, intrinsic requests, misses, command clicks, executions or selection changes. All 24 settled checks of 230 ms saw zero root renders, ribbon renders and motion requests.

### M3-E fixed regression checks

All three idle and three Foundations idle samples recorded zero root renders over six seconds. Foundations also recorded zero child renders, notifications, arrangements, projections or requests. Median CPU, working set and private memory were 0.078%, 98.3 MiB and 70.7 MiB for idle and 0.039%, 96.6 MiB and 68.3 MiB for Foundations.

Each fixed workload ran in three fresh release processes. The table reports medians and the longest observed interval.

| Fixed workload | First callback ms | CPU % | Working set MiB | Private MiB | Root / ribbon renders | P50 ms | P95 ms | P99 ms | Max ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Ribbon | 226.33 | 1.015 | 98.2 | 69.9 | 360 / 360 | 16.66 | 18.32 | 19.78 | 35.45 |
| Ribbon resize | 190.74 | 2.829 | 104.2 | 76.0 | 769 / 769 | 7.54 | 11.39 | 16.64 | 18.66 |

Active P95 was 18.32, 19.07 and 17.86 ms, with 360, 357 and 361 transitions. Each completed 180 clicks and executions except the second, which completed 179. Median handler and issue-to-render P95 were 184.1 and 577.1 µs. Resize P95 was 10.76, 11.97 and 11.39 ms. Every sweep crossed the clipping threshold and restored width 1000, 15 entries and 13 handles without rebuilding projections or requesting text. The higher active CPU and 1.13 ms increase over the historical M2-G resize P95 warranted a paired comparison.

**Same-process recovery.** Each cycle restored width 1000 without clipping, 16 entries and 13 handles. Only the first active phase missed the text cache once. Private memory started at 75.4 MiB. The five-second recovery samples were 64.0, 73.2, 73.2, 73.1 and 63.7 MiB. Resize P95 ranged from 9.73 to 11.41 ms.

**Slower active phases.** P95 was 18.15, 34.40, 18.25, 34.04 and 18.71 ms across the five cycles. The second and fourth completed 197 and 260 transitions respectively. The others completed 360 each. The longest interval reached 49.97 ms. On the two slower cycles maximum handler times were 315.7 and 400.1 µs and maximum issue-to-render times were 1.22 and 0.69 ms. This fixed workload makes no scroll requests. The counters do not explain the slower cadence.

Reproduce with fresh run names.

```powershell
.\scripts\Use-Workspace.ps1
.\scripts\Measure-Showcase.ps1 -Profile debug -ExpectedAdapter 'Intel(R) Graphics' -ExpectedHash 'AF239F464642184286053633D32BC4419D26AC8F35A59531D0D4FADDB3640F55' -Workload ribbon-scroll -RunName m3e-debug-01
$params = @{ Profile='release'; ExpectedAdapter='Intel(R) Graphics'; ExpectedHash='F93DF3427F71E81B20AAC616C262CE7F6E866506DC50D8552DE6FC89DDD5FCD8' }
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon-scroll -Repeat 3 -RunName m3e-scroll-01
$env:RIBBONKIT_TRACE_IDLE = '1'
.\scripts\Measure-Showcase.ps1 @params -Workload idle,foundation -Repeat 3 -RunName m3e-idle-01
Remove-Item Env:RIBBONKIT_TRACE_IDLE
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon,ribbon-resize -Repeat 3 -RunName m3e-controls-01
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon-retention -RunName m3e-retention-01
```

### M3-E paired follow-up

Repeated the [isolated comparison](#reproduce-the-comparison) in ignored `artifacts/m3e-fixed-comparison`. Use the preserved `artifacts/m3a-m2g-9c9bfe2/ribbonkit-showcase.exe` as `m2` with [its recorded SHA-256](m3.md#m3-a-verification), and the ordinary release above as `m3`. Run `-Workload ribbon,ribbon-resize` for each version in the order M2/M3, M3/M2, M2/M3. The sampler verified each hash and hardware adapter at the same executable path. No builds, captures or automation tests ran concurrently.

| Workload | Build | First callback ms | CPU % | Working set MiB | Private MiB | Root / ribbon renders | P50 ms | P95 ms | P99 ms | Max ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Ribbon | M2-G | 176.37 | 0.820 | 98.2 | 70.0 | 360 / 360 | 16.65 | 17.68 | 18.50 | 35.26 |
| Ribbon | M3-E | 241.91 | 0.605 | 100.3 | 72.2 | 360 / 360 | 16.68 | 17.76 | 18.52 | 19.83 |
| Ribbon resize | M2-G | 201.00 | 2.789 | 102.8 | 74.6 | 837 / 837 | 6.88 | 10.51 | 16.64 | 18.39 |
| Ribbon resize | M3-E | 196.30 | 2.668 | 105.1 | 76.5 | 800 / 800 | 7.14 | 10.87 | 16.39 | 19.22 |

The matched median P95 increases were 0.08 ms for active and 0.36 ms for resize, below the [review thresholds](m3.md#intel-performance-review). Active handler and issue-to-render P95 were 135.0 and 460.5 µs on M2-G and 116.2 and 403.8 µs on M3-E. Each active run completed 180 clicks and executions. Each resize restored the full width with 15 entries and 13 handles, zero intrinsic requests and zero projections. The higher standalone active CPU did not persist in this comparison. First callback varied from 137.82 to 262.25 ms in the three M3-E active runs. Keep monitoring startup and longer intervals in M3-I. The slower retention cadence did not recur in these fresh processes. No interval exceeded 50 ms across the M3-E checks.

## M3-F collapsed groups

On 21 December 2026 the [M3-F worktree](m3.md#m3-f-verification) based on `95e0e14` ran on the ThinkPad P14s Gen 6, Windows 11 build 26300, Rust 1.100.1 x64 MSVC, GPUI 0.3.0, 125%. The laptop reported battery power during development. The release sampler recorded AC at launch and verified the executable hash, Intel(R) Graphics, driver 32.0.101.8804 and `gpu_software=false`. No builds, captures or automation ran during sampling.

These regression probes use the original fixed definitions and the earlier **Inline only** scroll fixture. The table shows medians of three fresh runs and the largest single interval. Timings measure root render callback spacing. They do not measure presentation latency or the cost of opening a popup. The [flyout tests](../crates/ribbonkit-gpui/src/flyout/tests.rs) check settled renders and retained counts under a controlled GPUI clock. The combined surface workload still needs the minimized body in a later slice.

| Workload | First callback ms | CPU % | Working set MiB | Private MiB | Root / ribbon renders | P50 ms | P95 ms | P99 ms | Max ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Ribbon scroll | 182.21 | 0.430 | 97.8 | 69.3 | 112 / 112 | 16.66 | 17.53 | 35.23 | 36.14 |
| Ribbon | 192.26 | 0.625 | 100.6 | 72.5 | 355 / 355 | 16.66 | 17.32 | 34.41 | 35.31 |
| Ribbon resize | 176.10 | 3.553 | 105.6 | 76.2 | 790 / 790 | 7.20 | 10.06 | 16.35 | 31.94 |

**Scrolling.** P95 was 17.77, 17.53 and 17.53 ms. Each process made 80 motion requests across four animated cycles and zero across two immediate cycles. Final render entry after reversal took 164.64–187.73 ms with motion and 1.58–13.41 ms without. All 18 settled checks recorded zero root renders, ribbon renders and motion requests. Each run kept 29 text entries and 20 handles with zero projections, intrinsic requests, misses, clicks and selections. Median handler P95 was 92.2 µs.

**Active and resize.** Active P95 was 17.32, 17.31 and 17.42 ms over 355, 356 and 354 transitions. Median handler and issue-to-render P95 were 115.0 and 358.9 µs. Resize P95 was 10.06, 10.03 and 10.37 ms. Every sweep crossed the clipping threshold and restored width 1000, 15 entries and 13 handles without new projections, text requests or misses. Private memory after five seconds was 74.2, 74.3 and 74.5 MiB.

**Idle.** Idle and Foundations each recorded zero, one and zero root renders in the three six-second samples. Both isolated redraws coincided with pointer and activation changes at 4.685 s and 4.640 s respectively. Foundations had one child render and two arrangements with no notification, projection or text request. Repeating both probes produced zero renders. Median CPU, working set and private memory across the original three were 0.039%, 96.5 MiB and 68.7 MiB for idle and 0.059%, 96.3 MiB and 68.0 MiB for Foundations.

**Recovery.** Five active and resize cycles in one process restored width 1000 without clipping, 16 cache entries and 13 focus handles every time. Only the first active phase missed the text cache once. All five active phases completed 360 transitions with P95 from 17.32 to 17.51 ms. Resize P95 ranged from 10.12 to 10.91 ms. The maximum interval was 26.96 ms. Private memory started at 76.6 MiB. Five-second recovery samples were 74.5, 73.4, 77.1, 75.2 and 75.3 MiB.

Reproduce the standalone measurements from the repository root with fresh run names.

```powershell
.\scripts\Use-Workspace.ps1
$params = @{ Profile='release'; ExpectedAdapter='Intel(R) Graphics'; ExpectedHash='229B8B75FEE30BAF6DBEA1C52CE0F58E32F75C692CF25FE4F932F05BE6CDAA88' }
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon-scroll,ribbon,ribbon-resize -Repeat 3 -RunName m3f-controls-01
$env:RIBBONKIT_TRACE_IDLE = '1'
.\scripts\Measure-Showcase.ps1 @params -Workload idle,foundation -Repeat 3 -RunName m3f-idle-01
Remove-Item Env:RIBBONKIT_TRACE_IDLE
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon-retention -RunName m3f-retention-01
```

### M3-F comparison against M3-E

The initial scroll P99, active P99 and resize CPU warranted a second check. Used the [isolated comparison procedure](#reproduce-the-comparison) in ignored `artifacts/m3f-fixed-comparison`. The retained [M3-E binary](m3.md#m3-e-verification) matched its published SHA-256. The same sampler checked the hash and Intel hardware for each launch. Ran E/F, F/E, E/F at one executable path with `-Workload ribbon-scroll,ribbon,ribbon-resize` for each version. All 18 processes reported AC and driver 32.0.101.8804. Values are medians of three runs per version.

| Workload | E P95 ms | F P95 ms | E P99 ms | F P99 ms | E CPU % | F CPU % | E / F private MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Ribbon scroll | 17.26 | 17.48 | 17.74 | 33.18 | 0.469 | 0.410 | 69.3 / 69.1 |
| Ribbon | 17.43 | 17.37 | 34.50 | 19.43 | 0.683 | 0.781 | 72.3 / 71.8 |
| Ribbon resize | 10.64 | 10.47 | 16.65 | 16.63 | 3.359 | 3.359 | 76.3 / 76.3 |

**What to monitor.** Median P95 moved by at most 0.22 ms. Resize P95 for F was 14.18, 10.25 and 10.47 ms. The first sweep produced 557 renders, the others 775 and 761. All restored the original fit and counts. Active CPU was higher for F here, although its standalone median was lower than E in this comparison. The matched active maximum was 35.38 ms for E and 35.09 ms for F.

The [nearest-rank calculation](../apps/showcase/src/motion.rs) makes P99 the maximum for these short scroll samples of 81–82 intervals. F peaked at 34.43, 19.22 and 33.18 ms against E at 17.67, 17.74 and 18.28 ms. An earlier [M3-E run](#m3-e-scroll-motion) reached 35.14 ms. The repeated long intervals in F deserve further tracing. Median scroll handler P95 was 80.8 µs versus 90.2 µs in E. Both had zero projections or text requests during the probe, and no flyout was open. These counters do not identify a cause. No callback interval exceeded 50 ms across the standalone and matched runs. Keep presentation tracing and the matched M2-G review in M3-I.

## M3-G minimized ribbon

On 21 December 2026 the [M3-G worktree](m3.md#m3-g-verification) based on `169199a` ran on the ThinkPad P14s Gen 6, Windows 11 build 26300, Rust 1.100.1 x64 MSVC, GPUI 0.3.0, 125%. The release sampler checked the executable SHA-256 and live adapter. The initial 16 samples reported AC, Intel(R) Graphics, driver 32.0.101.8804 and hardware rendering. Builds, captures and interaction checks finished before sampling.

The table shows medians of three fresh processes and the largest individual interval. These probes measure root render callback spacing for the fixed ribbon and Inline only scroll fixture. The [new surface tests](m3.md#m3-g-verification) check open and closed idle behavior under the GPUI test clock. Timing the temporary body and interrupted closes on hardware remains part of the later motion and integration work.

| Workload | First callback ms | CPU % | Working set MiB | Private MiB | Root / ribbon renders | P50 ms | P95 ms | P99 ms | Max ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Ribbon scroll | 187.05 | 0.487 | 97.6 | 69.1 | 115 / 115 | 16.68 | 17.27 | 18.28 | 18.29 |
| Ribbon | 184.80 | 0.703 | 99.9 | 71.5 | 360 / 360 | 16.66 | 17.48 | 18.47 | 20.38 |
| Ribbon resize | 177.98 | 3.455 | 104.5 | 76.1 | 719 / 719 | 8.17 | 11.26 | 16.44 | 17.71 |

**Scrolling.** P95 was 17.27, 17.32 and 17.25 ms. Four animated cycles made 83, 82 and 83 motion requests. Each pair of immediate cycles made zero. After reversal the final render entry took 160.93–176.48 ms with motion and 0.62–15.94 ms without. All 18 settled checks recorded zero root renders, ribbon renders and motion requests. Each process retained 29 entries and 20 handles without new projections, intrinsic requests, misses, clicks or selections. Median handler P95 was 94.5 µs.

**Active and resize.** Active P95 was 17.48, 17.57 and 17.47 ms over 360, 360 and 361 transitions. Median handler and issue-to-render P95 were 116.5 and 419.8 µs. Resize P95 was 11.77, 11.09 and 11.26 ms. Each sweep crossed the clipping threshold and restored width 1000, 15 entries and 13 handles without projections, text requests or misses. After five seconds private memory was 74.1, 75.7 and 74.6 MiB.

**Idle.** All six traced samples recorded zero root renders. Foundations also recorded zero child renders, notifications and arrangements. Median CPU, working set and private memory were 0.020%, 96.2 MiB and 68.5 MiB for idle and 0.020%, 96.6 MiB and 68.3 MiB for Foundations.

**Recovery.** The first five-cycle process started at 76.2 MiB private memory. Five-second samples were 74.9, 64.4, 75.9, 75.8 and 64.7 MiB. Every sweep restored width 1000 without clipping, 16 entries and 13 focus handles. Only the first active phase missed the text cache once. Resize P95 ranged from 10.03 to 10.74 ms.

| Active cycle | Transitions | P50 ms | P95 ms | P99 ms | Max ms | Handler P95 µs | Issue to render P95 µs |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 358 | 16.66 | 17.53 | 18.55 | 34.78 | 96.3 | 370.7 |
| 2 | 356 | 16.66 | 17.37 | 34.60 | 34.73 | 83.4 | 378.4 |
| 3 | 177 | 33.45 | 35.71 | 51.00 | 51.07 | 220.9 | 644.2 |
| 4 | 361 | 16.60 | 18.57 | 19.45 | 20.56 | 192.8 | 623.5 |
| 5 | 359 | 16.64 | 19.23 | 20.17 | 35.34 | 206.6 | 615.5 |

Cycle 3 had three intervals over 50 ms at indices 12, 138 and 139 (50.18, 51.07 and 51.00 ms). The slower cadence extended across that phase. The maximum command handler time was 491.0 µs and the maximum issue-to-render time was 830.1 µs. Those two measurements cover only part of a frame. They cannot identify the source of the delay. The same process returned to 361 transitions in cycle 4.

**Repeat.** A later five-cycle run on AC with the same executable hash, Intel hardware, driver and 125% scale recorded 359–361 active transitions per phase. Active P95 was 18.42, 17.62, 17.56, 17.51 and 17.61 ms. The maximum interval across both workloads was 37.44 ms. Resize P95 ranged from 9.69 to 11.15 ms. Private memory started at 77.3 MiB and recovered to 65.1, 64.4, 73.7, 77.3 and 68.9 MiB. All five cycles again restored 16 entries and 13 handles. The earlier slowdown did not repeat. Keep it open for the matched M3-I review.

### M3-G resize comparison against M3-F

The standalone resize median was 1.20 ms above the [M3-F standalone median](#m3-f-collapsed-groups), crossing the review threshold. Repeated only `ribbon-resize` with the [isolated comparison procedure](#reproduce-the-comparison) in ignored `artifacts/m3g-resize-comparison`. Alternated F/G, G/F, F/G at one path. All six processes matched the published hashes, reported AC and used the same hardware Intel adapter and driver. Each restored width 1000, 15 entries and 13 handles. No new projections, intrinsic requests or misses.

| Build | P95 trials ms | Median P95 ms | Median P99 ms | Max ms | Median CPU % | Median private MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| M3-F | 9.41, 9.74, 9.34 | 9.41 | 16.47 | 21.12 | 2.261 | 76.3 |
| M3-G | 9.41, 9.66, 9.65 | 9.65 | 16.41 | 18.02 | 2.401 | 76.4 |

The paired comparison narrowed the difference in median P95 to 0.24 ms. Monitor resize variability and CPU in M3-I. These fixed-layout sweeps leave minimization disabled.

To reproduce the standalone runs, use fresh names under ignored `artifacts/measurements`.

```powershell
.\scripts\Use-Workspace.ps1
$params = @{ Profile='release'; ExpectedAdapter='Intel(R) Graphics'; ExpectedHash='3F731659C7DF31CEF922E64F691E795CF255A04B07AE6B5AF473C5D3001E015B' }
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon-scroll,ribbon,ribbon-resize -Repeat 3 -RunName m3g-controls-01
$env:RIBBONKIT_TRACE_IDLE = '1'
.\scripts\Measure-Showcase.ps1 @params -Workload idle,foundation -Repeat 3 -RunName m3g-idle-01
Remove-Item Env:RIBBONKIT_TRACE_IDLE
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon-retention -RunName m3g-retention-01
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon-retention -RunName m3g-retention-02
```

## M3-H tab and surface motion

On 21 December 2026 the [M3-H worktree](m3.md#m3-h-verification) based on `92d333e` ran on the ThinkPad P14s Gen 6, Windows 11 build 26300, Rust 1.100.1 x64 MSVC, GPUI 0.3.0, 125%. The ordinary release sampler checked SHA-256 and the actual renderer on every launch. All nine active samples reported AC and hardware Intel(R) Graphics, driver 32.0.101.8804. No concurrent builds, captures or UI Automation polling. The [separate Windows tests](m3.md#m3-h-verification) measure moving command bounds and interrupt a temporary close.

These are medians of three fresh processes per workload, except for the maximum across all three. Times measure root render callback spacing. The active ribbon case now repeatedly interrupts the selection marker and incoming content. The scroll case still uses the Inline only fixture. The resize sweep keeps the same tab and fixed layout throughout.

| Workload | First callback ms | CPU % | Working set MiB | Private MiB | Root / ribbon renders | P50 ms | P95 ms | P99 ms | Max ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Ribbon scroll | 158.13 | 0.352 | 97.7 | 69.2 | 114 / 114 | 16.67 | 17.96 | 19.02 | 35.32 |
| Ribbon | 161.42 | 0.547 | 99.4 | 71.1 | 360 / 360 | 16.67 | 17.32 | 18.67 | 21.10 |
| Ribbon resize | 170.86 | 2.773 | 105.2 | 76.9 | 605 / 605 | 9.79 | 12.94 | 16.75 | 19.27 |

**Scrolling.** P95 was 17.98, 17.96 and 17.27 ms. The 35.32 ms interval occurred in the first run. Subsequent maxima were 19.02 and 18.10 ms. Four animated cycles made 82, 81 and 83 frame requests. Two instant cycles per process made zero. Last render entry after reversal took 161.26–176.32 ms with motion and 3.60–15.70 ms without. Median handler P95 was 65.9 µs. All 18 settled samples recorded zero root renders, ribbon renders, motion requests, selections and clicks. The fixture kept 29 cache entries and 20 handles without new projections, intrinsic requests or misses.

**Active ribbon.** P95 was 17.24, 17.32 and 17.39 ms. Each process completed 45 cycles, 360 transitions, 180 clicks and executions, and 90 selections. Each returned to Home with Bold unchecked, 16 cache entries and 13 handles. The 90 projections matched the selection count. Each run had one intrinsic miss. The motion updates increased notifications to 356 from 180 in a 360-transition M3-G run. Root and ribbon renders remained one per step. Median handler and issue-to-render P95 were 95.1 and 258.1 µs.

**Resize.** P95 was 12.94, 12.06 and 13.67 ms. Each sweep crossed the clipping threshold and restored width 1000, 15 entries and 13 handles without new projections, intrinsic requests or misses. The five-second private memory samples were 74.3, 74.3 and 74.2 MiB. The median P95 was 1.68 ms above [M3-G](#m3-g-minimized-ribbon), triggering the paired check below.

**Idle.** All six traced runs reported zero root renders. The three Foundations samples also recorded zero child renders, notifications, arrangements and text requests. Median CPU, working set and private memory were 0.078%, 95.7 MiB and 67.9 MiB on the idle page and 0.059%, 96.5 MiB and 68.1 MiB on Foundations. Both CPU medians were slightly above M3-G's 0.020% with no redraws.

**Recovery.** The five-cycle process started at 78.2 MiB private memory. Five-second samples were 74.3, 73.9, 73.9, 73.4 and 77.5 MiB. All five restored width 1000 without clipping, 16 entries and 13 handles. Cycles 3 and 4 ended their active phase on View with three handles before the reset to Home. Only the first active phase missed the text cache once. Resize P95 ranged from 11.53 to 14.17 ms with zero new projections or intrinsic requests. No measured active, resize or scroll interval exceeded 50 ms in the 16 standalone processes.

| Active cycle | Transitions | P50 ms | P95 ms | P99 ms | Max ms | Handler P95 µs | Issue to render P95 µs |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 360 | 16.67 | 17.54 | 18.70 | 20.52 | 104.4 | 316.8 |
| 2 | 360 | 16.66 | 17.36 | 18.78 | 19.69 | 88.9 | 252.0 |
| 3 | 359 | 16.67 | 17.33 | 18.98 | 35.12 | 102.4 | 274.4 |
| 4 | 359 | 16.67 | 17.33 | 18.61 | 33.99 | 85.0 | 249.3 |
| 5 | 357 | 16.67 | 17.41 | 18.66 | 35.16 | 86.9 | 252.7 |

To reproduce the standalone samples, choose fresh names under ignored `artifacts/measurements`.

```powershell
.\scripts\Use-Workspace.ps1
$params = @{ Profile='release'; ExpectedAdapter='Intel(R) Graphics'; ExpectedHash='D9A6AF31531A87BC3E77B03BCD92E87EA3D4EF78FAE4F9BD668DCAAECB60CC35' }
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon-scroll,ribbon,ribbon-resize -Repeat 3 -RunName m3h-controls-01
$env:RIBBONKIT_TRACE_IDLE = '1'
.\scripts\Measure-Showcase.ps1 @params -Workload idle,foundation -Repeat 3 -RunName m3h-idle-01
Remove-Item Env:RIBBONKIT_TRACE_IDLE
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon-retention -RunName m3h-retention-01
```

### M3-H resize comparison against M3-G

Repeated `ribbon-resize` using the [isolated comparison procedure](#reproduce-the-comparison) in ignored `artifacts/m3h-comparison`. The preserved M3-G executable and ordinary M3-H build alternated G/H, H/G, G/H at one path. All six runs verified the release hashes, AC, hardware Intel(R) Graphics and driver 32.0.101.8804. All restored width 1000, 15 entries and 13 handles with zero new projections, intrinsic requests or misses.

| Build | P95 trials ms | Median P95 ms | Median P99 ms | Max ms | Median CPU % | Median private MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| M3-G | 10.97, 11.67, 11.50 | 11.50 | 16.60 | 25.14 | 3.242 | 75.7 |
| M3-H | 12.44, 10.98, 11.87 | 11.87 | 16.61 | 17.58 | 3.359 | 75.8 |

The matched median P95 difference was **+0.37 ms** (3.2%), below the 1.15 ms review threshold. Median CPU was 0.117 percentage points higher. The first pair had a 1.47 ms difference, the second favored H by 0.69 ms and the third differed by 0.37 ms. Keep watching resize variability and CPU. The matched M2-G integration comparison and dedicated surface workloads remain in M3-I.

## M3-I integration

On 21 December 2026 the ThinkPad P14s Gen 6 ran the [M3-I worktree](m3.md#m3-i-verification) based on `623771f` and the preserved M2-G executable from `9c9bfe2`. Windows 11 build 26300, 125%, Rust 1.100.1 x64 MSVC, GPUI 0.3.0. After reconnecting AC, every matched process reported Online, hardware Intel(R) Graphics and driver 32.0.101.8804. The sampler checked these ordinary release SHA-256 values before launch.

| Build | SHA-256 |
| --- | --- |
| M2-G | `28D1BBD2D038268CC6F5B85F65AE09FF277E4FB439206FFEEB1B07531E2D6B2A` |
| M3-I | `295C79887CDFB7BD093314677A9EF0DA3E6082CF7C6CED9C43D7488999B8DBBB` |

### Matched fixed workloads

Used the [isolated procedure](#reproduce-the-comparison) with `artifacts/m3i-comparison` as the base, `artifacts/m3a-m2g-9c9bfe2/ribbonkit-showcase.exe` and `target/release/ribbonkit-showcase.exe` as sources and `-Workload motion,scroll,resize,ribbon,ribbon-resize`. Alternated M2/M3, M3/M2, M2/M3. All 30 fresh processes used the same executable path and filename. No active trace, builds, captures or UI Automation polling ran concurrently. Each workload settled for two seconds before six seconds of sampling.

| Workload | M2-G P95 trials ms | M3-I P95 trials ms | Median change ms | Change |
| --- | --- | --- | ---: | ---: |
| motion | 17.65, 17.64, 17.50 | 17.86, 17.76, 17.92 | +0.22 | 1.2% |
| scroll | 17.60, 17.65, 17.54 | 17.45, 17.46, 17.56 | -0.14 | -0.8% |
| resize | 10.55, 9.80, 9.87 | 10.88, 9.82, 9.90 | +0.03 | 0.3% |
| ribbon | 17.67, 17.61, 17.60 | 17.49, 17.45, 17.66 | -0.12 | -0.7% |
| ribbon-resize | 9.69, 9.66, 10.02 | 10.51, 9.93, 10.18 | +0.49 | 5.1% |

All five differences are below the [review threshold](m3.md#intel-performance-review). Ribbon resize rose by 0.49 ms and 0.062 percentage points of CPU. The three pairs each showed a small increase, worth monitoring. The 12.94 ms standalone M3-H figure came from a different set of launches. The contemporaneous M2-G measurement is the comparison here.

Tables use the median of each run's statistics and the largest observed maximum. Times measure root render callback spacing. They do not measure screen presentation, GPU utilization or physical input latency.

**M2-G in this comparison**

| Workload | First callback ms | CPU % | Working set MiB | Private MiB | Root / ribbon renders | P50 ms | P95 ms | P99 ms | Max ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| motion | 143.11 | 0.487 | 97.4 | 69.8 | 359 / – | 16.68 | 17.64 | 18.28 | 36.06 |
| scroll | 150.26 | 0.857 | 100.1 | 71.9 | 360 / – | 16.67 | 17.60 | 18.62 | 37.52 |
| resize | 151.51 | 2.597 | 107.5 | 78.4 | 863 / – | 6.70 | 9.87 | 16.52 | 23.57 |
| ribbon | 149.13 | 0.547 | 100.4 | 72.4 | 360 / 360 | 16.67 | 17.61 | 18.45 | 33.97 |
| ribbon-resize | 147.43 | 2.670 | 104.5 | 76.3 | 848 / 848 | 6.85 | 9.69 | 16.66 | 21.44 |

**M3-I in this comparison**

| Workload | First callback ms | CPU % | Working set MiB | Private MiB | Root / ribbon renders | P50 ms | P95 ms | P99 ms | Max ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| motion | 143.89 | 0.468 | 92.0 | 64.2 | 359 / – | 16.70 | 17.86 | 19.12 | 34.87 |
| scroll | 150.71 | 0.624 | 94.7 | 66.5 | 361 / – | 16.67 | 17.46 | 18.29 | 34.80 |
| resize | 150.65 | 2.556 | 107.5 | 79.8 | 813 / – | 7.17 | 9.90 | 16.72 | 23.24 |
| ribbon | 149.09 | 0.565 | 99.8 | 71.5 | 359 / 359 | 16.65 | 17.49 | 18.27 | 35.81 |
| ribbon-resize | 148.78 | 2.732 | 104.5 | 76.0 | 826 / 826 | 7.08 | 10.18 | 16.27 | 18.46 |

Active M2-G completed 360, 359 and 361 transitions. M3-I completed 361, 359 and 357. All command, selection, partial-cycle and toggle checks passed. M3-I also animates interrupted tab changes during this workload. Median handler P95 changed from 84.1 to 94.5 µs and issue-to-render P95 from 283.1 to 302.4 µs. These small increases did not increase the median root interval P95. All fixed ribbon sweeps restored width 1000, 15 cache entries and 13 handles without new projections, intrinsic requests or misses. Five-second private memory samples were 74.2, 75.9 and 77.3 MiB for M2-G and 65.3, 73.2 and 75.9 MiB for M3-I. The largest matched interval was 37.52 ms on M2-G scrolling.

### Adaptive measurements

Three fresh runs per workload used the normal release executable at the workspace path. The scroll and surface probes time continuous animation segments separately from intentional pauses. The resize probe issues one new child width per root render. It ends after three complete round trips, which took 6.27–6.29 s here. The window remains 1000 logical pixels wide. The fixed ribbon resize workload above exercises a different path by resizing the native window.

| Workload | First callback ms | CPU % | Working set MiB | Private MiB | Root / ribbon renders | P50 ms | P95 ms | P99 ms | Max ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| ribbon-scroll | 149.71 | 0.410 | 97.8 | 69.1 | 116 / 116 | 16.67 | 17.38 | 18.27 | 20.03 |
| adaptive-resize | 149.15 | 0.779 | 100.1 | 71.7 | 374 / 374 | 16.65 | 17.54 | 18.75 | 35.04 |
| ribbon-surfaces | 147.18 | 0.449 | 98.6 | 70.1 | 192 / 192 | 16.66 | 17.79 | 18.49 | 36.02 |

- **Scrolling.** Four animated cycles requested 87, 84 and 83 frames. Two immediate cycles per run requested zero. Final render entry after reversal took 160.45–175.97 ms animated and 1.76–11.20 ms immediate. Median handler P95 was 82.7 µs. All 18 settled checks recorded zero root renders, child renders, motion requests, clicks and selections. The fixture kept 29 entries and 20 handles.
- **Adaptive resize.** Each process visited 63 widths 373 times in total, with five reversals. All six measured combinations appeared, the first observed collapse was at a 444 logical pixel inner viewport and 63 visits had residual overflow. The first collapse sample is specific to the sampled widths. All return visits matched the original groups, viewport and extent. Each run made 748 row arrangements, zero new projections and zero intrinsic requests or misses. The full layout retained 31 entries and 22 handles.
- **Surfaces.** Each process completed three cycles, 12 clicks, nine executions, six tab selections and three interrupted popup closes. This includes the event-only launcher and Copy. The median of three per-process P95s for the synchronous docked Font open call was 45.4 µs with only three observations per process. Each process recorded six projections, one intrinsic miss and 32 entries after visiting View. The narrowed dock retained 17 handles. All three restored samples recorded no renders, pending motion or open groups.

### Idle and recovery

All six traced samples recorded zero root renders. Foundations recorded zero ribbon renders, notifications, arrangements and text measurements. Median CPU, working set and private memory were 0.078%, 96.1 MiB and 68.2 MiB on idle and 0.039%, 96.5 MiB and 68.1 MiB on Foundations.

**Fixed recovery.** The process started at 77.1 MiB private memory. All five cycles restored width 1000 with no clipping, 16 entries and 13 handles. Only the first active phase missed the text cache once. The third active P99 reached 33.52 ms. The four other cycles stayed between 18.52 and 19.02 ms. Continue tracking the occasional longer intervals. The timing data cannot identify missed presentations.

| Cycle | Transitions | Active P50 / P95 / P99 ms | Max active ms | Handler / issue-to-render P95 µs | Resize P95 ms | Restored private MiB |
| --- | ---: | --- | ---: | --- | ---: | ---: |
| 1 | 359 | 16.63 / 17.84 / 18.73 | 34.34 | 102.7 / 428.7 | 10.11 | 75.3 |
| 2 | 358 | 16.65 / 17.54 / 18.52 | 36.42 | 86.1 / 287.1 | 9.98 | 64.6 |
| 3 | 356 | 16.66 / 17.87 / 33.52 | 36.28 | 105.3 / 470.4 | 10.18 | 77.1 |
| 4 | 359 | 16.67 / 17.60 / 18.66 | 35.29 | 105.4 / 416.5 | 10.23 | 77.5 |
| 5 | 359 | 16.67 / 17.73 / 19.02 | 35.83 | 102.0 / 422.1 | 10.12 | 73.9 |

**Adaptive recovery.** The first callback took 145.95 ms. Private memory started at 77.8 MiB. Each cycle combined one 125-visit round trip, one surface cycle and a switch to Indonesian Touch and back to English Compact. Each warm width sweep had zero intrinsic requests. Each complete cycle made six projections, 165 intrinsic requests and 77 misses including the intentional settings changes. The open flyout, minimized ribbon and restored Home tab kept 19, 10 and 22 handles respectively. All three 300 ms idle checks in every cycle recorded zero renders. All five six-second recovery periods were quiet with 31 cache entries, 22 handles, no popup and no pending motion. Private memory was sampled five seconds into recovery.

| Cycle | Root / ribbon renders | Active P50 / P95 / P99 ms | Max active ms | Restored private MiB |
| --- | ---: | --- | ---: | ---: |
| 1 | 193 / 193 | 16.69 / 17.91 / 33.30 | 34.26 | 69.7 |
| 2 | 191 / 191 | 16.63 / 17.66 / 18.27 | 34.65 | 69.7 |
| 3 | 194 / 194 | 16.68 / 17.58 / 18.42 | 18.50 | 69.5 |
| 4 | 195 / 195 | 16.69 / 17.69 / 20.06 | 33.88 | 69.5 |
| 5 | 191 / 191 | 16.66 / 17.66 / 18.68 | 35.62 | 69.4 |

The first five seconds of adaptive recovery testing averaged 0.546% CPU with 99.1 MiB working set and 70.5 MiB private memory at the sample point. Active intervals exclude intentional waits. Across all 47 release processes no measured active interval exceeded 50 ms. These finite recovery checks cannot rule out longer-term retention.

### Reproduce the additional M3-I runs

Use fresh run names and substitute the hash of the release build being checked. The commands show the recorded build.

```powershell
.\scripts\Use-Workspace.ps1
$ErrorActionPreference='Stop'
$params = @{ Profile='release'; ExpectedAdapter='Intel(R) Graphics'; ExpectedHash='295C79887CDFB7BD093314677A9EF0DA3E6082CF7C6CED9C43D7488999B8DBBB' }
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon-scroll,adaptive-resize,ribbon-surfaces -Repeat 3 -RunName m3i-controls-01
$env:RIBBONKIT_TRACE_IDLE = '1'
.\scripts\Measure-Showcase.ps1 @params -Workload idle,foundation -Repeat 3 -RunName m3i-idle-01
Remove-Item Env:RIBBONKIT_TRACE_IDLE
.\scripts\Measure-Showcase.ps1 @params -Workload ribbon-retention -RunName m3i-retention-01
.\scripts\Measure-Showcase.ps1 @params -Workload adaptive-retention -RunName m3i-adaptive-retention-01
```

## M4-A popup diagnostic

On 27 December 2026 the [focused Windows test](m4.md#m4-a-results) sampled both mounts at 125% on Intel(R) Graphics 32.0.101.8804. While the four cards were open with reduced motion, the render counts stayed constant across the scripted 1.6-second pause. The last unchanged state before Escape had 19 renders per mount in debug and 18 in release. The next observed change was the return to More options, 1,953 ms and 2,055 ms later respectively. Both mounts reported zero animation requests throughout. These are sampled ribbon counters. They do not measure GPU presentations or compare ordinary workloads with M3-I.

## M4-B command routing

On 27 December 2026 the [M4-B checks](m4.md#m4-b-results) used the ordinary release build on AC at 1920 × 1200, 60 Hz, 125%, Intel(R) Graphics 32.0.101.8804. The two focused probes used the same executable. Both matched the cache and focus counts from the saved M3-I logs in `m3i-idle-01` and `m3i-controls-01`.

| Workload | Settled interval | Cache entries | Focus handles | Renders while settled |
| --- | ---: | ---: | ---: | ---: |
| Foundations | 6.009 s | 15 | 13 | 0 |
| Restored adaptive ribbon | 300 ms | 32 | 17 | 0 |

Foundations had zero notifications, projections, arrangements, intrinsic requests or misses. The three adaptive surface cycles produced 12 clicks, nine executions and six selections. The restored ribbon requested no motion. These single samples check idle behavior and retention of the measured items. Full paired timing comparisons remain in M4-P.

The [portable wide-menu test](../crates/ribbonkit-core/tests/menus.rs) times the build of a prepared draft, then resolves every row in reverse order and checks each ID. One release run measured 170.4 µs and 38.6 µs for 1,000 rows, then 1.4921 ms and 539.3 µs for 10,000 rows. The test asserts identity, with no wall-clock threshold. Source inspection shows a single authored traversal with expected constant-time index operations per entry. Lookup follows at most four indexed entries without scanning siblings.

```powershell
.\scripts\Use-Workspace.ps1
cargo test --offline --locked --release -p ribbonkit-core --test menus wide_menus -- --nocapture
$env:RIBBONKIT_TRACE_IDLE = '1'
.\scripts\Measure-Showcase.ps1 -Profile release -ExpectedAdapter 'Intel(R) Graphics' -Workload foundation,ribbon-surfaces -RunName m4b-commands-01
```

Use a fresh run name for another sample.

## M4-C adaptive geometry

On 27 December 2026 one ordinary release sweep of the [M4-C layout](m4.md#m4-c-results) ran on AC at 125% on Intel(R) Graphics 32.0.101.8804, hardware rendering. The release SHA-256 was `6B9AF2B0B7C24E03C43BDE3A4A7DAEF0658F087387DABFF527268640A173131F`.

Across 373 visits to 63 widths, six fit choices and five reversals, all repeated widths selected identical layouts. The first collapse was at 444 logical pixels. The sweep recorded 748 viewport arrangements, zero projections, zero intrinsic requests and zero misses. It retained 31 cache entries and 22 handles. The observed root callback P95 was 17.76 ms in this one run. The paired performance comparison remains in M4-P.

```powershell
.\scripts\Use-Workspace.ps1
.\scripts\Measure-Showcase.ps1 -Profile release -Workload adaptive-resize -ExpectedAdapter 'Intel(R) Graphics' -RunName m4c-widths-01
```

Use a new run name for another sample.

## M4-D dropdown checks

On 27 December 2026 the [focused GPUI tests](../crates/ribbonkit-gpui/src/menu/tests.rs) exercised a 40-entry definition in a short client. A row drag, thumb drag and line wheel changed the offset with zero additional text measurement requests. After a warm open and 20 F4/Escape cycles the mount retained the same text entry and dock handle counts, with no additional motion requests. The open record owns the row handles and key subscription and was absent on close. Under the controlled GPUI clock the diagnostics stayed unchanged for another two seconds. This checks settled work in the test harness. Native input latency, heap retention and presentation timing remain unmeasured. See [M4-D verification](m4.md#m4-d-results) for the Windows runs.

## M4-E split focus and measurement

On 29 December 2026 the [GPUI split tests](../crates/ribbonkit-gpui/src/split/tests.rs) alternated a reduced layout and a 600 DIP layout three times. The focused arrow stayed addressable once in the accessibility tree. Each draw retained the starting handle count and added zero text measurement requests. Collapsing the group retired its extra arrow handle. Returning to full width restored the placement and the initial handle count. These are controlled GPUI assertions. No native timing or memory benchmark was run for this slice. See [M4-E verification](m4.md#m4-e-results).

## Measurement method

- A new process opens a 1000 × 650 logical window per workload. Startup measures entry into main through the first GPUI next-frame callback. It excludes process launch overhead. Time to the first visible presentation remains unknown.
- After a two-second settling timer, standard probes count root renders for six seconds per phase. [Ribbon scroll](#m3-e-scroll-motion) and the [adaptive probes](#adaptive-measurements) use scripted sequences with separate pauses or a fixed number of width visits. Intervals use monotonic timestamps and nearest-rank percentiles, excluding the initial timestamp. Motion repeats a 900 ms transition. The 400-cell grid travels up to 480 × 880 logical pixels. Resize alternates between widths of 820 and 1000 and can trigger extra callbacks between presentations. Programmatic scroll and resize bypass human input latency.
- CPU is process CPU time divided by wall time and logical processor count over approximately the first five seconds. Working set and private bytes are instantaneous samples at the end of that interval. The new probes also sample at the start and after resize recovery.
- Per-process GPU counters were unavailable in this environment. The original NVIDIA FrameView PresentMon_x64.exe 1.9.12728.0 attempt returned exit 1 with no usable capture. Display FPS, presentation latency and dropped frames remain unmeasured.

## Reproduce

Build the ordinary release executable from the root using a populated Cargo cache. Leave the window visible and untouched. The script starts a fresh process per workload and cycles through all workloads once per trial. Logs in `artifacts/measurements` include the power source at launch. Names include build, workload, device and trial. Use `-RunName` to create a new subdirectory. An existing name is rejected. Unnamed runs retain the original behavior of replacing matching files.

```powershell
.\scripts\Use-Workspace.ps1
cargo build --offline --locked --release
$env:RIBBONKIT_TRACE_IDLE = '1'
.\scripts\Measure-Showcase.ps1 -Profile release -ExpectedAdapter 'Intel(R) Graphics' -Workload idle,motion,scroll,resize,foundation -Repeat 3 -RunName review-01
Remove-Item Env:RIBBONKIT_TRACE_IDLE
```

Substitute the exact integrated device name on another laptop. Use `-Workload idle,motion` for a subset. For a battery comparison, save the AC logs before repeating unplugged. Only use `-Nvidia` for a separate NVIDIA run with nvidia-smi installed. Polling a discrete GPU can wake it.

To discover the device, run `cargo run --offline --locked --release -p showcase -- --probe=scroll`. The choices are idle, foundation, motion, scroll and resize. Each exits automatically. The script checks `gpu_device` and `gpu_software` from the actual renderer via `Window::gpu_specs()`. It rejects missing information, software rendering and a mismatched device. Without `-ExpectedAdapter`, the first hardware adapter observed must remain the same throughout that invocation.

The adapter check does not select a GPU. If the wrong GPU appears on a hybrid PC, use [Windows Graphics settings](https://support.microsoft.com/en-us/windows/hardware/display-graphics/optimizations-for-windowed-games-in-windows-11) to select the power-saving GPU for the relevant executable and restart it. Debug and release have separate paths. Verify the adapter again. The vendor alone cannot identify whether a GPU is integrated.

Add `-PresentMon 'path-to-PresentMon.exe'` with a compatible CLI to attempt a four-second PID-scoped capture. Check the CSV timestamps and contents. The script uses a unique session name and never requests elevation. If capture fails, check local ETW access and CLI compatibility separately.

## Original NVIDIA measurements, 15 December 2026

These single samples on the discrete GPU at 125% preceded minor changes to accessible text and capture support. The initial debug and release builds took 117 and 143 seconds with six Cargo jobs and some overlap. These timings describe setup only.

| Build | Workload | First callback ms | CPU % | Working set MiB | Private MiB | Renders | Median ms | P95 ms | GPU mean % | GPU used MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Debug | Idle | 1024 | 0.078 | 116.8 | 168.3 | 0 | — | — | 0 | 34 |
| Debug | Motion | 404 | 1.402 | 127.2 | 134.3 | 361 | 16.62 | 17.68 | 13.3 | 33–43 |
| Debug | Scroll | 499 | 2.572 | 129.6 | 141.1 | 358 | 16.66 | 17.89 | 12.4 | 33–43 |
| Debug | Resize | 482 | 3.846 | 123.7 | 480.6 | 550 | 10.57 | 15.65 | 17.3 | 52–85 |
| Release | Idle | 840 | 0.059 | 108.3 | 168.4 | 0 | — | — | 0 | 34 |
| Release | Motion | 384 | 0.682 | 118.8 | 134.7 | 358 | 16.68 | 17.82 | 13.1 | 33–43 |
| Release | Scroll | 480 | 1.072 | 121.1 | 142.1 | 360 | 16.66 | 17.92 | 13.2 | 33–43 |
| Release | Resize | 482 | 3.645 | 117.6 | 473.2 | 822 | 6.81 | 12.15 | 16.8 | 58–113 |

Each original GPU entry uses twelve nvidia-smi samples roughly 500 ms apart. Values are whole-device utilization means and memory ranges on the 6113 MiB GPU. Other software, clocks and sampling can affect them. In a separate preliminary release motion run, utilization was only 0-3%. Zero observed idle utilization does not prove the GPU powered down.

## M4-F menu lifetime

On 29 December 2026 the [consumer test](../crates/ribbonkit-gpui/tests/consumer.rs) opened four levels, invoked the deepest row and let the host open a sibling during delivery. Across 16 cycles the replacement state retained the same number of live focus handles and cached text entries. After the first cycle it added zero cache misses or animation requests. `RibbonDiagnostics.handles` now counts each open menu panel and its eligible row handles. These counters measure the active projection and text cache. They do not measure process memory. See [M4-F results](m4.md#m4-f-results).

## M4-G shared choice catalog

On 29 December 2026 the [public field test](../crates/ribbonkit-core/tests/fields.rs) built 10,000 choices with identical captions and distinct IDs. Two sessions shared one definition. Five writes selected IDs 9999, 0, 5000, 5000 and 9999. Four changed the revision. Each lookup returned the same item address in both sessions, and the second session retained its empty selection. Debug and release passed.

Source inspection of [value writes](../crates/ribbonkit-core/src/value.rs) confirms that the transaction stages only touched field IDs and values. Membership uses the definition's per-field index. The test checks identity and revision behavior. It does not measure allocator traffic, rendering time or gallery virtualization.

## M4-H option state changes

On 29 December 2026 the [independent consumer](../crates/ribbonkit-gpui/tests/consumer.rs) recorded `RibbonDiagnostics.requests` after the initial draw. A host toggle and choice restriction, checkbox and ordinary button activations, a three-state change, four radio arrow moves and repeated selection produced **zero additional intrinsic measurement requests** in debug and release. The test also traversed from the mixed checkbox through one radio stop to the launcher. This counter covers text measurement requests. It does not measure frame time or GPU cost. See [M4-H results](m4.md#m4-h-results).
