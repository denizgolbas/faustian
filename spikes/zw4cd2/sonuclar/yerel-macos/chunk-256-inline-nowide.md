load average before: 26.58 29.05 38.43

## kod_rope open: CHUNK_MAX = 256, inline, no 4-byte-char bitmap

macos aarch64, 10 rayon threads, block 1024 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 328 B, ChunkData 328 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 4688 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 4099 | 255.8 B | 0.2 | 5.1 | 4.9 | 3.3 | 1.8 MiB | 1.831 | 1.8 MiB | 1.831 | 2.9 MiB | 2.9 MiB |
| 100 MB | 104857672 | 409902 | 255.8 B | 9.4 | 364.6 | 76.5 | 57.5 | 182.8 MiB | 1.828 | 181.9 MiB | 1.819 | 185.1 MiB | 282.5 MiB |

Raw rounds (ms):

- 1 MB read: 0.2 0.2 0.2 0.2 0.2 0.1 0.2
- 1 MB seq:  6.6 4.5 6.6 4.4 5.4 4.8 5.1
- 1 MB par:  5.8 5.2 4.9 4.6 3.3 5.2 3.5
- 100 MB read: 12.3 21.7 7.9 9.4 7.7 10.5 8.4
- 100 MB seq:  370.8 378.4 360.9 381.5 329.2 364.6 331.9
- 100 MB par:  77.8 85.1 64.1 57.5 93.6 76.5 61.2

load average after: 25.81 28.85 38.30
