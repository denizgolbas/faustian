load average before: 2.15 0.73 0.30

## kod_rope open: CHUNK_MAX = 64, boxed (Box<ChunkData> in the tree)

linux x86_64, 4 rayon threads, block 256 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 8 B, ChunkData 96 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 848 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 16424 | 63.8 B | 0.1 | 4.3 | 1.9 | 1.9 | 2.9 MiB | 2.877 | 2.9 MiB | 2.872 | 3.4 MiB | 3.9 MiB |
| 100 MB | 104857672 | 1642164 | 63.9 B | 13.7 | 533.8 | 251.7 | 230.7 | 287.8 MiB | 2.878 | 287.0 MiB | 2.870 | 288.2 MiB | 389.1 MiB |

Raw rounds (ms):

- 1 MB read: 0.2 0.2 0.1 0.1 0.1 0.1 0.1
- 1 MB seq:  4.4 4.4 4.3 4.3 4.3 4.3 4.3
- 1 MB par:  2.3 1.9 2.2 2.0 1.9 1.9 1.9
- 100 MB read: 13.6 13.7 13.7 13.8 14.0 14.0 13.7
- 100 MB seq:  525.8 536.6 531.5 547.5 538.9 533.3 533.8
- 100 MB par:  255.0 244.8 244.2 260.8 251.7 269.2 230.7

load average after: 2.05 0.76 0.32
