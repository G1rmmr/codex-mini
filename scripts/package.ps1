$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)
$version = (Select-String '^version = "([^"]+)"' Cargo.toml | Select-Object -First 1).Matches.Groups[1].Value
$name = "codex-mini-$version-windows-x86_64"
python scripts/release-inputs.py --check dist/codex-mini.exe
if ($LASTEXITCODE -ne 0) { throw 'Release input verification failed.' }
$stagingRoot = [IO.Path]::GetFullPath((Join-Path $PWD 'target/package-staging'))
$staging = [IO.Path]::GetFullPath((Join-Path $stagingRoot ([Guid]::NewGuid().ToString())))
$package = Join-Path $staging $name
New-Item -ItemType Directory -Path $package -Force | Out-Null
try {
    Copy-Item dist/codex-mini.exe,dist/THIRD_PARTY_LICENSES.html,dist/BUILD_INFO.json,dist/LICENSES_INFO.json,LICENSE,README.md,DESIGN.md,THIRD_PARTY_NOTICES.md $package
    Copy-Item licenses,docs $package -Recurse
    Compress-Archive -Path $package -DestinationPath "dist/$name.zip" -Force
    python scripts/check-publication.py --archive "dist/$name.zip"
    if ($LASTEXITCODE -ne 0) { throw 'Archive privacy verification failed.' }
    $compiler = Get-Command ISCC.exe -ErrorAction SilentlyContinue
    $iscc = if ($compiler) { $compiler.Source } else { Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6/ISCC.exe' }
    if (!(Test-Path -LiteralPath $iscc)) { throw 'Install Inno Setup 6 to build Setup.exe.' }
    & $iscc "/DAppVersion=$version" "/DPayload=$package" "/O$(Join-Path $PWD dist)" "/F$name-Setup" scripts/windows-setup.iss
    if ($LASTEXITCODE -ne 0) { throw 'Windows installer compilation failed.' }
} finally {
    $resolvedStaging = [IO.Path]::GetFullPath($staging)
    if (-not $resolvedStaging.StartsWith($stagingRoot + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'Refusing to remove a staging path outside target/package-staging.'
    }
    Remove-Item -LiteralPath $resolvedStaging -Recurse -Force
}
