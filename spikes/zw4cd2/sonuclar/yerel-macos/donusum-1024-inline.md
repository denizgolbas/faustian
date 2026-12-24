load average before: 22.49 27.11 36.69

KOD_ROPE_CHUNK_MAX=1024, layout inline

## kod_rope conversions (ns/op, median of 7 rounds × 100000 random queries)

macos aarch64, 10 threads available

- 1 MB: 1048656 bytes, 19124 rows, 1025 chunks (avg 1023 B), build 2 ms
- 10 MB: 10485811 bytes, 189875 rows, 10242 chunks (avg 1024 B), build 33 ms

| op | 1 MB | 10 MB | 10 MB / 1 MB |
|---|---:|---:|---:|
| offset_to_point | 63 | 148 | 2.34× |
| point_to_offset | 71 | 271 | 3.84× |
| offset_to_point_utf16 | 78 | 275 | 3.52× |
| point_utf16_to_offset | 138 | 396 | 2.87× |
| offset_to_offset_utf16 | 56 | 147 | 2.64× |
| offset_utf16_to_offset | 592 | 918 | 1.55× |
| offset_to_chars | 51 | 134 | 2.63× |
| chars_to_offset | 68 | 171 | 2.50× |
| clip_offset | 75 | 140 | 1.87× |
| clip_point | 168 | 490 | 2.92× |
| line_len | 128 | 224 | 1.75× |
| offset_to_point (64 KB window) | 42 | 50 | 1.20× |
| point_to_offset (64 KB window) | 49 | 57 | 1.17× |
| replace (insert or delete 1 byte) | 18348 | 23301 | 1.27× |
| naive String scan: offset_to_point | 125503 | 913364 | 7.28× |

Reference growth from 1 MB to 10 MB: O(n) = 10×, O(log n) = 1.28× (log2 of leaf count).

load average after: 23.24 27.03 36.49
