param([string]$Compiler)

$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    cargo build --locked --release --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'NetSpeed release build failed.' }

    if (!$Compiler) {
        $onPath = Get-Command ISCC.exe -ErrorAction SilentlyContinue
        if ($onPath) { $Compiler = $onPath.Source }
        else {
            $locations = @(
                (Join-Path $PWD 'target\InnoSetup\ISCC.exe'),
                (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
                (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe')
            )
            $Compiler = $locations | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
        }
    }
    if (!$Compiler) { throw 'Install Inno Setup 6 or pass the path to ISCC.exe with -Compiler.' }
    & $Compiler 'installer\NetSpeed.iss'
    if ($LASTEXITCODE -ne 0) { throw 'Installer compilation failed.' }

    Copy-Item -LiteralPath 'target\x86_64-pc-windows-msvc\release\netspeed.exe' -Destination 'dist\NetSpeed.exe'
    Copy-Item -LiteralPath 'THIRD-PARTY-NOTICES.txt' -Destination 'dist\THIRD-PARTY-NOTICES.txt'
}
finally {
    Pop-Location
}
