param(
  [string]$RepoName = "quotatray",
  [string]$Tag = "v1.1.0",
  [ValidateSet("public", "private")]
  [string]$Visibility = "public",
  [switch]$DryRun
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $RepoRoot

$Version = $Tag.TrimStart("v")
$Description = "Frosted-glass local AI quota & Coding Plan monitor for Windows & macOS (MIT) - Antigravity, ChatGPT/Dots, Grok, Muse, Volcengine, Bailian, Claude, Codex, Trae, Qoder, Cursor. Bug feedback: 342175320@qq.com"
$Topics = @(
  "ai",
  "quota-monitor",
  "windows",
  "tauri",
  "rust",
  "claude-code",
  "codex",
  "cursor",
  "trae",
  "antigravity",
  "coding-plan",
  "system-tray"
)

$NotesFile = Join-Path $RepoRoot "docs\RELEASE_NOTES_$Tag.md"
$BundleDir = Join-Path $RepoRoot "src-tauri\target\release\bundle"
$NsisExe   = Join-Path $BundleDir "nsis\QuotaTray_${Version}_x64-setup.exe"
$MsiPkg    = Join-Path $BundleDir "msi\QuotaTray_${Version}_x64_en-US.msi"
$PortZip   = Join-Path $BundleDir "portable\QuotaTray_${Version}_x64_portable.zip"
$ShaFile   = Join-Path $BundleDir "SHA256SUMS.txt"

Write-Host "==> [1/6] Verifying local release bundles & generating SHA256SUMS.txt..." -ForegroundColor Cyan
foreach ($f in @($NotesFile, $NsisExe, $MsiPkg, $PortZip)) {
  if (-not (Test-Path $f)) {
    throw "Required release file missing: $f"
  }
}

$hashLines = foreach ($asset in @($NsisExe, $MsiPkg, $PortZip)) {
  $item = Get-Item $asset
  $hash = (Get-FileHash -Path $item.FullName -Algorithm SHA256).Hash.ToLower()
  "$hash  $($item.Name)"
}
[System.IO.File]::WriteAllLines($ShaFile, $hashLines, (New-Object System.Text.UTF8Encoding($false)))
Write-Host "Generated checksums at: $ShaFile"
$hashLines | ForEach-Object { Write-Host "  $_" }

$ghCmd = Get-Command gh -ErrorAction SilentlyContinue
if (-not $ghCmd) {
  throw "GitHub CLI (gh) is not installed or not in PATH. Install from https://cli.github.com/"
}

if ($DryRun) {
  Write-Host "`n==> [DryRun] Pre-flight check PASSED. Ready to execute:" -ForegroundColor Green
  Write-Host "  Repo Name  : $RepoName ($Visibility)"
  Write-Host "  Tag        : $Tag"
  Write-Host "  Notes File : $NotesFile"
  Write-Host "  Assets     :"
  Write-Host "    - $NsisExe"
  Write-Host "    - $MsiPkg"
  Write-Host "    - $PortZip"
  Write-Host "    - $ShaFile"
  Write-Host "  Topics     : $($Topics -join ', ')"
  exit 0
}

Write-Host "`n==> [2/6] Checking GitHub CLI authentication..." -ForegroundColor Cyan
$prevEap = $ErrorActionPreference
$ErrorActionPreference = "Continue"
gh auth status 1>$null 2>$null
$authCode = $LASTEXITCODE
$ErrorActionPreference = $prevEap

if ($authCode -ne 0) {
  Write-Host "Not signed into GitHub CLI yet. Launching browser sign-in..." -ForegroundColor Yellow
  gh auth login --hostname github.com --git-protocol https --web
  if ($LASTEXITCODE -ne 0) {
    throw "GitHub login was cancelled or failed."
  }
}

$Owner = (gh api user --jq .login).Trim()
if (-not $Owner) {
  throw "Could not resolve authenticated GitHub username."
}
$FullRepo = "$Owner/$RepoName"
Write-Host "Authenticated as GitHub user: $Owner (target repo: $FullRepo)" -ForegroundColor Green

Write-Host "`n==> [3/6] Creating or linking GitHub repository $FullRepo..." -ForegroundColor Cyan
$prevEap = $ErrorActionPreference
$ErrorActionPreference = "Continue"
gh repo view $FullRepo 1>$null 2>$null
$repoExists = ($LASTEXITCODE -eq 0)
$originUrl = git remote get-url origin 2>$null
$hasOrigin = ($LASTEXITCODE -eq 0 -and -not [string]::IsNullOrWhiteSpace($originUrl))
$ErrorActionPreference = $prevEap

if (-not $repoExists) {
  if ($hasOrigin) {
    git remote remove origin
  }
  gh repo create $FullRepo "--$Visibility" --source $RepoRoot --remote origin --description $Description
  if ($LASTEXITCODE -ne 0) {
    throw "Failed to create GitHub repository $FullRepo"
  }
} elseif (-not $hasOrigin) {
  git remote add origin "https://github.com/$FullRepo.git"
}

Write-Host "`n==> [4/6] Configuring repository description & 12 SEO topics..." -ForegroundColor Cyan
$topicArgs = @("repo", "edit", $FullRepo, "--description", $Description)
foreach ($t in $Topics) {
  $topicArgs += @("--add-topic", $t)
}
& gh @topicArgs
if ($LASTEXITCODE -ne 0) {
  Write-Warning "Could not update all repository topics; continuing..."
}

Write-Host "`n==> [5/6] Pushing main branch & tag $Tag..." -ForegroundColor Cyan
$existingTag = git tag -l $Tag
if (-not $existingTag) {
  git tag -a $Tag -m "QuotaTray $Tag"
}
git push -u origin main
if ($LASTEXITCODE -ne 0) { throw "git push main failed." }
git push origin $Tag
if ($LASTEXITCODE -ne 0) { throw "git push tag $Tag failed." }

Write-Host "`n==> [6/6] Publishing GitHub Release $Tag with Windows bundles & SHA256SUMS..." -ForegroundColor Cyan
$prevEap = $ErrorActionPreference
$ErrorActionPreference = "Continue"
gh release view $Tag --repo $FullRepo 1>$null 2>$null
$relExists = ($LASTEXITCODE -eq 0)
$ErrorActionPreference = $prevEap

if ($relExists) {
  gh release upload $Tag $NsisExe $MsiPkg $PortZip $ShaFile --clobber --repo $FullRepo
  gh release edit $Tag --title "QuotaTray $Tag" --notes-file $NotesFile --repo $FullRepo
} else {
  gh release create $Tag $NsisExe $MsiPkg $PortZip $ShaFile `
    --repo $FullRepo `
    --title "QuotaTray $Tag" `
    --notes-file $NotesFile `
    --latest
}
if ($LASTEXITCODE -ne 0) {
  throw "Failed to publish GitHub Release $Tag"
}

Write-Host "`n============================================================" -ForegroundColor Green
Write-Host "QuotaTray $Tag is LIVE on GitHub!" -ForegroundColor Green
Write-Host "Repository : https://github.com/$FullRepo"
Write-Host "Release    : https://github.com/$FullRepo/releases/tag/$Tag"
Write-Host "Final Tip  : Upload docs\social-preview.png in Settings -> General -> Social preview"
Write-Host "============================================================" -ForegroundColor Green
