### criterion, ubuntu-24.04

| scenario | units per batch | batch: median | batch: 95 % CI of the mean | per unit: median |
|---|---:|---:|---:|---:|
| open_1mb | 1 | 2.55 ms | 2.54 ms – 2.57 ms | 2.55 ms |
| open_10mb | 1 | 32.7 ms | 32.6 ms – 33.2 ms | 32.7 ms |
| open_100mb | 1 | 352 ms | 352 ms – 355 ms | 352 ms |
| open_100mb_parallel | 1 | 183 ms | 182 ms – 184 ms | 183 ms |
| rope_insert_random_1mb | 10,000 | 104 ms | 104 ms – 104 ms | 10.4 µs |
| buffer_insert_random_1mb | 10,000 | 226 ms | 225 ms – 228 ms | 22.6 µs |
| buffer_insert_random_10mb | 10,000 | 278 ms | 276 ms – 279 ms | 27.8 µs |
| multi_cursor_100_fresh | 200 | 370 ms | 369 ms – 370 ms | 1.85 ms |
| multi_cursor_100_edited | 200 | 474 ms | 473 ms – 479 ms | 2.37 ms |
| snapshot_clone_1mb | 1,000,000 | 30 ms | 29.9 ms – 30 ms | 30 ns |
| snapshot_clone_edited | 1,000,000 | 30 ms | 30 ms – 30 ms | 30 ns |
| edit_with_snapshot_held_1mb | 10,000 | 231 ms | 231 ms – 232 ms | 23.1 µs |
| anchors_10k_sorted | 10 | 5.76 ms | 5.75 ms – 5.79 ms | 576 µs |
| anchors_10k_mixed | 10 | 8.53 ms | 8.53 ms – 8.58 ms | 853 µs |
| ts_full_parse_50kloc | 1 | 294 ms | 282 ms – 297 ms | 294 ms |
| ts_reparse_50kloc | 20 | 78.9 ms | 78.5 ms – 79.2 ms | 3.94 ms |
| diff_10kloc_200hunks | 1 | 2.14 ms | 2.13 ms – 2.15 ms | 2.14 ms |
