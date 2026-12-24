linux x86_64, 4 threads available

Base text: 4194331 bytes, 76166 lines. 10000 anchors, 201 rounds; times are fastest / median / p95 in ms.
Each history ends with 2000 keystrokes timed one by one. "Along the history": anchors made while editing, half at random places, half near the latest edit. "Edited text only": every anchor sits in text inserted after the file was opened.

| operations | fragments (tombstones) | key digits mean / max | history: µs per operation | keystroke: median / p95 µs | anchors | in base text | `resolve_many`, creation order | `resolve_many`, document order | 10000 × `resolve` | 10000 × `anchor_at` |
|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|
| 2000 | 2002 (0) | 1.00 / 1 | 0.0 | 17.6 / 23.1 | along the history | 99% | 0.33 / 0.34 / 0.36 | 0.04 / 0.04 / 0.05 | 0.18 / 0.18 / 0.19 | 1.42 / 1.44 / 1.50 |
| | | | | | edited text only | 0% | 0.60 / 0.62 / 0.64 | 0.06 / 0.07 / 0.07 | 1.56 / 1.59 / 1.61 | 2.60 / 2.70 / 2.76 |
| 3000 | 3005 (100) | 1.75 / 2 | 21.3 | 18.8 / 21.5 | along the history | 98% | 0.27 / 0.28 / 0.29 | 0.07 / 0.07 / 0.08 | 0.49 / 0.50 / 0.52 | 3.28 / 3.31 / 3.37 |
| | | | | | edited text only | 0% | 0.93 / 0.96 / 0.98 | 0.07 / 0.08 / 0.09 | 1.78 / 1.80 / 1.83 | 2.72 / 2.85 / 2.90 |
| 12000 | 12018 (1075) | 1.57 / 3 | 21.0 | 22.3 / 24.9 | along the history | 97% | 0.38 / 0.40 / 0.42 | 0.15 / 0.16 / 0.19 | 0.76 / 0.78 / 0.80 | 3.46 / 3.49 / 3.52 |
| | | | | | edited text only | 0% | 1.24 / 1.26 / 1.30 | 0.18 / 0.19 / 0.21 | 2.63 / 2.68 / 2.73 | 3.25 / 3.28 / 3.34 |
| 102000 | 102176 (12586) | 1.79 / 4 | 26.0 | 25.7 / 28.6 | along the history | 85% | 1.84 / 1.87 / 1.89 | 1.25 / 1.27 / 1.29 | 2.57 / 2.61 / 2.65 | 5.47 / 5.52 / 5.62 |
| | | | | | edited text only | 0% | 4.08 / 4.16 / 4.24 | 1.15 / 1.17 / 1.19 | 5.26 / 5.31 / 5.39 | 5.77 / 5.85 / 5.97 |

Budget (ED-S4-04): `resolve_many` of 10000 anchors in at most 2 ms. Worst median on this machine:
- anchors in document order: 1.27 ms, within budget
- anchors in creation (shuffled) order: 4.16 ms, OVER BUDGET
