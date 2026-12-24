load average before: 25.64 30.40 39.94

## kod_rope open: CHUNK_MAX = 64, inline (ChunkData in the tree)

macos aarch64, 10 rayon threads, block 256 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 96 B, ChunkData 96 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 1904 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 16424 | 63.8 B | 0.1 | 3.6 | 1.6 | 1.4 | 2.9 MiB | 2.931 | 2.9 MiB | 2.920 | 3.2 MiB | 4.0 MiB |
| 100 MB | 104857672 | 1642164 | 63.9 B | 10.5 | 381.4 | 131.7 | 81.5 | 293.3 MiB | 2.933 | 291.5 MiB | 2.915 | 294.3 MiB | 393.7 MiB |

Raw rounds (ms):

- 1 MB read: 0.1 0.1 0.4 0.1 0.2 0.1 0.1
- 1 MB seq:  3.7 3.3 3.3 3.6 4.3 3.6 2.9
- 1 MB par:  1.8 1.6 1.8 1.6 1.6 1.4 1.6
- 100 MB read: 28.9 10.5 8.3 8.8 8.2 12.4 16.4
- 100 MB seq:  381.4 346.4 333.2 391.8 365.6 539.5 493.8
- 100 MB par:  165.8 84.3 81.5 83.0 131.7 242.7 192.0

load average after: 24.24 29.94 39.67
