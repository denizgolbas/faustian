load average before: 21.76 28.79 38.91

## kod_rope open: CHUNK_MAX = 64, boxed (Box<ChunkData> in the tree)

macos aarch64, 10 rayon threads, block 256 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 8 B, ChunkData 96 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 848 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 16424 | 63.8 B | 0.2 | 5.9 | 4.5 | 3.7 | 2.8 MiB | 2.786 | 2.8 MiB | 2.781 | 3.6 MiB | 3.8 MiB |
| 100 MB | 104857672 | 1642164 | 63.9 B | 10.0 | 451.4 | 254.9 | 218.7 | 278.7 MiB | 2.787 | 277.9 MiB | 2.779 | 279.3 MiB | 380.0 MiB |

Raw rounds (ms):

- 1 MB read: 0.3 0.1 0.2 0.2 0.2 0.9 0.1
- 1 MB seq:  7.8 8.2 5.8 5.5 4.9 5.9 5.9
- 1 MB par:  4.5 4.7 3.9 4.3 5.0 4.6 3.7
- 100 MB read: 27.0 9.6 8.3 7.8 16.1 10.1 10.0
- 100 MB seq:  404.3 423.8 465.5 373.1 563.1 545.2 451.4
- 100 MB par:  312.5 261.7 218.7 254.9 336.9 224.8 247.9

load average after: 22.02 28.73 38.83
