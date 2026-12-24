load average before: 4.24 1.27 0.44

## kod_rope open: CHUNK_MAX = 256, boxed (Box<ChunkData> in the tree)

linux x86_64, 4 rayon threads, block 1024 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 8 B, ChunkData 360 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 848 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 4099 | 255.8 B | 0.5 | 4.3 | 4.5 | 4.4 | 1.7 MiB | 1.719 | 1.7 MiB | 1.719 | 2.7 MiB | 2.7 MiB |
| 100 MB | 104857672 | 409902 | 255.8 B | 18.1 | 520.4 | 200.3 | 193.7 | 171.9 MiB | 1.719 | 171.7 MiB | 1.717 | 174.7 MiB | 272.2 MiB |

Raw rounds (ms):

- 1 MB read: 0.5 0.6 0.5 0.5 0.5 0.5 0.5
- 1 MB seq:  4.4 4.4 4.3 4.3 4.4 4.3 4.3
- 1 MB par:  4.6 4.4 4.5 4.5 4.5 4.5 4.5
- 100 MB read: 18.0 18.1 18.1 18.1 18.2 18.7 18.2
- 100 MB seq:  515.6 520.4 517.5 521.0 525.5 521.4 517.9
- 100 MB par:  201.8 193.7 195.7 200.3 202.1 202.2 194.2

load average after: 3.96 1.31 0.46
