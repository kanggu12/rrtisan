# Installs rrtisan on Windows from a GitHub release, for this user, and starts it. The copy in each release installs that one
# (Windows PowerShell 5.1 or PowerShell 7):
#
#   irm https://github.com/kanggu12/rrtisan/releases/download/vX.Y.Z/rrtisan-X.Y.Z-installer.ps1 | iex
#
# Settings, all optional, as environment variables:
#   RRTISAN_VERSION   another release, such as 0.1.0
#   RRTISAN_BIN_DIR   where the program goes, %LOCALAPPDATA%\Programs\rrtisan by default
#   RRTISAN_BASE_URL  another place with the files of the release, such as a mirror
#   RRTISAN_NO_START  anything here: only install it
# Only .NET and core commands: a Windows PowerShell that another shell has started may find the modules of PowerShell 7.
& {
  $ErrorActionPreference = 'Stop'
  # An old .NET does not offer by itself what GitHub asks for.
  [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
  $repo = 'kanggu12/rrtisan'
  # Written in by scripts/release/package.sh. Empty in the repository, where the newest release is installed.
  $release = ''
  $web = New-Object Net.WebClient
  $web.Headers['User-Agent'] = 'installer'
  $get = {
    param($from, $to)
    try { if ($to) { $web.DownloadFile($from, $to) } else { $web.DownloadString($from) } }
    catch { throw "rrtisan: could not get ${from}: $($_.Exception.GetBaseException().Message)" }
  }
  $version = if ($env:RRTISAN_VERSION) { $env:RRTISAN_VERSION } else { $release }
  if (-not $version) {
    if ((& $get "https://api.github.com/repos/$repo/releases/latest") -match '"tag_name":\s*"([^"]+)"') { $version = $Matches[1] }
  }
  $version = "$version" -replace '^v', ''
  if ($version -notmatch '^[0-9]') { throw 'rrtisan: no release found' }
  $base = if ($env:RRTISAN_BASE_URL) { $env:RRTISAN_BASE_URL } else { "https://github.com/$repo/releases/download/v$version" }
  $name = "rrtisan-$version-windows-x64"
  $dir = if ($env:RRTISAN_BIN_DIR) { $env:RRTISAN_BIN_DIR } else { Join-Path $env:LOCALAPPDATA 'Programs\rrtisan' }
  # Everything below is .NET, which knows nothing of the folder of this window and takes [ ] in a name as they are.
  $dir = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($dir)
  $exe = [IO.Path]::Combine($dir, 'rrtisan.exe')
  $new = [IO.Path]::Combine($dir, 'rrtisan-new.exe')
  $zip = Join-Path ([IO.Path]::GetTempPath()) "$name-$PID.zip"
  # What earlier runs left goes when it can.
  $sweep = { foreach ($f in [IO.Directory]::GetFiles($dir, 'rrtisan.exe.*.old')) { try { [IO.File]::Delete($f) } catch { } } }
  try {
    Write-Host "rrtisan $version for windows-x64"
    & $get "$base/$name.zip" $zip
    $want = ((& $get "$base/rrtisan-$version-checksums.txt") -split "`n" | Where-Object { $_ -match " $([regex]::Escape("$name.zip"))\s*$" }) -split ' ' | Select-Object -First 1
    $sha = [Security.Cryptography.SHA256]::Create()
    $file = [IO.File]::OpenRead($zip)
    try { $have = -join ($sha.ComputeHash($file) | ForEach-Object { $_.ToString('x2') }) } finally { $file.Dispose() }
    if ($have -ne $want) { throw 'rrtisan: the download does not have the checksum of the release; nothing was installed' }
    if ([IO.Directory]::Exists($exe)) { throw "rrtisan: $exe is a folder" }
    [void][IO.Directory]::CreateDirectory($dir)
    # Beside the old one first and then in its place: a full disk leaves the old one whole.
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::OpenRead($zip)
    try {
      $entry = $archive.Entries | Where-Object { $_.Name -eq 'rrtisan.exe' }
      [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $new, $true)
    } finally { $archive.Dispose() }
    $said = & $new --version
    if ($LASTEXITCODE -ne 0) { throw 'rrtisan: the program does not start here; nothing was installed' }
    # Windows renames the file of a program that runs, but does not replace it.
    & $sweep
    $old = $null
    if ([IO.File]::Exists($exe)) {
      $old = "$exe.$([DateTime]::Now.Ticks).old"
      [IO.File]::Move($exe, $old)
    }
    try { [IO.File]::Move($new, $exe) }
    catch {
      # Then the old one goes on.
      if ($old) { [IO.File]::Move($old, $exe) }
      throw
    }
    & $sweep
  } finally {
    $web.Dispose()
    foreach ($f in $zip, $new) { if ([IO.File]::Exists($f)) { [IO.File]::Delete($f) } }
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
  Write-Host "installed: $exe, $said"
  # Where nobody looks, as in a script, it is only installed.
  if ($env:RRTISAN_NO_START -or [Console]::IsOutputRedirected) { Write-Host 'start it with: rrtisan'; return }
  Write-Host 'the next time, start it with: rrtisan'
  Write-Host ''
  & $exe
}
