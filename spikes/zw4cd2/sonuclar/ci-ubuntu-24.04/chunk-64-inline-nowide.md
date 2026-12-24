load average before: 2.05 0.76 0.32

## kod_rope open: CHUNK_MAX = 64, inline, no 4-byte-char bitmap

linux x86_64, 4 rayon threads, block 256 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 88 B, ChunkData 88 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 1808 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 16424 | 63.8 B | 0.1 | 4.5 | 1.8 | 1.8 | 2.6 MiB | 2.622 | 2.6 MiB | 2.612 | 3.2 MiB | 3.6 MiB |
| 100 MB | 104857672 | 1642164 | 63.9 B | 14.8 | 520.0 | 198.2 | 196.4 | 262.4 MiB | 2.624 | 260.8 MiB | 2.608 | 263.2 MiB | 362.9 MiB |

Raw rounds (ms):

- 1 MB read: 0.1 0.1 0.1 0.1 0.1 0.1 0.1
- 1 MB seq:  4.5 4.4 4.8 4.5 4.4 4.4 4.5
- 1 MB par:  1.8 1.8 1.8 2.9 1.8 1.8 2.1
- 100 MB read: 15.5 14.8 14.8 14.6 14.8 14.8 14.3
- 100 MB seq:  527.3 520.0 517.9 525.9 515.3 518.5 525.5
- 100 MB par:  202.2 196.4 198.4 199.5 196.7 198.2 197.8

load average after: 1.97 0.76 0.32
