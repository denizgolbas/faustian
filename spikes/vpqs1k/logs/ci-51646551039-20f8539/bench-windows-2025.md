windows x86_64, 4 threads available

Base text: 4194331 bytes, 76166 lines. 10000 anchors, 201 rounds; times are fastest / median / p95 in ms.
Each history ends with 2000 keystrokes timed one by one. "Along the history": anchors made while editing, half at random places, half near the latest edit. "Edited text only": every anchor sits in text inserted after the file was opened.

| operations | fragments (tombstones) | key digits mean / max | history: µs per operation | keystroke: median / p95 µs | anchors | in base text | `resolve_many`, creation order | `resolve_many`, document order | 10000 × `resolve` | 10000 × `anchor_at` |
|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|
| 2000 | 2002 (0) | 1.00 / 1 | 0.0 | 15.1 / 18.4 | along the history | 99% | 0.19 / 0.20 / 0.25 | 0.03 / 0.03 / 0.03 | 0.18 / 0.19 / 0.21 | 1.66 / 1.71 / 2.10 |
| | | | | | edited text only | 0% | 1.33 / 1.37 / 1.41 | 0.05 / 0.05 / 0.06 | 1.47 / 1.51 / 1.55 | 3.41 / 3.44 / 3.53 |
| 3000 | 3005 (100) | 1.75 / 2 | 21.9 | 16.5 / 19.0 | along the history | 98% | 0.23 / 0.26 / 0.30 | 0.05 / 0.05 / 0.06 | 0.48 / 0.49 / 0.52 | 3.85 / 3.91 / 4.26 |
| | | | | | edited text only | 0% | 1.51 / 1.55 / 1.61 | 0.06 / 0.06 / 0.09 | 1.68 / 1.72 / 1.75 | 3.21 / 3.24 / 3.33 |
| 12000 | 12018 (1075) | 1.57 / 3 | 20.6 | 19.7 / 22.3 | along the history | 97% | 0.39 / 0.42 / 0.46 | 0.09 / 0.10 / 0.11 | 0.70 / 0.72 / 0.77 | 3.91 / 3.94 / 4.05 |
| | | | | | edited text only | 0% | 1.99 / 2.03 / 2.10 | 0.12 / 0.13 / 0.18 | 2.34 / 2.38 / 2.51 | 3.90 / 3.94 / 4.03 |
| 102000 | 102176 (12586) | 1.79 / 4 | 24.9 | 22.9 / 25.6 | along the history | 85% | 1.59 / 1.64 / 1.71 | 1.06 / 1.21 / 1.59 | 1.81 / 1.87 / 1.97 | 5.10 / 5.33 / 6.23 |
| | | | | | edited text only | 0% | 3.61 / 4.06 / 4.41 | 1.01 / 1.10 / 1.49 | 4.05 / 4.43 / 6.37 | 5.34 / 5.67 / 6.29 |

Budget (ED-S4-04): `resolve_many` of 10000 anchors in at most 2 ms. Worst median on this machine:
- anchors in document order: 1.21 ms, within budget
- anchors in creation (shuffled) order: 4.06 ms, OVER BUDGET
