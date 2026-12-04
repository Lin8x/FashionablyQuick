# FashionablyQuick installer for Windows: downloads a release for this user only, checks it
# against the signed SHA256SUMS, and installs it. Running it again updates in place.
#
#   irm https://github.com/Lin8x/FashionablyQuick/releases/latest/download/install.ps1 -OutFile install.ps1
#   .\install.ps1                    # newest stable release
#   .\install.ps1 -Version 0.2.1     # a specific release
#   .\install.ps1 -Uninstall         # remove it (your closet stays unless you add -Purge)
#
# Runs the official per-user installer silently (to %LOCALAPPDATA%\FashionablyQuick, with a Start
# menu entry and an entry in Settings → Apps). Nothing needs administrator rights. Downloads are verified with GnuPG (gpg.exe, from
# Gpg4win or Git for Windows) against the FashionablyQuick release key (fingerprint below) and
# with SHA-256; if either check fails, nothing is installed.
[CmdletBinding()]
param(
  [string]$Version = "",
  [switch]$Uninstall,
  [switch]$Purge
)
$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$Repo = "Lin8x/FashionablyQuick"
$AppId = "io.github.lin8x.fashionablyquick"
# The release key's fingerprint. It's published with the first release (0.2.0); until then this
# script refuses to install, because it can't verify anything.
$ReleaseFingerprint = ""

$Dest = Join-Path $env:LOCALAPPDATA "FashionablyQuick"

function Remove-App {
  Get-Process fashionablyquick -ErrorAction SilentlyContinue | Stop-Process -Force
  $uninstaller = Join-Path $Dest "uninstall.exe"
  if (Test-Path $uninstaller) {
    Start-Process -Wait $uninstaller -ArgumentList "/S"
  } else {
    Write-Host "FashionablyQuick isn't installed for this user."
  }
  if ($Purge) {
    Remove-Item -Recurse -Force (Join-Path $env:APPDATA $AppId) -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force (Join-Path $env:LOCALAPPDATA $AppId) -ErrorAction SilentlyContinue
    Write-Host "FashionablyQuick and its data on this computer were removed. Its key stays in Credential Manager until you delete it there."
  } else {
    Write-Host "FashionablyQuick was removed. Your closet is still on this computer (add -Purge to delete it)."
  }
}

if ($Uninstall) { Remove-App; exit 0 }

if (-not $ReleaseFingerprint) {
  throw "This script doesn't have the release key's fingerprint yet (it's published with the first release). Download from https://github.com/$Repo/releases and verify by hand."
}
$gpg = Get-Command gpg -ErrorAction SilentlyContinue
if (-not $gpg) {
  $git = "C:\Program Files\Git\usr\bin\gpg.exe"
  if (Test-Path $git) { $gpg = Get-Item $git } else { throw "This needs GnuPG (install Gpg4win or Git for Windows)." }
}

if (-not $Version) {
  $Version = (Invoke-RestMethod "https://api.github.com/repos/$Repo/releases/latest").tag_name.TrimStart("v")
}
$arch = if ($env:PROCESSOR_ARCHITECTURE -eq "ARM64") { "arm64" } else { "x64" }
$asset = "FashionablyQuick-Windows-$arch-setup.exe"
$base = "https://github.com/$Repo/releases/download/v$Version"

$tmp = Join-Path ([IO.Path]::GetTempPath()) ("fq-" + [Guid]::NewGuid())
New-Item -ItemType Directory $tmp | Out-Null
try {
  Write-Host "Downloading FashionablyQuick $Version..."
  foreach ($f in @("SHA256SUMS", "SHA256SUMS.asc", "release-key.asc", $asset)) {
    Invoke-WebRequest -UseBasicParsing "$base/$f" -OutFile (Join-Path $tmp $f)
  }
  # Verify: the key must be the one whose fingerprint is in this script, it must have signed
  # SHA256SUMS, and the download must match its line there.
  $env:GNUPGHOME = Join-Path $tmp "gnupg"
  New-Item -ItemType Directory $env:GNUPGHOME | Out-Null
  & $gpg --batch --quiet --import (Join-Path $tmp "release-key.asc") 2>$null
  $fprs = & $gpg --batch --with-colons --fingerprint 2>$null | Where-Object { $_ -like "fpr:*" } | ForEach-Object { $_.Split(":")[9] }
  if ($fprs -notcontains $ReleaseFingerprint) { throw "The downloaded release key isn't the FashionablyQuick key ($ReleaseFingerprint). Nothing was installed." }
  $status = & $gpg --batch --status-fd 1 --verify (Join-Path $tmp "SHA256SUMS.asc") (Join-Path $tmp "SHA256SUMS") 2>$null
  if (-not ($status | Where-Object { $_ -match "^\[GNUPG:\] VALIDSIG " -and $_ -match $ReleaseFingerprint })) {
    throw "SHA256SUMS isn't signed by the release key. Nothing was installed."
  }
  $want = (Get-Content (Join-Path $tmp "SHA256SUMS") | Where-Object { ($_ -split "\s+")[1].TrimStart("*") -eq $asset } | ForEach-Object { ($_ -split "\s+")[0] })
  if (-not $want) { throw "$asset isn't in the signed checksums." }
  $got = (Get-FileHash -Algorithm SHA256 (Join-Path $tmp $asset)).Hash
  if ($got.ToLowerInvariant() -ne $want.ToLowerInvariant()) { throw "$asset doesn't match its signed checksum. Nothing was installed." }
  Write-Host "Verified against the release key $ReleaseFingerprint."

  Get-Process fashionablyquick -ErrorAction SilentlyContinue | Stop-Process -Force
  $p = Start-Process -Wait -PassThru (Join-Path $tmp $asset) -ArgumentList "/S"
  if ($p.ExitCode -ne 0) { throw "The installer stopped with code $($p.ExitCode)." }
  Write-Host "Installed FashionablyQuick $Version. Open it from the Start menu."
} finally {
  Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
