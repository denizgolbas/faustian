load average before: 2.81 0.94 0.34

## kod_rope open: CHUNK_MAX = 128, boxed, no 4-byte-char bitmap

linux x86_64, 4 rayon threads, block 512 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 8 B, ChunkData 168 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 848 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 8203 | 127.8 B | 0.1 | 5.1 | 3.9 | 3.1 | 1.9 MiB | 1.937 | 1.9 MiB | 1.935 | 2.9 MiB | 2.9 MiB |
| 100 MB | 104857672 | 820214 | 127.8 B | 18.9 | 565.0 | 234.6 | 233.7 | 193.7 MiB | 1.937 | 193.4 MiB | 1.934 | 194.8 MiB | 294.5 MiB |

Raw rounds (ms):

- 1 MB read: 0.1 0.1 0.1 0.1 0.1 0.1 0.1
- 1 MB seq:  5.1 5.0 5.1 5.0 5.0 5.8 5.1
- 1 MB par:  3.1 3.1 4.5 4.4 3.9 3.1 4.2
- 100 MB read: 20.1 18.7 18.9 19.3 18.9 18.8 18.8
- 100 MB seq:  568.8 565.0 564.5 564.3 563.5 565.4 566.0
- 100 MB par:  240.7 237.3 234.6 233.9 233.7 235.2 234.3

load average after: 2.61 0.96 0.35
