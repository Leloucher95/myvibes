# Builds a signed Myvibes installer and the latest.json the in-app updater reads.
#   powershell -File scripts\release.ps1                 # build + latest.json only
#   powershell -File scripts\release.ps1 -Publish        # also creates the GitHub release v<version>
# The private key never enters the repo: it is read from $env:USERPROFILE\.tauri\myvibes.key
# (override with -KeyPath), or taken from TAURI_SIGNING_PRIVATE_KEY when already set (GitHub Actions,
# .github/workflows/release.yml). If the key has a password, set TAURI_SIGNING_PRIVATE_KEY_PASSWORD first.
param(
  [string]$KeyPath = "$env:USERPROFILE\.tauri\myvibes.key",
  [string]$Notes = "",
  [switch]$Publish
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not $env:TAURI_SIGNING_PRIVATE_KEY) {
  if (-not (Test-Path $KeyPath)) { throw "Clé de signature introuvable : $KeyPath (voir CLAUDE.md, « Mises à jour signées »)." }
  $env:TAURI_SIGNING_PRIVATE_KEY = Get-Content $KeyPath -Raw
}
if (-not $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD) { $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "" }

$conf = Get-Content "src-tauri\tauri.conf.json" -Raw | ConvertFrom-Json
$version = $conf.version
pnpm tauri build
if ($LASTEXITCODE -ne 0) { throw "Échec de la compilation." }

$nsis = "src-tauri\target\release\bundle\nsis"
$setup = "Myvibes_${version}_x64-setup.exe"
$sig = Get-Content "$nsis\$setup.sig" -Raw
$repo = "Leloucher95/myvibes"
$manifest = [ordered]@{
  version   = $version
  notes     = $Notes
  pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
  platforms = [ordered]@{
    "windows-x86_64" = [ordered]@{ signature = $sig.Trim(); url = "https://github.com/$repo/releases/download/v$version/$setup" }
  }
}
# No BOM: the updater parses this file as strict JSON.
[IO.File]::WriteAllText((Join-Path $root "$nsis\latest.json"), ($manifest | ConvertTo-Json -Depth 5), (New-Object Text.UTF8Encoding $false))
Write-Host "Prêt : $nsis\$setup et $nsis\latest.json"

if ($Publish) {
  gh release create "v$version" "$nsis\$setup" "$nsis\$setup.sig" "$nsis\latest.json" --repo $repo --title "Myvibes $version" --notes ($(if ($Notes) { $Notes } else { "Myvibes $version" }))
}
