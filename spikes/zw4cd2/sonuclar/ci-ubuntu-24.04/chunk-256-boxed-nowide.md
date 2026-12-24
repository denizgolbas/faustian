load average before: 3.91 1.38 0.50

## kod_rope open: CHUNK_MAX = 256, boxed, no 4-byte-char bitmap

linux x86_64, 4 rayon threads, block 1024 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 8 B, ChunkData 328 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 848 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 4099 | 255.8 B | 0.6 | 5.6 | 5.9 | 5.8 | 1.6 MiB | 1.594 | 1.6 MiB | 1.594 | 2.6 MiB | 2.6 MiB |
| 100 MB | 104857672 | 409902 | 255.8 B | 71.8 | 633.5 | 243.3 | 242.7 | 159.4 MiB | 1.594 | 159.2 MiB | 1.592 | 161.3 MiB | 259.7 MiB |

Raw rounds (ms):

- 1 MB read: 0.6 0.6 0.6 0.6 0.5 0.5 0.5
- 1 MB seq:  5.8 6.7 5.6 5.7 5.6 5.6 5.6
- 1 MB par:  5.9 6.0 5.9 5.8 5.8 5.9 5.9
- 100 MB read: 73.0 72.3 71.8 71.1 71.2 71.3 75.0
- 100 MB seq:  635.4 633.6 632.1 634.2 632.8 633.5 632.8
- 100 MB par:  247.3 242.7 242.8 243.7 243.3 249.3 243.2

load average after: 3.78 1.43 0.52
