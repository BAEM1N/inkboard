<p align="center">
  <img src="assets/inkboard_256.png" width="96" alt="Inkboard">
</p>

<h1 align="center">Inkboard</h1>

<p align="center">Windows 강의·발표용 화면 판서 · PDF 필기 · GIF와 PNG 저장</p>

Inkboard는 화면 위에 투명한 레이어를 띄워 PPT, PDF, 브라우저 등 **어떤 프로그램 위에서든** 펜으로 판서할 수 있게 해 주는 Windows 앱입니다.
일반 화면과 PDF에 필기하고, 발표 중에는 돋보기·스포트라이트·레이저와 KST 시계, 강의 타이머를 함께 사용할 수 있습니다.
펜 태블릿(Windows Ink)의 고해상도 좌표를 직접 받아 부드럽게 그리고, 손바닥·손가락 터치는 무시합니다.

## Inkboard 1.1.0 다운로드

Windows 10·11 64비트에서 사용할 수 있습니다. 기존 버전이 실행 중이면 알림 영역에서 Inkboard를 종료한 뒤 업데이트하세요.

| 다운로드 | 사용 방법 |
|---|---|
| [설치형 EXE](https://github.com/BAEM1N/inkboard/releases/download/v1.1.0/Inkboard_Setup_1.1.0.exe) | 시작 메뉴에 등록합니다. 바탕화면 바로가기와 자동 실행은 설치할 때 선택할 수 있습니다. |
| [포터블 EXE](https://github.com/BAEM1N/inkboard/releases/download/v1.1.0/Inkboard_Portable_1.1.0.exe) | 설치 없이 파일 하나를 실행합니다. 설정과 PDF 판서는 Windows 사용자 계정에 저장됩니다. |

두 파일 모두 코드 서명이 없어 Windows에서 경고가 표시될 수 있습니다. [릴리스 페이지](https://github.com/BAEM1N/inkboard/releases/tag/v1.1.0)에서 파일 이름과 SHA-256 체크섬을 확인하세요.

## 빠른 시작

1. **판서와 화면 조작** — 앱을 실행하면 오른쪽에 툴바가 나타납니다. 펜으로 쓰고 커서 버튼을 누르면 필기를 남겨 둔 채 다른 프로그램을 조작할 수 있습니다.
2. **발표** — 툴바 위에서 두 번째 버튼은 스포트라이트, 세 번째는 돋보기입니다. 함께 켜도 됩니다. 설정(⋯)에서 전체 화면 확대와 배율을 조절합니다.
3. **강의 시간 관리** — 설정(⋯) → 강의 도구 · 시계 · 녹화에서 KST 시계와 타이머를 함께 켜세요. 표시할 시간을 선택하고 시작을 누릅니다.
4. **PDF 필기** — 설정(⋯) → 문서 아이콘으로 PDF를 열면 각 페이지의 필기를 자동으로 저장합니다. PDF 원본은 변경하지 않습니다.

단축키가 다른 프로그램과 겹치면 **설정(⋯) → 단축키 설정**에서 충돌 표시가 있는 기능을 선택해 키를 바꾸거나 해제하세요.

## 판서 과정을 GIF로 저장하기

1. **설정(⋯) → 강의 도구 · 시계 · 녹화 → 판서 녹화**를 누릅니다. 기본 단축키는 `Ctrl + Alt + Shift + N`입니다.
2. 필기를 마칠 때마다 **카메라** 버튼이나 `Ctrl + Alt + Shift + C`를 누릅니다. 같은 이름으로 판서 과정 **GIF**와 최종 화면 **PNG**가 저장됩니다. 클립보드에는 최종 이미지를 복사합니다.
3. 화면에 쓴 내용은 그대로 남습니다. 이어서 쓰면 다음 GIF는 직전 캡처 화면의 필기에서 시작합니다. 새 문제를 빈 화면에서 시작하려면 녹화를 시작하기 전에 판서를 지우세요.
4. **녹화 종료**를 누르면 일반 캡처로 돌아갑니다. 마지막 구간을 GIF로 남기려면 종료 전에 캡처하세요.

[![직각삼각형을 그리고 빗변의 길이를 구하는 판서 과정](docs/inkboard-example.gif)](docs/inkboard-example.gif)

[GIF 예제 열기](docs/inkboard-example.gif) · [같은 판서의 최종 PNG 보기](docs/inkboard-example.png)

| 캡처할 때의 상태 | 저장 결과 |
|---|---|
| 녹화 꺼짐 | 기존처럼 판서 모니터의 현재 화면을 PNG로 저장 |
| 녹화 중 | 같은 폴더에 `.gif`와 `.png`를 한 쌍으로 저장하고 다음 구간 녹화 |
| GIF 저장 중 | 계속 필기할 수 있습니다. 다음 캡처는 저장 표시가 사라진 뒤 누르세요. |
| 저장 실패 | 녹화 구간을 초기화하지 않습니다. 저장 경로나 여유 공간을 확인하고 다시 캡처하세요. |

**배경과 재생 속도** — 투명 보드는 캡처 시점의 배경을 고정하고 그 위에 필기·수정·지우기 과정을 획 단위로 재생합니다. 화이트보드와 다크보드는 보드 색을 씁니다. 녹화 중 캡처에는 시계, 툴바, 레이저, 사라지는 펜과 확대 효과가 포함되지 않습니다. GIF의 각 장면은 0.05~3초, 마지막 장면은 1.5초 동안 표시되며 반복 재생됩니다. 긴 대기는 짧아집니다.

**슬라이드나 PDF를 넘기기 전에 캡처하세요.** 움직이는 배경과 음성은 기록하지 않습니다. PDF 페이지를 전환하면 현재 녹화가 끝납니다.

## 툴바

화면 오른쪽에 세로 툴바가 뜹니다. 버튼이 아닌 곳을 잡고 끌면 툴바를 옮길 수 있습니다.
오른쪽 아래에 작은 삼각형이 있는 버튼은 **마우스를 올리면 옆에 종류 선택 패널**이 열리고, **클릭하면 다음 종류로 바로 전환**됩니다.

| 아이콘 | 이름 | 역할 |
|:---:|---|---|
| <img src="docs/icons/eye.svg" height="22" alt="eye"> | 보이기 | 판서 레이어 보이기 / 숨기기 (숨기면 <img src="docs/icons/eye-off.svg" height="22" alt="eye-off"> 주황색) |
| <img src="docs/icons/scan.svg" height="22" alt="scan"> | 스포트라이트 | 커서 주위만 밝게 표시. 한 번 더 누르면 꺼짐 |
| <img src="docs/icons/zoom-in.svg" height="22" alt="zoom-in"> | 돋보기 | 커서 주위를 원형으로 확대. 스포트라이트와 함께 사용 가능 |
| <img src="docs/icons/cursor.svg" height="22" alt="cursor"> | 커서 모드 | 판서는 그대로 두고 아래 프로그램을 클릭·조작 |
| <img src="docs/icons/move.svg" height="22" alt="move"> | 선택 | 그린 것을 잡아서 이동, 모서리 핸들로 크기 조절. 선택한 채로 색·굵기를 누르면 그 대상에 적용 |
| <img src="docs/icons/pen.svg" height="22" alt="pen"> <img src="docs/icons/highlighter.svg" height="22" alt="highlighter"> <img src="docs/icons/type.svg" height="22" alt="type"> | 펜 그룹 | **펜** / **형광펜**(반투명, 굵게) / **텍스트**(클릭한 곳에 글자 입력, Enter 줄바꿈, 바깥 클릭으로 확정) |
| <img src="docs/icons/line.svg" height="22" alt="line"> <img src="docs/icons/dashed.svg" height="22" alt="dashed"> <img src="docs/icons/arrow.svg" height="22" alt="arrow"> | 선 그룹 | **직선** / **점선** / **화살표**. Shift를 누르면 수평·수직·45°로 고정 |
| <img src="docs/icons/square.svg" height="22" alt="square"> <img src="docs/icons/circle.svg" height="22" alt="circle"> | 도형 그룹 | **사각형** / **원**. Shift를 누르면 정사각형·정원 |
| <img src="docs/icons/size.svg" height="22" alt="size"> | 굵기 | 5단계 (1.5 / 3 / 5 / 8 / 10). 텍스트는 16~48pt |
| <img src="docs/icons/square-dashed.svg" height="22" alt="square-dashed"> <img src="docs/icons/board.svg" height="22" alt="board"> | 보드 | **투명** / **화이트보드** / **다크보드** 전환 |
| <img src="docs/icons/undo.svg" height="22" alt="undo"> | 되돌리기 | 마지막 작업 취소 |
| <img src="docs/icons/redo.svg" height="22" alt="redo"> | 다시 실행 | 취소한 작업 복구 |
| <img src="docs/icons/eraser.svg" height="22" alt="eraser"> | 지우개 | 닿은 획을 통째로 지움. 펜 뒤쪽(지우개 끝)으로도 바로 지울 수 있음 |
| <img src="docs/icons/trash.svg" height="22" alt="trash"> | 전체 삭제 | 화면의 판서 모두 지우기 (되돌리기 가능) |
| <img src="docs/icons/camera.svg" height="22" alt="camera"> | 캡처 | 일반 캡처는 PNG, 녹화 중에는 PNG + GIF 저장. 최종 이미지를 클립보드에 복사. 오른쪽 아래에 3초간 썸네일 (클릭하면 이미지 열기) |
| <img src="docs/icons/palette.svg" height="22" alt="palette"> | 색상 1~7 | 강의용으로 고른 부드러운 7색. **우클릭**하면 그 칸의 색 바꾸기 |
| <img src="docs/icons/custom-color.svg" height="22" alt="custom-color"> | 자유 색상 | 클릭하면 패널 고정: 추천 16색, 색상·명도 선택판, 색상 띠, <img src="docs/icons/pipette.svg" height="22" alt="pipette"> Windows 색 대화상자 |
| <img src="docs/icons/ellipsis.svg" height="22" alt="ellipsis"> | 설정 | 아래 설정 메뉴 열기 |

## 설정 메뉴

<img src="docs/icons/ellipsis.svg" height="22" alt="ellipsis"> 를 클릭하면 패널이 열리고 고정됩니다. 같은 버튼을 다시 누르거나 판서 화면을 누르면 닫힙니다.

| 아이콘 | 역할 |
|:---:|---|
| <img src="docs/icons/monitor-1.svg" height="22" alt="monitor-1"> | 판서할 모니터 선택 (화면 안 점 개수 = 모니터 번호). 판서 레이어는 고른 모니터 한 대에만 뜸 |
| <img src="docs/icons/folder-pen.svg" height="22" alt="folder-pen"> | 캡처 저장 폴더 바꾸기 |
| <img src="docs/icons/folder.svg" height="22" alt="folder"> | 캡처 저장 폴더 열기 |
| <img src="docs/icons/font.svg" height="22" alt="font"> | 텍스트 글꼴 선택 패널. 설치된 한글 글꼴을 미리보기로 보여 줌 (기본: Monoplex KR) |
| <img src="docs/icons/file-text.svg" height="22" alt="file-text"> | **PDF 열기**: 내장 PDF 뷰어를 판서 중인 모니터에 띄움. 그 위에 바로 판서 가능 |
| `80%` ~ `130%` | 툴바 크기 |
| <img src="docs/icons/power.svg" height="22" alt="power"> | Inkboard 종료 |

## 일반 화면 판서와 발표 효과

PDF를 열지 않아도 앱을 실행하면 **투명 보드**가 켜집니다. 펜으로 바탕화면, 브라우저, PPT 위에 쓰고 **커서**를 선택하면 판서를 남겨 둔 채 아래 프로그램을 조작할 수 있습니다. 화면을 넘겨도 판서는 같은 자리에 남습니다. 내장 PDF 뷰어에서는 기본으로 페이지별 판서로 전환합니다.

세로 툴바 맨 위 눈 아이콘 아래에 **스포트라이트**와 **돋보기**가 차례로 있습니다. 켜진 버튼은 파란색으로 표시됩니다. **화면 확대**, 반경·배율 조절과 **효과 끄기**는 설정(⋯)에 있습니다. 같은 버튼을 다시 누르면 꺼집니다. 발표 중 아래 프로그램을 클릭해야 한다면 먼저 커서 모드로 전환하세요.

- **스포트라이트**는 커서 주위의 원만 밝게 남깁니다. 단독 사용 중에는 − / + 로 반경을 조절합니다.
- **돋보기**는 커서 주위를 원형으로 확대합니다. 스포트라이트와 함께 켤 수 있습니다.
- **화면 확대**는 선택한 모니터 전체를 커서 기준으로 확대합니다. 다른 두 효과와 동시에 사용하지 않습니다.
- 확대 중에는 − / + 로 1.5배부터 5배까지 0.5배씩 조절합니다. 처음에는 2배입니다.
- 커서가 판서 모니터를 벗어나면 효과가 잠시 숨겨집니다. **효과 끄기**는 판서를 유지하면서 확대와 스포트라이트, 레이저를 끕니다.

## 강의 도구와 한국 시간

**설정(⋯) → 강의 도구 · 시계 · 녹화**를 누르세요. 켜진 기능은 파란색으로 표시합니다.

- **KST 시계**와 **타이머 표시**를 함께 켜면 판서 모니터 왼쪽 위에 한국 시간(UTC+9, 24시간제)과 남은 시간이 두 줄로 표시됩니다. 두 기능은 독립적으로 켜고 끌 수 있습니다. 시계는 PC의 시간대 설정과 관계없이 한국 시간을 표시합니다.
- **타이머**는 기본 5분입니다. 1·5·10·15·30분 중 선택하거나 1분 단위로 1~180분까지 맞춘 다음 **시작 / 계속**을 누르세요. 시간 변경과 **초기화**는 카운트다운을 멈추고 설정 시간으로 되돌립니다. 표시를 숨겨도 시간은 흐릅니다. 남은 시간이 없으면 빨간색으로 종료를 표시합니다.
- **사라지는 펜**은 일반 펜으로 그린 획을 2~5초 뒤 지웁니다. 마지막 1초 동안 서서히 흐려집니다. 기본은 3초입니다. 임시 획은 실행 취소 기록과 PDF, 녹화에 남지 않습니다.
- **레이저**는 커서에 빨간 점과 짧은 이동 궤적을 표시합니다. 커서 모드에서 사용하면 클릭도 가능합니다.
- **도형 보정**은 한 획으로 그린 원·타원, 사각형, 화살표를 펜을 떼는 순간 정리합니다. 화살표는 몸통을 그린 다음 끝에서 양쪽 날개를 이어 그리세요. 기본은 꺼짐이며 사라지는 펜에는 적용하지 않습니다.
- **판서 녹화**를 누른 뒤 **캡처**로 구간별 파일을 저장합니다. **녹화 종료**는 앱 내 재생용으로 마지막 구간을 보관합니다. **최근 재생**은 시작 당시 판서와 이후 획이 완성되거나 편집된 시점에 맞춰 순서대로 보여줍니다. 재생을 끝내면 작업 중인 판서가 돌아옵니다. 배경 화면, 음성, 레이저는 녹화하지 않습니다.
- 녹화는 현재 판서 화면 한 개를 대상으로 합니다. PDF 페이지나 창 크기가 바뀌어 판서 화면이 전환되거나 앱이 정상 종료되면 녹화를 마칩니다. 최근 구간 한 건을 `%APPDATA%\Inkboard\last-recording.json`에 저장하며, 다음 녹화가 저장될 때 교체됩니다. 같은 화면 크기에서 재생하세요.

## 내장 PDF 뷰어

설정(⋯) → 📄 문서 아이콘으로 PDF를 열면, Windows 내장 PDF 엔진을 쓰는 가벼운 뷰어가 판서 모니터에 최대화 창으로 뜹니다.
뷰어는 판서와 별도 창으로 돌아가므로 PDF 위에 그대로 판서하면 됩니다. 마지막으로 본 페이지를 기억합니다.

**PDF 자동 연동**은 기본으로 켜져 있습니다. 판서 앱이 실행 중이고 내장 뷰어가 판서 모니터 중앙을 덮고 있을 때 해당 페이지의 판서를 불러옵니다. 페이지를 넘기면 새 페이지의 판서가 표시되고 돌아오면 이전 필기가 복원됩니다. F11로 전체화면을 전환해도 페이지 크기에 맞춰 필기 위치를 조정합니다. PDF를 닫거나 강의 도구에서 연동을 끄면 일반 화면 판서로 돌아갑니다.

PDF 원본은 그대로 유지하고 판서만 `%APPDATA%\Inkboard\notes\문서ID\페이지번호.json`에 자동 저장합니다. 문서 ID는 파일 경로로 계산합니다. 다른 경로로 옮기거나 이름을 바꾸면 별도 문서로 인식합니다. 같은 경로의 PDF를 교체하면 기존 판서가 표시됩니다. 브라우저나 다른 PDF 뷰어에서는 일반 화면 판서로 동작합니다.

| 키 | 기능 |
|---|---|
| → ↓ PageDown Space, 휠 아래 | 다음 페이지 |
| ← ↑ PageUp, 휠 위 | 이전 페이지 |
| Home / End | 처음 / 끝 |
| 숫자 + Enter | 해당 페이지로 이동 |
| F11 (또는 더블클릭) | 전체화면 |
| Ctrl+O / 파일 끌어다 놓기 | 다른 PDF 열기 |

명령줄에서 바로 열기: `Inkboard.exe --pdf `"파일.pdf"`

## 알림 영역 아이콘

작업 표시줄 시계 옆에 파란 펜 아이콘이 생깁니다.

- **왼쪽 클릭**: 판서 레이어와 툴바를 맨 앞으로 (툴바가 숨겨져 있으면 다시 표시)
- **오른쪽 클릭**: 툴바 숨기기/보이기, 판서 숨기기/보이기, 종료

## 단축키

**설정(⋯) → 단축키 설정**에서 기능을 선택하고 입력 칸에서 키 조합을 누른 뒤 **저장**하세요. 한 번에 한 기능씩 변경합니다. **해제** 또는 **기본값**을 누른 경우에도 저장을 눌러 적용합니다. 설정 창을 열면 발표 효과가 꺼지고 창을 닫을 때까지 전역 단축키가 정지됩니다.

Ctrl, Alt, Shift 중 하나 이상을 조합하거나 기능 키를 단독으로 사용합니다. F12는 제외됩니다. 충돌 표시가 있는 기능은 다른 조합을 지정하세요. 설정은 `%APPDATA%\Inkboard\shortcuts.txt`에 보관합니다.

기본 조합은 `Ctrl + Alt + Shift`와 아래 키입니다.

| 키 | 기능 | 키 | 기능 |
|---|---|---|---|
| C | 캡처 (녹화 중 PNG + GIF) | X | 전체 삭제 |
| D | 펜 ↔ 커서 | B | 보드 전환 |
| V | 판서 보이기/숨기기 | ] / [ | 굵게 / 가늘게 |
| Z / Y | 되돌리기 / 다시 실행 | . / , | 다음 / 이전 색 |
| P / E | 펜 / 지우개 | L / R | 선 / 도형 |
| T | 툴바 숨기기/보이기 | S | 스포트라이트 |
| M | 돋보기 | F | 화면 확대 |
| - / = | 배율 또는 반경 줄이기 / 늘리기 | Q | 효과 끄기 |
| I | 사라지는 펜 | J | 레이저 포인터 |
| A | 도형 보정 | K | KST 시계 |
| U | 타이머 표시 / 숨기기 | G | 시작 / 일시정지 / 계속 |
| N | 판서 녹화 / 종료 | O | 최근 녹화 재생 / 중지 |

펜 태블릿의 단축 버튼에 위 키 조합을 지정하면 펜만으로 조작할 수 있습니다.

## 빌드

```powershell
# Rust (stable, x86_64-pc-windows-gnu 또는 msvc)
cargo test --locked --release
cargo build --locked --release --bin inkboard     # target\release\inkboard.exe

# 설치형 + 포터블 (Inno Setup 6 필요)
pwsh -File installer\build.ps1 -Version 1.1.0
```

아이콘 다시 만들기: `cargo run --release --bin mkicon`

## 설정 파일

`%APPDATA%\Inkboard`에 팔레트, 모니터, 글꼴, 캡처 폴더, 툴바 크기가 저장됩니다.
기본 저장 위치는 `사진\Inkboard`입니다. 녹화 중 캡처하면 `2026-12-08 153012.png`와 `2026-12-08 153012.gif`가 함께 생깁니다. 이름이 겹치면 두 파일에 같은 번호를 붙입니다.

## 라이선스

- 코드: [MIT](LICENSE)
- [Monoplex KR](assets/fonts/LICENSE.md) 글꼴: SIL Open Font License 1.1
- [Lucide](https://lucide.dev) 아이콘: ISC License (앱과 이 문서의 아이콘)
