windows x86_64, 4 threads available

Base text: 4194331 bytes, 76166 lines. 10000 anchors, 201 rounds; times are fastest / median / p95 in ms.
Each history ends with 2000 keystrokes timed one by one. "Along the history": anchors made while editing, half at random places, half near the latest edit. "Edited text only": every anchor sits in text inserted after the file was opened.

| operations | fragments (tombstones) | key digits mean / max | history: µs per operation | keystroke: median / p95 µs | anchors | in base text | `resolve_many`, creation order | `resolve_many`, document order | 10000 × `resolve` | 10000 × `anchor_at` |
|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|
| 2000 | 2002 (0) | 1.00 / 1 | 0.0 | 19.5 / 23.8 | along the history | 99% | 0.45 / 0.49 / 0.53 | 0.05 / 0.05 / 0.06 | 0.23 / 0.23 / 0.27 | 2.09 / 2.16 / 2.80 |
| | | | | | edited text only | 0% | 0.60 / 0.61 / 0.72 | 0.08 / 0.08 / 0.09 | 1.89 / 1.93 / 2.00 | 4.04 / 4.06 / 4.28 |
| 3000 | 3005 (100) | 1.75 / 2 | 28.8 | 22.0 / 27.9 | along the history | 98% | 0.42 / 0.44 / 0.49 | 0.09 / 0.10 / 0.12 | 0.58 / 0.59 / 0.62 | 4.59 / 4.66 / 4.81 |
| | | | | | edited text only | 0% | 1.26 / 1.32 / 1.42 | 0.10 / 0.10 / 0.13 | 2.23 / 2.26 / 2.35 | 3.86 / 3.93 / 4.02 |
| 12000 | 12018 (1075) | 1.57 / 3 | 27.6 | 26.9 / 39.4 | along the history | 97% | 0.55 / 0.61 / 0.65 | 0.18 / 0.18 / 0.21 | 0.89 / 0.92 / 0.98 | 4.68 / 4.81 / 5.03 |
| | | | | | edited text only | 0% | 1.24 / 1.29 / 1.51 | 0.22 / 0.23 / 0.27 | 2.93 / 3.01 / 3.19 | 4.83 / 4.93 / 5.18 |
| 102000 | 102176 (12586) | 1.79 / 4 | 34.3 | 30.7 / 37.4 | along the history | 85% | 1.82 / 1.96 / 2.28 | 1.33 / 1.57 / 1.99 | 2.27 / 2.36 / 2.48 | 6.47 / 7.11 / 8.01 |
| | | | | | edited text only | 0% | 4.54 / 5.33 / 6.12 | 1.41 / 1.69 / 2.15 | 5.15 / 6.16 / 7.01 | 7.35 / 8.23 / 9.32 |

Budget (ED-S4-04): `resolve_many` of 10000 anchors in at most 2 ms. Worst median on this machine:
- anchors in document order: 1.69 ms, within budget
- anchors in creation (shuffled) order: 5.33 ms, OVER BUDGET
