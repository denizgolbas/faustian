load average before: 22.45 28.60 38.66

## kod_rope open: CHUNK_MAX = 256, boxed (Box<ChunkData> in the tree)

macos aarch64, 10 rayon threads, block 1024 KiB, 7 rounds (median / min ms)

size_of: Chunk (as stored) 8 B, ChunkData 360 B, TextSummary 56 B, tree node (leaf or inner, up to 12 items) 848 B

| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 MB | 1048656 | 4099 | 255.8 B | 0.2 | 3.0 | 4.0 | 3.3 | 1.8 MiB | 1.821 | 1.8 MiB | 1.821 | 2.8 MiB | 2.8 MiB |
| 100 MB | 104857672 | 409902 | 255.8 B | 9.2 | 447.6 | 132.7 | 95.4 | 182.1 MiB | 1.821 | 181.9 MiB | 1.819 | 184.0 MiB | 282.5 MiB |

Raw rounds (ms):

- 1 MB read: 0.2 0.1 0.4 0.3 0.2 0.1 0.3
- 1 MB seq:  3.0 4.1 2.6 3.7 2.9 2.2 4.4
- 1 MB par:  4.4 3.8 3.3 3.9 4.3 4.0 4.5
- 100 MB read: 17.3 26.5 10.0 8.1 8.3 8.1 9.2
- 100 MB seq:  495.5 420.1 458.7 447.6 502.3 295.8 301.1
- 100 MB par:  161.6 182.8 161.5 132.7 95.4 128.4 103.0

load average after: 24.02 28.74 38.60
