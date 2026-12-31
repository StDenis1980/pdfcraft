<#
.SYNOPSIS
  Publish Tinta Office Preview 6: one GitHub release per app, with its Windows and Linux files.

.DESCRIPTION
  Without -Publish it only checks and prints what it would do. It stops before creating anything
  when a file is missing, a checksum differs, a tag exists already or a commit is not on GitHub.
  -Windows   the folder of tinta-build-release.ps1 (MSI, portable zips, SHA256SUMS.txt)
  -Linux     the Linux packages with their SHA256SUMS.txt
  -Commits   a file with one "<repo> <full commit sha>" line per app: the frozen commits
  -Notes     a folder with notes-<repo>.md for each app
  -PreRelease  mark the releases as pre-releases. Off by default (the owner's decision, 31 December 2026):
             Preview 5 offers this version by itself only without the mark. The title still says Preview 6.
  Run it again after a failure: releases that exist with all their files are left alone.
#>
param(
  [string] $Windows = 'C:\dev\tinta-release\preview6',
  [string] $Linux = 'C:\dev\tinta-release\preview6-linux',
  [string] $Commits = 'C:\dev\tinta-release\preview6-commits.txt',
  [string] $Notes = 'C:\dev\tinta-release\preview6-notes',
  [string[]] $Apps = @(),
  [switch] $PreRelease,
  [switch] $Publish
)
$ErrorActionPreference = 'Stop'
$Owner = 'StDenis1980'
$Release = @(
  @{ Repo = 'pdfcraft'; Name = 'Tinta PDF'; Slug = 'tinta-pdf'; Version = '0.24.0' }
  @{ Repo = 'wordcraft'; Name = 'Tinta Texto'; Slug = 'tinta-texto'; Version = '0.22.0' }
  @{ Repo = 'gridcraft'; Name = 'Tinta Calculo'; Slug = 'tinta-calculo'; Version = '0.21.0' }
  @{ Repo = 'deckcraft'; Name = 'Tinta Presenta'; Slug = 'tinta-presenta'; Version = '0.21.0' }
  @{ Repo = 'ibercorreo'; Name = 'Tinta Correo'; Slug = 'tinta-correo'; Version = '0.5.0' }
  @{ Repo = 'tintapartitura'; Name = 'Tinta Partitura'; Slug = 'tinta-partitura'; Version = '0.1.0' }
)
if ($Apps.Count) { $Release = @($Release | Where-Object { $Apps -contains $_.Repo }) }
if (-not $Release.Count) { throw 'No app matches -Apps' }

# gh writes to stderr when a thing does not exist; that is an answer here, not a failure.
function Gh-Try([string[]] $Arguments) {
  $old = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
  try { $out = & gh @Arguments 2>$null; $code = $LASTEXITCODE } finally { $ErrorActionPreference = $old }
  [pscustomobject]@{ Ok = ($code -eq 0); Out = ($out -join "`n") }
}
$problems = New-Object System.Collections.Generic.List[string]

function Read-Sums([string] $Folder) {
  $map = @{}
  $file = Join-Path $Folder 'SHA256SUMS.txt'
  if (-not (Test-Path $file)) { $problems.Add("no $file"); return $map }
  foreach ($line in Get-Content $file) {
    if ($line -match '^([0-9a-fA-F]{64})\s+\*?(.+)$') { $map[$Matches[2].Trim()] = $Matches[1].ToLowerInvariant() }
  }
  $map
}
# The checksums are looked up by each file's full folder name.
if (Test-Path $Windows) { $Windows = (Get-Item $Windows).FullName.TrimEnd('\', '/') }
if (Test-Path $Linux) { $Linux = (Get-Item $Linux).FullName.TrimEnd('\', '/') }
$sums = @{ $Windows = (Read-Sums $Windows); $Linux = (Read-Sums $Linux) }
$shas = @{}
if (Test-Path $Commits) {
  foreach ($line in Get-Content $Commits) { if ($line -match '^\s*(\w+)\s+([0-9a-f]{40})\s*$') { $shas[$Matches[1]] = $Matches[2] } }
} else { $problems.Add("no $Commits") }

$login = Gh-Try @('api', 'user', '--jq', '.login')
if (-not $login.Ok) { $problems.Add('gh is not signed in: gh auth login') }
elseif ($login.Out -ne $Owner) { $problems.Add("gh is signed in as $($login.Out), not $Owner") }

$plan = foreach ($app in $Release) {
  $tag = "v$($app.Version)"
  $prefix = '^' + [regex]::Escape($app.Slug) + '(-cli|-dictionaries-extra)?[-.]'
  $files = @()
  foreach ($folder in $Windows, $Linux) {
    if (-not (Test-Path $folder)) { $problems.Add("no folder $folder"); continue }
    $files += @(Get-ChildItem $folder -File | Where-Object { $_.Name -match $prefix })
  }
  foreach ($want in "$($app.Version).*\.msi$", "$($app.Version).*portable\.zip$", "$($app.Version).*\.AppImage$", "$($app.Version).*\.deb$", "$($app.Version).*\.rpm$", "$($app.Version).*linux.*\.tar\.gz$") {
    if (-not @($files | Where-Object { $_.Name -match $want }).Count) { $problems.Add("$($app.Name): no file like $want") }
  }
  foreach ($f in $files) {
    if ($f.Name -match '-(\d+\.\d+\.\d+)[-.]' -and $Matches[1] -ne $app.Version) { $problems.Add("$($f.Name): another version than $($app.Version)") }
    $want = $sums[$f.DirectoryName][$f.Name]
    if (-not $want) { $problems.Add("$($f.Name): not in SHA256SUMS.txt") }
    elseif ((Get-FileHash $f.FullName -Algorithm SHA256).Hash.ToLowerInvariant() -ne $want) { $problems.Add("$($f.Name): checksum differs") }
  }
  $note = Join-Path $Notes "notes-$($app.Repo).md"
  if (-not (Test-Path $note)) { $problems.Add("no $note") }
  $sha = $shas[$app.Repo]
  if (-not $sha) { $problems.Add("$($app.Repo): no commit in $Commits") }
  elseif (-not (Gh-Try @('api', "repos/$Owner/$($app.Repo)/commits/$sha", '--jq', '.sha')).Ok) { $problems.Add("$($app.Repo): commit $sha is not on GitHub") }

  $there = Gh-Try @('release', 'view', $tag, '--repo', "$Owner/$($app.Repo)", '--json', 'assets,isDraft')
  $state = 'new'
  if ($there.Ok) {
    # Read here and not with --jq: Windows PowerShell 5.1 drops the quotes a jq text needs.
    $release = $there.Out | ConvertFrom-Json
    $have = @($release.assets | ForEach-Object { $_.name })
    $missing = @((@($files.Name) + 'SHA256SUMS.txt') | Where-Object { $have -notcontains $_ })
    $state = if (-not $release.isDraft -and -not $missing.Count) { 'done' } elseif ($release.isDraft) { 'resume' } else { 'other' }
    if ($state -eq 'other') { $problems.Add("$($app.Repo): release $tag exists already without $($missing -join ', ')") }
  } elseif ((Gh-Try @('api', "repos/$Owner/$($app.Repo)/git/ref/tags/$tag")).Ok) { $problems.Add("$($app.Repo): tag $tag exists without a release") }
  [pscustomobject]@{ App = $app; Tag = $tag; Files = $files; Note = $note; Sha = $sha; State = $state }
}

foreach ($p in $plan) {
  Write-Output "$($p.App.Name) $($p.Tag) [$($p.State)] at $($p.Sha)"
  foreach ($f in $p.Files) { Write-Output ('    {0,9:N1} MB  {1}' -f ($f.Length / 1MB), $f.Name) }
}
Write-Output "Mark as pre-release: $([bool] $PreRelease)"
if ($problems.Count) {
  Write-Output ''; Write-Output "$($problems.Count) problem(s), nothing was published:"
  $problems | Select-Object -Unique | ForEach-Object { Write-Output "  - $_" }
  exit 1
}
if (-not $Publish) { Write-Output ''; Write-Output 'Checks passed. Nothing was published. Add -Publish to publish.'; exit 0 }

$work = Join-Path ([IO.Path]::GetTempPath()) "tinta-p6-$PID"
New-Item -ItemType Directory -Force -Path $work | Out-Null
try {
  foreach ($p in $plan | Where-Object { $_.State -ne 'done' }) {
    $repo = "$Owner/$($p.App.Repo)"
    Write-Output "==== $($p.App.Name) $($p.Tag)"
    # This release's own checksum list: only the files it carries.
    $list = Join-Path $work 'SHA256SUMS.txt'
    $lines = $p.Files | Sort-Object Name | ForEach-Object { "$($sums[$_.DirectoryName][$_.Name])  $($_.Name)" }
    [IO.File]::WriteAllText($list, (($lines -join "`n") + "`n"))
    if ($p.State -eq 'new') {
      $create = @('release', 'create', $p.Tag, '--repo', $repo, '--target', $p.Sha, '--title', "$($p.App.Name) $($p.App.Version) (Preview 6)", '--notes-file', $p.Note, '--draft')
      if ($PreRelease) { $create += '--prerelease' }
      & gh @create; if ($LASTEXITCODE) { throw "$($p.App.Repo): gh release create failed" }
    }
    # A draft until every file is up, so nobody sees half a release.
    foreach ($f in @($p.Files.FullName) + $list) {
      & gh release upload $p.Tag $f --repo $repo --clobber; if ($LASTEXITCODE) { throw "$($p.App.Repo): upload of $f failed; run the script again" }
    }
    & gh release edit $p.Tag --repo $repo --draft=false "--prerelease=$(if ($PreRelease) { 'true' } else { 'false' })"
    if ($LASTEXITCODE) { throw "$($p.App.Repo): publishing the draft failed; run the script again" }
  }
} finally { Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue }
# What GitHub now holds against the files here: names, checksums and the tagged commit.
$wrong = New-Object System.Collections.Generic.List[string]
foreach ($p in $plan) {
  $repo = "$Owner/$($p.App.Repo)"
  $got = Gh-Try @('api', "repos/$repo/releases/tags/$($p.Tag)")
  $digest = @{}
  if ($got.Ok) { foreach ($asset in ($got.Out | ConvertFrom-Json).assets) { $digest[$asset.name] = "$($asset.digest)" -replace '^sha256:' } }
  foreach ($f in $p.Files) {
    if ($digest[$f.Name] -ne $sums[$f.DirectoryName][$f.Name]) { $wrong.Add("$($p.App.Repo): $($f.Name) on GitHub differs or is missing") }
  }
  $at = Gh-Try @('api', "repos/$repo/commits/$($p.Tag)", '--jq', '.sha')
  if ($at.Out.Trim() -ne $p.Sha) { $wrong.Add("$($p.App.Repo): tag $($p.Tag) is at $($at.Out), not $($p.Sha)") }
}
if ($wrong.Count) { Write-Output 'PUBLISHED, BUT CHECK:'; $wrong | ForEach-Object { Write-Output "  - $_" }; exit 1 }
Write-Output 'ALL OK'
foreach ($p in $plan) { Write-Output "https://github.com/$Owner/$($p.App.Repo)/releases/tag/$($p.Tag)" }
