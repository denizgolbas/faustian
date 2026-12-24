load average before: 27.24 29.22 38.54

## kod_rope open: CHUNK_MAX = 128, inline, no 4-byte-char bitmap

macos aarch64, 10 rayon threads, block 512 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 168 B, ChunkData 168 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 2768 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 8203 | 127.8 B | 0.2 | 4.4 | 2.6 | 2.0 | 2.2 MiB | 2.195 | 2.2 MiB | 2.188 | 3.1 MiB | 3.2 MiB |
| 100 MB | 104857672 | 820214 | 127.8 B | 8.6 | 347.7 | 64.2 | 60.5 | 219.4 MiB | 2.194 | 218.4 MiB | 2.184 | 220.5 MiB | 319.5 MiB |

Raw rounds (ms):

- 1 MB read: 0.2 0.1 0.2 0.2 0.2 0.1 0.2
- 1 MB seq:  5.2 4.5 3.5 4.4 4.2 4.8 3.2
- 1 MB par:  2.8 2.6 2.1 2.7 2.0 2.9 2.3
- 100 MB read: 15.2 15.0 9.2 8.6 8.5 8.5 8.2
- 100 MB seq:  361.1 365.4 354.4 311.1 347.7 306.5 316.5
- 100 MB par:  63.2 131.5 82.2 62.7 66.8 60.5 64.2

load average after: 26.58 29.05 38.43
