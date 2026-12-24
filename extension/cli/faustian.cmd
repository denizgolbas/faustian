@echo off
rem The `faustian` command on Windows. Its commands (faustian chats, send, follow...) run the CLI,
rem cli\faustian.js, with the editor's own Node, so nothing needs installing; anything else opens the
rem editor (`faustian .`, `faustian file.txt`), as codium.cmd does. A folder named like a command
rem opens with .\ in front (`faustian .\chats`).
rem
rem The same file is used from two places: the extension's cli\ folder and the app's bin\ folder
rem (which the installer, or "Faustian: Install 'faustian' Command", puts on the PATH).
setlocal
set "VSCODE_DEV="
set "here=%~dp0"
if exist "%here%faustian.js" goto in_extension
set "app=%here%..\resources\app"
set "cli=%app%\extensions\faustian\cli\faustian.js"
goto found
:in_extension
set "app=%here%..\..\.."
set "cli=%here%faustian.js"
:found
set "exe=%app%\..\..\Faustian.exe"

set "first=%~1"
rem cmd splits --machine=desktop at the =, so its first word is --machine.
for %%c in (status chats show follow permissions accounts usage projects send stop chat start close reveal allow reject decide mode model effort auto-approve project items item devices device machines machine jobs job runs run completion help open __complete --help -h --version -v -m --machine) do if /i "%first%"=="%%c" goto cli
goto editor

:cli
rem Not inside an installed Faustian (the extension run from its sources): plain Node.
if not exist "%exe%" goto cli_node
set "FAUSTIAN_EDITOR=%exe%"
set "ELECTRON_RUN_AS_NODE=1"
"%exe%" "%cli%" %*
exit /b %ERRORLEVEL%
:cli_node
where node >nul 2>nul || goto no_app
node "%cli%" %*
exit /b %ERRORLEVEL%

:editor
if not exist "%exe%" goto no_app
set "ELECTRON_RUN_AS_NODE=1"
"%exe%" "%app%\out\cli.js" %*
exit /b %ERRORLEVEL%
:no_app
echo faustian: Faustian's app was not found next to this command 1>&2
exit /b 1
