$ErrorActionPreference='Stop'
$target=$env:PD_TARGET
$temp=$target+'.'+[guid]::NewGuid().ToString('N')+'.tmp'
try {
    $parent=Get-Process -Id $env:PD_PID -ErrorAction SilentlyContinue
    if ($parent -and !$parent.WaitForExit(60000)) { throw 'Still running' }
    & "$env:SystemRoot\System32\curl.exe" -q -fsSL --proto '=https' --proto-redir '=https' --max-time 180 --max-filesize 134217728 --output $temp $env:PD_URL
    if ($LASTEXITCODE -ne 0) { throw 'Download failed' }
    if (([BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash([IO.File]::ReadAllBytes($temp))).Replace('-','')) -ne $env:PD_HASH) { throw 'Checksum mismatch' }
    [IO.File]::Replace($temp,$target,$target+'.bak')
} catch {
    [IO.File]::WriteAllText((Join-Path $env:LOCALAPPDATA 'PveDesk\update-error.txt'),'Update failed. Check network access and write permissions, or download the latest version from GitHub Releases.')
    exit 1
} finally {
    if ([IO.File]::Exists($temp)) { [IO.File]::Delete($temp) }
}

