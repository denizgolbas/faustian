load average before: 24.67 28.04 37.46

## kod_rope open: CHUNK_MAX = 1024, boxed, no 4-byte-char bitmap

macos aarch64, 10 rayon threads, block 4096 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 8 B, ChunkData 1288 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 848 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 1025 | 1023.1 B | 0.2 | 4.5 | 3.9 | 3.1 | 1.6 MiB | 1.583 | 1.6 MiB | 1.583 | 5.6 MiB | 2.6 MiB |
| 100 MB | 104857672 | 102426 | 1023.7 B | 9.0 | 366.2 | 80.4 | 64.1 | 158.0 MiB | 1.580 | 158.0 MiB | 1.580 | 171.8 MiB | 258.1 MiB |

Raw rounds (ms):

- 1 MB read: 0.3 0.1 0.2 0.4 0.3 0.1 0.1
- 1 MB seq:  5.6 4.5 4.1 4.6 5.3 4.4 3.7
- 1 MB par:  3.9 5.4 5.2 3.8 3.1 7.3 3.9
- 100 MB read: 14.2 18.9 7.9 9.0 7.9 7.6 9.7
- 100 MB seq:  400.2 425.6 334.1 333.9 366.2 337.5 410.2
- 100 MB par:  88.4 73.1 100.6 64.1 91.2 80.4 71.7

load average after: 24.77 28.00 37.39
