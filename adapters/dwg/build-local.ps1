# Offline build of this package's optional adapter using a vetted ACadSharp.dll.
# The Roslyn compiler is provided by PowerShell 7.7. No package restore or SDK.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Destination)

$ErrorActionPreference = 'Stop'
if (-not $IsWindows -or [IntPtr]::Size -ne 8) { throw 'Use x64 PowerShell on Windows' }
$target = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Destination)
if (Test-Path -LiteralPath $target) { throw 'Choose a new directory' }
$library = (Resolve-Path -LiteralPath "$PSScriptRoot/../../bin/windows-x64/dwg/ACadSharp.dll").Path
$hash = '096E161485C821FF900653E07FD453C7337DE9C5FB4D2750923545CE76571349'
if ((Get-FileHash -LiteralPath $library -Algorithm SHA256).Hash -ne $hash) { throw 'Unexpected ACadSharp.dll' }
$runtime = Get-ChildItem -LiteralPath "$env:ProgramFiles/dotnet/shared/Microsoft.NETCore.App" -Directory |
    Where-Object { $_.Name -match '^8\.0\.\d+$' } |
    Sort-Object -Property { [version]$_.Name } -Descending | Select-Object -First 1
if (-not $runtime) { throw 'Install or use an existing x64 .NET 8 Runtime' }

$refs = [Collections.Generic.List[Microsoft.CodeAnalysis.MetadataReference]]::new()
foreach ($dll in (Get-ChildItem -LiteralPath $runtime.FullName -Filter '*.dll')) {
    if ($dll.Name -notlike '*.Native.dll' -and $dll.Name -match '^(System\.|netstandard|mscorlib|Microsoft\.CSharp)') {
        $refs.Add([Microsoft.CodeAnalysis.MetadataReference]::CreateFromFile($dll.FullName))
    }
}
$refs.Add([Microsoft.CodeAnalysis.MetadataReference]::CreateFromFile($library))
$syntax = [Microsoft.CodeAnalysis.CSharp.CSharpSyntaxTree]::ParseText([IO.File]::ReadAllText("$PSScriptRoot/Program.cs"))
$options = [Microsoft.CodeAnalysis.CSharp.CSharpCompilationOptions]::new(
    [Microsoft.CodeAnalysis.OutputKind]::ConsoleApplication
).WithOptimizationLevel([Microsoft.CodeAnalysis.OptimizationLevel]::Release).WithDeterministic($true)
$compilation = [Microsoft.CodeAnalysis.CSharp.CSharpCompilation]::Create(
    'CADBereitDwg',[Microsoft.CodeAnalysis.SyntaxTree[]]@($syntax), $refs,$options)
$buffer = [IO.MemoryStream]::new()
try {
    $result = $compilation.Emit($buffer)
    if (-not $result.Success) {
        $result.Diagnostics | Select-Object -First 12 | ForEach-Object ToString
        throw 'C# compilation failed'
    }
    $output = New-Item -ItemType Directory -Path $target
    [IO.File]::WriteAllBytes((Join-Path $output.FullName 'CADBereitDwg.dll'),$buffer.ToArray())
    [IO.File]::WriteAllText((Join-Path $output.FullName 'CADBereitDwg.runtimeconfig.json'),
        '{"runtimeOptions":{"tfm":"net8.0","rollForward":"Major","framework":{"name":"Microsoft.NETCore.App","version":"8.0.0"}}}')
    Copy-Item -LiteralPath $library -Destination $output.FullName
    Get-ChildItem -LiteralPath $output.FullName -File | Select-Object Name, Length
} finally {
    $buffer.Dispose()
}