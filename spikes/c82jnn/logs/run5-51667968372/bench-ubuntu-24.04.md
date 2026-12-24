runner: ubuntu-24.04

### ED-S4-07: one keystroke at N cursors (µs per keystroke, 200 keystrokes each)

Budget (plan/04 §5.1): ≤ 2 ms + 10 µs per extra cursor. Release build, one thread.

| file | history | fragments | cursors | key | p50 | p95 | max | budget | p95 within |
|---|---|---:|---:|---|---:|---:|---:|---:|---|
| small | fresh | 1 | 1 | type | 8.7 | 12.6 | 36.7 | 2000 | yes |
| small | fresh | 1 | 1 | backspace | 9.9 | 12.9 | 35.3 | 2000 | yes |
| small | fresh | 1 | 10 | type | 105.6 | 131.4 | 164.4 | 2090 | yes |
| small | fresh | 1 | 10 | backspace | 124.9 | 140.0 | 162.7 | 2090 | yes |
| small | fresh | 1 | 100 | type | 1187.4 | 1497.2 | 1752.3 | 2990 | yes |
| small | fresh | 1 | 100 | backspace | 1731.8 | 1898.4 | 2025.6 | 2990 | yes |
| small | fresh | 1 | 1000 | type | 17337.6 | 23594.1 | 39114.7 | 11990 | **no** |
| small | fresh | 1 | 1000 | backspace | 25999.1 | 28330.3 | 30247.4 | 11990 | **no** |
| small | edited | 18916 | 1 | type | 13.2 | 15.1 | 38.4 | 2000 | yes |
| small | edited | 18916 | 1 | backspace | 15.5 | 17.3 | 24.7 | 2000 | yes |
| small | edited | 18916 | 10 | type | 157.5 | 198.9 | 254.3 | 2090 | yes |
| small | edited | 18916 | 10 | backspace | 194.1 | 255.0 | 294.1 | 2090 | yes |
| small | edited | 18916 | 100 | type | 1418.8 | 1486.1 | 1836.3 | 2990 | yes |
| small | edited | 18916 | 100 | backspace | 1939.2 | 2025.8 | 2094.1 | 2990 | yes |
| small | edited | 18916 | 1000 | type | 18102.0 | 22555.1 | 23341.9 | 11990 | **no** |
| small | edited | 18916 | 1000 | backspace | 26898.6 | 28226.3 | 29405.3 | 11990 | **no** |
| large | fresh | 1 | 1 | type | 9.7 | 11.3 | 29.4 | 2000 | yes |
| large | fresh | 1 | 1 | backspace | 11.0 | 12.1 | 25.6 | 2000 | yes |
| large | fresh | 1 | 10 | type | 145.8 | 162.2 | 205.6 | 2090 | yes |
| large | fresh | 1 | 10 | backspace | 166.4 | 180.2 | 196.6 | 2090 | yes |
| large | fresh | 1 | 100 | type | 1640.6 | 2009.7 | 2214.3 | 2990 | yes |
| large | fresh | 1 | 100 | backspace | 2396.8 | 2811.4 | 3003.2 | 2990 | yes |
| large | fresh | 1 | 1000 | type | 22067.6 | 26422.2 | 28559.4 | 11990 | **no** |
| large | fresh | 1 | 1000 | backspace | 30334.0 | 32420.4 | 33855.7 | 11990 | **no** |
| large | edited | 19975 | 1 | type | 15.1 | 19.7 | 34.5 | 2000 | yes |
| large | edited | 19975 | 1 | backspace | 17.3 | 18.9 | 27.4 | 2000 | yes |
| large | edited | 19975 | 10 | type | 207.5 | 220.7 | 274.8 | 2090 | yes |
| large | edited | 19975 | 10 | backspace | 240.8 | 259.8 | 372.6 | 2090 | yes |
| large | edited | 19975 | 100 | type | 2121.5 | 2400.3 | 2814.6 | 2990 | yes |
| large | edited | 19975 | 100 | backspace | 2696.9 | 2930.2 | 3084.4 | 2990 | yes |
| large | edited | 19975 | 1000 | type | 25002.9 | 28927.4 | 30004.0 | 11990 | **no** |
| large | edited | 19975 | 1000 | backspace | 33043.1 | 34812.9 | 36532.4 | 11990 | **no** |

| cursors | resolve selections | Buffer::edit | anchor new cursors | N × Rope::replace alone | fragments after |
|---:|---:|---:|---:|---:|---:|
| 1 | 0.5 µs | 8.4 µs | 0.4 µs | 3.4 µs | 102 |
| 10 | 4.4 µs | 85.7 µs | 6.8 µs | 48.6 µs | 1011 |
| 100 | 30.9 µs | 933.1 µs | 68.5 µs | 543.5 µs | 10101 |
| 1000 | 518.3 µs | 11756.1 µs | 1048.6 µs | 5397.6 µs | 101001 |
