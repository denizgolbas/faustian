### criterion, windows-2025

| scenario | units per batch | batch: median | batch: 95 % CI of the mean | per unit: median |
|---|---:|---:|---:|---:|
| open_1mb | 1 | 3.02 ms | 3 ms – 3.02 ms | 3.02 ms |
| open_10mb | 1 | 34 ms | 33.9 ms – 34.2 ms | 34 ms |
| open_100mb | 1 | 344 ms | 343 ms – 346 ms | 344 ms |
| open_100mb_parallel | 1 | 188 ms | 183 ms – 197 ms | 188 ms |
| rope_insert_random_1mb | 10,000 | 86.7 ms | 85.8 ms – 86.9 ms | 8.67 µs |
| buffer_insert_random_1mb | 10,000 | 201 ms | 199 ms – 203 ms | 20.1 µs |
| buffer_insert_random_10mb | 10,000 | 267 ms | 262 ms – 271 ms | 26.7 µs |
| multi_cursor_100_fresh | 200 | 296 ms | 294 ms – 298 ms | 1.48 ms |
| multi_cursor_100_edited | 200 | 432 ms | 416 ms – 436 ms | 2.16 ms |
| snapshot_clone_1mb | 10,000 | 263 µs | 263 µs – 264 µs | 26.3 ns |
| snapshot_clone_edited | 10,000 | 263 µs | 263 µs – 265 µs | 26.3 ns |
| edit_with_snapshot_held_1mb | 10,000 | 208 ms | 205 ms – 208 ms | 20.8 µs |
| anchors_10k_sorted | 10 | 4.39 ms | 4.37 ms – 4.41 ms | 439 µs |
| anchors_10k_mixed | 10 | 7.38 ms | 7.36 ms – 7.42 ms | 738 µs |
| ts_full_parse_50kloc | 1 | 281 ms | 281 ms – 282 ms | 281 ms |
| ts_reparse_50kloc | 20 | 126 ms | 122 ms – 137 ms | 6.31 ms |
| diff_10kloc_200hunks | 1 | 1.83 ms | 1.83 ms – 1.86 ms | 1.83 ms |
