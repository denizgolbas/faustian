| check | result | detail |
|---|---|---|
| hub up (v2 remote/hub.js, named pipe) | PASS | READY \\.\pipe\faustian-hub-runneradmin-d45c988d |
| CLI-0.1 parity with v2 cli/faustian.js (status, chats, --json against schema.json) over the pipe | PASS | 42 passed, 0 failed |
| CLI-0.3 the Rust client replays its subset of the v2 corpus (fake hub on a named pipe) | PASS | {"cases":16,"checked":16,"failed":0,"docs":8,"docFailed":0,"noSchema":0} |
