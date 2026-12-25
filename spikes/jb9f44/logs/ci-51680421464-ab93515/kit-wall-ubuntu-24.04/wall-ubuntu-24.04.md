### criterion, ubuntu-24.04

| scenario | units per batch | batch: median | batch: 95 % CI of the mean | per unit: median |
|---|---:|---:|---:|---:|
| open_1mb | 1 | 2.37 ms | 2.36 ms – 2.37 ms | 2.37 ms |
| open_10mb | 1 | 32 ms | 31.9 ms – 32 ms | 32 ms |
| open_100mb | 1 | 335 ms | 335 ms – 338 ms | 335 ms |
| open_100mb_parallel | 1 | 165 ms | 164 ms – 167 ms | 165 ms |
| rope_insert_random_1mb | 10,000 | 83.6 ms | 83.3 ms – 84.5 ms | 8.36 µs |
| buffer_insert_random_1mb | 10,000 | 190 ms | 190 ms – 191 ms | 19 µs |
| buffer_insert_random_10mb | 10,000 | 239 ms | 238 ms – 241 ms | 23.9 µs |
| multi_cursor_100_fresh | 200 | 305 ms | 304 ms – 309 ms | 1.52 ms |
| multi_cursor_100_edited | 200 | 398 ms | 397 ms – 400 ms | 1.99 ms |
| snapshot_clone_1mb | 10,000 | 262 µs | 262 µs – 262 µs | 26.2 ns |
| snapshot_clone_edited | 10,000 | 265 µs | 265 µs – 265 µs | 26.5 ns |
| edit_with_snapshot_held_1mb | 10,000 | 194 ms | 194 ms – 194 ms | 19.4 µs |
| anchors_10k_sorted | 10 | 4.6 ms | 4.6 ms – 4.61 ms | 460 µs |
| anchors_10k_mixed | 10 | 6.71 ms | 6.7 ms – 6.73 ms | 671 µs |
| ts_full_parse_50kloc | 1 | 271 ms | 266 ms – 275 ms | 271 ms |
| ts_reparse_50kloc | 20 | 65.4 ms | 65 ms – 65.8 ms | 3.27 ms |
| diff_10kloc_200hunks | 1 | 1.65 ms | 1.65 ms – 1.67 ms | 1.65 ms |
