@echo off
setlocal DisableDelayedExpansion
pushd "%~dp0" || exit /b 1
set "NODE_OPTIONS="
set "NODE_PATH="
set "lang=ru"
set "profile="
if /I "%~n0"=="Studio-EN" set "lang=en"
if /I "%~n0"=="Studio-AutoCAD" set "profile=--autocad"
if /I "%~n0"=="Studio-AutoCAD-EN" (
  set "profile=--autocad"
  set "lang=en"
)
set "runtime=%~dp0bin\windows-x64\studio\node.exe"
if not exist "%runtime%" set "runtime=%ProgramFiles%\nodejs\node.exe"
if not exist "%runtime%" goto missing
set "mode=--open"
if /I "%~1"=="--check" set "mode=--check"
if /I "%~1"=="--no-open" set "mode="
"%runtime%" "studio\server.mjs" --lang %lang% %mode% %profile%
set "rc=%errorlevel%"
goto finish
:missing
echo Node.js is missing. Extract the complete Windows x64 package or install Node.js 22+.
echo https://nodejs.org/en/download
set "rc=1"
:finish
popd
if not "%rc%"=="0" if "%~1"=="" pause
exit /b %rc%
