load average before: 23.28 27.48 36.98

KOD_ROPE_CHUNK_MAX=256, layout inline

## kod_rope conversions (ns/op, median of 7 rounds × 100000 random queries)

macos aarch64, 10 threads available

- 1 MB: 1048656 bytes, 19124 rows, 4099 chunks (avg 256 B), build 2 ms
- 10 MB: 10485811 bytes, 189875 rows, 40983 chunks (avg 256 B), build 24 ms

| op | 1 MB | 10 MB | 10 MB / 1 MB |
|---|---:|---:|---:|
| offset_to_point | 70 | 236 | 3.37× |
| point_to_offset | 102 | 222 | 2.17× |
| offset_to_point_utf16 | 90 | 195 | 2.17× |
| point_utf16_to_offset | 135 | 520 | 3.85× |
| offset_to_offset_utf16 | 88 | 136 | 1.55× |
| offset_utf16_to_offset | 220 | 434 | 1.97× |
| offset_to_chars | 57 | 151 | 2.66× |
| chars_to_offset | 85 | 257 | 3.00× |
| clip_offset | 120 | 227 | 1.90× |
| clip_point | 212 | 600 | 2.83× |
| line_len | 152 | 396 | 2.61× |
| offset_to_point (64 KB window) | 72 | 55 | 0.76× |
| point_to_offset (64 KB window) | 74 | 65 | 0.88× |
| replace (insert or delete 1 byte) | 9599 | 12631 | 1.32× |
| naive String scan: offset_to_point | 81674 | 921629 | 11.28× |

Reference growth from 1 MB to 10 MB: O(n) = 10×, O(log n) = 1.28× (log2 of leaf count).

load average after: 22.49 27.11 36.69
