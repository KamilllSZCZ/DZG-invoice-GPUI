#Requires -Version 7.0
param([string]$SigningThumbprint, [string]$TimestampUrl)
$ErrorActionPreference = 'Stop'

function Protect-GarageArtifact([string]$File) {
    if (!$SigningThumbprint) { return }
    if ($SigningThumbprint -notmatch '^[A-Fa-f0-9]{40}$' -or $TimestampUrl -notmatch '^https://') {
        throw 'Specify a code signing certificate thumbprint and an HTTPS RFC 3161 timestamp URL.'
    }
    & signtool.exe sign /sha1 $SigningThumbprint /fd SHA256 /tr $TimestampUrl /td SHA256 $File
    if ($LASTEXITCODE) { throw "Signing failed for $File" }
    & signtool.exe verify /pa $File
    if ($LASTEXITCODE) { throw "Signature verification failed for $File" }
}

Push-Location (Split-Path -Parent $PSScriptRoot)
$originalFlags = $env:RUSTFLAGS
$originalPath = $env:PATH
$originalRc = $env:RC
$originalLto = $env:CARGO_PROFILE_RELEASE_LTO
$originalUnits = $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS
try {
    if (!$env:RC -and !(Get-Command rc.exe -ErrorAction SilentlyContinue)) {
        $sdk = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits/10/bin/*/x64/rc.exe'
        $resourceCompiler = Get-ChildItem -Path $sdk -File | Sort-Object FullName | Select-Object -Last 1
        if (!$resourceCompiler) { throw 'Windows SDK resource compiler (rc.exe) is required' }
        $env:RC = $resourceCompiler.FullName
        $env:PATH = "$($resourceCompiler.DirectoryName);$env:PATH"
    }
    $version = ((cargo metadata --offline --locked --no-deps --format-version 1 | ConvertFrom-Json).packages | Where-Object name -eq 'dualzone-garage').version
    if ($LASTEXITCODE -or $version -notmatch '^\d+\.\d+\.\d+$') { throw 'Invalid package version' }
    $target = 'x86_64-pc-windows-msvc'
    $env:CARGO_PROFILE_RELEASE_LTO = 'false'
    $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '16'
    $env:RUSTFLAGS = "$originalFlags -C target-feature=+crt-static".Trim()
    cargo build --target $target --target-dir target --release --locked --bin dualzone-garage
    if ($LASTEXITCODE) { throw 'Release build failed' }

    $work = (New-Item -ItemType Directory -Path target/installer -Force).FullName
    $exe = 'dualzone-garage.exe'
    $package = "DualZoneGarage-$version-x64.msi"
    Copy-Item -LiteralPath "target/$target/release/$exe" -Destination $work -Force
    $info = (Get-Item "$work/$exe").VersionInfo
    if ($info.ProductVersion -ne $version -or $info.FileVersion -ne $version -or $info.ProductName -ne 'Dual Zone Garage') {
        throw 'Windows version resource does not match Cargo.toml'
    }
    Protect-GarageArtifact "$work/$exe"
    & "$PSScriptRoot/branding.ps1" -Destination $work

    if (!(Test-Path target/wix.zip)) {
        Invoke-WebRequest 'https://github.com/wixtoolset/wix3/releases/download/wix3141rtm/wix314-binaries.zip' -OutFile target/wix.zip
    }
    if ((Get-FileHash target/wix.zip -Algorithm SHA256).Hash -ne '6AC824E1642D6F7277D0ED7EA09411A508F6116BA6FAE0AA5F2C7DAA2FF43D31') { throw 'Unexpected WiX archive' }
    Expand-Archive -LiteralPath target/wix.zip -DestinationPath target/wix -Force
    & target/wix/candle.exe -nologo -ext WixUtilExtension "-dProductVersion=$version" -out 'target\installer\' installer/garage.wxs installer/interface.wxs
    if ($LASTEXITCODE) { throw 'WiX compilation failed' }
    & target/wix/light.exe -nologo -cultures:pl-pl -loc installer/pl-pl.wxl -ext WixUIExtension -ext WixUtilExtension -out "$work/$package" "$work/garage.wixobj" "$work/interface.wixobj"
    if ($LASTEXITCODE) { throw 'MSI linking failed' }
    Protect-GarageArtifact "$work/$package"

    $sums = foreach ($file in $exe, $package) {
        $hash = (Get-FileHash -LiteralPath "$work/$file" -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $file"
    }
    Set-Content -LiteralPath "$work/SHA256SUMS.txt" -Value $sums -Encoding ascii
    & "$PSScriptRoot/verify.ps1" -Directory $work
    New-Item -ItemType Directory -Path dist -Force | Out-Null
    foreach ($file in $exe, $package, 'SHA256SUMS.txt') {
        Copy-Item -LiteralPath "$work/$file" -Destination dist -Force
    }
    $sums
} finally {
    $env:RC = $originalRc
    $env:PATH = $originalPath
    $env:RUSTFLAGS = $originalFlags
    $env:CARGO_PROFILE_RELEASE_LTO = $originalLto
    $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = $originalUnits
    Pop-Location
}
