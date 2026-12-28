#Requires -Version 5.1
# Called by test.ps1 -PrepareSandbox after both packages have been checked.
param(
    [Parameter(Mandatory)][string]$OutputDirectory,
    [Parameter(Mandatory)][string]$Baseline,
    [Parameter(Mandatory)][string]$Package
)
$ErrorActionPreference = 'Stop'
$bundle = (New-Item -ItemType Directory -Path (Join-Path $OutputDirectory 'bundle')).FullName
$dist = (New-Item -ItemType Directory -Path (Join-Path $bundle 'dist')).FullName
$tests = (New-Item -ItemType Directory -Path (Join-Path $bundle 'installer')).FullName
Copy-Item -LiteralPath $Package, 'dist/dualzone-garage.exe', 'dist/SHA256SUMS.txt' -Destination $dist
Copy-Item -LiteralPath "$PSScriptRoot/test.ps1" -Destination $tests
Copy-Item -LiteralPath $Baseline -Destination "$bundle/baseline.msi"

# Never map the source tree, user profile or writable output folders into the guest.
[xml]$config = @"
<Configuration>
  <Networking>Disable</Networking>
  <AudioInput>Disable</AudioInput>
  <ClipboardRedirection>Disable</ClipboardRedirection>
  <MappedFolders>
    <MappedFolder>
      <HostFolder>PACKAGE_DIRECTORY</HostFolder>
      <SandboxFolder>C:\GarageBundle</SandboxFolder>
      <ReadOnly>true</ReadOnly>
    </MappedFolder>
  </MappedFolders>
  <LogonCommand>
    <Command>powershell.exe -NoLogo -NoProfile -NoExit -ExecutionPolicy RemoteSigned -File C:\GarageBundle\installer\test.ps1 -PreviousMsi C:\GarageBundle\baseline.msi -Launch</Command>
  </LogonCommand>
</Configuration>
"@
$config.Configuration.MappedFolders.MappedFolder.HostFolder = $bundle
$path = Join-Path $OutputDirectory 'DualZoneGarage.wsb'
$config.Save($path)
Write-Output $path
