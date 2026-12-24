local machine: Apple M5 class laptop (10 cores), macOS, shared with other agents
load average before: 37.13 38.96 27.38
commit: ab02435
rustc 1.100.1 (20ddd0171 2026-11-25)

macos aarch64, 10 threads available

Base text: 4194331 bytes, 76166 lines. 10000 anchors, 201 rounds; times are fastest / median / p95 in ms.
Each history ends with 2000 keystrokes timed one by one. "Along the history": anchors made while editing, half at random places, half near the latest edit. "Edited text only": every anchor sits in text inserted after the file was opened.

| operations | fragments (tombstones) | key digits mean / max | history: µs per operation | keystroke: median / p95 µs | anchors | in base text | `resolve_many`, creation order | `resolve_many`, document order | 10000 × `resolve` | 10000 × `anchor_at` |
|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|
| 2000 | 2002 (0) | 1.00 / 1 | 0.0 | 11.4 / 29.9 | along the history | 99% | 0.16 / 0.19 / 0.57 | 0.02 / 0.03 / 0.08 | 0.13 / 0.16 / 0.26 | 0.74 / 1.84 / 4.53 |
| | | | | | edited text only | 0% | 0.25 / 0.65 / 2.88 | 0.04 / 0.04 / 0.25 | 0.81 / 1.54 / 2.65 | 1.59 / 2.74 / 4.29 |
| 3000 | 3005 (100) | 1.75 / 2 | 26.5 | 16.0 / 37.1 | along the history | 98% | 0.16 / 0.16 / 0.48 | 0.04 / 0.04 / 0.14 | 0.25 / 0.34 / 0.81 | 1.93 / 3.26 / 5.61 |
| | | | | | edited text only | 0% | 0.44 / 0.71 / 1.57 | 0.05 / 0.05 / 0.18 | 0.96 / 2.19 / 5.59 | 1.70 / 3.30 / 6.31 |
| 12000 | 12018 (1075) | 1.57 / 3 | 34.8 | 26.3 / 38.3 | along the history | 97% | 0.20 / 0.21 / 0.67 | 0.07 / 0.07 / 0.23 | 0.37 / 0.45 / 0.98 | 1.90 / 2.80 / 5.75 |
| | | | | | edited text only | 0% | 0.56 / 1.40 / 2.03 | 0.09 / 0.15 / 0.28 | 1.34 / 3.49 / 6.17 | 2.07 / 4.36 / 7.21 |
| 102000 | 102176 (12586) | 1.79 / 4 | 31.1 | 19.6 / 62.0 | along the history | 85% | 0.97 / 1.93 / 3.60 | 1.12 / 2.19 / 3.41 | 0.94 / 2.44 / 4.86 | 4.75 / 8.99 / 13.26 |
| | | | | | edited text only | 0% | 4.50 / 7.26 / 10.50 | 1.05 / 2.09 / 3.95 | 4.75 / 10.90 / 19.81 | 5.42 / 13.13 / 25.48 |

Budget (ED-S4-04): `resolve_many` of 10000 anchors in at most 2 ms. Worst median on this machine:
- anchors in document order: 2.19 ms, OVER BUDGET
- anchors in creation (shuffled) order: 7.26 ms, OVER BUDGET

load average after: 31.03 37.45 27.10
