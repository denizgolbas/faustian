load average before: 23.01 27.89 37.57

## kod_rope open: CHUNK_MAX = 256, boxed, no 4-byte-char bitmap

macos aarch64, 10 rayon threads, block 1024 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 8 B, ChunkData 328 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 848 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 4099 | 255.8 B | 0.2 | 4.9 | 5.3 | 3.8 | 1.8 MiB | 1.821 | 1.8 MiB | 1.821 | 2.8 MiB | 2.8 MiB |
| 100 MB | 104857672 | 409902 | 255.8 B | 13.9 | 484.7 | 141.6 | 120.9 | 182.1 MiB | 1.821 | 181.9 MiB | 1.819 | 183.9 MiB | 282.5 MiB |

Raw rounds (ms):

- 1 MB read: 0.2 0.1 0.2 0.3 0.1 0.2 0.5
- 1 MB seq:  4.1 4.9 4.2 5.6 5.4 6.0 4.6
- 1 MB par:  3.8 5.3 5.5 5.3 5.0 5.5 4.4
- 100 MB read: 13.9 16.5 8.9 14.2 9.8 18.5 9.4
- 100 MB seq:  488.8 405.1 493.8 374.4 465.4 517.1 484.7
- 100 MB par:  141.6 120.9 211.8 133.5 213.0 149.9 127.4

load average after: 23.41 27.89 37.52
