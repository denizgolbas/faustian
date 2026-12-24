runner: windows-2025

### ED-S4-07: one keystroke at N cursors (µs per keystroke, 200 keystrokes each)

Budget (plan/04 §5.1): ≤ 2 ms + 10 µs per extra cursor. Release build, one thread.

| file | history | fragments | cursors | key | p50 | p95 | max | budget | p95 within |
|---|---|---:|---:|---|---:|---:|---:|---:|---|
| small | fresh | 1 | 1 | type | 8.8 | 15.5 | 90.8 | 2000 | yes |
| small | fresh | 1 | 1 | backspace | 9.8 | 11.0 | 35.5 | 2000 | yes |
| small | fresh | 1 | 10 | type | 99.0 | 130.1 | 216.4 | 2090 | yes |
| small | fresh | 1 | 10 | backspace | 118.2 | 140.4 | 206.6 | 2090 | yes |
| small | fresh | 1 | 100 | type | 1084.1 | 1297.7 | 1442.1 | 2990 | yes |
| small | fresh | 1 | 100 | backspace | 1584.6 | 1899.7 | 6238.0 | 2990 | yes |
| small | fresh | 1 | 1000 | type | 15818.2 | 20240.7 | 27768.3 | 11990 | **no** |
| small | fresh | 1 | 1000 | backspace | 23366.1 | 25749.8 | 30525.0 | 11990 | **no** |
| small | edited | 18916 | 1 | type | 13.1 | 15.4 | 32.3 | 2000 | yes |
| small | edited | 18916 | 1 | backspace | 15.3 | 16.9 | 29.0 | 2000 | yes |
| small | edited | 18916 | 10 | type | 148.9 | 181.1 | 259.5 | 2090 | yes |
| small | edited | 18916 | 10 | backspace | 187.8 | 283.6 | 368.0 | 2090 | yes |
| small | edited | 18916 | 100 | type | 1298.2 | 1380.2 | 1653.5 | 2990 | yes |
| small | edited | 18916 | 100 | backspace | 1781.2 | 1921.3 | 2632.9 | 2990 | yes |
| small | edited | 18916 | 1000 | type | 16210.3 | 20702.7 | 21562.3 | 11990 | **no** |
| small | edited | 18916 | 1000 | backspace | 24165.3 | 25208.2 | 30990.9 | 11990 | **no** |
| large | fresh | 1 | 1 | type | 9.5 | 11.9 | 45.0 | 2000 | yes |
| large | fresh | 1 | 1 | backspace | 10.6 | 11.9 | 33.7 | 2000 | yes |
| large | fresh | 1 | 10 | type | 137.6 | 165.5 | 370.0 | 2090 | yes |
| large | fresh | 1 | 10 | backspace | 156.9 | 182.0 | 216.2 | 2090 | yes |
| large | fresh | 1 | 100 | type | 1501.7 | 1760.2 | 2613.3 | 2990 | yes |
| large | fresh | 1 | 100 | backspace | 2004.5 | 2224.2 | 3030.5 | 2990 | yes |
| large | fresh | 1 | 1000 | type | 21643.0 | 25221.0 | 33313.7 | 11990 | **no** |
| large | fresh | 1 | 1000 | backspace | 28679.0 | 30519.4 | 39764.3 | 11990 | **no** |
| large | edited | 19975 | 1 | type | 15.1 | 16.8 | 30.8 | 2000 | yes |
| large | edited | 19975 | 1 | backspace | 17.4 | 25.8 | 75.7 | 2000 | yes |
| large | edited | 19975 | 10 | type | 196.7 | 231.7 | 378.3 | 2090 | yes |
| large | edited | 19975 | 10 | backspace | 230.8 | 262.8 | 353.8 | 2090 | yes |
| large | edited | 19975 | 100 | type | 2171.2 | 2542.9 | 3882.0 | 2990 | yes |
| large | edited | 19975 | 100 | backspace | 2958.0 | 3312.0 | 4240.4 | 2990 | **no** |
| large | edited | 19975 | 1000 | type | 23303.5 | 26505.9 | 29722.3 | 11990 | **no** |
| large | edited | 19975 | 1000 | backspace | 30464.9 | 31594.2 | 36859.9 | 11990 | **no** |

| cursors | resolve selections | Buffer::edit | anchor new cursors | N × Rope::replace alone | fragments after |
|---:|---:|---:|---:|---:|---:|
| 1 | 0.8 µs | 10.5 µs | 0.6 µs | 3.9 µs | 102 |
| 10 | 4.4 µs | 77.1 µs | 7.5 µs | 48.3 µs | 1011 |
| 100 | 34.9 µs | 917.3 µs | 72.5 µs | 620.2 µs | 10101 |
| 1000 | 361.8 µs | 9561.3 µs | 836.3 µs | 5374.4 µs | 101001 |
