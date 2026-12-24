| check | result | detail |
|---|---|---|
| the package is installed | PASS | Faustian.CliSpike.Local_0.0.1.0_arm64__v294ztbcsr9pr |
| the alias file exists in WindowsApps | PASS | C:\Users\runneradmin\AppData\Local\Microsoft\WindowsApps\faustian.exe |
| CLI-0.4 the alias starts the Rust exe: faustian --version | PASS | exit 0, printed '0.1.79' |
| the alias passes arguments and stdout through (--version --json) | PASS | {"v":1,"version":"0.1.79"} |
| the exe started through the alias has a package identity | PASS | package=Faustian.CliSpike.Local_0.0.1.0_arm64__v294ztbcsr9pr exe=C:\Program Files\WindowsApps\Faustian.CliSpike.Local_0.0.1.0_arm64__v294ztbcsr9pr\faustian.exe  |
| CLI-0.4 from inside the package: status --json on the outside hub pipe, owner check passes | PASS | exit 0, {"v":1,"running":true,"protocol":3,"phone":false,"windows":[{"id":"53532dbf","label":"One","chats":3}],"chats":{"total": |
| from inside the package: chats --json (Turkish nicknames survive the pipe) | PASS | exit 0 |
| INFO child the package exe itself, started with std::process::Command: NOT broken away: the write was virtualised into the package | PASS | package identity in child report: True; real=False virtual=True |
| INFO child the package exe itself, started with BREAKAWAY_ENABLE_PROCESS_TREE: NOT broken away: the write was virtualised into the package | PASS | package identity in child report: True; real=False virtual=True |
| INFO child node.exe (outside the package; what the hub is), started with std::process::Command: BROKEN AWAY: the write is visible in the real %APPDATA% | PASS | package identity in child report: False; real=True virtual=False |
| INFO child node.exe, started with BREAKAWAY_ENABLE_PROCESS_TREE: BROKEN AWAY: the write is visible in the real %APPDATA% | PASS | package identity in child report: False; real=True virtual=False |
