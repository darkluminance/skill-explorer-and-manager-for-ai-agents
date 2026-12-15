$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$versionLine = Select-String -Path (Join-Path $repo 'Cargo.toml') -Pattern '^version = "([^"]+)"$'
$version = $versionLine.Matches[0].Groups[1].Value
$target = 'x86_64-pc-windows-msvc'
Push-Location $repo
try {
    cargo build --locked --release --target $target
    if ($LASTEXITCODE -ne 0) { throw "Cargo returned $LASTEXITCODE." }
    $binary = Join-Path $repo "target/$target/release/skill-explorer.exe"
    $directory = Join-Path $repo 'dist'
    New-Item -ItemType Directory -Force -Path $directory | Out-Null
    $archive = Join-Path $directory "skill-explorer-$version-windows-x64.zip"
    Compress-Archive -LiteralPath $binary, (Join-Path $repo 'README.md') -DestinationPath $archive -Force
    $hash = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $(Split-Path -Leaf $archive)" | Set-Content -LiteralPath "$archive.sha256" -Encoding ascii
    Get-Item -LiteralPath $archive
} finally {
    Pop-Location
}
