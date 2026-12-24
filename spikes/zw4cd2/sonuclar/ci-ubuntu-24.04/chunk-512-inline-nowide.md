load average before: 2.65 0.95 0.35

## kod_rope open: CHUNK_MAX = 512, inline, no 4-byte-char bitmap

linux x86_64, 4 rayon threads, block 2048 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 648 B, ChunkData 648 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 8528 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 2049 | 511.8 B | 0.1 | 4.3 | 4.3 | 4.3 | 1.5 MiB | 1.541 | 1.5 MiB | 1.541 | 3.5 MiB | 2.5 MiB |
| 100 MB | 104857672 | 204899 | 511.8 B | 59.6 | 527.5 | 184.7 | 182.3 | 152.7 MiB | 1.527 | 151.9 MiB | 1.519 | 156.3 MiB | 252.2 MiB |

Raw rounds (ms):

- 1 MB read: 0.1 0.1 0.1 0.1 0.1 0.1 0.1
- 1 MB seq:  4.8 5.3 4.3 4.3 4.3 4.3 4.3
- 1 MB par:  4.3 4.4 4.3 4.3 4.3 4.3 4.6
- 100 MB read: 61.2 58.9 59.6 59.2 61.0 59.2 60.0
- 100 MB seq:  525.7 528.5 531.7 527.5 525.7 525.0 527.5
- 100 MB par:  184.7 182.3 184.7 187.0 187.4 184.8 182.9

load average after: 2.52 0.95 0.35
