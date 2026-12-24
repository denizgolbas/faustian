load average before: 2.92 0.91 0.31

## kod_rope open: CHUNK_MAX = 1024, boxed (Box<ChunkData> in the tree)

linux x86_64, 4 rayon threads, block 4096 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 8 B, ChunkData 1416 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 848 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 1025 | 1023.1 B | 0.1 | 4.0 | 4.1 | 4.0 | 1.5 MiB | 1.463 | 1.5 MiB | 1.463 | 5.5 MiB | 2.5 MiB |
| 100 MB | 104857672 | 102426 | 1023.7 B | 97.1 | 492.0 | 179.7 | 179.2 | 146.1 MiB | 1.461 | 146.0 MiB | 1.460 | 157.5 MiB | 246.2 MiB |

Raw rounds (ms):

- 1 MB read: 0.6 0.1 0.1 0.1 0.1 0.1 0.1
- 1 MB seq:  4.1 4.0 4.0 4.0 4.0 4.0 4.0
- 1 MB par:  4.1 4.1 4.1 4.0 4.1 4.0 4.2
- 100 MB read: 97.1 98.1 96.2 97.3 97.2 96.5 95.9
- 100 MB seq:  492.4 491.5 495.4 493.6 492.0 491.3 491.8
- 100 MB par:  185.3 179.2 179.7 179.7 182.4 179.2 179.9

load average after: 2.77 0.91 0.32
