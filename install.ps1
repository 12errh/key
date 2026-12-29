$ErrorActionPreference = "Stop"

$Repo = "12errh/key"
$Bin = "key"

$Arch = if ($env:PROCESSOR_ARCHITECTURE -eq "ARM64" -or $env:PROCESSOR_ARCHITEW6432 -eq "ARM64") {
  "aarch64"
} elseif ([Environment]::Is64BitOperatingSystem) {
  "x86_64"
} else {
  throw "unsupported architecture: 32-bit Windows is not supported (supported: x86_64, arm64)"
}

$Target = "$Arch-pc-windows-msvc"
$Asset = "$Bin-$Target.zip"

$Version = if ($env:KEY_VERSION) { $env:KEY_VERSION } else { "latest" }
if ($Version -eq "latest") {
  $Url = "https://github.com/$Repo/releases/latest/download/$Asset"
} else {
  if (-not $Version.StartsWith("v")) { $Version = "v$Version" }
  $Url = "https://github.com/$Repo/releases/download/$Version/$Asset"
}
$SumUrl = "$Url.sha256"

$InstallDir = if ($env:KEY_INSTALL_DIR) { $env:KEY_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA "key\bin" }
$Tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("key-install-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $Tmp | Out-Null

try {
  Write-Host "Installing $Bin ($Target)..."
  Write-Host "Downloading: $Url"
  [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
  $ZipPath = Join-Path $Tmp $Asset
  $SumPath = Join-Path $Tmp "$Asset.sha256"
  Invoke-WebRequest -Uri $Url -OutFile $ZipPath -UseBasicParsing
  Invoke-WebRequest -Uri $SumUrl -OutFile $SumPath -UseBasicParsing

  $Expected = ((Get-Content -Path $SumPath -Raw).Trim() -split '\s+')[0].ToLowerInvariant()
  if ($Expected -notmatch '^[0-9a-f]{64}$') {
    throw "invalid checksum file: $SumUrl"
  }
  $Actual = (Get-FileHash -Path $ZipPath -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($Actual -ne $Expected) {
    throw "checksum mismatch for $Asset (expected $Expected, got $Actual)"
  }
  Write-Host "Checksum verified (SHA-256)"

  Expand-Archive -Path $ZipPath -DestinationPath $Tmp -Force

  New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
  Copy-Item -Force (Join-Path $Tmp "$Bin.exe") (Join-Path $InstallDir "$Bin.exe")

  $UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
  if (-not $UserPath) { $UserPath = "" }
  if ($UserPath -notlike "*$InstallDir*") {
    $NewPath = if ($UserPath.Trim().Length -gt 0) { "$UserPath;$InstallDir" } else { $InstallDir }
    [Environment]::SetEnvironmentVariable("Path", $NewPath, "User")
    $env:Path = "$env:Path;$InstallDir"
    Write-Host "Added to user PATH: $InstallDir"
    Write-Host "Restart your terminal to use 'key' everywhere."
  }

  Write-Host "Installed: $(Join-Path $InstallDir "$Bin.exe")"
  Write-Host "Run: key"
}
finally {
  Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $Tmp
}
