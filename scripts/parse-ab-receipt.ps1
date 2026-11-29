# Summarise one compare-4gb receipt: frame-time spread over the anchored
# window, plus the texture/device-removal counters and the last audit lines.
#
#   .\scripts\parse-ab-receipt.ps1 -Log target\4gb-ab\<run>\Baseline.log -AfterSeconds 90 -BeforeSeconds 150
#
# A "visible-window" sample is a `ms/frame ... N draws/frame` line with at
# least -MinDraws draws, the same filter the harness uses for its
# final-eight median. -AfterSeconds/-BeforeSeconds cut on the log's own
# timestamps, measured from its first line, so they can match the harness's
# `-VisibleStartSeconds` and collection length. p95/p99 are interpolated
# between neighbouring sorted samples; with a handful of samples they are
# indicative, not precise.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Log,
    [ValidateRange(1, 100000)][int]$MinDraws = 500,
    [ValidateRange(0, 100000)][int]$WarmupSkip = 0,
    [double]$AfterSeconds = -1,
    [double]$BeforeSeconds = -1
)

$ErrorActionPreference = 'Stop'
if (-not (Test-Path -LiteralPath $Log -PathType Leaf)) { throw "not found: $Log" }

$frame = [regex]'(\d+(?:\.\d+)?) ms/frame .*?, (\d+) draws/frame'
$stamp = [regex]'^(\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?)Z'
$samples = [System.Collections.Generic.List[double]]::new()
$visible = 0
$first = $null
foreach ($line in Get-Content -LiteralPath $Log) {
    # The window is measured from the log's first timestamped line, which is
    # near launch, so -AfterSeconds can match the harness's anchor.
    if ($null -eq $first) {
        $s = $stamp.Match($line)
        if ($s.Success) {
            $first = [datetime]::Parse($s.Groups[1].Value, [Globalization.CultureInfo]::InvariantCulture, [Globalization.DateTimeStyles]::AssumeUniversal -bor [Globalization.DateTimeStyles]::AdjustToUniversal)
        }
    }
    $m = $frame.Match($line)
    if (-not $m.Success) { continue }
    if ([int]$m.Groups[2].Value -lt $MinDraws) { continue }
    if ($null -ne $first -and ($AfterSeconds -ge 0 -or $BeforeSeconds -ge 0)) {
        $s = $stamp.Match($line)
        if (-not $s.Success) { continue }
        $at = [datetime]::Parse($s.Groups[1].Value, [Globalization.CultureInfo]::InvariantCulture, [Globalization.DateTimeStyles]::AssumeUniversal -bor [Globalization.DateTimeStyles]::AdjustToUniversal)
        $offset = ($at - $first).TotalSeconds
        if ($AfterSeconds -ge 0 -and $offset -lt $AfterSeconds) { continue }
        if ($BeforeSeconds -ge 0 -and $offset -gt $BeforeSeconds) { continue }
    }
    $visible++
    if ($visible -le $WarmupSkip) { continue }
    $samples.Add([double]::Parse($m.Groups[1].Value, [Globalization.CultureInfo]::InvariantCulture))
}

if ($samples.Count -eq 0) {
    "samples: 0 (no lines with $MinDraws+ draws in the requested window)"
    exit 0
}

$sorted = @($samples | Sort-Object)
function Get-Percentile([double[]]$values, [double]$p) {
    if ($values.Count -eq 1) { return $values[0] }
    $pos = ($values.Count - 1) * $p
    $lo = [int][Math]::Floor($pos)
    $hi = [int][Math]::Ceiling($pos)
    if ($lo -eq $hi) { return $values[$lo] }
    $w = $pos - $lo
    return $values[$lo] * (1 - $w) + $values[$hi] * $w
}
$last = @($samples | Select-Object -Last 8 | Sort-Object)
$lastMedian = ($last[[int][Math]::Floor(($last.Count - 1) / 2)] + $last[[int][Math]::Floor($last.Count / 2)]) / 2

$text = Get-Content -LiteralPath $Log -Raw
$count = { param($pattern) ([regex]::Matches($text, $pattern)).Count }
$audit = [regex]::Match($text, 'query audit[^\r\n]*')
$mem = [regex]::Matches($text, 'memory audit frame=[^\r\n]*') | Select-Object -Last 1

"file: $Log"
"samples: {0} (>= {1} draws, warmup skipped {2})" -f $samples.Count, $MinDraws, $WarmupSkip
"median: {0:F1} ms/frame" -f (Get-Percentile $sorted 0.5)
"p95: {0:F1} ms/frame" -f (Get-Percentile $sorted 0.95)
"p99: {0:F1} ms/frame" -f (Get-Percentile $sorted 0.99)
"max: {0:F1} ms/frame" -f $sorted[-1]
"final-eight median: {0:F1} ms/frame" -f $lastMedian
"device removed / 0x887A0006: {0}" -f (& $count 'device removed|887A0006')
"texture picked by index changed: {0}" -f (& $count 'picked by index changed')
"card has no room: {0}" -f (& $count 'card has no room')
if ($audit.Success) { "audit: " + $audit.Value }
if ($mem) { "memory: " + $mem.Value }
