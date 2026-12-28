#Requires -Version 7.0
param([string]$Directory = 'dist')
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    $version = ((cargo metadata --offline --locked --no-deps --format-version 1 | ConvertFrom-Json).packages | Where-Object name -eq 'dualzone-garage').version
    if ($LASTEXITCODE -or !$version) { throw 'Missing version' }
    $exe = 'dualzone-garage.exe'
    $msi = "DualZoneGarage-$version-x64.msi"
    $sums = @(Get-Content -LiteralPath "$Directory/SHA256SUMS.txt")
    if ($sums.Count -ne 2) { throw 'Unexpected checksum list' }
    foreach ($file in $exe, $msi) {
        $digest = (Get-FileHash "$Directory/$file" -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($sums -cnotcontains "$digest  $file") { throw "Checksum mismatch for $file" }
    }
    $info = (Get-Item "$Directory/$exe").VersionInfo
    if ($info.ProductVersion -ne $version -or $info.FileVersion -ne $version -or $info.OriginalFilename -ne $exe) {
        throw 'Incorrect EXE metadata'
    }

    $dumpbin = (Get-Command dumpbin.exe -ErrorAction SilentlyContinue).Source
    if (!$dumpbin) {
        $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio/Installer/vswhere.exe'
        $dumpbin = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -find 'VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe' |
            Sort-Object | Select-Object -Last 1
    }
    if (!$dumpbin) { throw 'MSVC dumpbin.exe is required to verify runtime dependencies' }
    $imports = & $dumpbin /nologo /dependents "$Directory/$exe"
    if ($LASTEXITCODE -or !($imports -match 'kernel32\.dll') -or
        $imports -match '^\s*(vcruntime|msvcp|msvcr\d|concrt|vcomp)\S*\.dll') {
        throw 'Failed to confirm a self-contained MSVC runtime'
    }

    $work = (New-Item -ItemType Directory -Force target/installer).FullName
    $check = (New-Item -ItemType Directory (Join-Path $work ([guid]::NewGuid().ToString('N')))).FullName
    try {
        # Read MSI tables directly. This avoids lossy decompilation of localized dialog events.
        Add-Type -Path target/wix/Microsoft.Deployment.WindowsInstaller.dll
        $db = [Microsoft.Deployment.WindowsInstaller.Database]::new(
            (Resolve-Path "$Directory/$msi").Path, [Microsoft.Deployment.WindowsInstaller.DatabaseOpenMode]::ReadOnly)
        try {
            if ($db.SummaryInfo.Template -ne 'x64;1045' -or
                $db.ExecuteScalar("SELECT Value FROM Property WHERE Property='ProductVersion'") -ne $version -or
                $db.ExecuteScalar("SELECT Value FROM Property WHERE Property='UpgradeCode'") -ne '{36AE9C60-C75E-4001-87C4-728FA31F258E}') {
                throw 'Incorrect MSI metadata'
            }
            $previous = 0
            foreach ($action in 'WixCloseApplications','RequireClosedGarage','InstallValidate','InstallInitialize','RemoveExistingProducts') {
                $sequence = $db.ExecuteScalar("SELECT Sequence FROM InstallExecuteSequence WHERE Action='$action'")
                if ($sequence -le $previous) { throw "Incorrect MSI sequence for $action" }
                $previous = $sequence
            }
            $stream = $db.OpenView("SELECT Data FROM _Streams WHERE Name='cab1.cab'")
            $stream.Execute()
            $record = $stream.Fetch()
            try { $record.GetStream(1, "$check\payload.cab") } finally { $record.Dispose(); $stream.Dispose() }
        } finally { $db.Dispose() }
        & expand.exe "$check\payload.cab" "$check\GarageExe" | Out-Null
        if ($LASTEXITCODE -or (Get-FileHash "$check/GarageExe").Hash -ne (Get-FileHash "$Directory/$exe").Hash) {
            throw 'Different EXE in MSI'
        }
    } finally {
        if ((Split-Path -Parent $check) -eq $work -and (Split-Path -Leaf $check) -match '^[a-f0-9]{32}$') {
            Remove-Item -LiteralPath $check -Recurse -Force
        }
    }
} finally { Pop-Location }
