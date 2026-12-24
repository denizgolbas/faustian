load average before: 3.92 1.10 0.38

## kod_rope open: CHUNK_MAX = 256, inline (ChunkData in the tree)

linux x86_64, 4 rayon threads, block 1024 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 360 B, ChunkData 360 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 5072 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 4099 | 255.8 B | 0.2 | 4.8 | 4.8 | 4.8 | 1.8 MiB | 1.822 | 1.8 MiB | 1.822 | 2.8 MiB | 2.8 MiB |
| 100 MB | 104857672 | 409902 | 255.8 B | 74.0 | 530.3 | 211.3 | 208.6 | 182.0 MiB | 1.820 | 181.1 MiB | 1.811 | 183.7 MiB | 281.6 MiB |

Raw rounds (ms):

- 1 MB read: 0.2 0.2 0.2 0.2 0.2 0.1 0.1
- 1 MB seq:  5.2 4.8 4.8 4.8 4.7 4.7 4.7
- 1 MB par:  4.9 4.9 4.9 4.8 4.8 4.8 4.8
- 100 MB read: 74.4 73.7 74.3 74.1 74.0 73.7 72.7
- 100 MB seq:  532.8 530.7 529.9 530.4 528.3 530.3 527.3
- 100 MB par:  212.2 211.8 211.7 208.6 210.6 211.1 211.3

load average after: 4.24 1.27 0.44
