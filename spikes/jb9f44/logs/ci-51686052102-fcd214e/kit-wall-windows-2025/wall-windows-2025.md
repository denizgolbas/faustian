### criterion, windows-2025

| scenario | units per batch | batch: median | batch: 95 % CI of the mean | per unit: median |
|---|---:|---:|---:|---:|
| open_1mb | 1 | 2.63 ms | 2.59 ms – 2.65 ms | 2.63 ms |
| open_10mb | 1 | 28.2 ms | 28 ms – 29 ms | 28.2 ms |
| open_100mb | 1 | 291 ms | 287 ms – 293 ms | 291 ms |
| open_100mb_parallel | 1 | 168 ms | 157 ms – 173 ms | 168 ms |
| rope_insert_random_1mb | 10,000 | 78.6 ms | 78.1 ms – 80.3 ms | 7.86 µs |
| buffer_insert_random_1mb | 10,000 | 189 ms | 188 ms – 192 ms | 18.9 µs |
| buffer_insert_random_10mb | 10,000 | 261 ms | 253 ms – 265 ms | 26.1 µs |
| multi_cursor_100_fresh | 200 | 265 ms | 260 ms – 274 ms | 1.32 ms |
| multi_cursor_100_edited | 200 | 407 ms | 401 ms – 415 ms | 2.04 ms |
| snapshot_clone_1mb | 1,000,000 | 59.9 ms | 59.8 ms – 60.2 ms | 59.9 ns |
| snapshot_clone_edited | 1,000,000 | 60 ms | 59.8 ms – 60.2 ms | 60 ns |
| edit_with_snapshot_held_1mb | 10,000 | 181 ms | 179 ms – 182 ms | 18.1 µs |
| anchors_10k_sorted | 10 | 3.91 ms | 3.88 ms – 3.94 ms | 391 µs |
| anchors_10k_mixed | 10 | 5.71 ms | 5.71 ms – 5.75 ms | 571 µs |
| ts_full_parse_50kloc | 1 | 242 ms | 241 ms – 253 ms | 242 ms |
| ts_reparse_50kloc | 20 | 204 ms | 200 ms – 221 ms | 10.2 ms |
| diff_10kloc_200hunks | 1 | 1.27 ms | 1.26 ms – 1.28 ms | 1.27 ms |
