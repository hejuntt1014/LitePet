[CmdletBinding()]
param([switch]$Offline)

$ErrorActionPreference = 'Stop'
$project = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
Push-Location -LiteralPath $project
try {
    if (![Environment]::Is64BitOperatingSystem -or $env:OS -ne 'Windows_NT') {
        throw 'Use a Windows x64 build host.'
    }
    $options = @('--locked')
    if ($Offline) { $options += '--offline' }
    cargo test --workspace @options
    if ($LASTEXITCODE -ne 0) { throw 'The test suite failed.' }
    cargo build --release --bin litepet @options
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed.' }

    $release = Get-Item -LiteralPath 'target/release/litepet.exe'
    $version = $release.VersionInfo.ProductVersion
    if ($version -notmatch '^\d+\.\d+\.\d+') { throw 'The application version is missing.' }
    $out = New-Item -ItemType Directory -Force -Path 'dist'
    $normalExe = Join-Path $out.FullName 'LitePet.exe'
    $running = Get-Process -Name LitePet -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $normalExe }
    if ($running) {
        $out = New-Item -ItemType Directory -Force -Path (Join-Path $out.FullName "v$version")
        Write-Host "LitePet is running. Placing the new release in $($out.FullName)."
    }
    $core = @(
        'LICENSE', 'NOTICE.md', 'assets/buttons/NOTICE', 'assets/buttons/LICENSE-tabler',
        'crates/litepet-scenery/LITE-LICENSE', 'assets/desktop/LICENSE-gpui',
        'assets/desktop/LICENSE-components', 'assets/desktop/LICENSE-lucide',
        'assets/buttons/LICENSE-codicon', 'assets/hd/LICENSE-realesrgan',
        'assets/hd/README.md', 'docs/themes.md', 'docs/format.md', 'docs/a3.md',
        'assets/games/a3/engine/NOTICE.md', 'assets/games/a3/web/THIRD_PARTY.md',
        'docs/screenshots/a3-table.png', 'assets/studio/PROMPTS.md',
        'assets/xiaoke/redrawn/PROMPTS.md',
        'assets/hd/LICENSE-onnxruntime', 'assets/hd/ThirdPartyNotices-onnxruntime.txt'
    )
    $exe = Join-Path $out.FullName 'LitePet.exe'
    Copy-Item -LiteralPath $release.FullName -Destination $exe -Force
    $zipFile = Join-Path $out.FullName 'LitePet-windows-x64.zip'
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $tempZip = Join-Path $out.FullName ([guid]::NewGuid().ToString() + '.zip')
    $archive = [IO.Compression.ZipFile]::Open($tempZip, [IO.Compression.ZipArchiveMode]::Create)
    try {
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,$exe,'LitePet.exe')
        foreach ($item in $core) {
            $full = (Resolve-Path -LiteralPath $item).Path
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,$full,$item)
        }
    } finally {
        $archive.Dispose()
    }
    $reader = [IO.Compression.ZipFile]::OpenRead($tempZip)
    try {
        if ($reader.Entries.Count -ne ($core.Count + 1)) { throw 'Unexpected file count in the release.' }
        foreach ($item in $core) {
            if (!$reader.GetEntry($item)) { throw "Archive missing $item" }
        }
        $stream = $reader.GetEntry('LitePet.exe').Open()
        try {
            $inZip = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash
            if ($inZip -ne (Get-FileHash -LiteralPath $release.FullName -Algorithm SHA256).Hash) {
                throw 'The archived executable does not match the build.'
            }
        } finally {
            $stream.Dispose()
        }
    } finally {
        $reader.Dispose()
    }
    Move-Item -LiteralPath $tempZip -Destination $zipFile -Force
    $hashes = foreach ($path in @($exe,$zipFile)) {
        $digest = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
        "$digest  $([IO.Path]::GetFileName($path))"
    }
    $hashes | Set-Content -LiteralPath (Join-Path $out.FullName 'SHA256SUMS') -Encoding Ascii
    $hashes
} finally {
    Pop-Location
}
