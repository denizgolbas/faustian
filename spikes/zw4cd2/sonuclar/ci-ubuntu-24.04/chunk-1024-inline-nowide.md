load average before: 3.03 0.99 0.35

## kod_rope open: CHUNK_MAX = 1024, inline, no 4-byte-char bitmap

linux x86_64, 4 rayon threads, block 4096 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 1288 B, ChunkData 1288 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 16208 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 1025 | 1023.1 B | 0.1 | 5.1 | 5.1 | 5.0 | 1.5 MiB | 1.470 | 1.5 MiB | 1.470 | 5.5 MiB | 2.5 MiB |
| 100 MB | 104857672 | 102426 | 1023.7 B | 98.4 | 621.1 | 199.1 | 196.6 | 144.9 MiB | 1.449 | 144.2 MiB | 1.442 | 158.2 MiB | 244.3 MiB |

Raw rounds (ms):

- 1 MB read: 0.1 0.1 0.1 0.1 0.1 0.1 0.1
- 1 MB seq:  5.4 4.9 5.1 5.1 5.1 4.9 5.0
- 1 MB par:  5.0 5.2 5.1 5.5 5.1 5.6 5.0
- 100 MB read: 99.1 98.0 99.0 98.4 98.3 98.0 99.2
- 100 MB seq:  618.5 620.3 620.1 622.2 621.2 622.0 621.1
- 100 MB par:  202.8 199.1 196.6 200.2 199.1 202.7 198.3

load average after: 2.87 1.00 0.35
