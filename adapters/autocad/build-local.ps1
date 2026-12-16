# Offline build via the compiler included with PowerShell 7.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Destination)
$ErrorActionPreference = 'Stop'
if (-not $IsWindows -or [IntPtr]::Size -ne 8) { throw 'Windows x64 required' }
$dir = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Destination)
if (Test-Path -LiteralPath $dir) { throw 'Choose a new build folder' }
$core = Get-ChildItem -LiteralPath "$env:ProgramFiles/dotnet/shared/Microsoft.NETCore.App" -Directory |
    Where-Object { $_.Name -match '^8\.0\.\d+$' } |
    Sort-Object -Property { [version]$_.Name } -Descending | Select-Object -First 1
if (-not $core) { throw '.NET 8 x64 Runtime required' }
$refs = [Collections.Generic.List[Microsoft.CodeAnalysis.MetadataReference]]::new()
foreach ($lib in (Get-ChildItem -LiteralPath $core.FullName -Filter '*.dll')) {
    if ($lib.Name -notlike '*.Native.dll' -and $lib.Name -match '^(System\.|netstandard|mscorlib|Microsoft\.CSharp)') {
        $refs.Add([Microsoft.CodeAnalysis.MetadataReference]::CreateFromFile($lib.FullName))
    }
}
$trees = foreach ($source in 'Program.cs','Drawing.cs','Edits.cs') {
    [Microsoft.CodeAnalysis.CSharp.CSharpSyntaxTree]::ParseText([IO.File]::ReadAllText("$PSScriptRoot/$source"),$null,$source)
}
$options = [Microsoft.CodeAnalysis.CSharp.CSharpCompilationOptions]::new(
    [Microsoft.CodeAnalysis.OutputKind]::ConsoleApplication
).WithOptimizationLevel([Microsoft.CodeAnalysis.OptimizationLevel]::Release).WithDeterministic($true)
$build = [Microsoft.CodeAnalysis.CSharp.CSharpCompilation]::Create(
    'CADBereitAcad',[Microsoft.CodeAnalysis.SyntaxTree[]]$trees, $refs,$options)
$buffer = [IO.MemoryStream]::new()
try {
    $result = $build.Emit($buffer)
    if (-not $result.Success) {
        $result.Diagnostics | Select-Object -First 15 | ForEach-Object ToString
        throw 'C# compilation failed'
    }
    $output = New-Item -ItemType Directory -Path $dir
    [IO.File]::WriteAllBytes((Join-Path $output.FullName 'CADBereitAcad.dll'),$buffer.ToArray())
    [IO.File]::WriteAllText((Join-Path $output.FullName 'CADBereitAcad.runtimeconfig.json'),
        '{"runtimeOptions":{"tfm":"net8.0","rollForward":"Major","framework":{"name":"Microsoft.NETCore.App","version":"8.0.0"}}}')
    Get-ChildItem -LiteralPath $output.FullName -File | Select-Object Name, Length
} finally {
    $buffer.Dispose()
}
