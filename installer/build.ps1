$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    $version = ((cargo metadata --offline --no-deps --format-version 1 | ConvertFrom-Json).packages | Where-Object name -eq 'dualzone-garage').version
    if (!$version) { throw 'Missing package version' }
    $env:CARGO_PROFILE_RELEASE_LTO = 'false'
    $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '16'
    cargo build --release --locked
    if ($LASTEXITCODE) { throw 'Release build failed' }
    if (!(Test-Path target/wix.zip)) {
        Invoke-WebRequest 'https://github.com/wixtoolset/wix3/releases/download/wix3141rtm/wix314-binaries.zip' -OutFile target/wix.zip
    }
    if ((Get-FileHash target/wix.zip).Hash -ne '6AC824E1642D6F7277D0ED7EA09411A508F6116BA6FAE0AA5F2C7DAA2FF43D31') { throw 'Unexpected WiX archive' }
    if (!(Test-Path target/wix/candle.exe)) { Expand-Archive target/wix.zip target/wix }
    & target/wix/candle.exe -nologo "-dProductVersion=$version" -out target/garage.wixobj installer/garage.wxs
    if ($LASTEXITCODE) { throw 'WiX compilation failed' }
    $package = "DualZoneGarage-$version-x64.msi"
    & target/wix/light.exe -nologo -out "target/$package" target/garage.wixobj
    if ($LASTEXITCODE) { throw 'MSI linking failed' }

    New-Item -ItemType Directory -Path dist -Force | Out-Null
    Copy-Item -LiteralPath 'target/release/dualzone-garage.exe' -Destination dist -Force
    Move-Item -LiteralPath "target/$package" -Destination "dist/$package" -Force
} finally { Pop-Location }
