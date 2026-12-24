## S9 breakaway checks: x64

- OS: Microsoft Windows Server 2025 Datacenter 10.0.26100
- Package: `Faustian.Preview.Local_0.0.1.0_x64__v294ztbcsr9pr`
- WACK: WARNING

| transport | check | ENABLE: real profile | control (no flag): real profile | pass |
|---|---|---|---|---|
| direct | 1 npm i -g -> real %APPDATA%\npm | True | True | False |
| direct | 2 pip install --user -> real %APPDATA%\Python | True | True | False |
| direct | 3 setx -> real HKCU\Environment | True | True | False |
| direct | 4a gh auth status reads the real sign-in | True |  | True |
| direct | 4b gh config set -> real %APPDATA%\GitHub CLI | True | True | False |
| direct | 5 the shell runs and answers |  |  | True |
| direct | 6 hub starts an exe of the install folder by path |  |  | True |
| direct | probe: own file write -> real %APPDATA% | False | False | False |
| direct | probe: own HKCU write -> real HKCU | False | False | False |
| conpty | 1 npm i -g -> real %APPDATA%\npm | True | True | False |
| conpty | 2 pip install --user -> real %APPDATA%\Python | True | True | False |
| conpty | 3 setx -> real HKCU\Environment | True | True | False |
| conpty | 4a gh auth status reads the real sign-in | True |  | True |
| conpty | 4b gh config set -> real %APPDATA%\GitHub CLI | True | True | False |
| conpty | 5 the shell runs and answers |  |  | True |
| conpty | 6 hub starts an exe of the install folder by path |  |  | True |
| conpty | probe: own file write -> real %APPDATA% | False | False | False |
| conpty | probe: own HKCU write -> real HKCU | False | False | False |

| run | hub has identity | child has identity | grandchild has identity | child file real/private | npm real/private | pip real/private | setx real | gh write real/private |
|---|---|---|---|---|---|---|---|---|
| enable/direct | True | True | True | False/True | True/False | True/False | True | True/False |
| enable/conpty | True | True | True | False/True | True/False | True/False | True | True/False |
| none/direct | True | True | True | False/True | True/False | True/False | True | True/False |
| none/conpty | True | True | True | False/True | True/False | True/False | True | True/False |
| override/conpty | True | True | True | False/True | True/False | True/False | True | True/False |
| disable/conpty | True | True | True | False/True | True/False | True/False | True | True/False |

Check 7 (update while children run): pass=True

```json
{
    "ran":  true,
    "beatsBeforeUpdate":  {
                              "launch":  2,
                              "hub":  2,
                              "pkgimage":  2,
                              "cmd":  2
                          },
    "plainUpdate":  "Deployment failed with HRESULT: 0x80073D02, The package could not be installed because resources it modifies are currently in use.\r",
    "forcedUpdate":  "ok",
    "versionBefore":  "0.0.1.0",
    "versionAfter":  "0.0.2.0",
    "aliveAfterUpdate":  {
                             "launch":  false,
                             "hub":  false,
                             "pkgimage":  false,
                             "cmd":  true
                         },
    "lastPkgimageBeat":  "8 spawn=ok:0",
    "oldInstallDirExists":  false,
    "aliasAfterUpdate":  "s9 0.0.0 package=Faustian.Preview.Local_0.0.2.0_x64__v294ztbcsr9pr"
}
```
