load average before: 27.35 29.12 38.34

## kod_rope open: CHUNK_MAX = 512, inline, no 4-byte-char bitmap

macos aarch64, 10 rayon threads, block 2048 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 648 B, ChunkData 648 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 8528 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 2049 | 511.8 B | 0.1 | 3.0 | 3.1 | 2.9 | 1.8 MiB | 1.846 | 1.8 MiB | 1.846 | 3.9 MiB | 2.9 MiB |
| 100 MB | 104857672 | 204899 | 511.8 B | 10.6 | 339.0 | 68.2 | 54.6 | 182.9 MiB | 1.829 | 181.9 MiB | 1.819 | 192.0 MiB | 282.2 MiB |

Raw rounds (ms):

- 1 MB read: 0.1 0.2 0.1 0.2 0.1 0.1 0.1
- 1 MB seq:  3.4 3.0 3.2 2.9 3.2 2.7 2.7
- 1 MB par:  2.9 3.2 3.1 2.9 3.1 2.9 3.3
- 100 MB read: 12.1 10.7 9.0 9.7 8.2 10.6 14.9
- 100 MB seq:  389.2 316.9 306.4 304.9 339.0 419.1 367.3
- 100 MB par:  68.2 66.9 54.6 63.8 80.9 73.0 104.6

load average after: 26.12 28.83 38.18
