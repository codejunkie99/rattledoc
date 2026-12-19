# RattleDoc Head-to-Head Benchmark Results

Cold-start subprocess measurements (Linux `os.wait4` peak RSS + monotonic `perf_counter_ns`), verified with `qpdf --check` (PDF) and `pngcheck` (PNG).

## Latency, Memory & Output Size

| Workload | Engine | p50 (ms) | p95 (ms) | Min (ms) | Peak RSS (MB) | Output Size | Valid |
|---|---|---:|---:|---:|---:|---:|:---:|
| `report` | **rattle-doc** | 19.31 | 19.86 | 19.20 | 13.0 | 42.4 KB | PASS |
| `report` | **reportlab** | 292.28 | 300.11 | 287.81 | 22.6 | 6.7 KB | PASS |
| `report` | **weasyprint** | 1413.76 | 1444.43 | 1374.54 | 59.8 | 31.6 KB | PASS |
| `report` | **chrome-headless** | 1009.06 | 1033.55 | 964.20 | 143.6 | 126.0 KB | PASS |
| `report` | **playwright-chrome** | 1558.91 | 1564.25 | 1502.01 | 124.1 | 71.3 KB | PASS |
| `deck` | **rattle-doc** | 8.85 | 9.03 | 8.79 | 13.0 | 23.0 KB | PASS |
| `deck` | **reportlab** | 272.32 | 276.59 | 270.87 | 22.4 | 6.9 KB | PASS |
| `deck` | **weasyprint** | 1266.38 | 1282.29 | 1245.02 | 55.6 | 24.7 KB | PASS |
| `deck` | **chrome-headless** | 1012.30 | 1022.52 | 993.19 | 142.6 | 85.0 KB | PASS |
| `deck` | **playwright-chrome** | 1436.49 | 1484.67 | 1402.99 | 123.7 | 62.9 KB | PASS |
| `invoice` | **rattle-doc** | 5.07 | 5.09 | 4.91 | 13.0 | 10.9 KB | PASS |
| `invoice` | **reportlab** | 273.45 | 286.54 | 266.91 | 22.5 | 3.0 KB | PASS |
| `invoice` | **weasyprint** | 1016.66 | 1036.04 | 994.38 | 53.9 | 16.7 KB | PASS |
| `invoice` | **chrome-headless** | 956.42 | 957.75 | 940.04 | 142.0 | 53.5 KB | PASS |
| `invoice` | **playwright-chrome** | 1493.98 | 1509.30 | 1400.44 | 123.7 | 38.3 KB | PASS |
| `deck-png` | **rattle-doc** | 2850.86 | 2896.19 | 2849.97 | 27.9 | 13,504.9 KB | PASS |
| `deck-png` | **playwright-chrome** | 2004.80 | 2025.75 | 1966.06 | 128.7 | 291.5 KB | PASS |

## Binary / Runtime Footprint on Disk

| Engine | Footprint (MB) | Notes |
|---|---:|---|
| **rattle-doc** | 1.641 | Standalone ELF binary (1,720,320 bytes, 0 runtime deps) |
| **reportlab** | 8.1 | reportlab pkg (8.1 MB) + Python 3.12 runtime |
| **weasyprint** | 14.5 | weasyprint + Pango/Cairo/HarfBuzz/fontTools (+ Python runtime) |
| **chrome-headless** | 458.3 | /opt/google/chrome (458.3 MB) |
| **playwright-chrome** | 483.3 | Chrome (458.3 MB) + Playwright driver + Python |
