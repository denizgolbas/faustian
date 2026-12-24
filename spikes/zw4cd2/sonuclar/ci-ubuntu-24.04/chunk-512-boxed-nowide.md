load average before: 2.52 0.95 0.35

## kod_rope open: CHUNK_MAX = 512, boxed, no 4-byte-char bitmap

linux x86_64, 4 rayon threads, block 2048 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 8 B, ChunkData 648 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 848 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 2049 | 511.8 B | 0.1 | 4.3 | 4.4 | 4.3 | 1.4 MiB | 1.423 | 1.4 MiB | 1.423 | 3.4 MiB | 2.4 MiB |
| 100 MB | 104857672 | 204899 | 511.8 B | 12.7 | 499.6 | 182.7 | 177.4 | 142.2 MiB | 1.422 | 142.1 MiB | 1.421 | 149.9 MiB | 242.4 MiB |

Raw rounds (ms):

- 1 MB read: 0.5 0.1 0.1 0.1 0.1 0.1 0.1
- 1 MB seq:  4.4 4.3 4.3 4.4 4.3 4.3 4.3
- 1 MB par:  4.5 4.4 4.4 4.3 4.4 4.4 4.4
- 100 MB read: 13.5 12.5 12.7 12.8 12.7 12.2 12.5
- 100 MB seq:  499.6 499.8 497.5 505.6 503.3 498.5 499.5
- 100 MB par:  190.7 185.4 186.1 177.4 178.1 180.7 182.7

load average after: 2.36 0.97 0.36
