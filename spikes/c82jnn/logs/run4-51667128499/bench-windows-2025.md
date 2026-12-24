runner: windows-2025

### ED-S4-07: one keystroke at N cursors (µs per keystroke, 200 keystrokes each)

Budget (plan/04 §5.1): ≤ 2 ms + 10 µs per extra cursor. Release build, one thread.

| file | history | fragments | cursors | key | p50 | p95 | max | budget | p95 within |
|---|---|---:|---:|---|---:|---:|---:|---:|---|
| small | fresh | 1 | 1 | type | 11.4 | 20.1 | 103.0 | 2000 | yes |
| small | fresh | 1 | 1 | backspace | 12.7 | 16.0 | 48.8 | 2000 | yes |
| small | fresh | 1 | 10 | type | 129.7 | 231.0 | 403.3 | 2090 | yes |
| small | fresh | 1 | 10 | backspace | 218.2 | 262.5 | 1462.6 | 2090 | yes |
| small | fresh | 1 | 100 | type | 1416.0 | 1639.5 | 1953.2 | 2990 | yes |
| small | fresh | 1 | 100 | backspace | 2039.6 | 2979.2 | 3472.7 | 2990 | yes |
| small | fresh | 1 | 1000 | type | 15038.4 | 20376.4 | 21949.4 | 11990 | **no** |
| small | fresh | 1 | 1000 | backspace | 26813.8 | 30356.8 | 40202.5 | 11990 | **no** |
| small | edited | 18916 | 1 | type | 16.8 | 19.3 | 50.6 | 2000 | yes |
| small | edited | 18916 | 1 | backspace | 20.1 | 23.1 | 39.7 | 2000 | yes |
| small | edited | 18916 | 10 | type | 194.5 | 225.7 | 361.5 | 2090 | yes |
| small | edited | 18916 | 10 | backspace | 239.6 | 282.2 | 336.6 | 2090 | yes |
| small | edited | 18916 | 100 | type | 1644.9 | 1771.7 | 2108.8 | 2990 | yes |
| small | edited | 18916 | 100 | backspace | 2265.0 | 2396.2 | 3091.4 | 2990 | yes |
| small | edited | 18916 | 1000 | type | 16623.9 | 20882.3 | 27489.6 | 11990 | **no** |
| small | edited | 18916 | 1000 | backspace | 27197.7 | 29462.1 | 33268.5 | 11990 | **no** |
| large | fresh | 1 | 1 | type | 11.9 | 16.1 | 50.1 | 2000 | yes |
| large | fresh | 1 | 1 | backspace | 13.6 | 15.2 | 46.5 | 2000 | yes |
| large | fresh | 1 | 10 | type | 177.4 | 209.5 | 345.1 | 2090 | yes |
| large | fresh | 1 | 10 | backspace | 201.5 | 238.5 | 262.2 | 2090 | yes |
| large | fresh | 1 | 100 | type | 1850.1 | 2139.5 | 3038.6 | 2990 | yes |
| large | fresh | 1 | 100 | backspace | 2503.1 | 3051.0 | 4049.7 | 2990 | **no** |
| large | fresh | 1 | 1000 | type | 21942.8 | 26048.1 | 34932.1 | 11990 | **no** |
| large | fresh | 1 | 1000 | backspace | 32810.1 | 44394.8 | 150387.7 | 11990 | **no** |
| large | edited | 19975 | 1 | type | 19.6 | 24.7 | 55.1 | 2000 | yes |
| large | edited | 19975 | 1 | backspace | 23.0 | 26.0 | 120.5 | 2000 | yes |
| large | edited | 19975 | 10 | type | 261.2 | 307.2 | 408.1 | 2090 | yes |
| large | edited | 19975 | 10 | backspace | 303.7 | 360.0 | 441.4 | 2090 | yes |
| large | edited | 19975 | 100 | type | 2308.1 | 2601.8 | 3850.9 | 2990 | yes |
| large | edited | 19975 | 100 | backspace | 2992.8 | 3493.9 | 4862.4 | 2990 | **no** |
| large | edited | 19975 | 1000 | type | 25573.5 | 30461.0 | 36193.5 | 11990 | **no** |
| large | edited | 19975 | 1000 | backspace | 36367.4 | 58722.5 | 72005.0 | 11990 | **no** |

| cursors | resolve selections | Buffer::edit | anchor new cursors | N × Rope::replace alone | fragments after |
|---:|---:|---:|---:|---:|---:|
| 1 | 1.0 µs | 13.0 µs | 0.8 µs | 5.0 µs | 102 |
| 10 | 5.3 µs | 101.3 µs | 8.0 µs | 61.3 µs | 1011 |
| 100 | 41.0 µs | 1098.8 µs | 87.3 µs | 757.6 µs | 10101 |
| 1000 | 440.9 µs | 11739.4 µs | 973.5 µs | 6880.6 µs | 101001 |
