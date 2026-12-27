@echo off
setlocal DisableDelayedExpansion
pushd "%~dp0" || exit /b 1
"bin\windows-x64\cadbereit.exe" setup --workspace WorkspaceReview --auto-dwg --quality --autocad --brief
set "rc=%errorlevel%"
if "%rc%"=="0" echo WorkspaceReview  /  docs\QUALITY.md
popd
if /I not "%~1"=="--quiet" pause
exit /b %rc%
