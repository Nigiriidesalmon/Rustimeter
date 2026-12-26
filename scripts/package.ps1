# Run after cargo build --locked --release --target x86_64-pc-windows-msvc.
[CmdletBinding()]
param(
    [string]$TargetDir = $env:CARGO_TARGET_DIR,
    [string]$OutputDir = (Join-Path $PSScriptRoot '..\dist')
)

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
if (!$TargetDir) { $TargetDir = Join-Path $root 'target' }
$metadata = cargo metadata --manifest-path "$root\Cargo.toml" --locked --no-deps --format-version 1
if ($LASTEXITCODE -ne 0) { throw 'Could not read Cargo metadata' }
$version = ($metadata | ConvertFrom-Json).packages[0].version
$sysroot = rustc --print sysroot
if ($LASTEXITCODE -ne 0) { throw 'Could not locate Rust notices' }

$name = "Rustimeter-v$version"
$files = [ordered]@{
    'rustimeter.exe' = "$TargetDir\x86_64-pc-windows-msvc\release\rustimeter.exe"
    'README.txt' = "$root\docs\README.txt"
    'LEEME.txt' = "$root\docs\LEEME.txt"
    'LICENSE' = "$root\LICENSE"
    'PAWNIO-MODULES-LICENSE.txt' = "$root\assets\pawnio\COPYING"
    'THIRD-PARTY-NOTICES.txt' = "$root\THIRD-PARTY-NOTICES.txt"
    'RUST-LIBRARY.html' = "$sysroot\share\doc\rust\COPYRIGHT-library.html"
}

# Hash the contents separately from the downloadable archive.
$manifest = foreach ($entry in $files.GetEnumerator()) {
    $hash = (Get-FileHash -LiteralPath $entry.Value -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $($entry.Key)"
}
$dir = New-Item -ItemType Directory -Path $OutputDir -Force
$zip = Join-Path $dir.FullName "$name-win64.zip"
$stream = [IO.File]::Create($zip)
try {
    $archive = [IO.Compression.ZipArchive]::new($stream, [IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($entry in $files.GetEnumerator()) {
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
                $archive, $entry.Value, "$name/$($entry.Key)"
            )
        }
        $writer = [IO.StreamWriter]::new($archive.CreateEntry("$name/SHA256SUMS.txt").Open())
        try { $manifest | ForEach-Object { $writer.WriteLine($_) } }
        finally { $writer.Dispose() }
    } finally { $archive.Dispose() }
} finally { $stream.Dispose() }

$hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  $name-win64.zip" | Set-Content -LiteralPath (Join-Path $dir.FullName 'SHA256SUMS.txt') -Encoding ascii
Write-Output $zip
