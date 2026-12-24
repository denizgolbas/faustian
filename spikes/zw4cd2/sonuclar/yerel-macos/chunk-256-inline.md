load average before: 23.34 29.66 39.51

## kod_rope open: CHUNK_MAX = 256, inline (ChunkData in the tree)

macos aarch64, 10 rayon threads, block 1024 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 360 B, ChunkData 360 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 5072 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 4099 | 255.8 B | 0.1 | 2.3 | 2.4 | 2.4 | 1.8 MiB | 1.831 | 1.8 MiB | 1.831 | 2.9 MiB | 2.9 MiB |
| 100 MB | 104857672 | 409902 | 255.8 B | 10.7 | 376.1 | 63.7 | 54.8 | 182.8 MiB | 1.828 | 181.9 MiB | 1.819 | 185.6 MiB | 282.5 MiB |

Raw rounds (ms):

- 1 MB read: 0.2 0.1 0.1 0.1 0.1 0.1 0.1
- 1 MB seq:  2.9 2.3 2.3 2.3 2.4 2.6 2.3
- 1 MB par:  2.7 2.4 2.8 2.6 2.4 2.4 2.4
- 100 MB read: 14.0 14.2 7.8 8.9 10.7 15.1 9.2
- 100 MB seq:  466.6 376.1 359.8 419.5 381.6 307.9 270.5
- 100 MB par:  65.2 64.6 61.8 186.8 63.7 54.8 62.2

load average after: 22.67 29.42 39.36
