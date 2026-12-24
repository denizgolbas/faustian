runner: ubuntu-24.04

### ED-S4-07: one keystroke at N cursors (µs per keystroke, 200 keystrokes each)

Budget (plan/04 §5.1): ≤ 2 ms + 10 µs per extra cursor. Release build, one thread.

| file | history | fragments | cursors | key | p50 | p95 | max | budget | p95 within |
|---|---|---:|---:|---|---:|---:|---:|---:|---|
| small | fresh | 1 | 1 | type | 9.3 | 12.1 | 67.8 | 2000 | yes |
| small | fresh | 1 | 1 | backspace | 11.9 | 17.9 | 39.3 | 2000 | yes |
| small | fresh | 1 | 10 | type | 114.1 | 135.9 | 172.8 | 2090 | yes |
| small | fresh | 1 | 10 | backspace | 134.0 | 145.1 | 157.0 | 2090 | yes |
| small | fresh | 1 | 100 | type | 1415.2 | 1700.6 | 2320.0 | 2990 | yes |
| small | fresh | 1 | 100 | backspace | 1943.7 | 2140.2 | 2294.2 | 2990 | yes |
| small | fresh | 1 | 1000 | type | 14638.6 | 18677.5 | 21264.8 | 11990 | **no** |
| small | fresh | 1 | 1000 | backspace | 24488.4 | 26738.8 | 32302.4 | 11990 | **no** |
| small | edited | 18916 | 1 | type | 15.0 | 17.5 | 25.7 | 2000 | yes |
| small | edited | 18916 | 1 | backspace | 17.6 | 20.0 | 29.7 | 2000 | yes |
| small | edited | 18916 | 10 | type | 175.7 | 189.8 | 228.1 | 2090 | yes |
| small | edited | 18916 | 10 | backspace | 213.6 | 228.3 | 252.5 | 2090 | yes |
| small | edited | 18916 | 100 | type | 1663.1 | 1725.4 | 1830.4 | 2990 | yes |
| small | edited | 18916 | 100 | backspace | 2209.6 | 2600.9 | 3813.2 | 2990 | yes |
| small | edited | 18916 | 1000 | type | 15334.0 | 18820.2 | 19928.1 | 11990 | **no** |
| small | edited | 18916 | 1000 | backspace | 25470.7 | 27760.7 | 29046.0 | 11990 | **no** |
| large | fresh | 1 | 1 | type | 11.7 | 14.3 | 31.1 | 2000 | yes |
| large | fresh | 1 | 1 | backspace | 12.3 | 14.6 | 20.6 | 2000 | yes |
| large | fresh | 1 | 10 | type | 164.7 | 194.0 | 229.6 | 2090 | yes |
| large | fresh | 1 | 10 | backspace | 186.9 | 200.9 | 215.3 | 2090 | yes |
| large | fresh | 1 | 100 | type | 1863.3 | 2201.1 | 2380.6 | 2990 | yes |
| large | fresh | 1 | 100 | backspace | 2485.9 | 2756.7 | 2850.9 | 2990 | yes |
| large | fresh | 1 | 1000 | type | 19589.9 | 22185.8 | 23748.2 | 11990 | **no** |
| large | fresh | 1 | 1000 | backspace | 29762.7 | 32249.6 | 33607.7 | 11990 | **no** |
| large | edited | 19975 | 1 | type | 18.3 | 20.6 | 28.1 | 2000 | yes |
| large | edited | 19975 | 1 | backspace | 22.2 | 24.4 | 30.0 | 2000 | yes |
| large | edited | 19975 | 10 | type | 246.1 | 269.0 | 308.3 | 2090 | yes |
| large | edited | 19975 | 10 | backspace | 281.1 | 319.5 | 365.9 | 2090 | yes |
| large | edited | 19975 | 100 | type | 2382.0 | 2588.1 | 2696.0 | 2990 | yes |
| large | edited | 19975 | 100 | backspace | 2961.0 | 3195.9 | 3393.1 | 2990 | **no** |
| large | edited | 19975 | 1000 | type | 20512.9 | 24154.1 | 24692.8 | 11990 | **no** |
| large | edited | 19975 | 1000 | backspace | 31312.8 | 33874.0 | 35453.7 | 11990 | **no** |

| cursors | resolve selections | Buffer::edit | anchor new cursors | N × Rope::replace alone | fragments after |
|---:|---:|---:|---:|---:|---:|
| 1 | 0.8 µs | 9.2 µs | 0.5 µs | 4.2 µs | 102 |
| 10 | 5.1 µs | 91.6 µs | 6.2 µs | 56.3 µs | 1011 |
| 100 | 37.1 µs | 1069.3 µs | 72.9 µs | 703.7 µs | 10101 |
| 1000 | 449.5 µs | 11370.6 µs | 805.7 µs | 6824.3 µs | 101001 |
