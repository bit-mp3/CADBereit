# Windows PowerShell 5.1 or PowerShell 7. Run with & in the calling shell.
# -CheckOnly reads package metadata and module locations without importing CAD.
# -Wheelhouse accepts a trusted local folder containing all wheels, including
# transitive dependencies. The normal install uses the Python package index.
[CmdletBinding(DefaultParameterSetName='Install')]
param(
    [string]$Python,
    [Parameter(ParameterSetName='Install')][switch]$Remember,
    [Parameter(ParameterSetName='Check', Mandatory)][switch]$CheckOnly,
    [Parameter(ParameterSetName='Install')][string]$Wheelhouse,
    [Parameter(ParameterSetName='Install')][switch]$Fresh
)
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'Windows x64 is required.' }

$requirements = Join-Path $PSScriptRoot 'requirements.txt'
$pins = @(Get-Content -LiteralPath $requirements | Where-Object { $_ -notmatch '^\s*(#|$)' })
if (-not $pins.Count -or ($pins -notmatch '^[a-z][a-z0-9-]*==[0-9]+(\.[0-9]+)*$')) {
    throw 'Expected a list of exact package versions in requirements.txt.'
}
$key = (Get-FileHash -LiteralPath $requirements -Algorithm SHA256).Hash.Substring(0, 12)
$folder = Join-Path $env:LOCALAPPDATA "CADBereit\cad-$key"
if ($Fresh) { $folder += '-' + [guid]::NewGuid().ToString('N') }
$managed = Join-Path $folder 'Scripts\python.exe'

function Find-CADBereitPython {
    # Query the launcher's installed versions first. Never request a download.
    $launcher = Get-Command -Name py.exe -CommandType Application -ErrorAction SilentlyContinue |
        Select-Object -First 1
    if ($launcher) {
        $available = & $launcher.Source -0p
        foreach ($version in '3.13', '3.12') {
            if ($available -match ('^\s*-(?:V:)?' + [regex]::Escape($version) + '(?:-64)?\s')) {
                $json = & $launcher.Source "-$version" -I -B -c 'import json,sys; print(json.dumps(sys.executable))'
                if ($LASTEXITCODE -eq 0) { return ($json | ConvertFrom-Json) }
            }
        }
    }
    $candidate = Get-Command -Name python.exe -CommandType Application -ErrorAction SilentlyContinue |
        Where-Object { $_.Source -notmatch '\\WindowsApps\\' } | Select-Object -First 1
    if ($candidate) { return $candidate.Source }
    throw 'Install CPython 3.13 x64 or pass -Python with a full path to python.exe.'
}

$create = $false
if ($CheckOnly) {
    if (-not $Python) { $Python = $env:CADBEREIT_PYTHON }
    if (-not $Python -and (Test-Path -LiteralPath $managed -PathType Leaf)) { $Python = $managed }
} elseif (Test-Path -LiteralPath $folder) {
    if (-not (Test-Path -LiteralPath $managed -PathType Leaf)) {
        throw 'Incomplete environment. Use -Fresh to create a separate environment.'
    }
    $Python = $managed
} else {
    $create = $true
}
if (-not $Python) { $Python = Find-CADBereitPython }
$Python = (Get-Item -LiteralPath $Python).FullName
if ((Split-Path -Leaf $Python) -ne 'python.exe' -or -not (Test-Path -LiteralPath $Python -PathType Leaf)) {
    throw 'Pass -Python with a full path to python.exe.'
}

$checkVersion = @'
import sys, sysconfig
if (sys.implementation.name != 'cpython' or sys.version_info[:2] not in ((3, 12), (3, 13))
        or sysconfig.get_platform() != 'win-amd64' or sysconfig.get_config_var('Py_GIL_DISABLED')):
    raise SystemExit('Expected standard CPython 3.12 or 3.13 x64 for Windows.')
