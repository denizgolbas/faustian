load average before: 25.86 28.33 37.61

## kod_rope open: CHUNK_MAX = 512, boxed, no 4-byte-char bitmap

macos aarch64, 10 rayon threads, block 2048 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 8 B, ChunkData 648 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 848 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 2049 | 511.8 B | 0.1 | 3.0 | 3.3 | 2.8 | 1.7 MiB | 1.662 | 1.7 MiB | 1.662 | 3.7 MiB | 2.7 MiB |
| 100 MB | 104857672 | 204899 | 511.8 B | 8.8 | 392.9 | 98.7 | 88.6 | 166.1 MiB | 1.661 | 166.0 MiB | 1.660 | 173.5 MiB | 266.2 MiB |

Raw rounds (ms):

- 1 MB read: 0.1 0.1 0.1 0.1 0.1 0.1 0.1
- 1 MB seq:  4.2 3.0 3.0 3.1 2.8 2.8 3.2
- 1 MB par:  3.5 3.3 2.8 3.6 3.0 3.6 2.8
- 100 MB read: 11.8 24.6 8.3 8.9 8.8 8.4 8.3
- 100 MB seq:  460.0 355.6 406.9 320.7 414.2 392.9 344.1
- 100 MB par:  88.6 88.6 107.5 104.8 97.5 129.1 98.7

load average after: 24.67 28.04 37.46
