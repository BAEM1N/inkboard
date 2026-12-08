<p align="center">
  <img src="assets/inkboard_256.png" width="96" alt="Inkboard">
</p>

<h1 align="center">Inkboard</h1>

<p align="center">강의·발표용 가벼운 화면 판서 앱 (Windows) · PDF 뷰어 내장</p>

Inkboard는 화면 위에 투명한 레이어를 띄워 PPT, PDF, 브라우저 등 **어떤 프로그램 위에서든** 펜으로 판서할 수 있게 해 주는 Windows 앱입니다.
Rust로 작성되어 메모리 약 50MB, 대기 중 CPU 사용률이 거의 0%입니다.
펜 태블릿(Windows Ink)의 고해상도 좌표를 직접 받아 부드럽게 그리고, 손바닥·손가락 터치는 무시합니다.

## 설치

[Releases](../../releases)에서 둘 중 하나를 받으세요.

| 파일 | 설명 |
|---|---|
| `Inkboard_Setup_x.y.z.exe` | 설치형. 시작 메뉴·바탕화면 바로가기, 제거 지원. 관리자 권한 불필요 |
| `Inkboard_Portable_x.y.z.exe` | 포터블. 설치 없이 exe 하나만 실행 |

> 코드 서명이 되어 있지 않아 처음 실행할 때 "Windows의 PC 보호" 창이 뜰 수 있습니다. **추가 정보 → 실행**을 누르세요.

요구 사항: Windows 10 / 11 (64비트)

## 툴바

화면 오른쪽에 세로 툴바가 뜹니다. 버튼이 아닌 곳을 잡고 끌면 툴바를 옮길 수 있습니다.
오른쪽 아래에 작은 삼각형이 있는 버튼은 **마우스를 올리면 옆에 종류 선택 패널**이 열리고, **클릭하면 다음 종류로 바로 전환**됩니다.

| 아이콘 | 이름 | 역할 |
|:---:|---|---|
| <img src="docs/icons/eye.svg" height="22" alt="eye"> | 보이기 | 판서 레이어 보이기 / 숨기기 (숨기면 <img src="docs/icons/eye-off.svg" height="22" alt="eye-off"> 주황색) |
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
| <img src="docs/icons/camera.svg" height="22" alt="camera"> | 캡처 | 판서 모니터를 PNG로 저장 + 클립보드 복사. 오른쪽 아래에 3초간 썸네일 (클릭하면 이미지 열기) |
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
## 내장 PDF 뷰어

설정(⋯) → 📄 문서 아이콘으로 PDF를 열면, Windows 내장 PDF 엔진을 쓰는 가벼운 뷰어가 판서 모니터에 최대화 창으로 뜹니다.
뷰어는 판서와 별도 창으로 돌아가므로 PDF 위에 그대로 판서하면 됩니다. 마지막으로 본 페이지를 기억합니다.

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

모두 `Ctrl + Alt + Shift` + 키 (다른 프로그램과 겹치지 않도록)

| 키 | 기능 | 키 | 기능 |
|---|---|---|---|
| C | 캡처 | X | 전체 삭제 |
| D | 펜 ↔ 커서 | B | 보드 전환 |
| V | 판서 보이기/숨기기 | ] / [ | 굵게 / 가늘게 |
| Z / Y | 되돌리기 / 다시 실행 | . / , | 다음 / 이전 색 |
| P / E | 펜 / 지우개 | L / R | 선 / 도형 |
| T | 툴바 숨기기/보이기 | | |

펜 태블릿의 단축 버튼에 위 키 조합을 지정하면 펜만으로 조작할 수 있습니다.

## 빌드

```powershell
# Rust (stable, x86_64-pc-windows-gnu 또는 msvc)
cargo build --release --bin inkboard     # target\release\inkboard.exe

# 설치형 + 포터블 (Inno Setup 6 필요)
powershell -ExecutionPolicy Bypass -File installer\build.ps1 -Version 1.0.0
```

아이콘 다시 만들기: `cargo run --release --bin mkicon`

## 설정 파일

`%APPDATA%\Inkboard`에 팔레트, 모니터, 글꼴, 캡처 폴더, 툴바 크기가 저장됩니다.
캡처 기본 위치는 `사진\Inkboard`이고, 파일 이름은 `2026-12-08 153012.png` 형식입니다.

## 라이선스

- 코드: [MIT](LICENSE)
- [Monoplex KR](assets/fonts/LICENSE.md) 글꼴: SIL Open Font License 1.1
- [Lucide](https://lucide.dev) 아이콘: ISC License (앱과 이 문서의 아이콘)
