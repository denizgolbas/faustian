### criterion, windows-2025

| scenario | units per batch | batch: median | batch: 95 % CI of the mean | per unit: median |
|---|---:|---:|---:|---:|
| open_1mb | 1 | 3.35 ms | 3.34 ms – 3.37 ms | 3.35 ms |
| open_10mb | 1 | 36.6 ms | 36.4 ms – 36.8 ms | 36.6 ms |
| open_100mb | 1 | 370 ms | 367 ms – 378 ms | 370 ms |
| open_100mb_parallel | 1 | 217 ms | 207 ms – 216 ms | 217 ms |
| rope_insert_random_1mb | 10,000 | 110 ms | 109 ms – 111 ms | 11 µs |
| buffer_insert_random_1mb | 10,000 | 252 ms | 251 ms – 254 ms | 25.2 µs |
| buffer_insert_random_10mb | 10,000 | 305 ms | 305 ms – 312 ms | 30.5 µs |
| multi_cursor_100_fresh | 200 | 365 ms | 364 ms – 369 ms | 1.82 ms |
| multi_cursor_100_edited | 200 | 481 ms | 477 ms – 487 ms | 2.41 ms |
| snapshot_clone_1mb | 1,000,000 | 30.2 ms | 30.2 ms – 30.3 ms | 30.2 ns |
| snapshot_clone_edited | 1,000,000 | 30.3 ms | 30.2 ms – 30.4 ms | 30.3 ns |
| edit_with_snapshot_held_1mb | 10,000 | 256 ms | 255 ms – 257 ms | 25.6 µs |
| anchors_10k_sorted | 10 | 5.45 ms | 5.44 ms – 5.47 ms | 545 µs |
| anchors_10k_mixed | 10 | 9.04 ms | 9.04 ms – 9.14 ms | 904 µs |
| ts_full_parse_50kloc | 1 | 350 ms | 348 ms – 360 ms | 350 ms |
| ts_reparse_50kloc | 20 | 121 ms | 121 ms – 127 ms | 6.07 ms |
| diff_10kloc_200hunks | 1 | 2.37 ms | 2.37 ms – 2.41 ms | 2.37 ms |
