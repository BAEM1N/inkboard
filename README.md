<p align="center">
  <img src="assets/inkboard_256.png" width="96" alt="Inkboard">
</p>

<h1 align="center">Inkboard</h1>

<p align="center">강의·발표용 가벼운 화면 판서 앱 (Windows) + 강의용 PDF 뷰어</p>

Inkboard는 화면 위에 투명한 레이어를 띄워 어떤 프로그램 위에서든 펜으로 판서할 수 있게 해 주는 Windows 앱입니다.
Rust로 작성되어 메모리 약 50MB, 대기 중 CPU 사용률이 거의 0%입니다.
펜 태블릿(Windows Ink)의 필압·고해상도 좌표를 직접 받아 부드럽게 그립니다.

## 주요 기능

- **판서**: 펜 / 형광펜 / 텍스트, 직선 / 점선 / 화살표, 사각형 / 원
- **지우개**: 획 단위로 지우기, 펜 뒤쪽(지우개 끝)으로 바로 지우기
- **선택 도구**: 그린 것을 잡아서 이동, 모서리 핸들로 크기 조절, 선택 후 색·굵기 변경
- **보드**: 투명 / 화이트보드 / 다크보드
- **모니터 선택**: 여러 모니터 중 하나에만 판서 레이어 표시
- **커서 모드**: 판서를 유지한 채 아래 프로그램 클릭
- **캡처**: 선택한 모니터를 PNG로 저장 + 클립보드 복사 + 썸네일 미리보기
- **색상**: 강의용으로 고른 부드러운 7색 + 자유 색상(컬러피커)
- **실행 취소 / 다시 실행**, 손바닥·손가락 터치 무시
- **알림 영역 아이콘**: 클릭하면 판서·툴바를 맨 앞으로, 우클릭 메뉴
- **Inkboard PDF**: Windows 내장 PDF 엔진을 쓰는 가벼운 PDF 뷰어. 툴바 설정(⋯)에서 열면 판서 중인 모니터에 바로 띄움

## 설치

[Releases](../../releases)에서 `Inkboard_Setup_x.y.z.exe`를 받아 실행하세요. 관리자 권한 없이 설치됩니다.

> 코드 서명이 되어 있지 않아 처음 실행할 때 "Windows의 PC 보호" 창이 뜰 수 있습니다. **추가 정보 → 실행**을 누르세요.

요구 사항: Windows 10 / 11 (64비트)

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

**Inkboard PDF**: `→ ↓ PageDown Space 휠` 다음, `← ↑ PageUp 휠` 이전, `Home/End`, 숫자 + `Enter`로 페이지 이동, `F11` 전체화면, `Ctrl+O` 열기

## 빌드

```powershell
# Rust (stable, x86_64-pc-windows-gnu 또는 msvc)
cargo build --release            # target\release\inkboard.exe, inkboard-pdf.exe

# 설치 파일 (Inno Setup 6 필요)
powershell -ExecutionPolicy Bypass -File installer\build.ps1 -Version 1.0.0
```

아이콘 다시 만들기: `cargo run --release --bin mkicon`

## 설정 파일

`%APPDATA%\Inkboard` 에 팔레트, 모니터, 글꼴, 캡처 폴더, 툴바 크기가 저장됩니다.
캡처 기본 위치는 `사진\Inkboard` 입니다.

## 라이선스

- 코드: [MIT](LICENSE)
- [Monoplex KR](assets/fonts/LICENSE.md) 글꼴: SIL Open Font License 1.1
- [Lucide](https://lucide.dev) 아이콘: ISC License
