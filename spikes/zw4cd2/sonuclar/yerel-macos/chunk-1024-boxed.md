load average before: 25.78 29.03 38.64

## kod_rope open: CHUNK_MAX = 1024, boxed (Box<ChunkData> in the tree)

macos aarch64, 10 rayon threads, block 4096 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 8 B, ChunkData 1416 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 848 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 1025 | 1023.1 B | 0.1 | 3.0 | 2.7 | 2.5 | 1.6 MiB | 1.583 | 1.6 MiB | 1.583 | 5.6 MiB | 2.6 MiB |
| 100 MB | 104857672 | 102426 | 1023.7 B | 9.3 | 314.1 | 74.9 | 59.7 | 158.0 MiB | 1.580 | 158.0 MiB | 1.580 | 172.5 MiB | 258.1 MiB |

Raw rounds (ms):

- 1 MB read: 0.2 0.2 0.2 0.1 0.1 0.1 0.1
- 1 MB seq:  3.3 3.6 3.1 2.3 3.0 3.0 2.8
- 1 MB par:  2.6 2.9 2.8 3.0 2.5 2.7 2.6
- 100 MB read: 15.0 18.2 9.4 8.9 9.3 8.9 8.9
- 100 MB seq:  341.5 314.1 273.8 284.2 296.0 323.3 349.7
- 100 MB par:  68.0 60.8 88.9 104.9 76.4 59.7 74.9

load average after: 27.24 29.28 38.67
