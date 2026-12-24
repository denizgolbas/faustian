runner: windows-2025

### ED-S4-07: one keystroke at N cursors (µs per keystroke, 200 keystrokes each)

Budget (plan/04 §5.1): ≤ 2 ms + 10 µs per extra cursor. Release build, one thread.

| file | history | fragments | cursors | key | p50 | p95 | max | budget | p95 within |
|---|---|---:|---:|---|---:|---:|---:|---:|---|
| small | fresh | 1 | 1 | type | 11.1 | 17.3 | 97.8 | 2000 | yes |
| small | fresh | 1 | 1 | backspace | 12.3 | 15.1 | 35.2 | 2000 | yes |
| small | fresh | 1 | 10 | type | 129.6 | 172.3 | 452.7 | 2090 | yes |
| small | fresh | 1 | 10 | backspace | 154.1 | 182.3 | 252.6 | 2090 | yes |
| small | fresh | 1 | 100 | type | 1444.6 | 1753.5 | 3321.2 | 2990 | yes |
| small | fresh | 1 | 100 | backspace | 2024.3 | 2355.3 | 2655.4 | 2990 | yes |
| small | fresh | 1 | 1000 | type | 15677.9 | 21792.8 | 25236.2 | 11990 | **no** |
| small | fresh | 1 | 1000 | backspace | 26534.6 | 28830.2 | 35880.7 | 11990 | **no** |
| small | edited | 18916 | 1 | type | 16.7 | 19.2 | 54.0 | 2000 | yes |
| small | edited | 18916 | 1 | backspace | 19.7 | 22.1 | 63.4 | 2000 | yes |
| small | edited | 18916 | 10 | type | 195.8 | 239.7 | 293.4 | 2090 | yes |
| small | edited | 18916 | 10 | backspace | 241.4 | 283.0 | 411.4 | 2090 | yes |
| small | edited | 18916 | 100 | type | 1642.7 | 1768.1 | 1995.6 | 2990 | yes |
| small | edited | 18916 | 100 | backspace | 2255.1 | 2492.4 | 3482.0 | 2990 | yes |
| small | edited | 18916 | 1000 | type | 16815.6 | 21105.3 | 26901.0 | 11990 | **no** |
| small | edited | 18916 | 1000 | backspace | 27279.7 | 29682.9 | 33320.3 | 11990 | **no** |
| large | fresh | 1 | 1 | type | 11.9 | 16.2 | 52.4 | 2000 | yes |
| large | fresh | 1 | 1 | backspace | 13.4 | 15.5 | 41.5 | 2000 | yes |
| large | fresh | 1 | 10 | type | 179.6 | 217.5 | 360.5 | 2090 | yes |
| large | fresh | 1 | 10 | backspace | 204.9 | 262.5 | 429.4 | 2090 | yes |
| large | fresh | 1 | 100 | type | 1892.3 | 2138.7 | 2622.5 | 2990 | yes |
| large | fresh | 1 | 100 | backspace | 2519.7 | 2803.9 | 3721.4 | 2990 | yes |
| large | fresh | 1 | 1000 | type | 22607.6 | 26368.3 | 32712.7 | 11990 | **no** |
| large | fresh | 1 | 1000 | backspace | 32457.1 | 34662.9 | 40435.1 | 11990 | **no** |
| large | edited | 19975 | 1 | type | 19.5 | 22.6 | 59.2 | 2000 | yes |
| large | edited | 19975 | 1 | backspace | 22.5 | 25.2 | 56.6 | 2000 | yes |
| large | edited | 19975 | 10 | type | 265.7 | 376.7 | 475.8 | 2090 | yes |
| large | edited | 19975 | 10 | backspace | 305.3 | 365.9 | 424.4 | 2090 | yes |
| large | edited | 19975 | 100 | type | 2322.7 | 2476.0 | 3892.4 | 2990 | yes |
| large | edited | 19975 | 100 | backspace | 3016.5 | 3459.1 | 4568.6 | 2990 | **no** |
| large | edited | 19975 | 1000 | type | 24931.4 | 28494.2 | 30845.2 | 11990 | **no** |
| large | edited | 19975 | 1000 | backspace | 35453.0 | 37916.4 | 46298.5 | 11990 | **no** |

| cursors | resolve selections | Buffer::edit | anchor new cursors | N × Rope::replace alone | fragments after |
|---:|---:|---:|---:|---:|---:|
| 1 | 0.9 µs | 11.6 µs | 0.7 µs | 5.3 µs | 102 |
| 10 | 5.5 µs | 106.5 µs | 8.5 µs | 61.3 µs | 1011 |
| 100 | 41.5 µs | 1115.9 µs | 86.8 µs | 749.2 µs | 10101 |
| 1000 | 444.4 µs | 11882.2 µs | 991.9 µs | 7211.1 µs | 101001 |
