runner: ubuntu-24.04

### ED-S4-07: one keystroke at N cursors (µs per keystroke, 200 keystrokes each)

Budget (plan/04 §5.1): ≤ 2 ms + 10 µs per extra cursor. Release build, one thread.

| file | history | fragments | cursors | key | p50 | p95 | max | budget | p95 within |
|---|---|---:|---:|---|---:|---:|---:|---:|---|
| small | fresh | 1 | 1 | type | 10.6 | 15.2 | 49.9 | 2000 | yes |
| small | fresh | 1 | 1 | backspace | 12.1 | 14.7 | 35.2 | 2000 | yes |
| small | fresh | 1 | 10 | type | 130.0 | 158.5 | 203.3 | 2090 | yes |
| small | fresh | 1 | 10 | backspace | 152.7 | 169.6 | 182.2 | 2090 | yes |
| small | fresh | 1 | 100 | type | 1457.3 | 1760.2 | 2183.1 | 2990 | yes |
| small | fresh | 1 | 100 | backspace | 2062.8 | 2258.3 | 2446.8 | 2990 | yes |
| small | fresh | 1 | 1000 | type | 17770.4 | 24388.0 | 27847.3 | 11990 | **no** |
| small | fresh | 1 | 1000 | backspace | 29002.2 | 31426.9 | 32964.0 | 11990 | **no** |
| small | edited | 18916 | 1 | type | 16.0 | 18.5 | 31.3 | 2000 | yes |
| small | edited | 18916 | 1 | backspace | 19.2 | 22.1 | 36.5 | 2000 | yes |
| small | edited | 18916 | 10 | type | 191.7 | 205.2 | 217.1 | 2090 | yes |
| small | edited | 18916 | 10 | backspace | 237.0 | 295.4 | 381.8 | 2090 | yes |
| small | edited | 18916 | 100 | type | 1705.0 | 1748.0 | 1788.4 | 2990 | yes |
| small | edited | 18916 | 100 | backspace | 2315.6 | 2401.3 | 2504.4 | 2990 | yes |
| small | edited | 18916 | 1000 | type | 19367.7 | 24675.8 | 25789.6 | 11990 | **no** |
| small | edited | 18916 | 1000 | backspace | 30530.9 | 31851.1 | 33787.2 | 11990 | **no** |
| large | fresh | 1 | 1 | type | 11.7 | 13.9 | 31.5 | 2000 | yes |
| large | fresh | 1 | 1 | backspace | 13.4 | 14.6 | 23.5 | 2000 | yes |
| large | fresh | 1 | 10 | type | 179.5 | 200.4 | 240.5 | 2090 | yes |
| large | fresh | 1 | 10 | backspace | 207.3 | 225.1 | 283.7 | 2090 | yes |
| large | fresh | 1 | 100 | type | 1872.7 | 2433.7 | 2722.4 | 2990 | yes |
| large | fresh | 1 | 100 | backspace | 2746.6 | 3130.0 | 3624.1 | 2990 | **no** |
| large | fresh | 1 | 1000 | type | 24555.5 | 28586.6 | 31516.5 | 11990 | **no** |
| large | fresh | 1 | 1000 | backspace | 34377.3 | 36040.1 | 38347.8 | 11990 | **no** |
| large | edited | 19975 | 1 | type | 18.1 | 19.8 | 29.3 | 2000 | yes |
| large | edited | 19975 | 1 | backspace | 21.3 | 23.3 | 31.7 | 2000 | yes |
| large | edited | 19975 | 10 | type | 252.3 | 269.9 | 325.0 | 2090 | yes |
| large | edited | 19975 | 10 | backspace | 293.3 | 315.4 | 360.0 | 2090 | yes |
| large | edited | 19975 | 100 | type | 2394.4 | 2522.5 | 2771.7 | 2990 | yes |
| large | edited | 19975 | 100 | backspace | 3204.7 | 3706.2 | 4012.8 | 2990 | **no** |
| large | edited | 19975 | 1000 | type | 26819.1 | 30863.3 | 31622.6 | 11990 | **no** |
| large | edited | 19975 | 1000 | backspace | 37852.6 | 39513.3 | 46314.6 | 11990 | **no** |

| cursors | resolve selections | Buffer::edit | anchor new cursors | N × Rope::replace alone | fragments after |
|---:|---:|---:|---:|---:|---:|
| 1 | 0.7 µs | 10.2 µs | 0.6 µs | 4.4 µs | 102 |
| 10 | 5.4 µs | 103.1 µs | 8.9 µs | 60.8 µs | 1011 |
| 100 | 40.4 µs | 1131.7 µs | 88.9 µs | 686.9 µs | 10101 |
| 1000 | 493.6 µs | 13195.8 µs | 1162.7 µs | 6636.2 µs | 101001 |
