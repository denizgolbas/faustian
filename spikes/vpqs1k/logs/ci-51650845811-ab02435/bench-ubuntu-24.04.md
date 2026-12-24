linux x86_64, 4 threads available

Base text: 4194331 bytes, 76166 lines. 10000 anchors, 201 rounds; times are fastest / median / p95 in ms.
Each history ends with 2000 keystrokes timed one by one. "Along the history": anchors made while editing, half at random places, half near the latest edit. "Edited text only": every anchor sits in text inserted after the file was opened.

| operations | fragments (tombstones) | key digits mean / max | history: µs per operation | keystroke: median / p95 µs | anchors | in base text | `resolve_many`, creation order | `resolve_many`, document order | 10000 × `resolve` | 10000 × `anchor_at` |
|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|
| 2000 | 2002 (0) | 1.00 / 1 | 0.0 | 19.1 / 24.5 | along the history | 99% | 0.29 / 0.31 / 0.37 | 0.05 / 0.05 / 0.06 | 0.23 / 0.24 / 0.27 | 2.22 / 2.25 / 2.40 |
| | | | | | edited text only | 0% | 0.82 / 0.86 / 0.88 | 0.07 / 0.07 / 0.08 | 1.96 / 1.98 / 2.03 | 4.13 / 4.18 / 4.28 |
| 3000 | 3005 (100) | 1.75 / 2 | 27.3 | 21.7 / 30.0 | along the history | 98% | 0.30 / 0.32 / 0.38 | 0.07 / 0.07 / 0.09 | 0.63 / 0.65 / 0.66 | 5.10 / 5.22 / 5.35 |
| | | | | | edited text only | 0% | 1.35 / 1.39 / 1.43 | 0.08 / 0.08 / 0.11 | 2.23 / 2.25 / 2.30 | 4.23 / 4.27 / 4.35 |
| 12000 | 12018 (1075) | 1.57 / 3 | 26.3 | 24.9 / 30.4 | along the history | 97% | 0.46 / 0.49 / 0.54 | 0.13 / 0.13 / 0.17 | 0.90 / 0.92 / 1.03 | 5.15 / 5.24 / 5.40 |
| | | | | | edited text only | 0% | 1.60 / 1.62 / 2.16 | 0.17 / 0.19 / 0.23 | 3.10 / 3.12 / 3.19 | 5.11 / 5.17 / 5.27 |
| 102000 | 102176 (12586) | 1.79 / 4 | 31.5 | 29.6 / 34.7 | along the history | 85% | 2.10 / 2.16 / 2.22 | 1.51 / 1.73 / 1.94 | 2.44 / 2.49 / 2.60 | 6.83 / 7.33 / 8.39 |
| | | | | | edited text only | 0% | 5.42 / 6.04 / 6.67 | 1.57 / 1.74 / 1.93 | 5.98 / 6.60 / 7.38 | 7.35 / 7.97 / 8.49 |

Budget (ED-S4-04): `resolve_many` of 10000 anchors in at most 2 ms. Worst median on this machine:
- anchors in document order: 1.74 ms, within budget
- anchors in creation (shuffled) order: 6.04 ms, OVER BUDGET
