#Requires -Version 5.1
# Run only on an empty test account. The hosted runner uses a lower-version MSI fixture.
[CmdletBinding(DefaultParameterSetName = 'Run')]
param(
    [string]$PreviousMsi,
    [Parameter(ParameterSetName = 'Run')][switch]$Launch,
    [Parameter(ParameterSetName = 'Prepare')][switch]$PrepareSandbox
)
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)

function Get-GarageMsiVersion([string]$File) {
    $installer = New-Object -ComObject WindowsInstaller.Installer
    $db = $installer.OpenDatabase($File, 0)
    $info = @{}
    foreach ($name in 'ProductName','ProductVersion','UpgradeCode') {
        $query = $db.OpenView("SELECT Value FROM Property WHERE Property='$name'")
        try {
            [void]$query.Execute()
            $row = $query.Fetch()
            $info[$name] = $row.StringData(1)
        } finally { [void]$query.Close() }
    }
    if ($info.ProductName -ne 'Dual Zone Garage' -or
        $info.UpgradeCode -ne '{36AE9C60-C75E-4001-87C4-728FA31F258E}') {
        throw "Unexpected Windows Installer product in $File"
    }
    return [version]$info.ProductVersion
}

function Invoke-GarageWindow([string]$File, [switch]$CheckRunning) {
    $start = [Diagnostics.ProcessStartInfo]::new($File)
    $start.UseShellExecute = $false
    $start.EnvironmentVariables['APPDATA'] = $env:APPDATA
    $app = [Diagnostics.Process]::Start($start)
    try {
        $deadline = [datetime]::UtcNow.AddSeconds(30)
        do {
            Start-Sleep -Milliseconds 200
            $app.Refresh()
        } until ($app.HasExited -or $app.MainWindowHandle -ne 0 -or [datetime]::UtcNow -gt $deadline)
        if ($app.HasExited -or !$app.MainWindowHandle -or !(Test-Path -LiteralPath $database)) {
            throw "Application start failed for $File"
        }
        if ($CheckRunning) {
            $hash = (Get-FileHash -LiteralPath $installed).Hash
            Invoke-GarageMsi 'running' '/i' $package '' 1603
            if ($app.HasExited -or (Get-FileHash -LiteralPath $installed).Hash -ne $hash -or
                !(Select-String -Path "$run/running.log" -SimpleMatch 'RequireClosedGarage' -Quiet)) {
                throw 'Running instance was not protected'
            }
        }
    } finally {
        $app.Refresh()
        if (!$app.HasExited -and (!$app.CloseMainWindow() -or !$app.WaitForExit(30000))) {
            throw 'Close the application on the test desktop'
        }
    }
    $view = Get-Content -LiteralPath "$profileRoot/view.json" -Raw | ConvertFrom-Json
    if ($app.ExitCode -ne 0 -or !$view.window -or $view.setup -ne 'Welcome') {
        throw "Missing first-run window state after closing $File"
    }
    Write-Output "Application window verified: $File"
}

function Invoke-GarageMsi([string]$Name, [string]$Mode, [string]$Package, [string]$Options = '', [int]$Expected = 0) {
    $log = Join-Path $run "$Name.log"
    $arguments = "$Mode ""$Package"" /qn /norestart $Options /L*v ""$log"""
    $process = Start-Process msiexec.exe -ArgumentList $arguments -WindowStyle Hidden -PassThru -Wait
    if ($process.ExitCode -ne $Expected) {
        throw "$Name failed with exit code $($process.ExitCode), expected $Expected. See $log"
    }
    Write-Output "$Name ($Expected)"
}

function Assert-GarageProfile {
    if (!(Test-Path -LiteralPath $marker) -or (Get-Content -LiteralPath $marker -Raw).Trim() -ne $testId) {
        throw 'Application profile changed unexpectedly'
    }
}

function Assert-GarageInstalled([bool]$WithDesktop) {
    if ((Get-FileHash -LiteralPath $installed).Hash -ne (Get-FileHash dist/dualzone-garage.exe).Hash -or
        (Get-ItemPropertyValue -LiteralPath $registry -Name Version) -ne $version) { throw 'Incorrect installed application' }
    if ((Test-Path -LiteralPath $desktop) -ne $WithDesktop) { throw 'Unexpected desktop shortcut state' }
    $shell = New-Object -ComObject WScript.Shell
    foreach ($link in @($menu, $desktop)) {
        if ($link -eq $desktop -and !$WithDesktop) { continue }
        $shortcut = $shell.CreateShortcut($link)
        if ($shortcut.TargetPath -ne $installed -or !$shortcut.IconLocation) { throw "Invalid shortcut $link" }
    }
    Assert-GarageProfile
}

