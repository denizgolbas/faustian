load average before: 2.53 0.86 0.31

## kod_rope open: CHUNK_MAX = 128, inline, no 4-byte-char bitmap

linux x86_64, 4 rayon threads, block 512 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 168 B, ChunkData 168 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 2768 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 8203 | 127.8 B | 0.1 | 4.7 | 2.6 | 2.6 | 2.0 MiB | 1.994 | 2.0 MiB | 1.989 | 3.0 MiB | 3.0 MiB |
| 100 MB | 104857672 | 820214 | 127.8 B | 41.0 | 550.0 | 201.3 | 199.1 | 199.4 MiB | 1.994 | 198.5 MiB | 1.985 | 200.4 MiB | 299.6 MiB |

Raw rounds (ms):

- 1 MB read: 0.4 0.1 0.2 0.1 0.1 0.1 0.1
- 1 MB seq:  5.1 4.7 4.7 4.7 4.7 4.7 4.7
- 1 MB par:  3.9 4.0 2.6 2.7 2.6 2.6 2.6
- 100 MB read: 40.8 41.0 41.4 40.9 41.5 42.8 40.1
- 100 MB seq:  548.6 550.0 550.3 551.8 552.5 547.9 545.5
- 100 MB par:  203.8 201.2 203.9 201.3 199.7 199.1 202.6

load average after: 2.81 0.94 0.34
