vosk-grammar satırları yalnız cevap kümesidir (92 söz); öbürleri 200 söz.

| Motor | Koşul | WER % | İlk deneme % | Bir tekrarla % | Belirsiz % | Yanlış işlem (T2+) | p50 ms | p95 ms |
|---|---|---|---|---|---|---|---|---|
| apple | sessiz | 14.6 | 82.0 | 83.5 | 16.0 | 4 (0) | 9789 | 36254 |
| apple | sessiz + RNNoise | 14.8 | 82.5 | 84.0 | 15.5 | 4 (0) | 9489 | 31578 |
| apple | kafe 15 dB | 21.5 | 73.5 | 79.0 | 23.0 | 7 (0) | 1103 | 5268 |
| apple | kafe 10 dB | 39.1 | 57.5 | 65.5 | 37.5 | 10 (0) | 1295 | 5856 |
| apple | kafe 5 dB | 73.8 | 24.5 | 33.5 | 72.0 | 7 (0) | 9702 | 40504 |
| apple | kafe 5 dB + RNNoise | 76.9 | 25.0 | 33.5 | 73.0 | 4 (0) | 9631 | 44505 |
| apple | kafe-2 5 dB (Yelda'sız kalabalık) | 83.8 | 18.5 | 29.5 | 78.5 | 6 (0) | 1010 | 4646 |
| whisper-turbo | sessiz | 19.3 | 81.5 | 84.5 | 18.5 | 0 (0) | 3557 | 5674 |
| whisper-turbo | kafe 10 dB | 51.5 | 48.5 | 60.0 | 48.5 | 6 (0) | 1267 | 1546 |
| whisper-turbo | kafe 5 dB | 105.9 | 21.0 | 30.5 | 73.0 | 12 (0) | 4258 | 34925 |
| whisper-turbo | kafe 5 dB + RNNoise | 119.1 | 17.5 | 26.0 | 80.5 | 4 (0) | 1459 | 6752 |
| whisper-turbo | kafe-2 5 dB (Yelda'sız kalabalık) | 115.4 | 15.0 | 21.0 | 78.5 | 13 (0) | 1574 | 9268 |
| whisper-small | sessiz | 29.8 | 67.0 | 70.0 | 31.5 | 3 (0) | 324 | 416 |
| whisper-small | kafe 10 dB | 67.7 | 36.0 | 49.0 | 61.5 | 5 (1) | 331 | 466 |
| vosk | sessiz | 35.7 | 63.0 | 68.0 | 32.0 | 10 (0) | 2730 | 11237 |
| vosk | kafe 5 dB | 92.5 | 12.0 | 21.5 | 85.5 | 5 (0) | 2439 | 15602 |
| vosk-grammar | sessiz | 1.2 | 100.0 | 100.0 | 0.0 | 0 (0) | 12 | 19 |
| vosk-grammar | kafe 15 dB | 10.5 | 87.0 | 92.4 | 7.6 | 5 (0) | 9 | 20 |
| vosk-grammar | kafe 10 dB | 24.7 | 76.1 | 89.1 | 22.8 | 1 (0) | 14 | 28 |
| vosk-grammar | kafe 5 dB | 72.2 | 38.0 | 56.5 | 58.7 | 3 (0) | 11 | 27 |
| vosk-grammar | kafe 5 dB + RNNoise | 65.4 | 34.8 | 56.5 | 60.9 | 4 (0) | 10 | 19 |
| vosk-grammar | kafe-2 5 dB (Yelda'sız kalabalık) | 80.9 | 23.9 | 38.0 | 73.9 | 2 (0) | 11 | 23 |

Cevap kümesi (c001–c092, 92 söz), iki motor kuralı (evet/hayır için Vosk gramer de aynı demeli):

| Motor | Koşul | Tek motor ilk % | Tek motor yanlış | İki motor ilk % | İki motor yanlış |
|---|---|---|---|---|---|
| apple | sessiz | 94.6 | 0 | 94.6 | 0 |
| apple | kafe 15 dB | 94.6 | 0 | 90.2 | 0 |
| apple | kafe 10 dB | 83.7 | 0 | 73.9 | 0 |
| apple | kafe 5 dB | 42.4 | 1 | 35.9 | 0 |
| apple | kafe 5 dB + RNNoise | 45.7 | 0 | 39.1 | 0 |
| apple | kafe-2 5 dB (Yelda'sız kalabalık) | 35.9 | 1 | 27.2 | 0 |
| whisper-turbo | sessiz | 87.0 | 0 | 87.0 | 0 |
| whisper-turbo | kafe 10 dB | 57.6 | 1 | 52.2 | 0 |
| whisper-turbo | kafe 5 dB | 32.6 | 2 | 27.2 | 0 |
| whisper-turbo | kafe 5 dB + RNNoise | 26.1 | 1 | 22.8 | 0 |
| whisper-turbo | kafe-2 5 dB (Yelda'sız kalabalık) | 22.8 | 5 | 18.5 | 1 |
| whisper-small | sessiz | 76.1 | 0 | 76.1 | 0 |
| whisper-small | kafe 10 dB | 47.8 | 0 | 46.7 | 0 |
