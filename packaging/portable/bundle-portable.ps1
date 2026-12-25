param(
    [string]$TargetDir = "target/release",
    [string]$OutZip = "dist/Parget-Portable.zip"
)

$ErrorActionPreference = "Stop"
$Staging = "dist/staging"
if (Test-Path $Staging) { Remove-Item -Recurse -Force $Staging }
New-Item -ItemType Directory -Force -Path $Staging | Out-Null

Copy-Item "$TargetDir/parget-hub.exe" "$Staging/parget-hub.exe"
Copy-Item "$TargetDir/parget.exe" "$Staging/parget.exe"
Copy-Item "$TargetDir/worker-wallpaper.exe" "$Staging/worker-wallpaper.exe"
Copy-Item "$TargetDir/parget-saver.exe" "$Staging/parget-saver.scr"
Copy-Item -Recurse "locales" "$Staging/locales"
Copy-Item "assets/parget.svg" "$Staging/parget.svg"
Copy-Item "README.md" "$Staging/README.md"

New-Item -ItemType Directory -Force -Path (Split-Path $OutZip) | Out-Null
Compress-Archive -Path "$Staging/*" -DestinationPath $OutZip -Force
Remove-Item -Recurse -Force $Staging
Write-Host "Created portable bundle: $OutZip"
