runner: windows-2025

### ED-S4-07: one keystroke at N cursors (µs per keystroke, 200 keystrokes each)

Budget (plan/04 §5.1): ≤ 2 ms + 10 µs per extra cursor. Release build, one thread.

| file | history | fragments | cursors | key | p50 | p95 | max | budget | p95 within |
|---|---|---:|---:|---|---:|---:|---:|---:|---|
| small | fresh | 1 | 1 | type | 12.2 | 21.3 | 111.3 | 2000 | yes |
| small | fresh | 1 | 1 | backspace | 12.8 | 17.4 | 41.8 | 2000 | yes |
| small | fresh | 1 | 10 | type | 126.7 | 164.9 | 554.8 | 2090 | yes |
| small | fresh | 1 | 10 | backspace | 209.4 | 268.0 | 442.6 | 2090 | yes |
| small | fresh | 1 | 100 | type | 1426.5 | 1711.8 | 1930.9 | 2990 | yes |
| small | fresh | 1 | 100 | backspace | 2063.4 | 2279.1 | 2973.3 | 2990 | yes |
| small | fresh | 1 | 1000 | type | 19069.2 | 24418.2 | 26887.8 | 11990 | **no** |
| small | fresh | 1 | 1000 | backspace | 28991.5 | 30896.1 | 34097.9 | 11990 | **no** |
| small | edited | 18916 | 1 | type | 16.5 | 19.5 | 33.5 | 2000 | yes |
| small | edited | 18916 | 1 | backspace | 19.3 | 21.8 | 37.3 | 2000 | yes |
| small | edited | 18916 | 10 | type | 193.2 | 221.9 | 288.8 | 2090 | yes |
| small | edited | 18916 | 10 | backspace | 236.1 | 274.9 | 427.0 | 2090 | yes |
| small | edited | 18916 | 100 | type | 1731.6 | 1953.2 | 4762.4 | 2990 | yes |
| small | edited | 18916 | 100 | backspace | 2349.4 | 2478.0 | 3606.4 | 2990 | yes |
| small | edited | 18916 | 1000 | type | 20658.4 | 24739.6 | 25260.1 | 11990 | **no** |
| small | edited | 18916 | 1000 | backspace | 29810.0 | 31233.5 | 37935.7 | 11990 | **no** |
| large | fresh | 1 | 1 | type | 12.1 | 17.8 | 49.2 | 2000 | yes |
| large | fresh | 1 | 1 | backspace | 13.9 | 23.4 | 65.1 | 2000 | yes |
| large | fresh | 1 | 10 | type | 174.9 | 215.7 | 484.0 | 2090 | yes |
| large | fresh | 1 | 10 | backspace | 202.8 | 237.8 | 296.2 | 2090 | yes |
| large | fresh | 1 | 100 | type | 1958.9 | 2348.9 | 4660.5 | 2990 | yes |
| large | fresh | 1 | 100 | backspace | 2881.7 | 3201.0 | 3730.0 | 2990 | **no** |
| large | fresh | 1 | 1000 | type | 25326.0 | 29534.4 | 31271.1 | 11990 | **no** |
| large | fresh | 1 | 1000 | backspace | 34967.2 | 45010.6 | 125451.0 | 11990 | **no** |
| large | edited | 19975 | 1 | type | 19.3 | 21.6 | 53.8 | 2000 | yes |
| large | edited | 19975 | 1 | backspace | 22.3 | 24.6 | 55.6 | 2000 | yes |
| large | edited | 19975 | 10 | type | 253.3 | 329.6 | 540.6 | 2090 | yes |
| large | edited | 19975 | 10 | backspace | 427.5 | 531.9 | 703.3 | 2090 | yes |
| large | edited | 19975 | 100 | type | 3140.1 | 4842.2 | 14048.2 | 2990 | **no** |
| large | edited | 19975 | 100 | backspace | 4071.5 | 4518.5 | 8130.5 | 2990 | **no** |
| large | edited | 19975 | 1000 | type | 28775.6 | 31863.7 | 37822.6 | 11990 | **no** |
| large | edited | 19975 | 1000 | backspace | 38017.0 | 43294.2 | 47757.8 | 11990 | **no** |

| cursors | resolve selections | Buffer::edit | anchor new cursors | N × Rope::replace alone | fragments after |
|---:|---:|---:|---:|---:|---:|
| 1 | 0.9 µs | 12.5 µs | 0.7 µs | 5.3 µs | 102 |
| 10 | 5.5 µs | 107.1 µs | 9.9 µs | 64.2 µs | 1011 |
| 100 | 45.7 µs | 1215.6 µs | 91.7 µs | 738.3 µs | 10101 |
| 1000 | 641.9 µs | 14586.1 µs | 1338.1 µs | 7483.2 µs | 101001 |
