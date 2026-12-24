runner: ubuntu-24.04

### ED-S4-07: one keystroke at N cursors (µs per keystroke, 200 keystrokes each)

Budget (plan/04 §5.1): ≤ 2 ms + 10 µs per extra cursor. Release build, one thread.

| file | history | fragments | cursors | key | p50 | p95 | max | budget | p95 within |
|---|---|---:|---:|---|---:|---:|---:|---:|---|
| small | fresh | 1 | 1 | type | 6.6 | 8.8 | 21.7 | 2000 | yes |
| small | fresh | 1 | 1 | backspace | 7.6 | 8.7 | 53.3 | 2000 | yes |
| small | fresh | 1 | 10 | type | 80.6 | 100.2 | 122.0 | 2090 | yes |
| small | fresh | 1 | 10 | backspace | 92.8 | 101.4 | 109.2 | 2090 | yes |
| small | fresh | 1 | 100 | type | 855.1 | 1023.7 | 1129.3 | 2990 | yes |
| small | fresh | 1 | 100 | backspace | 1238.9 | 1337.6 | 1501.0 | 2990 | yes |
| small | fresh | 1 | 1000 | type | 10440.0 | 16325.2 | 17939.4 | 11990 | **no** |
| small | fresh | 1 | 1000 | backspace | 19818.4 | 22196.8 | 46524.1 | 11990 | **no** |
| small | edited | 18916 | 1 | type | 10.4 | 11.8 | 18.3 | 2000 | yes |
| small | edited | 18916 | 1 | backspace | 12.5 | 14.1 | 18.9 | 2000 | yes |
| small | edited | 18916 | 10 | type | 119.6 | 128.2 | 132.8 | 2090 | yes |
| small | edited | 18916 | 10 | backspace | 144.3 | 154.2 | 207.7 | 2090 | yes |
| small | edited | 18916 | 100 | type | 1011.3 | 1031.6 | 1134.4 | 2990 | yes |
| small | edited | 18916 | 100 | backspace | 1389.7 | 1425.7 | 1468.6 | 2990 | yes |
| small | edited | 18916 | 1000 | type | 11138.9 | 16587.7 | 18484.1 | 11990 | **no** |
| small | edited | 18916 | 1000 | backspace | 18919.5 | 20598.4 | 26917.5 | 11990 | **no** |
| large | fresh | 1 | 1 | type | 7.5 | 8.8 | 27.2 | 2000 | yes |
| large | fresh | 1 | 1 | backspace | 8.5 | 9.2 | 14.4 | 2000 | yes |
| large | fresh | 1 | 10 | type | 110.7 | 124.2 | 165.9 | 2090 | yes |
| large | fresh | 1 | 10 | backspace | 128.6 | 136.5 | 143.6 | 2090 | yes |
| large | fresh | 1 | 100 | type | 1116.5 | 2221.8 | 3443.2 | 2990 | yes |
| large | fresh | 1 | 100 | backspace | 1521.6 | 1608.7 | 1665.5 | 2990 | yes |
| large | fresh | 1 | 1000 | type | 15331.3 | 18473.6 | 20220.0 | 11990 | **no** |
| large | fresh | 1 | 1000 | backspace | 22456.9 | 25025.4 | 30321.1 | 11990 | **no** |
| large | edited | 19975 | 1 | type | 12.0 | 13.0 | 18.8 | 2000 | yes |
| large | edited | 19975 | 1 | backspace | 13.9 | 15.1 | 20.2 | 2000 | yes |
| large | edited | 19975 | 10 | type | 157.8 | 166.4 | 284.0 | 2090 | yes |
| large | edited | 19975 | 10 | backspace | 180.5 | 193.6 | 242.4 | 2090 | yes |
| large | edited | 19975 | 100 | type | 1404.5 | 1458.1 | 1588.1 | 2990 | yes |
| large | edited | 19975 | 100 | backspace | 1771.9 | 1808.0 | 2012.1 | 2990 | yes |
| large | edited | 19975 | 1000 | type | 17744.3 | 22106.6 | 23845.7 | 11990 | **no** |
| large | edited | 19975 | 1000 | backspace | 25276.3 | 27296.5 | 54566.6 | 11990 | **no** |

| cursors | resolve selections | Buffer::edit | anchor new cursors | N × Rope::replace alone | fragments after |
|---:|---:|---:|---:|---:|---:|
| 1 | 0.5 µs | 6.7 µs | 0.4 µs | 2.7 µs | 102 |
| 10 | 3.1 µs | 61.9 µs | 5.1 µs | 37.5 µs | 1011 |
| 100 | 23.0 µs | 670.4 µs | 54.5 µs | 424.9 µs | 10101 |
| 1000 | 277.6 µs | 8031.1 µs | 713.1 µs | 4191.7 µs | 101001 |
