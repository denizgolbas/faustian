load average before: 24.91 28.53 38.02

## kod_rope open: CHUNK_MAX = 64, boxed, no 4-byte-char bitmap

macos aarch64, 10 rayon threads, block 256 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 8 B, ChunkData 88 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 848 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 16424 | 63.8 B | 0.1 | 3.9 | 2.8 | 2.5 | 2.8 MiB | 2.786 | 2.8 MiB | 2.781 | 3.4 MiB | 3.8 MiB |
| 100 MB | 104857672 | 1642164 | 63.9 B | 8.9 | 461.2 | 240.2 | 206.4 | 278.7 MiB | 2.787 | 277.9 MiB | 2.779 | 279.3 MiB | 380.0 MiB |

Raw rounds (ms):

- 1 MB read: 0.2 0.3 0.2 0.1 0.1 0.1 0.1
- 1 MB seq:  3.4 3.9 4.0 3.6 5.4 3.2 3.9
- 1 MB par:  3.1 3.3 2.7 2.9 2.6 2.5 2.8
- 100 MB read: 33.6 7.8 8.9 14.7 10.9 8.2 8.1
- 100 MB seq:  532.3 461.2 504.4 556.7 454.7 372.6 456.6
- 100 MB par:  242.8 399.7 240.2 225.0 253.3 206.4 233.5

load average after: 24.64 28.37 37.85
