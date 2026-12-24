load average before: 2.13 0.82 0.34

## kod_rope open: CHUNK_MAX = 64, boxed, no 4-byte-char bitmap

linux x86_64, 4 rayon threads, block 256 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 8 B, ChunkData 88 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 848 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 16424 | 63.8 B | 0.1 | 4.9 | 2.4 | 2.2 | 2.6 MiB | 2.626 | 2.6 MiB | 2.621 | 3.0 MiB | 3.6 MiB |
| 100 MB | 104857672 | 1642164 | 63.9 B | 16.0 | 588.0 | 277.9 | 265.9 | 262.7 MiB | 2.627 | 261.9 MiB | 2.619 | 263.6 MiB | 364.1 MiB |

Raw rounds (ms):

- 1 MB read: 0.1 0.1 0.1 0.1 0.1 0.1 0.1
- 1 MB seq:  4.9 4.9 5.1 4.9 4.9 4.9 4.8
- 1 MB par:  2.6 2.2 2.6 2.4 2.6 2.2 2.2
- 100 MB read: 16.2 15.9 16.6 15.9 16.0 16.1 15.8
- 100 MB seq:  583.7 586.8 588.0 593.6 586.4 610.4 603.6
- 100 MB par:  273.4 277.9 265.9 282.7 278.1 278.4 266.3

load average after: 2.04 0.82 0.34
