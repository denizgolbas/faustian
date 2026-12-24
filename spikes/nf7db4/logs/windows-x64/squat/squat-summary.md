| check | result | detail |
|---|---|---|
| the squatter (another user) holds the hub pipe name | PASS | squatter up as sqt listening  |
| CLI-0.5 the client refuses the squatted pipe: exit 5, wrong-owner | PASS | exit 5; {"v":1,"ok":false,"error":{"code":"wrong-owner","message":"not connecting: the pipe's server is not ours (server pid 2044 runs as S-1-5-21-1326781838-1725453237-3268527573-1003, we run as S-1-5-21-1326781838-1725453237-3268527573-500)","exit":5}} |
| CLI-0.5 and sent nothing: the squatter saw no bytes | PASS | squatter up as sqt listening connection  |
| control: with the owner check off, the same client hands its hello to the squatter | PASS | squatter up as sqt listening connection connection connection received 82 bytes: "{\"t\":\"hello\",\"role\":\"client\",\"client\":{\"name\":\"faustian-cli\",\"version\":\"0.1.79\"}}\n"  |
