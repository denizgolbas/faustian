load average before: 2.36 0.72 0.29

## kod_rope open: CHUNK_MAX = 64, inline (ChunkData in the tree)

linux x86_64, 4 rayon threads, block 256 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 96 B, ChunkData 96 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 1904 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 16424 | 63.8 B | 0.1 | 3.9 | 2.0 | 1.5 | 2.8 MiB | 2.760 | 2.7 MiB | 2.749 | 3.0 MiB | 3.8 MiB |
| 100 MB | 104857672 | 1642164 | 63.9 B | 59.3 | 554.2 | 168.8 | 168.2 | 276.1 MiB | 2.761 | 274.5 MiB | 2.745 | 276.9 MiB | 376.6 MiB |

Raw rounds (ms):

- 1 MB read: 0.1 0.1 0.1 0.1 0.1 0.1 0.1
- 1 MB seq:  4.0 3.9 3.8 3.9 3.9 3.8 3.8
- 1 MB par:  2.2 2.1 2.0 1.6 1.8 2.0 1.5
- 100 MB read: 60.1 58.2 59.3 57.3 59.3 61.2 60.9
- 100 MB seq:  538.7 549.6 554.3 556.5 550.7 554.2 557.6
- 100 MB par:  171.0 168.9 168.8 168.6 168.4 171.2 168.2

load average after: 2.15 0.73 0.30
