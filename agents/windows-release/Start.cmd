@echo off
setlocal DisableDelayedExpansion
pushd "%~dp0" || exit /b 1
set "CADBEREIT_LANG=ru"
set "workspace=Workspace"
set "next=README-RU.md  /  Demo.cmd"
if /I "%~n0"=="Start-EN" (
    set "CADBEREIT_LANG=en"
    set "workspace=Workspace-EN"
    set "next=README-EN.md  /  Demo-EN.cmd"
)
"bin\windows-x64\cadbereit.exe" setup --workspace "%workspace%" --auto-dwg --quality --brief
set "rc=%errorlevel%"
if not "%rc%"=="0" goto done
echo.
echo %next%
:done
popd
if /I not "%~1"=="--quiet" pause
exit /b %rc%
