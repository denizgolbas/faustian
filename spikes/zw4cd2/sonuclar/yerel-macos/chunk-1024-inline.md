load average before: 22.40 29.14 39.15

## kod_rope open: CHUNK_MAX = 1024, inline (ChunkData in the tree)

macos aarch64, 10 rayon threads, block 4096 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 1416 B, ChunkData 1416 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 17744 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 1025 | 1023.1 B | 0.2 | 4.2 | 4.1 | 2.7 | 1.9 MiB | 1.856 | 1.9 MiB | 1.855 | 5.9 MiB | 2.9 MiB |
| 100 MB | 104857672 | 102426 | 1023.7 B | 9.9 | 365.3 | 65.1 | 46.2 | 182.8 MiB | 1.828 | 181.9 MiB | 1.819 | 197.7 MiB | 282.0 MiB |

Raw rounds (ms):

- 1 MB read: 0.3 0.2 0.2 0.2 0.2 0.4 0.2
- 1 MB seq:  4.3 4.2 4.1 4.1 4.7 4.2 3.3
- 1 MB par:  4.9 4.1 4.3 2.7 4.0 4.4 3.1
- 100 MB read: 12.3 10.5 8.9 9.9 8.0 14.7 8.6
- 100 MB seq:  375.2 422.4 365.3 310.8 368.4 340.1 297.7
- 100 MB par:  120.2 65.1 78.3 46.2 58.5 71.6 59.6

load average after: 22.53 29.06 39.06
