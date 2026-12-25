# Installs rrtisan on Windows from a GitHub release, for this user. The copy in each release installs that release
# (Windows PowerShell 5.1 or PowerShell 7):
#
#   irm https://github.com/kanggu12/rrtisan/releases/download/vX.Y.Z/rrtisan-X.Y.Z-installer.ps1 | iex
#
# Settings, all optional, as environment variables:
#   RRTISAN_VERSION   another release, such as 0.1.0
#   RRTISAN_BIN_DIR   where the program goes, %LOCALAPPDATA%\Programs\rrtisan by default
#   RRTISAN_BASE_URL  another place with the files of the release, such as a mirror
# Only .NET and core commands: a Windows PowerShell that another shell has started may find the modules of PowerShell 7.
& {
  $ErrorActionPreference = 'Stop'
  # An old .NET does not offer by itself what GitHub asks for.
  [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
  $repo = 'kanggu12/rrtisan'
  # Written in by scripts/package.sh. Empty in the repository, where the newest release is installed.
  $release = ''
  $web = New-Object Net.WebClient
  $web.Headers['User-Agent'] = 'installer'
  $version = if ($env:RRTISAN_VERSION) { $env:RRTISAN_VERSION } else { $release }
  if (-not $version) {
    if ($web.DownloadString("https://api.github.com/repos/$repo/releases/latest") -match '"tag_name":\s*"([^"]+)"') { $version = $Matches[1] }
  }
  $version = "$version" -replace '^v', ''
  if ($version -notmatch '^[0-9]') { throw 'rrtisan: no release found' }
  $base = if ($env:RRTISAN_BASE_URL) { $env:RRTISAN_BASE_URL } else { "https://github.com/$repo/releases/download/v$version" }
  $name = "rrtisan-$version-windows-x64"
  $dir = if ($env:RRTISAN_BIN_DIR) { $env:RRTISAN_BIN_DIR } else { Join-Path $env:LOCALAPPDATA 'Programs\rrtisan' }
  $exe = Join-Path $dir 'rrtisan.exe'
  $new = "$exe.new"
  $zip = Join-Path ([IO.Path]::GetTempPath()) "$name-$PID.zip"
  try {
    Write-Host "rrtisan $version for windows-x64"
    $web.DownloadFile("$base/$name.zip", $zip)
    $want = ($web.DownloadString("$base/rrtisan-$version-checksums.txt") -split "`n" | Where-Object { $_ -match " $([regex]::Escape("$name.zip"))\s*$" }) -split ' ' | Select-Object -First 1
    $sha = [Security.Cryptography.SHA256]::Create()
    $file = [IO.File]::OpenRead($zip)
    try { $have = -join ($sha.ComputeHash($file) | ForEach-Object { $_.ToString('x2') }) } finally { $file.Dispose() }
    if ($have -ne $want) { throw 'rrtisan: the download does not have the checksum of the release; nothing was installed' }
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    # Beside the old one first and then in its place: a full disk leaves the old one whole.
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::OpenRead($zip)
    try {
      $entry = $archive.Entries | Where-Object { $_.Name -eq 'rrtisan.exe' }
      [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $new, $true)
    } finally { $archive.Dispose() }
    # Windows renames the file of a program that runs, but does not replace it. What earlier runs left goes when it can.
    Get-ChildItem -Path $dir -Filter 'rrtisan.exe.*.old' | Remove-Item -Force -ErrorAction SilentlyContinue
    if (Test-Path $exe) { Move-Item -Path $exe -Destination "$exe.$([DateTime]::Now.Ticks).old" }
    Move-Item -Path $new -Destination $exe
    Get-ChildItem -Path $dir -Filter 'rrtisan.exe.*.old' | Remove-Item -Force -ErrorAction SilentlyContinue
  } finally {
    $web.Dispose()
    foreach ($f in $zip, $new) { if (Test-Path $f) { Remove-Item -Force $f } }
  }
  # For this window and for those to come.
  if (($env:Path -split ';') -notcontains $dir) { $env:Path = "$env:Path;$dir" }
  # Read from the registry itself, as Windows writes %USERPROFILE% and its like there, and these have to stay.
  $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
  if ($key) {
    $path = [string]$key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
    if (($path -split ';') -notcontains $dir) {
      $key.SetValue('Path', (@($path.TrimEnd(';'), $dir) | Where-Object { $_ }) -join ';', 'ExpandString')
      # Setting any variable this way tells the running programs that the environment has changed.
      [Environment]::SetEnvironmentVariable('RRTISAN_PATH', $null, 'User')
    }
    $key.Dispose()
  }
  Write-Host "installed: $exe"
  Write-Host 'start it with: rrtisan'
}
