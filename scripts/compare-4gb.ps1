[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Exe,
    [ValidateRange(30, 900)][int]$Seconds = 180,
    [ValidateRange(30, 900)][int]$StartupSeconds = 240,
    [string]$DataDir = "$env:USERPROFILE\AppData\Local\victory\data",
    [string]$CacheDir = "$env:USERPROFILE\AppData\Local\victory\cache",
    [string]$SettingsFile = "$env:USERPROFILE\AppData\Local\victory\victory-settings.txt",
    [ValidateSet('Both', 'Baseline', 'Candidate')][string]$Variant = 'Both',
    [ValidateSet('OnDemand', 'HalfResolution', 'RayTracingWork', 'TextureWait', 'TargetReserve', 'DynamicWait')][string]$Candidate = 'OnDemand',
    [switch]$ScriptedInput
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$binary = Join-Path $repo 'target\release\victory.exe'
$exePath = (Get-Item -LiteralPath $Exe).FullName
$dataPath = (Get-Item -LiteralPath $DataDir).FullName
$cachePath = (Get-Item -LiteralPath $CacheDir).FullName
$settingsPath = (Get-Item -LiteralPath $SettingsFile).FullName
if (-not (Test-Path -LiteralPath (Join-Path $dataPath '7952987A\saves') -PathType Container)) {
    throw "The existing VIctory saves were not found under $dataPath. Pass the data directory used by the previous runs."
}
if (-not (Test-Path -LiteralPath $binary -PathType Leaf)) {
    throw 'Build the release executable with cargo build --release --locked -p victory.'
}

$runRoot = Join-Path $repo ('target\4gb-ab\' + (Get-Date -Format 'yyyyMMdd-HHmmss') + "-$PID")
New-Item -ItemType Directory -Path $runRoot | Out-Null
$variants = switch ($Variant) {
    'Both' { 'Baseline'; $Candidate }
    'Baseline' { 'Baseline' }
    'Candidate' { $Candidate }
}
$base = @(
    'play', ('"' + $exePath + '"'),
    '--settings-file', ('"' + $settingsPath + '"'),
    '--series-s', '--dlss', 'off', '--no-framegen-ready',
    '--fps', '30', '--cpu-small-buffers-kib', '64',
    '--set', ('"VICTORY_DATA_DIR=' + $dataPath + '"'),
    '--set', ('"VICTORY_CACHE_DIR=' + $cachePath + '"'),
    '--set', 'VICTORY_SERIES_S_TEMPORAL=1',
    '--set', 'VICTORY_RELAY=1',
    '--set', 'VICTORY_TEXTURE_CACHE_MODE=off',
    '--set', 'VICTORY_TEXTURE_DROP_MIPS=0',
    '--set', 'VICTORY_NAN_SCRUB=0',
    '--set', 'VICTORY_BVH_BUILDER=0',
    '--set', 'VICTORY_RT_RESOLVE=0',
    '--set', 'VICTORY_INDIRECT_WINDOW=1',
    '--set', 'VICTORY_INDIRECT_BATCH=2'
)
# Scripted Enter also maps to controller A in VIctory's GameInput shim.
# Use holds with gaps so slow title screens still see separate presses.
$keys = '5-7:Enter,12-14:Enter,20-22:Enter,30-32:Enter,42-44:Enter,55-57:Enter,70-72:Enter'
if ($ScriptedInput) { $keys += ',90-96:W,100-104:Left' }
$base += @('--set', "VICTORY_KEYS=$keys")

$framePattern = '(\d+(?:\.\d+)?) ms/frame .*?, (\d+) draws/frame'
$heavyFrame = [regex]' ms/frame .*?, [0-9]{3,} draws/frame'

foreach ($name in $variants) {
    if (Get-Process -Name victory, game_scarlett_master -ErrorAction SilentlyContinue) {
        throw 'Close the running title before starting a benchmark.'
    }
    $levels = [int]($name -eq 'OnDemand')
    $halfRes = [int]($name -eq 'HalfResolution')
    $textureNoWait = [int]($name -ne 'TextureWait')
    $targetReservePeak = [int]($name -eq 'TargetReserve')
    $dynamicWait = [int]($name -eq 'DynamicWait')
    $settings = @(
        '--set', "VICTORY_LEVELS_ON_DEMAND=$levels",
        '--set', "VICTORY_SERIES_S_540P=$halfRes",
        '--set', "VICTORY_TEXTURE_NO_WAIT=$textureNoWait",
        '--set', "VICTORY_TARGET_RESERVE_PEAK=$targetReservePeak",
        '--set', "VICTORY_DYNAMIC_WAIT=$dynamicWait"
    )
    if ($name -eq 'RayTracingWork') {
        $rtWork = (Get-Content -LiteralPath (Join-Path $PSScriptRoot 'rt_work_off_hashes.txt') -Raw).Trim()
        if ($rtWork -notmatch '\A[0-9a-f]{16}(?:,[0-9a-f]{16})*\z') {
            throw 'The ray-tracing work list contains an invalid shader hash.'
        }
        # Keep both indirect-light probe GatherCopy shaders. The full list
        # darkened interiors in the 720p comparison.
        $lightProbes = 'ce33eeaaf36bce05', 'cfd83392ec9ae408'
        $rtWork = ($rtWork.Split(',') | Where-Object { $_ -notin $lightProbes }) -join ','
        # Keep the launcher's existing heat-haze and decal-defrag exclusions.
        $settings += @('--set', "VICTORY_LEAVE_OUT=02384a60fda6f2d0,731a39171b568298,$rtWork")
    }
    $arguments = ($base + $settings) -join ' '
    $stdout = Join-Path $runRoot "$name.stdout.txt"
    $stderr = Join-Path $runRoot "$name.stderr.txt"
    $receipt = Join-Path $runRoot "$name.log"
    Set-Content -LiteralPath (Join-Path $runRoot "$name.command.txt") -Value "$binary $arguments"
    Write-Host "Starting $name using saves in $dataPath. Output: $runRoot"
    $process = Start-Process -FilePath $binary -ArgumentList $arguments -WorkingDirectory $repo `
        -RedirectStandardOutput $stdout -RedirectStandardError $stderr -WindowStyle Hidden -PassThru
    try {
        $gameplayStarted = $false
        $startup = [Diagnostics.Stopwatch]::StartNew()
        $stream = [IO.File]::Open($stderr, 'Open', 'Read', 'ReadWrite')
        $reader = [IO.StreamReader]::new($stream)
        try {
            while (-not $process.HasExited -and $startup.Elapsed.TotalSeconds -lt $StartupSeconds) {
                while ($null -ne ($entry = $reader.ReadLine())) {
                    if (-not $heavyFrame.IsMatch($entry)) { continue }
                    $frame = [regex]::Match($entry, $framePattern)
                    if ($frame.Success -and [int]$frame.Groups[2].Value -ge 500) {
                        $gameplayStarted = $true
                        break
                    }
                }
                if ($gameplayStarted) { break }
                [void]$process.WaitForExit(1000)
            }
        } finally {
            $reader.Dispose()
        }
        if ($gameplayStarted) {
            Write-Host "$name is rendering the scene. Measuring for $Seconds seconds."
            $finishedEarly = $process.WaitForExit($Seconds * 1000)
        } else {
            $finishedEarly = $process.HasExited
        }
        if (-not $finishedEarly) {
            if (-not $process.HasExited) { [void]$process.CloseMainWindow() }
            if (-not $process.WaitForExit(3000)) {
                try {
                    $process.Kill()
                } catch {
                    if (-not $process.HasExited) { throw }
                }
                if (-not $process.WaitForExit(15000)) { throw "Could not stop $name (PID $($process.Id))." }
            }
        }
        $exitCode = $process.ExitCode
    } finally {
        $process.Dispose()
        $line = Get-Content -LiteralPath $stdout | Where-Object { $_.StartsWith('Log: ') } | Select-Object -First 1
        if ($line) {
            $liveLog = $line.Substring(5).Trim()
            if (Test-Path -LiteralPath $liveLog -PathType Leaf) {
                Copy-Item -LiteralPath $liveLog -Destination $receipt
            }
        }
    }
    if ($finishedEarly) { throw "$name ended early with exit code $exitCode. See $stderr and $stdout." }
    if (-not $gameplayStarted) { throw "$name did not reach the scene within $StartupSeconds seconds. See $stderr and $stdout." }
    if (-not (Test-Path -LiteralPath $receipt -PathType Leaf)) {
        throw "$name produced no copied runtime log. See $stdout and $stderr."
    }
    Write-Host "Saved $receipt"
    $heavy = @(Select-String -LiteralPath $receipt -Pattern $framePattern |
        ForEach-Object {
            $row = $_.Matches[0]
            if ([int]$row.Groups[2].Value -ge 500) {
                [double]::Parse($row.Groups[1].Value, [Globalization.CultureInfo]::InvariantCulture)
            }
        })
    if ($heavy.Count -eq 0) {
        Write-Warning "$name has no gameplay samples (500+ draws/frame). Do not use it for FPS comparison."
    } else {
        $last = @($heavy | Select-Object -Last 8 | Sort-Object)
        $low = [int][Math]::Floor(($last.Count - 1) / 2)
        $high = [int][Math]::Floor($last.Count / 2)
        $median = ($last[$low] + $last[$high]) / 2
        Write-Host ('{0}: {1} heavy samples; final {2} median {3:F1} ms/frame' -f $name, $heavy.Count, $last.Count, $median)
    }
}
