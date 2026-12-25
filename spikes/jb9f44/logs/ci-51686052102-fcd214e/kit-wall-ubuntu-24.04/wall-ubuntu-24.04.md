### criterion, ubuntu-24.04

| scenario | units per batch | batch: median | batch: 95 % CI of the mean | per unit: median |
|---|---:|---:|---:|---:|
| open_1mb | 1 | 3.12 ms | 3.12 ms – 3.28 ms | 3.12 ms |
| open_10mb | 1 | 40.1 ms | 40.1 ms – 40.5 ms | 40.1 ms |
| open_100mb | 1 | 432 ms | 431 ms – 434 ms | 432 ms |
| open_100mb_parallel | 1 | 207 ms | 207 ms – 208 ms | 207 ms |
| rope_insert_random_1mb | 10,000 | 107 ms | 107 ms – 107 ms | 10.7 µs |
| buffer_insert_random_1mb | 10,000 | 232 ms | 232 ms – 234 ms | 23.2 µs |
| buffer_insert_random_10mb | 10,000 | 280 ms | 280 ms – 284 ms | 28 µs |
| multi_cursor_100_fresh | 200 | 375 ms | 375 ms – 376 ms | 1.88 ms |
| multi_cursor_100_edited | 200 | 490 ms | 490 ms – 492 ms | 2.45 ms |
| snapshot_clone_1mb | 1,000,000 | 33.8 ms | 33.8 ms – 33.8 ms | 33.8 ns |
| snapshot_clone_edited | 1,000,000 | 33.8 ms | 33.8 ms – 33.8 ms | 33.8 ns |
| edit_with_snapshot_held_1mb | 10,000 | 240 ms | 239 ms – 240 ms | 24 µs |
| anchors_10k_sorted | 10 | 5.73 ms | 5.72 ms – 5.77 ms | 573 µs |
| anchors_10k_mixed | 10 | 8.8 ms | 8.79 ms – 8.84 ms | 880 µs |
| ts_full_parse_50kloc | 1 | 300 ms | 295 ms – 303 ms | 300 ms |
| ts_reparse_50kloc | 20 | 83.7 ms | 83.5 ms – 89.5 ms | 4.18 ms |
| diff_10kloc_200hunks | 1 | 2.12 ms | 2.11 ms – 2.13 ms | 2.12 ms |
