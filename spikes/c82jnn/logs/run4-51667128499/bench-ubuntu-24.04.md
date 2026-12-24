runner: ubuntu-24.04

### ED-S4-07: one keystroke at N cursors (µs per keystroke, 200 keystrokes each)

Budget (plan/04 §5.1): ≤ 2 ms + 10 µs per extra cursor. Release build, one thread.

| file | history | fragments | cursors | key | p50 | p95 | max | budget | p95 within |
|---|---|---:|---:|---|---:|---:|---:|---:|---|
| small | fresh | 1 | 1 | type | 6.9 | 9.4 | 22.2 | 2000 | yes |
| small | fresh | 1 | 1 | backspace | 7.9 | 9.5 | 35.8 | 2000 | yes |
| small | fresh | 1 | 10 | type | 81.1 | 98.7 | 128.5 | 2090 | yes |
| small | fresh | 1 | 10 | backspace | 97.6 | 107.9 | 133.2 | 2090 | yes |
| small | fresh | 1 | 100 | type | 919.6 | 1098.1 | 1223.9 | 2990 | yes |
| small | fresh | 1 | 100 | backspace | 1293.8 | 1398.8 | 1509.0 | 2990 | yes |
| small | fresh | 1 | 1000 | type | 10282.2 | 14335.3 | 16693.4 | 11990 | **no** |
| small | fresh | 1 | 1000 | backspace | 18131.5 | 21532.7 | 22999.1 | 11990 | **no** |
| small | edited | 18916 | 1 | type | 10.9 | 12.4 | 18.2 | 2000 | yes |
| small | edited | 18916 | 1 | backspace | 12.9 | 14.7 | 19.7 | 2000 | yes |
| small | edited | 18916 | 10 | type | 128.1 | 138.1 | 564.1 | 2090 | yes |
| small | edited | 18916 | 10 | backspace | 151.6 | 297.1 | 532.0 | 2090 | yes |
| small | edited | 18916 | 100 | type | 1072.1 | 1094.8 | 1310.7 | 2990 | yes |
| small | edited | 18916 | 100 | backspace | 1445.7 | 1481.5 | 1812.0 | 2990 | yes |
| small | edited | 18916 | 1000 | type | 13960.9 | 18640.1 | 20091.7 | 11990 | **no** |
| small | edited | 18916 | 1000 | backspace | 21529.7 | 23547.2 | 46785.0 | 11990 | **no** |
| large | fresh | 1 | 1 | type | 8.1 | 9.6 | 31.0 | 2000 | yes |
| large | fresh | 1 | 1 | backspace | 9.0 | 9.7 | 15.7 | 2000 | yes |
| large | fresh | 1 | 10 | type | 119.0 | 132.4 | 169.3 | 2090 | yes |
| large | fresh | 1 | 10 | backspace | 136.4 | 146.2 | 178.3 | 2090 | yes |
| large | fresh | 1 | 100 | type | 1210.3 | 1400.5 | 1453.5 | 2990 | yes |
| large | fresh | 1 | 100 | backspace | 1648.4 | 1955.2 | 2109.5 | 2990 | yes |
| large | fresh | 1 | 1000 | type | 16893.3 | 22019.2 | 40343.1 | 11990 | **no** |
| large | fresh | 1 | 1000 | backspace | 23615.2 | 25142.3 | 26155.5 | 11990 | **no** |
| large | edited | 19975 | 1 | type | 12.8 | 14.1 | 20.1 | 2000 | yes |
| large | edited | 19975 | 1 | backspace | 14.7 | 16.1 | 21.6 | 2000 | yes |
| large | edited | 19975 | 10 | type | 170.8 | 181.7 | 193.7 | 2090 | yes |
| large | edited | 19975 | 10 | backspace | 191.3 | 200.3 | 231.9 | 2090 | yes |
| large | edited | 19975 | 100 | type | 1501.5 | 1537.5 | 1781.7 | 2990 | yes |
| large | edited | 19975 | 100 | backspace | 1890.6 | 1930.1 | 1994.9 | 2990 | yes |
| large | edited | 19975 | 1000 | type | 18408.3 | 22528.5 | 28649.3 | 11990 | **no** |
| large | edited | 19975 | 1000 | backspace | 25826.9 | 27509.8 | 30655.5 | 11990 | **no** |

| cursors | resolve selections | Buffer::edit | anchor new cursors | N × Rope::replace alone | fragments after |
|---:|---:|---:|---:|---:|---:|
| 1 | 0.5 µs | 6.4 µs | 0.4 µs | 2.8 µs | 102 |
| 10 | 3.4 µs | 64.2 µs | 5.2 µs | 39.4 µs | 1011 |
| 100 | 23.3 µs | 698.7 µs | 54.4 µs | 440.9 µs | 10101 |
| 1000 | 276.9 µs | 8094.7 µs | 713.5 µs | 4403.3 µs | 101001 |
