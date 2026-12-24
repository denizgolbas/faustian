load average before: 2.76 0.81 0.29

## kod_rope open: CHUNK_MAX = 128, inline (ChunkData in the tree)

linux x86_64, 4 rayon threads, block 512 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 184 B, ChunkData 184 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 2960 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 8203 | 127.8 B | 0.1 | 4.0 | 3.0 | 2.1 | 2.1 MiB | 2.131 | 2.1 MiB | 2.126 | 3.0 MiB | 3.1 MiB |
| 100 MB | 104857672 | 820214 | 127.8 B | 17.3 | 448.8 | 171.1 | 169.8 | 213.1 MiB | 2.131 | 212.2 MiB | 2.122 | 214.7 MiB | 313.2 MiB |

Raw rounds (ms):

- 1 MB read: 0.4 0.1 0.1 0.1 0.1 0.1 0.1
- 1 MB seq:  4.3 4.0 4.0 4.0 4.0 4.0 4.0
- 1 MB par:  3.0 3.7 2.2 2.1 2.1 3.2 3.0
- 100 MB read: 19.1 16.9 16.7 17.3 17.1 17.7 17.8
- 100 MB seq:  449.5 448.8 454.8 447.5 446.6 447.4 451.1
- 100 MB par:  171.0 172.0 169.8 170.9 171.9 171.1 172.9

load average after: 2.62 0.82 0.29