try {
    # The clean guest needs only Windows PowerShell, Windows Installer and this bundle.
    $portable = (Resolve-Path -LiteralPath 'dist/dualzone-garage.exe').Path
    $version = (Get-Item -LiteralPath $portable).VersionInfo.ProductVersion
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Invalid EXE version' }
    $package = (Resolve-Path "dist/DualZoneGarage-$version-x64.msi").Path
    $sums = @(Get-Content -LiteralPath 'dist/SHA256SUMS.txt')
    foreach ($file in $portable, $package) {
        $digest = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash
        if ($sums.Count -ne 2 -or $sums -notcontains "$digest  $(Split-Path -Leaf $file)") {
            throw "Invalid checksum for $file"
        }
    }
    if ((Get-GarageMsiVersion $package) -ne [version]$version) { throw 'MSI and EXE versions differ' }
    $testId = [guid]::NewGuid().ToString('N')
    $run = if ($PreviousMsi -and !$PrepareSandbox) {
        (New-Item -ItemType Directory -Path (Join-Path $env:TEMP "GarageTest-$testId")).FullName
    } else {
        (New-Item -ItemType Directory -Path "target/installer/test-$testId").FullName
    }
    if (!$PreviousMsi) {
        $PreviousMsi = Join-Path $run 'baseline.msi'
        & target/wix/candle.exe -nologo -ext WixUtilExtension '-dProductVersion=0.0.1' -out "$run/baseline.wixobj" installer/garage.wxs
        if ($LASTEXITCODE) { throw 'Baseline compilation failed' }
        & target/wix/light.exe -nologo -cultures:pl-pl -loc installer/pl-pl.wxl -ext WixUIExtension -ext WixUtilExtension -out $PreviousMsi "$run/baseline.wixobj" target/installer/interface.wixobj
        if ($LASTEXITCODE) { throw 'Baseline linking failed' }
    }
    $PreviousMsi = (Resolve-Path -LiteralPath $PreviousMsi).Path
    if ((Get-GarageMsiVersion $PreviousMsi) -ge [version]$version) {
        throw 'Expected an earlier Dual Zone Garage baseline'
    }
    if ($PrepareSandbox) {
        & "$PSScriptRoot/sandbox.ps1" -OutputDirectory $run -Baseline $PreviousMsi -Package $package
        return
    }
    Write-Output "Windows Installer test logs: $run"
    $application = Join-Path $env:LOCALAPPDATA 'Dual Zone Garage'
    $installed = Join-Path $application 'dualzone-garage.exe'
    $menu = Join-Path ([Environment]::GetFolderPath('Programs')) 'Dual Zone Garage.lnk'
    $desktop = Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'Dual Zone Garage.lnk'
    $registry = 'HKCU:\Software\DualZoneGarage\Desktop'
    $profileRoot = Join-Path $env:APPDATA 'pl.dualzonegarage.invoices'
    $database = Join-Path $profileRoot 'data/app.sqlite'
    $marker = Join-Path $profileRoot 'msi-test.txt'
    foreach ($path in $application, $menu, $desktop, $registry, $profileRoot) {
        if (Test-Path -LiteralPath $path) { throw "Use an empty Windows test account. Already present: $path" }
    }
    if (Get-Process -Name dualzone-garage -ErrorAction SilentlyContinue) { throw 'An application instance is already running' }
    New-Item -ItemType Directory -Path $profileRoot | Out-Null
    Set-Content -LiteralPath $marker -Value $testId
    $activePackage = $null
    try {
        Invoke-GarageMsi 'clean-install' '/i' $package
        $activePackage = $package
        Assert-GarageInstalled $false
        if ($Launch) {
            Invoke-GarageWindow $installed
            $initialHash = (Get-FileHash -LiteralPath $database).Hash
        }
        Invoke-GarageMsi 'clean-uninstall' '/x' $package
        $activePackage = $null
        Assert-GarageProfile
        if ($Launch -and (Get-FileHash -LiteralPath $database).Hash -ne $initialHash) {
            throw 'First uninstall changed the database'
        }

        Invoke-GarageMsi 'baseline' '/i' $PreviousMsi
        $activePackage = $PreviousMsi
        if (!(Test-Path -LiteralPath $installed) -or (Test-Path -LiteralPath $desktop)) { throw 'Unexpected baseline layout' }
        if ($Launch) {
            # Exercise the actual standalone release, independent of the baseline's runtime.
            Invoke-GarageWindow $portable -CheckRunning
            $databaseHash = (Get-FileHash -LiteralPath $database).Hash
        }
        Invoke-GarageMsi 'upgrade' '/i' $package 'DESKTOPSHORTCUT=1'
        $activePackage = $package
        Assert-GarageInstalled $true
        Invoke-GarageMsi 'downgrade' '/i' $PreviousMsi '' 1603
        if (!(Select-String -Path "$run/downgrade.log" -SimpleMatch 'WIX_DOWNGRADE_DETECTED' -Quiet)) {
            throw 'Unrelated failure while testing downgrade protection'
        }
        Assert-GarageInstalled $true
        Invoke-GarageMsi 'uninstall' '/x' $package
        $activePackage = $null
        Assert-GarageProfile
        foreach ($path in $installed, $menu, $desktop) {
            if (Test-Path -LiteralPath $path) { throw "Not removed: $path" }
        }
    } finally {
        if ($activePackage) { Invoke-GarageMsi 'cleanup' '/x' $activePackage }
    }
    Assert-GarageProfile
    if ($Launch -and (Get-FileHash -LiteralPath $database).Hash -ne $databaseHash) {
        throw 'Database changed during installation or removal'
    }
    Remove-Item -LiteralPath $marker
    if (!(Get-ChildItem -LiteralPath $profileRoot -Force)) { Remove-Item -LiteralPath $profileRoot }
    Write-Output 'Windows Installer tests passed'
} finally { Pop-Location }
