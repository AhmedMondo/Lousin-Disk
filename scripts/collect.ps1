$ErrorActionPreference='Stop'
Set-Location -LiteralPath (Split-Path $PSScriptRoot)
New-Item -ItemType Directory -Path release -Force | Out-Null
Copy-Item -LiteralPath target/release/lousin-disk.exe -Destination release/Lousin-Disk-x64.exe
$installer=Get-ChildItem -Path target/release/bundle/nsis/*x64*setup.exe | Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (!$installer) {throw "Missing NSIS executable"}
Copy-Item -LiteralPath $installer.FullName -Destination release/Lousin-Disk-x64-Setup.exe
Get-FileHash release/*.exe | ForEach-Object { "$($_.Hash)  $(Split-Path $_.Path -Leaf)" } | Set-Content release/SHA256SUMS.txt -Encoding ascii
Get-ChildItem release
