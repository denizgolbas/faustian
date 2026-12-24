load average before: 23.24 27.03 36.49

KOD_ROPE_CHUNK_MAX=1024, layout inline-nowide

## kod_rope conversions (ns/op, median of 7 rounds × 100000 random queries)

macos aarch64, 10 threads available

- 1 MB: 1048656 bytes, 19124 rows, 1025 chunks (avg 1023 B), build 3 ms
- 10 MB: 10485811 bytes, 189875 rows, 10242 chunks (avg 1024 B), build 27 ms

| op | 1 MB | 10 MB | 10 MB / 1 MB |
|---|---:|---:|---:|
| offset_to_point | 66 | 144 | 2.17× |
| point_to_offset | 78 | 178 | 2.28× |
| offset_to_point_utf16 | 276 | 406 | 1.47× |
| point_utf16_to_offset | 146 | 316 | 2.17× |
| offset_to_offset_utf16 | 173 | 330 | 1.91× |
| offset_utf16_to_offset | 776 | 1448 | 1.87× |
| offset_to_chars | 68 | 150 | 2.21× |
| chars_to_offset | 96 | 177 | 1.85× |
| clip_offset | 67 | 141 | 2.09× |
| clip_point | 192 | 441 | 2.30× |
| line_len | 158 | 324 | 2.04× |
| offset_to_point (64 KB window) | 48 | 54 | 1.12× |
| point_to_offset (64 KB window) | 63 | 75 | 1.19× |
| replace (insert or delete 1 byte) | 17196 | 23931 | 1.39× |
| naive String scan: offset_to_point | 75825 | 873146 | 11.52× |

Reference growth from 1 MB to 10 MB: O(n) = 10×, O(log n) = 1.28× (log2 of leaf count).

load average after: 25.26 27.26 36.35
