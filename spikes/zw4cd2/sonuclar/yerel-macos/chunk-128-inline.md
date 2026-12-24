load average before: 24.24 29.94 39.67

## kod_rope open: CHUNK_MAX = 128, inline (ChunkData in the tree)

macos aarch64, 10 rayon threads, block 512 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 184 B, ChunkData 184 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 2960 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 8203 | 127.8 B | 0.1 | 2.5 | 1.5 | 1.4 | 2.2 MiB | 2.194 | 2.2 MiB | 2.188 | 3.0 MiB | 3.2 MiB |
| 100 MB | 104857672 | 820214 | 127.8 B | 9.9 | 324.4 | 77.8 | 53.9 | 219.4 MiB | 2.194 | 218.4 MiB | 2.184 | 221.3 MiB | 319.5 MiB |

Raw rounds (ms):

- 1 MB read: 0.3 0.1 0.1 0.1 0.1 0.1 0.1
- 1 MB seq:  3.6 2.5 2.4 3.1 2.5 2.5 2.6
- 1 MB par:  1.7 1.5 1.4 1.8 1.5 1.4 1.5
- 100 MB read: 14.3 14.4 10.0 9.9 7.9 8.5 8.0
- 100 MB seq:  330.0 317.1 289.2 336.9 312.9 324.4 433.9
- 100 MB par:  56.8 114.5 54.0 103.1 53.9 77.8 110.9

load average after: 23.34 29.66 39.51
