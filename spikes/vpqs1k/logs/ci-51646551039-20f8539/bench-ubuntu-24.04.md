linux x86_64, 4 threads available

Base text: 4194331 bytes, 76166 lines. 10000 anchors, 201 rounds; times are fastest / median / p95 in ms.
Each history ends with 2000 keystrokes timed one by one. "Along the history": anchors made while editing, half at random places, half near the latest edit. "Edited text only": every anchor sits in text inserted after the file was opened.

| operations | fragments (tombstones) | key digits mean / max | history: µs per operation | keystroke: median / p95 µs | anchors | in base text | `resolve_many`, creation order | `resolve_many`, document order | 10000 × `resolve` | 10000 × `anchor_at` |
|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|
| 2000 | 2002 (0) | 1.00 / 1 | 0.0 | 15.7 / 19.8 | along the history | 99% | 0.26 / 0.27 / 0.32 | 0.04 / 0.04 / 0.05 | 0.18 / 0.19 / 0.20 | 1.70 / 1.72 / 1.75 |
| | | | | | edited text only | 0% | 1.42 / 1.44 / 1.47 | 0.06 / 0.06 / 0.10 | 1.49 / 1.51 / 1.53 | 3.18 / 3.20 / 3.23 |
| 3000 | 3005 (100) | 1.75 / 2 | 21.1 | 17.8 / 21.6 | along the history | 98% | 0.22 / 0.22 / 0.27 | 0.06 / 0.06 / 0.07 | 0.48 / 0.49 / 0.50 | 3.92 / 3.95 / 3.99 |
| | | | | | edited text only | 0% | 1.59 / 1.62 / 1.65 | 0.06 / 0.06 / 0.08 | 1.70 / 1.72 / 1.76 | 3.27 / 3.29 / 3.32 |
| 12000 | 12018 (1075) | 1.57 / 3 | 20.9 | 20.5 / 24.6 | along the history | 97% | 0.39 / 0.42 / 0.45 | 0.10 / 0.10 / 0.11 | 0.70 / 0.71 / 0.73 | 3.92 / 3.95 / 4.00 |
| | | | | | edited text only | 0% | 2.08 / 2.10 / 2.14 | 0.13 / 0.14 / 0.19 | 2.39 / 2.42 / 2.48 | 3.95 / 3.99 / 4.03 |
| 102000 | 102176 (12586) | 1.79 / 4 | 25.8 | 24.8 / 28.8 | along the history | 85% | 1.63 / 1.67 / 1.70 | 1.13 / 1.19 / 1.41 | 1.85 / 1.89 / 1.94 | 5.10 / 5.17 / 5.29 |
| | | | | | edited text only | 0% | 3.94 / 4.02 / 4.36 | 1.08 / 1.15 / 1.38 | 4.13 / 4.24 / 4.47 | 5.32 / 5.49 / 6.26 |

Budget (ED-S4-04): `resolve_many` of 10000 anchors in at most 2 ms. Worst median on this machine:
- anchors in document order: 1.19 ms, within budget
- anchors in creation (shuffled) order: 4.02 ms, OVER BUDGET
