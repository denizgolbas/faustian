load average before: 27.70 29.34 38.64

## kod_rope open: CHUNK_MAX = 64, inline, no 4-byte-char bitmap

macos aarch64, 10 rayon threads, block 256 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 88 B, ChunkData 88 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 1808 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 16424 | 63.8 B | 0.2 | 3.4 | 1.6 | 1.4 | 2.9 MiB | 2.931 | 2.9 MiB | 2.920 | 3.5 MiB | 4.0 MiB |
| 100 MB | 104857672 | 1642164 | 63.9 B | 9.8 | 421.6 | 128.6 | 92.7 | 293.3 MiB | 2.933 | 291.5 MiB | 2.915 | 294.0 MiB | 393.7 MiB |

Raw rounds (ms):

- 1 MB read: 0.2 0.2 0.1 0.2 0.1 0.2 0.1
- 1 MB seq:  3.3 4.9 5.3 3.4 3.2 3.3 4.0
- 1 MB par:  1.7 1.6 1.9 1.4 1.6 1.6 1.5
- 100 MB read: 17.7 9.8 8.7 10.0 11.4 9.8 8.9
- 100 MB seq:  364.7 504.5 460.5 407.3 458.2 421.6 384.8
- 100 MB par:  132.7 145.9 155.7 92.7 103.2 128.6 96.5

load average after: 27.24 29.22 38.54
