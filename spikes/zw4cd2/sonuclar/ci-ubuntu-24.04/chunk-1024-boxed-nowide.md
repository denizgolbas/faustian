load average before: 2.72 1.00 0.36

## kod_rope open: CHUNK_MAX = 1024, boxed, no 4-byte-char bitmap

linux x86_64, 4 rayon threads, block 4096 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 8 B, ChunkData 1288 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 848 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 1025 | 1023.1 B | 0.1 | 5.1 | 5.2 | 5.0 | 1.3 MiB | 1.338 | 1.3 MiB | 1.338 | 5.3 MiB | 2.3 MiB |
| 100 MB | 104857672 | 102426 | 1023.7 B | 99.0 | 586.5 | 211.8 | 210.4 | 133.6 MiB | 1.336 | 133.5 MiB | 1.335 | 147.6 MiB | 233.7 MiB |

Raw rounds (ms):

- 1 MB read: 0.6 0.1 0.1 0.1 0.1 0.1 0.1
- 1 MB seq:  5.0 5.7 5.4 5.1 5.2 5.1 5.0
- 1 MB par:  5.3 5.0 5.2 5.3 5.0 5.2 5.1
- 100 MB read: 99.3 99.6 98.3 98.0 99.0 99.1 98.6
- 100 MB seq:  589.2 589.0 585.5 586.5 585.6 586.0 587.8
- 100 MB par:  215.2 211.8 210.4 210.7 213.7 214.2 210.9

load average after: 3.06 1.10 0.39
