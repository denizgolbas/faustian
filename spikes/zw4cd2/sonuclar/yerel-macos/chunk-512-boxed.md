load average before: 24.02 28.74 38.60

## kod_rope open: CHUNK_MAX = 512, boxed (Box<ChunkData> in the tree)

macos aarch64, 10 rayon threads, block 2048 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 8 B, ChunkData 712 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 848 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 2049 | 511.8 B | 0.1 | 2.6 | 2.7 | 2.6 | 1.7 MiB | 1.662 | 1.7 MiB | 1.662 | 3.7 MiB | 2.7 MiB |
| 100 MB | 104857672 | 204899 | 511.8 B | 10.6 | 369.3 | 108.8 | 87.5 | 166.1 MiB | 1.661 | 166.0 MiB | 1.660 | 171.5 MiB | 266.2 MiB |

Raw rounds (ms):

- 1 MB read: 0.2 0.1 0.1 0.1 0.2 0.1 0.1
- 1 MB seq:  2.4 2.6 2.9 2.8 2.6 2.5 2.7
- 1 MB par:  2.7 2.6 2.7 2.9 3.1 3.2 2.6
- 100 MB read: 13.0 31.0 9.1 9.4 10.6 12.7 7.6
- 100 MB seq:  380.0 383.6 314.9 367.1 391.3 369.3 359.7
- 100 MB par:  138.3 112.7 108.8 165.6 87.5 88.4 92.9

load average after: 25.78 29.03 38.64
