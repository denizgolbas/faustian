load average before: 2.99 0.85 0.29

## kod_rope open: CHUNK_MAX = 1024, inline (ChunkData in the tree)

linux x86_64, 4 rayon threads, block 4096 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 1416 B, ChunkData 1416 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 17744 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 1025 | 1023.1 B | 0.1 | 4.0 | 4.1 | 3.9 | 1.6 MiB | 1.610 | 1.6 MiB | 1.610 | 5.6 MiB | 2.6 MiB |
| 100 MB | 104857672 | 102426 | 1023.7 B | 98.8 | 523.1 | 166.6 | 161.2 | 158.6 MiB | 1.586 | 157.8 MiB | 1.578 | 169.7 MiB | 257.9 MiB |

Raw rounds (ms):

- 1 MB read: 0.1 0.1 0.1 0.1 0.1 0.1 0.1
- 1 MB seq:  4.4 4.1 4.0 4.0 4.1 4.0 4.0
- 1 MB par:  4.1 3.9 4.1 4.4 4.1 4.0 4.0
- 100 MB read: 102.0 100.2 102.8 98.7 98.8 97.3 97.9
- 100 MB seq:  524.0 525.6 523.1 523.0 523.5 520.9 519.3
- 100 MB par:  170.1 170.2 168.4 164.8 166.6 162.5 161.2

load average after: 2.83 0.86 0.29
