# Inkboard 설치 파일 빌드
# 사용: powershell -ExecutionPolicy Bypass -File installer\build.ps1 [-Version 1.0.0]
param([string]$Version = "1.0.0")
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
$env:Path += ";$env:USERPROFILE\.cargo\bin"

cargo build --release --bin inkboard --bin inkboard-pdf
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

$stage = Join-Path $root "dist\stage"
Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item "target\release\inkboard.exe" "$stage\Inkboard.exe"
Copy-Item "target\release\inkboard-pdf.exe" "$stage\Inkboard PDF.exe"
& "$PSScriptRoot\set-icon.ps1" "$stage\Inkboard.exe" "assets\inkboard.ico"
& "$PSScriptRoot\set-icon.ps1" "$stage\Inkboard PDF.exe" "assets\inkboard_pdf.ico"

# 오픈소스 라이선스 고지
$lic = @"
Inkboard / Inkboard PDF - 사용된 오픈소스

1) Monoplex KR 글꼴 - SIL Open Font License 1.1
$(Get-Content "assets\fonts\LICENSE.md" -Raw -Encoding utf8)

2) Lucide 아이콘 - ISC License
Copyright (c) for portions of Lucide are held by Cole Bemis 2013-2022 as part of Feather (MIT).
All other copyright (c) for Lucide are held by Lucide Contributors 2022.
Permission to use, copy, modify, and/or distribute this software for any purpose with or without
fee is hereby granted, provided that the above copyright notice and this permission notice appear
in all copies.

3) Rust 라이브러리 (MIT 또는 Apache-2.0): tiny-skia, resvg, usvg, png, fontdue, windows, windows-sys 등
"@
Set-Content "$stage\THIRD_PARTY_LICENSES.txt" $lic -Encoding utf8

$iscc = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
if (!(Test-Path $iscc)) { $iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" }
& $iscc "/DAppVersion=$Version" "$PSScriptRoot\inkboard.iss"
if ($LASTEXITCODE -ne 0) { throw "ISCC failed" }
Get-Item "dist\Inkboard_Setup_$Version.exe"
