load average before: 2.48 0.86 0.31

## kod_rope open: CHUNK_MAX = 512, boxed (Box<ChunkData> in the tree)

linux x86_64, 4 rayon threads, block 2048 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 8 B, ChunkData 712 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 848 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 2049 | 511.8 B | 0.1 | 3.5 | 3.5 | 3.5 | 1.5 MiB | 1.548 | 1.5 MiB | 1.548 | 3.6 MiB | 2.6 MiB |
| 100 MB | 104857672 | 204899 | 511.8 B | 59.2 | 404.1 | 156.0 | 152.1 | 154.7 MiB | 1.547 | 154.6 MiB | 1.546 | 159.7 MiB | 254.9 MiB |

Raw rounds (ms):

- 1 MB read: 0.5 0.1 0.1 0.1 0.1 0.1 0.1
- 1 MB seq:  3.5 3.5 3.5 3.5 3.6 3.5 3.5
- 1 MB par:  3.5 3.6 3.5 3.5 3.5 3.5 3.5
- 100 MB read: 60.1 59.3 59.2 58.8 57.8 58.5 59.3
- 100 MB seq:  399.9 405.1 404.3 401.4 401.4 404.1 407.1
- 100 MB par:  163.2 165.3 156.0 152.3 154.5 156.9 152.1

load average after: 2.36 0.87 0.31
