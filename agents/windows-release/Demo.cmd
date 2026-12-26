@echo off
setlocal DisableDelayedExpansion
pushd "%~dp0" || exit /b 1
set "rc=1"
set "CADBEREIT_LANG=ru"
set "workspace=Workspace"
if /I "%~n0"=="Demo-EN" (
    set "CADBEREIT_LANG=en"
    set "workspace=Workspace-EN"
)
"bin\windows-x64\cadbereit.exe" setup --workspace "%workspace%" --auto-dwg --quality --brief || goto done
cd /d "%workspace%" || goto done
set "out=issue/demo-%RANDOM%-%RANDOM%"
"..\bin\windows-x64\cadbereit.exe" issue examples/workshop.ap --dir "%out%" --auto-dwg --brief
set "rc=%errorlevel%"
if not "%rc%"=="0" goto done
echo.
echo %workspace%/%out%/sheets.pdf
:done
popd
if /I not "%~1"=="--quiet" pause
exit /b %rc%
