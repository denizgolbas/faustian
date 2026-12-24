windows x86_64, 4 threads available

Base text: 4194331 bytes, 76166 lines. 10000 anchors, 201 rounds; times are fastest / median / p95 in ms.
Each history ends with 2000 keystrokes timed one by one. "Along the history": anchors made while editing, half at random places, half near the latest edit. "Edited text only": every anchor sits in text inserted after the file was opened.

| operations | fragments (tombstones) | key digits mean / max | history: µs per operation | keystroke: median / p95 µs | anchors | in base text | `resolve_many`, creation order | `resolve_many`, document order | 10000 × `resolve` | 10000 × `anchor_at` |
|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|
| 2000 | 2002 (0) | 1.00 / 1 | 0.0 | 13.4 / 16.1 | along the history | 99% | 0.21 / 0.25 / 0.30 | 0.02 / 0.02 / 0.03 | 0.15 / 0.15 / 0.16 | 1.11 / 1.15 / 1.23 |
| | | | | | edited text only | 0% | 0.36 / 0.38 / 0.41 | 0.04 / 0.04 / 0.05 | 1.04 / 1.07 / 1.12 | 2.24 / 2.27 / 3.41 |
| 3000 | 3005 (100) | 1.75 / 2 | 19.1 | 14.3 / 16.1 | along the history | 98% | 0.20 / 0.20 / 0.25 | 0.03 / 0.03 / 0.04 | 0.36 / 0.37 / 0.39 | 2.71 / 2.88 / 5.81 |
| | | | | | edited text only | 0% | 0.81 / 0.85 / 1.16 | 0.04 / 0.04 / 0.06 | 1.20 / 1.23 / 1.28 | 2.27 / 2.30 / 2.40 |
| 12000 | 12018 (1075) | 1.57 / 3 | 18.3 | 18.1 / 20.3 | along the history | 97% | 0.28 / 0.29 / 0.34 | 0.07 / 0.07 / 0.10 | 0.57 / 0.60 / 0.76 | 2.70 / 2.82 / 3.97 |
| | | | | | edited text only | 0% | 0.81 / 0.84 / 0.89 | 0.10 / 0.11 / 0.14 | 1.79 / 1.83 / 2.14 | 2.69 / 2.79 / 2.99 |
| 102000 | 102176 (12586) | 1.79 / 4 | 22.6 | 20.4 / 22.5 | along the history | 85% | 1.10 / 1.17 / 1.53 | 0.73 / 0.86 / 1.16 | 1.28 / 1.34 / 1.44 | 3.54 / 3.86 / 5.75 |
| | | | | | edited text only | 0% | 2.57 / 3.56 / 5.35 | 0.71 / 0.89 / 1.29 | 3.16 / 4.94 / 6.92 | 3.58 / 4.10 / 6.23 |

Budget (ED-S4-04): `resolve_many` of 10000 anchors in at most 2 ms. Worst median on this machine:
- anchors in document order: 0.89 ms, within budget
- anchors in creation (shuffled) order: 3.56 ms, OVER BUDGET
