load average before: 3.96 1.31 0.46

## kod_rope open: CHUNK_MAX = 256, inline, no 4-byte-char bitmap

linux x86_64, 4 rayon threads, block 1024 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 328 B, ChunkData 328 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 4688 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 4099 | 255.8 B | 0.1 | 5.5 | 5.6 | 5.6 | 1.7 MiB | 1.685 | 1.7 MiB | 1.685 | 2.7 MiB | 2.7 MiB |
| 100 MB | 104857672 | 409902 | 255.8 B | 17.3 | 628.2 | 243.7 | 242.2 | 168.3 MiB | 1.683 | 167.4 MiB | 1.674 | 171.5 MiB | 268.0 MiB |

Raw rounds (ms):

- 1 MB read: 0.1 0.5 0.1 0.1 0.1 0.1 0.1
- 1 MB seq:  6.3 6.4 5.5 5.5 5.5 5.5 5.6
- 1 MB par:  6.1 5.6 5.6 5.6 5.7 5.6 5.7
- 100 MB read: 17.4 17.4 17.3 17.1 17.3 17.5 17.2
- 100 MB seq:  628.2 629.6 627.9 629.6 630.0 627.8 627.1
- 100 MB par:  243.7 245.0 242.2 243.6 246.1 242.6 255.2

load average after: 3.91 1.38 0.50
