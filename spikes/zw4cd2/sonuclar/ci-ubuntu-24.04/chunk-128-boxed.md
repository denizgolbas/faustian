load average before: 2.62 0.82 0.29

## kod_rope open: CHUNK_MAX = 128, boxed (Box<ChunkData> in the tree)

linux x86_64, 4 rayon threads, block 512 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 8 B, ChunkData 184 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 848 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 8203 | 127.8 B | 0.1 | 4.1 | 3.3 | 3.2 | 2.1 MiB | 2.062 | 2.1 MiB | 2.060 | 3.0 MiB | 3.1 MiB |
| 100 MB | 104857672 | 820214 | 127.8 B | 16.5 | 468.4 | 197.2 | 196.5 | 206.2 MiB | 2.062 | 205.9 MiB | 2.059 | 207.2 MiB | 307.0 MiB |

Raw rounds (ms):

- 1 MB read: 0.2 0.1 0.1 0.1 0.1 0.1 0.1
- 1 MB seq:  4.1 4.2 4.1 4.1 4.1 4.1 4.2
- 1 MB par:  3.2 3.3 3.3 3.9 3.2 3.4 3.5
- 100 MB read: 18.6 16.4 16.5 16.6 16.4 16.4 16.5
- 100 MB seq:  469.9 468.4 469.9 467.4 467.8 474.3 468.0
- 100 MB par:  198.1 196.5 196.6 197.2 196.6 197.2 198.3

load average after: 2.49 0.82 0.29
