param(
    [Parameter(Mandatory=$true)][string]$Version,
    [string]$Notes = "Gameplay improvements and bug fixes."
)

$ErrorActionPreference = "Stop"
$tag = if ($Version.StartsWith("v")) { $Version } else { "v$Version" }
$semver = $tag.TrimStart("v")

# 1. Bump version in native/Cargo.toml
$cargoPath = "f:\Hajime\native\Cargo.toml"
$cargoTxt = Get-Content $cargoPath -Raw
$cargoTxt = $cargoTxt -replace 'version\s*=\s*"[^"]+"', "version = `"$semver`""
Set-Content -Path $cargoPath -Value $cargoTxt -NoNewline

# 2. Build release binary
Push-Location "f:\Hajime\native"
cargo build --release
Pop-Location

# 3. Package HajimeNoIppo_Release.zip
$stage = "f:\Hajime\release_stage\HajimeNoIppo"
if (Test-Path "f:\Hajime\release_stage") { Remove-Item "f:\Hajime\release_stage" -Recurse -Force }
New-Item -ItemType Directory -Path $stage -Force | Out-Null
Copy-Item "f:\Hajime\native\target\release\HajimeNoIppo.exe" "$stage\HajimeNoIppo.exe"
Copy-Item "f:\Hajime\assets" "$stage\assets" -Recurse
Copy-Item "f:\Hajime\README.md" "$stage\README.md"

$zipPath = "f:\Hajime\HajimeNoIppo_Release.zip"
if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
Compress-Archive -Path $stage -DestinationPath $zipPath -CompressionLevel Optimal
Remove-Item "f:\Hajime\release_stage" -Recurse -Force

# 4. Commit, tag, and push
Push-Location "f:\Hajime"
git add -A
git commit -m "Release $tag - $Notes"
git tag -f $tag
git push origin main --tags
Pop-Location

if (Get-Command gh -ErrorAction SilentlyContinue) {
    gh release create $tag $zipPath --title "Hajime no Ippo $tag" --notes $Notes
    Write-Host "Published GitHub Release $tag!"
} else {
    Write-Host ""
    Write-Host "Pushed tag $tag! Now upload HajimeNoIppo_Release.zip to:"
    Write-Host "  https://github.com/ulkdome-bit/HajimeNoIppo/releases/new?tag=$tag"
}
