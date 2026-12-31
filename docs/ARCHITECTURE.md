# Inkboard 코드 안내

고칠 곳을 찾고, 고칠 때 깨뜨리면 안 되는 것을 확인하는 문서입니다. `src`에 파일을 더하면 아래 표에도 한 줄 적습니다. 빠지면 시험이 실패합니다.

## 큰 그림

```
펜·마우스 → overlay → ink(도형) → canvas(다시 그리기) → surface → 화면
                         │
                         ├ tape(녹화) → export(PNG·GIF)
                         └ pages(PDF 쪽마다 저장) ← pdf · pdf_mac(따로 도는 뷰어)
toolbar · hotkeys · tray → main의 App → 위의 모든 것
```

- 앱 상태는 `main.rs`의 `App` 하나에 있고, 창 메시지는 모두 한 스레드에서 처리합니다. 다른 스레드에서 도는 것은 GIF 저장(`export.rs`), PDF 그리기(`pdf.rs`), 화면 공유(`share.rs`)뿐이고, 모두 `App`을 만지지 않습니다.
- PDF 뷰어는 같은 실행 파일을 `--pdf`로 켠 다른 프로세스입니다. 판서 앱에는 문서 번호, 쪽, 쪽의 자리만 알려 줍니다.
- 공용 코드는 Win32 함수를 그대로 부릅니다. macOS에서는 `src/mac`이 같은 이름의 함수를 AppKit으로 구현합니다.

## 파일

| 파일 | 하는 일 |
|---|---|
| `main.rs` | 앱 상태 `App`, 되돌리기, 모니터 전환, 시작과 종료 |
| `overlay.rs` | 판서 창. 펜과 마우스 입력을 획으로 바꾼다 |
| `touch.rs` | 떠 있는 펜이 만든 약한 입력을 거른다(Windows) |
| `ink.rs` | 도형의 모양과 그리는 법, 닿았는지 검사 |
| `correct.rs` | 도형 자동 보정 |
| `select.rs` | 선택, 이동, 크기 바꾸기 |
| `text.rs` | 글자 입력 상자와 글꼴 |
| `markup.rs` | 글자 도구에 쓴 마크다운과 LaTeX 수식의 배치. 수식은 latex-rust가 만든 SVG를 외곽선으로 바꾸고, 한글은 빈자리를 두었다가 우리 글꼴로 채운다 |
| `canvas.rs` | 바뀐 부분만 다시 그린다 |
| `surface.rs` | 레이어 창에 픽셀을 올린다 |
| `paint.rs` | 툴바와 패널을 그리는 도구 |
| `icons.rs` | 아이콘과 커서 |
| `toolbar.rs` | 툴바와 펼침 패널의 배치와 누름 처리, 타이머 |
| `settings.rs` | ⋯ 설정 패널과 글꼴 목록 |
| `pictures.rs` | 패널을 그림으로 뽑는 시험, 버튼 자리표 확인 |
| `hotkeys.rs` | 단축키를 눌렀을 때 할 일 |
| `shortcuts.rs` | 단축키 설정 창과 저장 |
| `tray.rs` | 알림 영역 아이콘과 메뉴 |
| `window.rs` | 창 만들기, 겹치는 순서, 키보드 빌리기, 알림 창 |
| `monitor.rs` | 모니터 목록과 판서할 모니터 |
| `presenter.rs` | 스포트라이트, 돋보기, 전체화면 확대 |
| `lens.rs` | 확대할 화면 읽기(Windows) |
| `time_screen.rs` | 시계와 카운트다운 |
| `lesson.rs` | 도형 보정, 녹화, PDF 연동을 켜고 끄기, 진행 알림 |
| `tape.rs` | 판서 녹화와 재생 |
| `export.rs` | 캡처, PNG와 GIF 저장 |
| `region.rs` | 영역 캡처할 부분 고르기 |
| `toast.rs` | 캡처 뒤의 썸네일 |
| `clipboard.rs` | 캡처와 공유 주소를 클립보드에 넣기 |
| `share.rs` | 화면 공유. 바뀐 부분만 JPEG로 보내는 HTTP 서버. 브라우저에서 보는 페이지는 `share.html` |
| `pages.rs` | PDF 쪽마다 판서를 바꾸고 저장하기 |
| `desk.rs` | 일반 화면 판서를 남겨 두고 다시 불러오기 |
| `save_pdf.rs` | 판서를 담은 PDF 만들기. 자기 자신을 `--save-pdf`로 켠 다른 프로세스에서 돈다 |
| `documents.rs` | 옮기거나 이름을 바꾼 PDF를 내용으로 알아보고 판서와 짝짓기 |
| `pdf.rs` | PDF 뷰어(Windows) |
| `pdf_mac.rs` | PDF 뷰어(macOS) |
| `config.rs` | 설정 파일 읽고 쓰기 |
| `alert.rs` | 앱 모양의 알림 창과 확인 창. 부를 때는 `window.rs`의 `warn`과 `ask`를 쓴다 |
| `dialogs.rs` | 파일과 폴더를 고르는 창 |
| `diag.rs` | 진단 기록 |
| `smoke.rs` | 동작 시험에서만 켜지는 갈고리 |
| `sys.rs` | Windows와 macOS 가운데 하나를 고르는 곳 |
| `mac/mod.rs` | macOS 층의 입구 |
| `mac/types.rs` | Win32와 같은 이름의 자료형과 상수 |
| `mac/win.rs` | 창, 메시지, 입력 |
| `mac/os.rs` | 단축키, 화면 읽기, 글꼴, 메뉴 막대 |
| `mac/zoom.rs` | 확대하거나 공유할 화면 읽기(ScreenCaptureKit) |
| `bin/mkicon.rs` | 앱 아이콘 만들기 |

