load average before: 24.64 28.37 37.85

## kod_rope open: CHUNK_MAX = 128, boxed, no 4-byte-char bitmap

macos aarch64, 10 rayon threads, block 512 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 8 B, ChunkData 168 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 848 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 8203 | 127.8 B | 0.1 | 2.6 | 2.1 | 2.0 | 2.1 MiB | 2.142 | 2.1 MiB | 2.140 | 3.1 MiB | 3.2 MiB |
| 100 MB | 104857672 | 820214 | 127.8 B | 10.9 | 446.4 | 162.8 | 132.0 | 214.2 MiB | 2.142 | 213.9 MiB | 2.139 | 216.7 MiB | 315.0 MiB |

Raw rounds (ms):

- 1 MB read: 0.1 0.1 0.5 0.5 0.1 0.1 0.1
- 1 MB seq:  2.6 2.7 2.8 2.6 3.2 2.6 2.5
- 1 MB par:  2.1 2.5 2.4 2.0 2.0 2.0 2.1
- 100 MB read: 29.9 15.4 8.6 7.8 9.9 11.5 10.9
- 100 MB seq:  446.4 486.9 425.4 478.2 480.3 390.8 418.3
- 100 MB par:  172.4 199.2 138.7 177.4 162.8 152.1 132.0

load average after: 23.71 28.11 37.71
