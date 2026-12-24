## S9 breakaway checks: x64

- OS: Microsoft Windows Server 2025 Datacenter 10.0.26100
- Package: `Faustian.Preview.Local_0.0.1.0_x64__v294ztbcsr9pr`
- WACK: not run
- Ran as: runnervm8z2it\s9user, administrator: False, integrity: Medium

Fresh runs (npm and Python folders removed first; gh keeps its folder, which holds the sign-in):

| transport | check | ENABLE on the hub: real | no flag (direct): real | control (kept inside): real | pass |
|---|---|---|---|---|---|
| direct | 1 npm i -g -> real %APPDATA%\npm | True | True | False | True |
| direct | 2 pip install --user -> real %APPDATA%\Python | True | True | False | True |
| direct | 3 setx -> real HKCU\Environment | True | True | True | False |
| direct | 4a gh auth status reads the real sign-in | True |  |  | True |
| direct | 4b gh config set -> real %APPDATA%\GitHub CLI | True | True | True | False |
| direct | 5 the shell runs and answers |  |  |  | True |
| direct | 6 hub starts an exe of the install folder by path |  |  |  | True |
| direct | probe: an exe outside the package writes the real %APPDATA% | True | True | False | True |
| direct | probe: an exe outside the package writes the real HKCU | True | True | False | True |
| conpty | 1 npm i -g -> real %APPDATA%\npm | True | True | False | True |
| conpty | 2 pip install --user -> real %APPDATA%\Python | True | True | False | True |
| conpty | 3 setx -> real HKCU\Environment | True | True | True | False |
| conpty | 4a gh auth status reads the real sign-in | True |  |  | True |
| conpty | 4b gh config set -> real %APPDATA%\GitHub CLI | True | True | True | False |
| conpty | 5 the shell runs and answers |  |  |  | True |
| conpty | 6 hub starts an exe of the install folder by path |  |  |  | True |
| conpty | probe: an exe outside the package writes the real %APPDATA% | True | True | False | True |
| conpty | probe: an exe outside the package writes the real HKCU | True | True | False | True |

Tool writes per run (real/private):

| run (hub policy/transport) | npm, Python folders existed | npm | pip | setx real | gh write | failed exits |
|---|---|---|---|---|---|---|
| enabledirect | False, False | True/False | True/False | True | True/False | gh-read=1 |
| enableconpty | True, True | True/False | True/False | True | True/False | gh-read=1 |
| nonedirect | True, True | True/False | True/False | True | True/False | gh-read=1 |
| noneconpty | True, True | True/False | True/False | True | True/False | gh-read=1 |
| disabledirect | True, True | True/False | True/False | True | True/False | gh-read=1 |
| disableconpty | True, True | True/False | True/False | True | True/False | gh-read=1 |
| overrideconpty | True, True | True/False | True/False | True | True/False | gh-read=1 |
| noneattr-inside | True, True | True/False | True/False | True | True/False | gh-read=1 |
| noneattr-disable | True, True | True/False | True/False | True | True/False | gh-read=1 |
| noneattr-override | True, True | True/False | True/False | True | True/False | gh-read=1 |
| enableattr-inside | True, True | True/False | True/False | True | True/False | gh-read=1 |
| enabledirectfresh | False, False | True/False | True/False | True | True/False | gh-read=1 |
| enableconptyfresh | False, False | True/False | True/False | True | True/False | gh-read=1 |
| nonedirectfresh | False, False | True/False | True/False | True | True/False | gh-read=1 |
| noneattr-insidefresh | False, False | False/True | False/True | True | True/False | gh-read=1 |
| disabledirectfresh | False, False | False/True | False/True | True | True/False | gh-read=1 |

Probes: `P` has package identity, `-` none; then the file write and the HKCU write: `R` real profile, `V` virtualized.

| probe | enabledirect | enableconpty | nonedirect | noneconpty | disabledirect | disableconpty | overrideconpty | noneattr-inside | noneattr-disable | noneattr-override | enableattr-inside | enabledirectfresh | enableconptyfresh | nonedirectfresh | noneattr-insidefresh | disabledirectfresh |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| launch | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V |
| hub | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V |
| pkg | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V |
| grand-pkg | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V |
| out | - R R | - R R | - R R | - R R | P V V | P V V | - R R | P V V | P V V | - R R | P V V | - R R | - R R | - R R | P V V | P V V |
| grand-out | - R R | - R R | - R R | - R R | P V V | P V V | - R R | P V V | P V V | - R R | P V V | - R R | - R R | - R R | P V V | P V V |
| cmdout | - R R | - R R | - R R | - R R | P V V | P V V | - R R | P V V | P V V | - R R | P V V | - R R | - R R | - R R | P V V | P V V |
| grand-cmdout | - R R | - R R | - R R | - R R | P V V | P V V | - R R | P V V | P V V | - R R | P V V | - R R | - R R | - R R | P V V | P V V |
| out-enable | - R R | - R R | - R R | - R R | - R R | - R R | - R R | - R R | - R R | - R R | - R R | - R R | - R R | - R R | - R R | - R R |
| grand-out-enable | - R R | - R R | - R R | - R R | - R R | - R R | - R R | - R R | - R R | - R R | - R R | - R R | - R R | - R R | - R R | - R R |
| out-disable | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V |
| grand-out-disable | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V |
| out-override | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V |
| grand-out-override | - R R | - R R | - R R | - R R | P V V | P V V | - R R | - R R | - R R | - R R | - R R | - R R | - R R | - R R | - R R | P V V |
| out-inside | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V |
| grand-out-inside | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V | P V V |

Invoke-CommandInDesktopPackage with the exe outside the package: icdp = `P V V`, grand-icdp = `- R R`, icdp-prevent = `P V V`, grand-icdp-prevent = `P V V`

Check 7 (update while children run): pass=True

```json
{
    "ran":  true,
    "beatsBeforeUpdate":  {
                              "launch":  3,
                              "hub":  2,
                              "pkgimage":  2,
                              "outimage":  2,
                              "cmd":  2,
                              "ptycmd":  2,
                              "outptycmd":  2
                          },
    "plainUpdate":  "ok",
    "forcedUpdate":  null,
    "versionBefore":  "0.0.1.0",
    "versionAfter":  "0.0.2.0",
    "aliveAfterUpdate":  {
                             "launch":  true,
                             "hub":  true,
                             "pkgimage":  true,
                             "outimage":  true,
                             "cmd":  true,
                             "ptycmd":  true,
                             "outptycmd":  true
                         },
    "lastPkgimageBeat":  "38 spawn=err:3",
    "lastOutimageBeat":  "38 spawn=ok:0",
    "oldInstallDirExists":  false,
    "aliasAfterUpdate":  "error: Program \u0027faustian-s9.exe\u0027 failed to run: The process cannot access the file because it is being used by another processAt C:\\s9user\\checks.ps1:212 char:25\r\n+     try { $aliasAfter = \u0026 $alias version 2\u003e\u00261; if ($LASTEXITCODE -eq  ...\r\n+                         ~~~~~~~~~~~~~~~~~~~~~."
}
```
