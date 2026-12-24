load average before: 22.66 28.75 38.77

## kod_rope open: CHUNK_MAX = 128, boxed (Box<ChunkData> in the tree)

macos aarch64, 10 rayon threads, block 512 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 8 B, ChunkData 184 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 848 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 8203 | 127.8 B | 0.1 | 2.6 | 2.6 | 2.5 | 2.1 MiB | 2.142 | 2.1 MiB | 2.140 | 2.7 MiB | 3.2 MiB |
| 100 MB | 104857672 | 820214 | 127.8 B | 10.4 | 372.6 | 130.4 | 113.3 | 214.2 MiB | 2.142 | 213.9 MiB | 2.139 | 215.3 MiB | 315.0 MiB |

Raw rounds (ms):

- 1 MB read: 0.1 0.1 0.1 0.2 0.1 0.1 0.1
- 1 MB seq:  3.0 2.5 2.6 2.6 2.8 3.5 2.6
- 1 MB par:  2.6 2.6 2.7 2.5 2.5 2.9 3.9
- 100 MB read: 13.5 14.3 8.6 8.8 7.7 15.9 10.4
- 100 MB seq:  366.2 372.6 486.6 395.5 515.0 315.0 357.5
- 100 MB par:  113.3 129.5 175.8 130.4 145.5 121.0 142.5

load average after: 22.45 28.60 38.66
