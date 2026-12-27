# Inkboard 설치 파일 빌드. 버전은 Cargo.toml에서 읽는다.
# 사용: powershell -ExecutionPolicy Bypass -File installer\build.ps1
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
$env:Path += ";$env:USERPROFILE\.cargo\bin"
$Version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "(.+?)"').Groups[1].Value

cargo build --locked --release --bin inkboard
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

$stage = Join-Path $root "dist\stage"
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item "target\release\inkboard.exe" "$stage\Inkboard.exe"
& "$PSScriptRoot\set-icon.ps1" "$stage\Inkboard.exe" "assets\inkboard.ico"

# Inkboard와 오픈소스 라이선스 고지
Get-Content "LICENSE", "installer\THIRD_PARTY_LICENSES.txt", "assets\fonts\LICENSE.md" -Encoding utf8 | Set-Content "$stage\THIRD_PARTY_LICENSES.txt" -Encoding utf8

$iscc = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
if (!(Test-Path $iscc)) { $iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" }
& $iscc "/DAppVersion=$Version" "$PSScriptRoot\inkboard.iss"
if ($LASTEXITCODE -ne 0) { throw "ISCC failed" }
# 포터블: exe 하나 (설치 없이 실행)
$portable = "dist\Inkboard_Portable_$Version.exe"
Copy-Item "$stage\Inkboard.exe" $portable -Force
# 포터블에는 고지 파일이 들어 있지 않으므로 릴리스에 함께 올린다
Copy-Item "$stage\THIRD_PARTY_LICENSES.txt" "dist\" -Force
Get-Item "dist\Inkboard_Setup_$Version.exe", $portable