print('Python', sys.version.split()[0], 'x64')
'@
& $Python -I -B -X utf8 -c $checkVersion
if ($LASTEXITCODE) { throw 'Choose a compatible interpreter with -Python.' }
if ($create) {
    $source = @('--index-url', 'https://pypi.org/simple')
    if ($Wheelhouse) {
        if (-not (Test-Path -LiteralPath $Wheelhouse -PathType Container)) {
            throw 'The wheelhouse folder does not exist.'
        }
        $source = @('--no-index', '--find-links', (Get-Item -LiteralPath $Wheelhouse).FullName)
    }
    # Never update an existing environment, including the base interpreter.
    New-Item -ItemType Directory -Path $folder | Out-Null
    & $Python -I -B -X utf8 -m venv $folder
    if ($LASTEXITCODE) { throw 'Could not create the environment. Retry with -Fresh.' }
    $Python = $managed
    & $Python -I -B -X utf8 -m pip --isolated --disable-pip-version-check --no-input --no-cache-dir --require-virtualenv install --only-binary=:all: @source @pins
    if ($LASTEXITCODE) { throw 'Wheel installation failed. Retry with -Fresh.' }
    & $Python -I -B -X utf8 -m pip --isolated --disable-pip-version-check check
    if ($LASTEXITCODE) { throw 'Inconsistent dependencies in the new environment.' }
}

$checkPackages = @'
import importlib.metadata as metadata
from importlib.util import find_spec
import sys
modules = {'pillow': ['PIL'], 'pywin32': [
    'pythoncom', 'pywintypes', 'win32com', 'win32con', 'win32gui', 'win32process', 'win32ui']}
errors = []
for pin in sys.argv[2:]:
    package, expected = pin.split('==')
    try:
        found = metadata.version(package)
    except metadata.PackageNotFoundError:
        if package == 'openpyxl' and sys.argv[1] == 'True':
            print('Warning: openpyxl missing. XLSX export unavailable, CSV supported.')
            continue
        found = 'missing'
    if found != expected:
        errors.append(f'{pin} required, found {found}')
    else:
        for module in modules.get(package, [package]):
            if find_spec(module) is None:
                errors.append(f'{package}: missing module {module}')
if errors:
    raise SystemExit('\n'.join(errors))
print('CAD package versions and module locations verified.')
'@
& $Python -I -B -X utf8 -c $checkPackages ($CheckOnly.ToString()) @pins
if ($LASTEXITCODE) { throw 'Package check failed. Run setup.ps1 -Fresh to create a separate environment.' }
if (-not (Test-Path -LiteralPath (Join-Path $env:WINDIR 'Fonts\GOST2304A.ttf') -PathType Leaf)) {
    Write-Warning 'GOST2304A.ttf missing. Install the licensed font for SPDS title blocks.'
}
if (-not $CheckOnly) {
    if ($Remember) {
        $bin = Join-Path $PSScriptRoot '..\..\bin\windows-x64'
        if (-not (Test-Path -LiteralPath (Join-Path $bin 'cadbereit.exe') -PathType Leaf)) {
            throw 'Use -Remember only from the extracted Windows package.'
        }
        $file = [IO.Path]::GetFullPath((Join-Path $bin 'autocad\python.path'))
        if (Test-Path -LiteralPath $file) {
            if ([IO.File]::ReadAllText($file).Trim() -ne $Python) { throw 'Another interpreter is already configured.' }
        } else {
            $bytes = [Text.Encoding]::UTF8.GetBytes($Python)
            $stream = [IO.File]::Open($file, [IO.FileMode]::CreateNew)
            try { $stream.Write($bytes, 0, $bytes.Length) } finally { $stream.Dispose() }
        }
        Write-Output 'Interpreter saved for this local CADBereit installation.'
    }
    $env:CADBEREIT_PYTHON = $Python
    Write-Output 'CADBEREIT_PYTHON set for this process only.'
}
Write-Output 'To select this interpreter in PowerShell, run'
Write-Output ("`$env:CADBEREIT_PYTHON = '" + $Python.Replace("'", "''") + "'")
