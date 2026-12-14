# Work laptop baseline · 15 December 2026

ThinkPad P14s Gen 6, Intel Core Ultra 7 255H, 16 logical processors, 31.49 GiB of OS-visible physical RAM, Windows 11 Pro 26H2 build 26300.10248. The OS reported Intel Graphics 32.0.101.8804 and NVIDIA RTX PRO 500 Blackwell Generation Laptop GPU 32.0.16.2114. GPUI selected the latter and reported software emulation false. NVIDIA reported 6113 MiB total graphics memory. The system drive had about 16.4 GiB free initially and 12.1 GiB after local builds.

These are single samples on the discrete laptop GPU at 125%. They do not establish integrated graphics performance, battery life or guaranteed refresh rates. The measurements preceded minor changes to accessible text and capture support. The initial debug and release builds took 117 and 143 seconds respectively with six Cargo jobs and some overlap. They are setup observations, not isolated compiler benchmarks.

## Measurements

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

### How to read these numbers

- A new process opens a 1000 × 650 logical window per row. Startup measures entry into main through the first GPUI next-frame callback. It excludes process launch overhead and does not establish time to first visible present. Separate launches reached about 1.45 seconds. Cache and device warm-up were uncontrolled.
- After a two-second settling timer, probes count root renders for six seconds. Intervals use monotonic timestamps and nearest-rank percentiles, excluding the first timestamp. The motion workload repeats a 900 ms transition. The 400-cell grid traveled up to 480 × 880 logical pixels. Resize alternated between widths of 820 and 1000. Programmatic scroll and resize bypass human input latency.
- CPU is process CPU time divided by wall time and logical processor count over approximately the first five seconds. Working set and private bytes are instantaneous process samples at the end of that interval. Resize substantially increased private bytes. Repeated resize and recovery in a single process need a longer trace before concluding whether resources are retained.
- Each GPU entry uses twelve nvidia-smi samples roughly 500 ms apart. Values are whole-device utilization means and memory ranges. Other software, clocks and sampling can affect them. In a separate preliminary release motion run, utilization was only 0–3%. Per-process GPU counters were unavailable here. Zero observed idle utilization does not prove the GPU powered down.
- NVIDIA FrameView's PresentMon_x64.exe 1.9.12728.0 returned exit 1 with no usable capture. PID and name targeting were tried. No display FPS, presentation latency or dropped frame rate is claimed. Resizing can trigger extra callbacks between presentations. Do not convert the resize intervals to displayed FPS.

## Reproduce

Build ordinary debug and release executables from the root. Leave the window visible and untouched during the run. The script uses one fresh process per workload and replaces logs under artifacts/measurements.

```powershell
.\scripts\Use-Workspace.ps1
cargo build --locked
cargo build --locked --release
.\scripts\Measure-Showcase.ps1 -Profile release -Workload idle,motion
.\scripts\Measure-Showcase.ps1 -Nvidia
```

Omit -Nvidia on machines without nvidia-smi. Add `-PresentMon 'path-to-PresentMon.exe'` with a compatible CLI to attempt a four-second PID-scoped capture. Check the CSV timestamps and contents. The script uses a unique session name and never requests elevation. A standalone installation is optional. If capture fails, check local ETW access and CLI compatibility separately.

For a single run use `cargo run --locked --release -p showcase -- --probe=scroll`. The choices are idle, motion, scroll and resize. Each exits automatically. Keep build output out of runtime measurements.
