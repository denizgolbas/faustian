load average before: 26.12 28.83 38.18

## kod_rope open: CHUNK_MAX = 1024, inline, no 4-byte-char bitmap

macos aarch64, 10 rayon threads, block 4096 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 1288 B, ChunkData 1288 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 16208 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 1025 | 1023.1 B | 0.1 | 3.0 | 3.0 | 2.8 | 1.5 MiB | 1.484 | 1.5 MiB | 1.484 | 5.5 MiB | 2.5 MiB |
| 100 MB | 104857672 | 102426 | 1023.7 B | 11.4 | 343.2 | 66.8 | 57.2 | 146.3 MiB | 1.463 | 145.5 MiB | 1.455 | 164.3 MiB | 245.7 MiB |

Raw rounds (ms):

- 1 MB read: 0.3 0.1 0.2 0.1 0.1 0.1 0.1
- 1 MB seq:  3.7 3.0 3.0 3.1 2.6 3.4 3.0
- 1 MB par:  2.8 3.9 3.0 3.8 3.0 3.6 3.0
- 100 MB read: 11.9 38.2 7.4 11.4 11.0 9.0 15.1
- 100 MB seq:  362.8 366.7 294.7 307.3 519.8 343.2 312.1
- 100 MB par:  66.8 60.6 57.2 103.3 66.1 87.7 86.5

load average after: 24.91 28.53 38.02