## 지켜야 할 것

- **창 순서**: 모든 창의 주인은 판서 창이고, 순서는 `window.rs`의 `keep_top`이 정합니다. 창을 새로 만들면 여기에 넣습니다.
- **키보드**: 키보드를 쓰는 창은 `take_keys`와 `give_back_keys`로 감쌉니다. 그래야 닫은 뒤 원래 프로그램이 다시 입력을 받습니다.
- **판서를 고치는 명령**: 먼저 `App::ready`를 부릅니다. 긋던 획과 쓰던 글자를 확정하고 지금 보이는 쪽에 맞춥니다.
- **쪽 바꾸기**: `pages::sync` 안에서는 알림 창을 띄우지 않습니다. 떠 있는 동안에도 쪽이 넘어가기 때문입니다. `notices`에 적으면 타이머가 띄웁니다.
- **판서 저장**: `pages::autosave`는 화면을 덮는 창이 떠 있을 때도 불러야 합니다. 읽지 못한 파일은 덮어쓰지 않습니다. 손상된 파일은 `쪽.damaged번호.json`으로 치워 둡니다.
- **상태 빌리기**: `app()`과 PDF 뷰어의 `ui()`는 전역 상태를 고칠 수 있게 꺼냅니다. 이미 꺼낸 것이 있으면 다시 부르지 말고 인수로 넘깁니다.
- **픽셀 순서**: `Pixmap`에는 BGRA로 담습니다. 파일로 저장할 때만 RGBA로 바꿉니다.
- **확대 화면**: 확대한 그림은 일반 레이어 창에 그립니다. 그래야 화면 공유에도 보입니다.
- **설정 글자**: 패널 글꼴에는 쓰는 글자만 들어 있습니다. 문구에 새 글자를 넣으면 `assets/fonts/ui-font.py`로 다시 만듭니다.

## 자주 고치는 곳

| 하고 싶은 일 | 볼 곳 |
|---|---|
| 툴바 버튼 추가 | `toolbar.rs`의 `Act`, `tb_items`, `toolbar_click` |
| 설정 항목 추가 | `settings.rs`, 켜고 끄는 값이면 `lesson.rs` |
| 단축키 추가 | `shortcuts.rs`의 `HOTKEYS`, `hotkeys.rs`의 `handle_hotkey` |
| 그리기 도구 추가 | `ink.rs`의 `Tool`과 `draw_shape`, `overlay.rs` |
| 저장 형식 변경 | `pages.rs`의 `Saved`, `tape.rs`의 `Saved`. 예전 파일도 읽혀야 한다 |
| 새 Win32 함수 사용 | `mac/win.rs`나 `mac/os.rs`에도 같은 이름으로 구현 |

## 시험

| 명령 | 보는 것 |
|---|---|
| `cargo test --release` | 단위 시험. 창을 띄우지 않는다 |
| `cargo clippy --release --all-targets` | 경고가 없어야 한다 |
| `python -X utf8 tests/smoke/run.py` | 실제 창을 숨은 데스크톱에 띄워 조작한다(Windows). [설명](../tests/smoke/README.md) |
| `python -X utf8 tests/smoke/setup_check.py` | 설치, 업데이트, 제거(Windows). `installer`를 고쳤으면 돌린다 |
| `cargo test --release -- --ignored live --nocapture` | 실제 화면을 읽는 확대 기능(Windows) |
| `python -X utf8 tests/smoke/doc_shots.py` | 설명서의 툴바, 설정, PDF 그림을 실제 앱 화면에서 다시 만든다(Windows). `run.py`를 먼저 돌린다 |
| `python -X utf8 tests/smoke/demo.py ko` | 기능 데모의 GIF와 장면 그림을 다시 만든다(Windows). 영문은 `en`. `run.py`를 먼저 돌린다 |
| `INKBOARD_SHOTS=폴더 cargo test --release pictures` | 패널 모양을 그림으로 남기고 버튼 자리표를 다시 만든다 |

## 코드 지도

- [codegraph](https://github.com/colbymchenry/codegraph): 고치기 전에 영향받는 곳을 찾습니다. 처음에는 `codegraph init`, 그 뒤에는 `codegraph sync`. `codegraph impact 함수`, `codegraph callers 함수`, `codegraph explore "궁금한 것"`.
- [graphify](https://github.com/Graphify-Labs/graphify): 전체 구조를 그림으로 봅니다. `graphify update .`를 돌리면 `graphify-out/graph.html`이 생깁니다.

둘 다 이름으로 연결을 짐작하는 부분이 있습니다. 결과가 이상하면 코드를 직접 확인합니다. 만들어진 파일은 저장소에 올리지 않습니다.
