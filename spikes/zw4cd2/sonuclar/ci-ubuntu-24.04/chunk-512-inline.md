load average before: 2.75 0.86 0.30

## kod_rope open: CHUNK_MAX = 512, inline (ChunkData in the tree)

linux x86_64, 4 rayon threads, block 2048 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 712 B, ChunkData 712 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 9296 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 2049 | 511.8 B | 0.1 | 3.5 | 3.5 | 3.5 | 1.7 MiB | 1.680 | 1.7 MiB | 1.680 | 3.7 MiB | 2.7 MiB |
| 100 MB | 104857672 | 204899 | 511.8 B | 59.1 | 453.6 | 158.0 | 157.2 | 166.4 MiB | 1.664 | 165.5 MiB | 1.655 | 170.2 MiB | 265.8 MiB |

Raw rounds (ms):

- 1 MB read: 0.1 0.1 0.1 0.1 0.1 0.1 0.1
- 1 MB seq:  4.0 3.6 3.5 3.5 3.5 3.5 3.5
- 1 MB par:  3.8 3.5 3.5 3.5 3.6 3.6 3.5
- 100 MB read: 59.6 60.2 60.6 58.5 59.1 59.0 59.1
- 100 MB seq:  454.2 456.2 455.8 451.0 451.2 450.4 453.6
- 100 MB par:  157.6 160.5 157.2 157.3 158.0 158.8 158.8

load average after: 2.48 0.86 0.31
