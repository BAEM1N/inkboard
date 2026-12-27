<p align="center">
  <img src="assets/inkboard_256.png" width="96" alt="Inkboard">
</p>

<h1 align="center">Inkboard</h1>

<p align="center">Windows·macOS 강의·발표용 화면 판서 · PDF 필기 · GIF와 PNG 저장</p>

Inkboard는 화면 위에 투명한 레이어를 띄워 PPT, PDF, 브라우저 등 **어떤 프로그램 위에서든** 펜으로 판서할 수 있게 해 주는 Windows·macOS 앱입니다.
일반 화면과 PDF에 필기하고, 스포트라이트와 확대 기능으로 강조하거나 전체화면에서 한국 시간과 카운트다운을 보여줄 수 있습니다.
펜 태블릿(Windows Ink)의 고해상도 좌표를 직접 받아 부드럽게 그리고, 손바닥·손가락 터치는 무시합니다.

## Inkboard 1.2.2 다운로드

Windows판 1.2.2는 Windows 10(2004 이상)·11 64비트에서, macOS판 1.2.0은 macOS 12.3 이상(Apple Silicon·Intel)에서 사용할 수 있습니다. macOS판 1.2.2는 준비 중입니다. 일반 화면에 남아 있는 판서는 먼저 캡처하고, 실행 중인 Inkboard를 종료한 뒤 업데이트하세요.

