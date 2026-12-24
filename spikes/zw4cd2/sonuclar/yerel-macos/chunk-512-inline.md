load average before: 22.69 29.31 39.27

## kod_rope open: CHUNK_MAX = 512, inline (ChunkData in the tree)

macos aarch64, 10 rayon threads, block 2048 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 712 B, ChunkData 712 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 9296 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 2049 | 511.8 B | 0.2 | 3.9 | 3.7 | 3.1 | 1.8 MiB | 1.846 | 1.8 MiB | 1.846 | 3.9 MiB | 2.9 MiB |
| 100 MB | 104857672 | 204899 | 511.8 B | 8.6 | 316.5 | 57.8 | 50.1 | 182.9 MiB | 1.829 | 181.9 MiB | 1.819 | 190.8 MiB | 282.2 MiB |

Raw rounds (ms):

- 1 MB read: 0.9 0.1 0.6 0.2 0.2 0.1 0.2
- 1 MB seq:  2.7 2.9 3.9 2.9 5.2 4.8 5.2
- 1 MB par:  3.1 3.3 3.4 4.8 8.0 4.1 3.7
- 100 MB read: 14.8 9.0 8.1 8.6 7.5 7.9 9.5
- 100 MB seq:  431.8 322.1 297.0 317.0 305.9 316.5 285.8
- 100 MB par:  73.2 59.9 57.1 50.1 52.9 72.8 57.8

load average after: 22.40 29.14 39.15
