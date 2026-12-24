runner: windows-2025

### ED-S4-07: one keystroke at N cursors (µs per keystroke, 200 keystrokes each)

Budget (plan/04 §5.1): ≤ 2 ms + 10 µs per extra cursor. Release build, one thread.

| file | history | fragments | cursors | key | p50 | p95 | max | budget | p95 within |
|---|---|---:|---:|---|---:|---:|---:|---:|---|
| small | fresh | 1 | 1 | type | 21.3 | 43.2 | 197.1 | 2000 | yes |
| small | fresh | 1 | 1 | backspace | 22.7 | 51.4 | 174.2 | 2000 | yes |
| small | fresh | 1 | 10 | type | 140.7 | 219.1 | 311.8 | 2090 | yes |
| small | fresh | 1 | 10 | backspace | 154.0 | 193.4 | 339.3 | 2090 | yes |
| small | fresh | 1 | 100 | type | 1439.7 | 1972.4 | 3368.6 | 2990 | yes |
| small | fresh | 1 | 100 | backspace | 2042.7 | 2297.1 | 3443.8 | 2990 | yes |
| small | fresh | 1 | 1000 | type | 15323.8 | 21537.4 | 27586.7 | 11990 | **no** |
| small | fresh | 1 | 1000 | backspace | 27527.4 | 34408.3 | 45917.1 | 11990 | **no** |
| small | edited | 18916 | 1 | type | 25.8 | 32.9 | 104.7 | 2000 | yes |
| small | edited | 18916 | 1 | backspace | 29.7 | 36.3 | 77.3 | 2000 | yes |
| small | edited | 18916 | 10 | type | 192.5 | 231.3 | 268.2 | 2090 | yes |
| small | edited | 18916 | 10 | backspace | 299.3 | 632.9 | 3901.9 | 2090 | yes |
| small | edited | 18916 | 100 | type | 1698.3 | 2203.6 | 2578.1 | 2990 | yes |
| small | edited | 18916 | 100 | backspace | 2329.1 | 3551.2 | 3966.6 | 2990 | **no** |
| small | edited | 18916 | 1000 | type | 17534.1 | 25561.7 | 38651.1 | 11990 | **no** |
| small | edited | 18916 | 1000 | backspace | 30686.2 | 45188.3 | 56430.9 | 11990 | **no** |
| large | fresh | 1 | 1 | type | 12.2 | 21.7 | 45.4 | 2000 | yes |
| large | fresh | 1 | 1 | backspace | 22.3 | 26.8 | 79.7 | 2000 | yes |
| large | fresh | 1 | 10 | type | 180.6 | 223.6 | 513.9 | 2090 | yes |
| large | fresh | 1 | 10 | backspace | 241.8 | 352.7 | 591.0 | 2090 | yes |
| large | fresh | 1 | 100 | type | 1873.0 | 2132.8 | 2917.1 | 2990 | yes |
| large | fresh | 1 | 100 | backspace | 2521.2 | 2873.3 | 3956.3 | 2990 | yes |
| large | fresh | 1 | 1000 | type | 23174.4 | 26520.1 | 34020.2 | 11990 | **no** |
| large | fresh | 1 | 1000 | backspace | 33344.8 | 35964.4 | 40456.1 | 11990 | **no** |
| large | edited | 19975 | 1 | type | 19.4 | 25.8 | 46.3 | 2000 | yes |
| large | edited | 19975 | 1 | backspace | 22.6 | 25.1 | 56.1 | 2000 | yes |
| large | edited | 19975 | 10 | type | 260.7 | 312.8 | 385.0 | 2090 | yes |
| large | edited | 19975 | 10 | backspace | 306.1 | 355.1 | 1694.1 | 2090 | yes |
| large | edited | 19975 | 100 | type | 2296.6 | 2523.7 | 3861.2 | 2990 | yes |
| large | edited | 19975 | 100 | backspace | 3153.6 | 3561.1 | 3962.9 | 2990 | **no** |
| large | edited | 19975 | 1000 | type | 25328.9 | 28741.8 | 40795.6 | 11990 | **no** |
| large | edited | 19975 | 1000 | backspace | 35879.5 | 38632.0 | 45580.4 | 11990 | **no** |

| cursors | resolve selections | Buffer::edit | anchor new cursors | N × Rope::replace alone | fragments after |
|---:|---:|---:|---:|---:|---:|
| 1 | 0.9 µs | 12.0 µs | 0.7 µs | 6.1 µs | 102 |
| 10 | 5.5 µs | 102.5 µs | 8.3 µs | 61.8 µs | 1011 |
| 100 | 43.7 µs | 1098.2 µs | 87.0 µs | 706.7 µs | 10101 |
| 1000 | 492.9 µs | 12063.2 µs | 1020.0 µs | 6902.4 µs | 101001 |