| 다운로드 | 사용 방법 |
|---|---|
| [Windows 설치형 EXE](https://github.com/BAEM1N/inkboard/releases/download/v1.2.2/Inkboard_Setup_1.2.2.exe) | 시작 메뉴에 등록합니다. 바탕화면 바로가기와 자동 실행은 설치할 때 선택할 수 있습니다. |
| [Windows 포터블 EXE](https://github.com/BAEM1N/inkboard/releases/download/v1.2.2/Inkboard_Portable_1.2.2.exe) | 설치 없이 파일 하나를 실행합니다. 설정과 PDF 판서는 Windows 사용자 계정에 저장됩니다. |
| [macOS 앱 1.2.0 (zip)](https://github.com/BAEM1N/inkboard/releases/download/v1.2.0/Inkboard_macOS_1.2.0.zip) | 압축을 풀고 `Inkboard.app`을 응용 프로그램 폴더로 옮깁니다. |

**이전 버전에서 업데이트하려면** 설치형 EXE를 그대로 실행하세요. 이전 버전을 지울 필요가 없고 설정과 PDF 판서도 남습니다.

**Windows에서 바로 실행하려면** 포터블 EXE를 바탕화면에 저장하고 더블클릭하세요. 기존 설치본의 바로가기가 있다면 파일 이름이 `Inkboard_Portable_1.2.2.exe`인 파일을 선택하세요. 설치형과 포터블은 같은 Windows 계정의 설정과 PDF 판서를 공유합니다.

Windows 실행 파일은 코드 서명이 없고 macOS 앱은 공증을 받지 않아 처음 열 때 경고가 표시될 수 있습니다. [최신 릴리스](https://github.com/BAEM1N/inkboard/releases/latest)에서 배포 파일을 확인할 수 있습니다.

<details>
<summary>다운로드한 파일의 SHA-256 확인하기</summary>

다운로드한 파일이 있는 폴더에서 아래 명령을 실행하고, 결과를 체크섬 목록([Windows 1.2.2](https://github.com/BAEM1N/inkboard/releases/download/v1.2.2/SHA256SUMS.txt), [macOS 1.2.0](https://github.com/BAEM1N/inkboard/releases/download/v1.2.0/SHA256SUMS.txt))의 같은 파일명 옆 값과 대조하세요. 값이 다르면 파일을 실행하지 마세요.

Windows PowerShell에서 받은 파일에 맞는 명령을 사용하세요.

```powershell
Get-FileHash .\Inkboard_Portable_1.2.2.exe -Algorithm SHA256 | Format-List Hash
Get-FileHash .\Inkboard_Setup_1.2.2.exe -Algorithm SHA256 | Format-List Hash
```

macOS 터미널에서는 압축을 풀기 전에 확인하세요.

```sh
shasum -a 256 Inkboard_macOS_1.2.0.zip
```

</details>

## macOS판

1.2.0부터 같은 소스로 macOS판도 제공합니다. 기능은 Windows판과 같고, 차이는 아래와 같습니다.

| 기능 | macOS판 |
|---|---|
| 단축키 | Windows의 `Ctrl`·`Alt`·`Shift`는 Mac의 `⌃ Control`·`⌥ Option`·`⇧ Shift`입니다. 단축키 설정 창에서는 `⌘ Command` 조합도 쓸 수 있습니다 |
| 캡처, 돋보기, 전체 화면 확대 | **시스템 설정 → 개인정보 보호 및 보안 → 화면 및 시스템 오디오 녹화**에서 Inkboard를 허용해야 합니다 |
| 알림 영역 아이콘 | 메뉴 막대에 나옵니다 |
| 텍스트 입력 | 글자를 입력하는 동안 Inkboard가 앞으로 나오고, 입력을 마치면 원래 앱으로 돌아갑니다 |
| 내장 PDF 뷰어 | macOS 내장 PDF 엔진으로 그립니다. 전체 화면은 `F5`·`F11`·`⌃⌘F`·두 번 클릭, 열기는 `⌘O`입니다 |

macOS 설정은 `~/Library/Application Support/Inkboard`에, 캡처는 `~/Pictures/Inkboard`에 저장됩니다.
공증되지 않은 앱이라 처음 열 때 차단될 수 있습니다. 그러면 **시스템 설정 → 개인정보 보호 및 보안**의 아래쪽에서 **그래도 열기**를 누르세요(macOS 14는 Finder에서 Control-클릭 → **열기**).

## 1.2.2 변경 사항

- 알림과 확인 창을 툴바, 설정과 같은 모양으로 바꿨습니다. 지우기처럼 되돌릴 수 없는 일은 빨간 버튼으로 보이고, Enter를 눌러도 실행되지 않습니다.
- 설치 프로그램이 이전 버전을 알아보고 바로 업데이트합니다. 켜져 있는 Inkboard는 PDF 판서를 저장한 뒤 자동으로 닫고, 바로가기와 자동 실행 설정은 그대로 둡니다.
- 임시 폴더를 다른 드라이브로 옮겨 연결해 둔 PC에서 설치가 "오류 448"로 멈추던 문제를 고쳤습니다.

## 1.2.1 변경 사항

- **시계와 카운트다운** 화면에는 시간만 나옵니다. 카운트다운은 분·초를 정하고 재생 아이콘을 누르면 바로 줄어듭니다.
- **설정 패널**을 다시 정리하고 **모든 쪽 판서 지우기**를 추가했습니다. 지금 보는 PDF의 판서를 모든 쪽에서 지웁니다.
- 손상된 판서 파일이 있어도 그 쪽만 빈 쪽으로 시작하고 PDF 연동은 계속됩니다. 손상된 파일은 지우지 않고 이름을 바꿔 남깁니다.
- 시계나 영역 캡처 화면이 떠 있는 동안에도 PDF 판서를 저장합니다.
- GIF 저장에 실패하면 다시 저장할지 묻습니다. 그사이 쪽을 넘겼어도 같은 녹화로 저장합니다.
- 돋보기와 전체화면 확대를 Windows 10·11의 최신 화면 캡처 방식으로 바꿨습니다. **Windows 10은 2004 이상**이 필요합니다.

## 1.2.0 변경 사항

- **macOS판**을 새로 제공합니다. 판서, 툴바와 설정, 발표 효과, 캡처, 강의 시계, 내장 PDF 뷰어와 쪽별 판서, 단축키 설정을 Windows판과 같게 씁니다.
- macOS에서는 메뉴 막대 아이콘으로 실행 상태를 확인하고, 단축키에 `⌘ Command` 조합도 쓸 수 있습니다.

## 1.1.4 변경 사항

- **발표 도구** 한 버튼에서 스포트라이트, 돋보기, 전체화면 확대, 효과 끄기를 선택합니다.
- **강의 시계**에서 한국 시간과 카운트다운을 전체화면으로 전환합니다.
- **캡처**는 전체 화면과 드래그 영역 중 마지막 선택을 기억합니다. GIF에는 지운 획을 제외하고 남은 판서만 재생됩니다.
- **설정**에서 GIF 저장, 도형 자동 보정, PDF 자동 연동을 바로 바꾸고 단축키 충돌 건수를 확인합니다.
- 사라지는 펜과 레이저 포인터를 제거했습니다. 두 도구에 지정했던 단축키는 적용되지 않습니다.

## 빠른 시작

1. **판서와 화면 조작** — 앱을 실행하면 오른쪽에 툴바가 나타납니다. 펜으로 쓰고 커서 버튼을 누르면 필기를 남겨 둔 채 다른 프로그램을 조작할 수 있습니다.
2. **발표** — 툴바 두 번째 버튼을 누를 때마다 스포트라이트 → 돋보기 → 전체화면 확대 → 끄기 순으로 바뀝니다. 마우스를 올리면 네 아이콘 중 하나를 바로 고를 수 있습니다.
3. **강의 시간 관리** — 세 번째 버튼을 한 번 누르면 전체화면 KST 시계, 두 번 누르면 타이머가 열립니다. 분·초를 정한 뒤 아래 재생 아이콘을 누르면 바로 줄어듭니다. 한 번 더 누르거나 Esc로 닫습니다.
4. **PDF 필기** — 설정(⋯) → **PDF 열기**를 선택하면 각 페이지의 필기를 자동으로 저장합니다. PDF 원본은 변경하지 않습니다.

단축키가 다른 프로그램과 겹치면 **설정(⋯) → 단축키**에서 충돌 표시가 있는 기능을 선택해 키를 바꾸거나 해제하세요.

## 판서 과정을 GIF로 저장하기

1. **카메라**를 누르면 처음에는 판서 모니터 전체가 PNG로 저장됩니다. 마우스를 올려 카메라 또는 자르기 아이콘을 선택하면 바로 전체 캡처 또는 영역 선택이 시작됩니다. 다음 실행에도 마지막으로 고른 방식이 기본입니다.
2. **영역 캡처**에서는 정지 화면에서 원하는 부분을 드래그합니다. Esc 또는 우클릭으로 취소합니다. 두 방식 모두 최종 이미지를 클립보드에 복사합니다.
3. GIF도 필요하면 필기 전에 **설정(⋯) → GIF 함께 저장**을 켜세요. 기본은 꺼짐이며 선택은 앱을 다시 열어도 유지됩니다. 단축키는 `Ctrl + Alt + Shift + N`입니다. 켜져 있으면 카메라에 빨간 점이 나타납니다.
4. 저장에 성공하면 기존 판서는 다음 GIF의 첫 화면에 남고, 이후 작성한 획만 순서대로 나타납니다. **전체 삭제**를 누르면 빈 화면에서 다시 기록합니다. 지운 획과 지우는 동작은 GIF에 나오지 않습니다.

[![직각삼각형을 그리고 빗변의 길이를 구하는 판서 과정](docs/inkboard-example.gif)](docs/inkboard-example.gif)

[GIF 예제 열기](docs/inkboard-example.gif) · [같은 판서의 최종 PNG 보기](docs/inkboard-example.png)

| 캡처할 때의 상태 | 저장 결과 |
|---|---|
| 녹화 꺼짐 | 기존처럼 판서 모니터의 현재 화면을 PNG로 저장 |
| 녹화 중 | 같은 폴더에 `.gif`와 `.png`를 한 쌍으로 저장하고 다음 구간 녹화 |
| GIF 저장 중 | 계속 필기할 수 있습니다. 다음 캡처는 저장 표시가 사라진 뒤 누르세요. |
| 저장 실패 | 다시 저장할지 묻습니다. 저장 경로나 여유 공간을 확인하고 **예**를 누르면 같은 녹화로 다시 저장합니다. |

**배경과 재생 속도** — 투명 보드는 캡처 시점의 배경을 고정하고 그 위에 마지막에 남아 있는 필기만 획 단위로 재생합니다. 화이트보드와 다크보드는 보드 색을 씁니다. 녹화 중 캡처에는 시계, 툴바와 확대 효과가 포함되지 않습니다. GIF의 각 장면은 0.05~3초, 마지막 장면은 1.5초 동안 표시되며 반복 재생됩니다. 긴 대기는 짧아집니다.

**슬라이드나 PDF를 넘기기 전에 캡처하세요.** 움직이는 배경과 음성은 기록하지 않습니다. PDF 페이지를 전환하면 새 페이지에서 기록을 다시 시작합니다.

## 툴바

화면 오른쪽에 세로 툴바가 뜹니다. 버튼이 아닌 곳을 잡고 끌면 툴바를 옮길 수 있습니다.
작은 삼각형이 있는 버튼에 마우스를 올리면 선택 메뉴가 열립니다. 카메라를 클릭하면 선택된 방식으로 즉시 캡처합니다.

| 아이콘 | 이름 | 역할 |
|:---:|---|---|
| <img src="docs/icons/eye.svg" height="22" alt="eye"> | 보이기 | 판서 레이어 보이기 / 숨기기 (숨기면 <img src="docs/icons/eye-off.svg" height="22" alt="eye-off"> 주황색) |
| <img src="docs/icons/scan.svg" height="22" alt="스포트라이트"> <img src="docs/icons/zoom-in.svg" height="22" alt="돋보기"> | 발표 도구 | 스포트라이트 → 돋보기 → 전체화면 확대 → 끄기 |
| <img src="docs/icons/clock.svg" height="22" alt="clock"> <img src="docs/icons/timer.svg" height="22" alt="timer"> | 시계·타이머 | 한국 시간 → 타이머 → 닫기 |
| <img src="docs/icons/cursor.svg" height="22" alt="cursor"> | 커서 모드 | 판서는 그대로 두고 아래 프로그램을 클릭·조작 |
| <img src="docs/icons/move.svg" height="22" alt="move"> | 선택 | 그린 것을 잡아서 이동, 모서리 핸들로 크기 조절. 선택한 채로 색·굵기를 누르면 그 대상에 적용 |
| <img src="docs/icons/pen.svg" height="22" alt="pen"> <img src="docs/icons/highlighter.svg" height="22" alt="highlighter"> <img src="docs/icons/type.svg" height="22" alt="type"> | 펜 그룹 | **펜** / **형광펜**(반투명, 굵게) / **텍스트**(클릭한 곳에 글자 입력, Enter 줄바꿈, 바깥 클릭으로 확정) |
| <img src="docs/icons/line.svg" height="22" alt="line"> <img src="docs/icons/dashed.svg" height="22" alt="dashed"> <img src="docs/icons/arrow.svg" height="22" alt="arrow"> | 선 그룹 | **직선** / **점선** / **화살표**. Shift를 누르면 수평·수직·45°로 고정 |
| <img src="docs/icons/square.svg" height="22" alt="square"> <img src="docs/icons/circle.svg" height="22" alt="circle"> | 도형 그룹 | **사각형** / **원**. Shift를 누르면 정사각형·정원 |
| <img src="docs/icons/size.svg" height="22" alt="size"> | 굵기 | 5단계 (1.5 / 3 / 5 / 8 / 10). 텍스트는 16~48px(화면 배율 100% 기준) |
| <img src="docs/icons/square-dashed.svg" height="22" alt="square-dashed"> <img src="docs/icons/board.svg" height="22" alt="board"> | 보드 | **투명** / **화이트보드** / **다크보드** 전환 |
| <img src="docs/icons/undo.svg" height="22" alt="undo"> | 되돌리기 | 마지막 작업 취소 |
| <img src="docs/icons/redo.svg" height="22" alt="redo"> | 다시 실행 | 취소한 작업 복구 |
| <img src="docs/icons/eraser.svg" height="22" alt="eraser"> | 지우개 | 닿은 획을 통째로 지움. 펜 뒤쪽(지우개 끝)으로도 바로 지울 수 있음 |
| <img src="docs/icons/trash.svg" height="22" alt="trash"> | 전체 삭제 | 화면의 판서 모두 지우기 (되돌리기 가능). 연동된 PDF에서는 보이는 쪽만 지웁니다 |
| <img src="docs/icons/camera.svg" height="22" alt="camera"> | 캡처 | 일반 캡처는 PNG, 녹화 중에는 PNG + GIF 저장. 최종 이미지를 클립보드에 복사. 오른쪽 아래에 3초간 썸네일 (클릭하면 이미지 열기) |
| <img src="docs/icons/palette.svg" height="22" alt="palette"> | 색상 1~7 | 강의용으로 고른 부드러운 7색. **우클릭**하면 그 칸의 색 바꾸기 |
| <img src="docs/icons/custom-color.svg" height="22" alt="custom-color"> | 자유 색상 | 클릭하면 패널 고정: 추천 16색, 색상·명도 선택판, 색상 띠, <img src="docs/icons/pipette.svg" height="22" alt="pipette"> Windows 색 대화상자 |
| <img src="docs/icons/ellipsis.svg" height="22" alt="ellipsis"> | 설정 | 아래 설정 메뉴 열기 |

## 설정 메뉴

툴바 아래 **⋯**를 누르면 설정이 열립니다. 같은 버튼을 다시 누르거나 판서 화면을 누르면 닫힙니다.

| 항목 | 사용 방법 |
|---|---|
| PDF 열기 · PDF 자동 연동 | 문서 열기, 쪽마다 판서를 따로 불러오고 저장하기 |
| 모든 쪽 판서 지우기 | 지금 보는 PDF의 판서를 모든 쪽에서 지웁니다. PDF를 보지 않거나 자동 연동을 끄면 흐리게 표시됩니다. |
| 글꼴 · 도형 자동 보정 | 텍스트 글꼴 변경, 손으로 그린 도형 정리 |
| 기본 캡처 | 전체 화면 또는 영역 선택. 설정에서 바꾸면 캡처 없이 기본값만 변경됩니다. |
| 저장 폴더 | 현재 폴더를 열거나 다른 폴더로 변경 |
| GIF 함께 저장 · 최근 판서 재생 | PNG와 함께 판서 과정을 GIF로 저장, 판서 기록 재생 |
| 판서 화면 · 툴바 크기 | 모니터 번호와 크기(80~130%) 선택. 모니터가 하나면 판서 화면은 나오지 않습니다. |
| 확대 배율 · 조명 크기 | − / +로 조절합니다. 스포트라이트 사용 중에는 조명 크기가 나옵니다. |
| 단축키 | 단축키 변경. 다른 프로그램과 겹치면 충돌 건수가 나옵니다. |
| Inkboard 종료 | 앱을 닫습니다. 일반 화면 판서는 먼저 캡처하세요. |

기본 캡처와 세 스위치의 상태는 앱을 다시 열어도 유지됩니다.

## 일반 화면 판서와 발표 효과

PDF를 열지 않아도 앱을 실행하면 **투명 보드**가 켜집니다. 펜으로 바탕화면, 브라우저, PPT 위에 쓰고 **커서**를 선택하면 판서를 남겨 둔 채 아래 프로그램을 조작할 수 있습니다. 화면을 넘겨도 판서는 같은 자리에 남습니다. 내장 PDF 뷰어에서는 기본으로 페이지별 판서로 전환합니다.

세로 툴바의 눈 아이콘 바로 아래에 **발표 도구**가 있습니다. 버튼을 누르면 다음 효과로 넘어갑니다. 마우스를 올려 효과를 고르거나 빗금 친 원 <img src="docs/icons/ban.svg" height="18" alt="효과 끄기">을 누르세요. 이 버튼은 앱을 종료하지 않습니다.

- **스포트라이트**는 커서 주위의 원만 밝게 남깁니다. 켜져 있는 동안 설정(⋯)의 − / + 로 크기를 조절합니다.
- **돋보기**는 커서 주변을 원형으로 확대합니다.
- **화면 확대**는 선택한 모니터 전체를 커서 기준으로 확대합니다. 세 효과는 한 번에 하나만 켜집니다.
- 돋보기와 전체화면 확대가 켜져 있을 때만 숫자패드 `+` / `−`로 배율을 조절합니다. 기본 2배, 범위 1.5~5배, 한 번에 0.5배씩 바뀝니다. 숫자패드가 없으면 설정(⋯)의 − / + 버튼을 사용하세요.
- 커서가 판서 모니터를 벗어나면 효과가 잠시 숨겨집니다. **효과 끄기**는 판서를 유지하면서 확대와 스포트라이트를 끕니다.

## 강의 도구와 한국 시간

시계와 타이머는 툴바의 한 버튼으로 사용합니다. 도형 보정과 PDF 자동 연동은 **설정(⋯)**에 있습니다.

- **현재 시간**은 PC의 시간대와 관계없이 한국 시간(UTC+9)을 24시간 형식으로 표시합니다. 화면에는 시간만 나옵니다. 툴바의 시계 버튼을 다시 누르면 타이머로 바뀌고, Esc로 닫습니다.
- **타이머**는 기본 5분입니다. 분과 초를 클릭해 숫자를 입력하거나 각 숫자 아래의 − / + 로 조절하세요. 아래의 재생 아이콘이나 Enter를 누르면 바로 줄어듭니다. 가는 중에 화면을 누르면 멈추고, 다시 누르면 이어서 갑니다. 멈춘 화면의 되돌리기 아이콘은 처음 시간으로 돌립니다. 화면을 닫아도 카운트다운은 계속됩니다. 시간이 다 되면 00:00이 붉게 표시되고, 누르면 시간 설정으로 돌아갑니다.
- **도형 보정**은 한 획으로 그린 원·타원, 사각형, 화살표를 펜을 떼는 순간 정리합니다. 화살표는 몸통을 그린 다음 끝에서 양쪽 날개를 이어 그리세요. 기본은 꺼짐입니다.
- **최근 판서 재생**은 GIF 옵션이 켜져 있으면 현재 구간을 재생합니다. 꺼져 있으면 마지막으로 보관한 구간을 재생합니다.
- GIF를 끄거나 앱을 정상 종료하면 마지막 구간을 %APPDATA%\Inkboard\last-recording.json에 보관합니다. 화면 영상이나 음성은 기록하지 않습니다.

## 내장 PDF 뷰어

설정(⋯) → **PDF 열기**를 선택하면, Windows 내장 PDF 엔진을 쓰는 가벼운 뷰어가 판서 모니터에 최대화 창으로 뜹니다.
뷰어는 판서와 별도 창으로 돌아가므로 PDF 위에 그대로 판서하면 됩니다. 마지막으로 본 페이지를 기억합니다.

**PDF 자동 연동**은 기본으로 켜져 있습니다. 판서 앱이 실행 중이고 내장 뷰어가 판서 모니터 중앙을 덮고 있을 때 해당 페이지의 판서를 불러옵니다. 페이지를 넘기면 새 페이지의 판서가 표시되고 돌아오면 이전 필기가 복원됩니다. F11로 전체화면을 전환해도 페이지 크기에 맞춰 필기 위치를 조정합니다. PDF를 닫거나 설정에서 연동을 끄면 일반 화면 판서로 돌아갑니다.

PDF 원본은 그대로 유지하고 판서만 `%APPDATA%\Inkboard\notes\문서ID\페이지번호.json`에 자동 저장합니다. 문서 ID는 파일 경로로 계산합니다. 다른 경로로 옮기거나 이름을 바꾸면 별도 문서로 인식합니다. 같은 경로의 PDF를 교체하면 기존 판서가 표시됩니다. 브라우저나 다른 PDF 뷰어에서는 일반 화면 판서로 동작합니다.

같은 PDF를 빈 상태에서 다시 쓰려면 그 PDF를 보면서 **설정(⋯) → 모든 쪽 판서 지우기**를 누르세요. 확인 창에서 **예**를 누르면 그 PDF에 쓴 판서를 모든 쪽에서 지웁니다. 되돌릴 수 없습니다. 다른 PDF와 일반 화면의 판서는 그대로 남습니다.

| 키 | 기능 |
|---|---|
| → ↓ PageDown Space, 휠 아래 | 다음 페이지 |
| ← ↑ PageUp, 휠 위 | 이전 페이지 |
| Home / End | 처음 / 끝 |
| 숫자 + Enter | 해당 페이지로 이동 |
| F11 (또는 더블클릭) | 전체화면 |
| Ctrl+O / 파일 끌어다 놓기 | 다른 PDF 열기 |

명령줄에서 바로 열기: `Inkboard.exe --pdf "파일.pdf"`

## 알림 영역 아이콘

작업 표시줄 시계 옆에 파란 펜 아이콘이 생깁니다.

- **왼쪽 클릭**: 판서 레이어와 툴바를 맨 앞으로 (툴바가 숨겨져 있으면 다시 표시)
- **오른쪽 클릭**: 툴바 숨기기/보이기, 판서 숨기기/보이기, 종료

툴바를 숨긴 채 아이콘이 보이지 않으면 Inkboard를 한 번 더 실행하세요. 숨긴 툴바가 다시 나타납니다.

## 단축키

**설정(⋯) → 단축키**에서 기능을 선택하고 입력 칸에서 키 조합을 누른 뒤 **저장**하세요. 한 번에 한 기능씩 변경합니다. **해제** 또는 **기본값**을 누른 경우에도 저장을 눌러 적용합니다. 설정 창을 열면 발표 효과가 꺼지고 창을 닫을 때까지 전역 단축키가 정지됩니다.

Ctrl, Alt, Shift 중 하나 이상을 조합하거나 기능 키를 단독으로 사용합니다. F12는 제외됩니다. 충돌 표시가 있는 기능은 다른 조합을 지정하세요. 설정은 `%APPDATA%\Inkboard\shortcuts.txt`에 보관합니다.

기본 조합은 `Ctrl + Alt + Shift`와 아래 키입니다.

| 키 | 기능 | 키 | 기능 |
|---|---|---|---|
| C | 전체 화면 캡처 | W | 영역 드래그 캡처 |
| X | 전체 삭제 | | |
| D | 펜 ↔ 커서 | B | 보드 전환 |
| V | 판서 보이기/숨기기 | ] / [ | 굵게 / 가늘게 |
| Z / Y | 되돌리기 / 다시 실행 | . / , | 다음 / 이전 색 |
| P / E | 펜 / 지우개 | L / R | 선 / 도형 |
| T | 툴바 숨기기/보이기 | S | 스포트라이트 |
| M | 돋보기 | F | 화면 확대 |
| - / = | 배율 또는 조명 크기 줄이기 / 늘리기 | Q | 효과 끄기 |
| A | 도형 보정 | K | KST 시계 |
| U | 타이머 표시 / 숨기기 | G | 시작 / 일시정지 / 계속 |
| N | GIF 함께 저장 켜기 / 끄기 | O | 최근 녹화 재생 / 중지 |

펜 태블릿의 단축 버튼에 위 키 조합을 지정하면 펜만으로 조작할 수 있습니다.

## 빌드

```powershell
# Rust (stable, x86_64-pc-windows-gnu 또는 msvc)
cargo test --locked --release
cargo build --locked --release --bin inkboard     # target\release\inkboard.exe

# 설치형 + 포터블 (Inno Setup 6.7 이상 필요)
powershell -ExecutionPolicy Bypass -File installer\build.ps1
```

아이콘 다시 만들기: `cargo run --release --bin mkicon`

macOS (Xcode Command Line Tools와 Rust 필요):

```sh
cargo test --locked
sh installer/macos/build.sh              # dist/Inkboard.app, dist/Inkboard_macOS_<버전>.zip
rustup target add aarch64-apple-darwin x86_64-apple-darwin   # 겸용으로 만들 때 한 번만
sh installer/macos/build.sh --universal  # Apple Silicon + Intel 겸용
sh installer/macos/make-cert.sh          # 한 번만: 이 Mac 전용 서명 인증서 (다시 빌드해도 macOS 권한 유지)
```

macOS판은 Win32 함수와 같은 이름을 AppKit으로 구현한 층(`src/mac`)을 통해 공용 코드를 그대로 씁니다. 플랫폼 선택은 `src/sys.rs`에 있습니다.

## 설정 파일

`%APPDATA%\Inkboard`(macOS는 `~/Library/Application Support/Inkboard`)에 팔레트, 모니터, 글꼴, 캡처 폴더와 기본 방식, GIF 저장, 도형 보정, PDF 연동, 툴바 크기가 저장됩니다.
기본 저장 위치는 `%USERPROFILE%\Pictures\Inkboard`(macOS는 `~/Pictures/Inkboard`)입니다. 녹화 중 캡처하면 `2026-12-08 153012.png`와 `2026-12-08 153012.gif`가 함께 생깁니다. 이름이 겹치면 두 파일에 같은 번호를 붙입니다.

## 라이선스

- 코드: [MIT](LICENSE)
- [Monoplex KR](assets/fonts/LICENSE.md) 글꼴: SIL Open Font License 1.1
- [Inkboard UI](assets/fonts/LICENSE.md) 글꼴: SIL Open Font License 1.1 (IBM Plex Sans KR에서 설정에 쓰는 글자만 뽑은 것)
- [Lucide](https://lucide.dev) 아이콘: ISC License (앱과 이 문서의 아이콘)
- 앱에 들어 있는 라이브러리의 고지: [THIRD_PARTY_LICENSES.txt](installer/THIRD_PARTY_LICENSES.txt)
