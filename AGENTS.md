# Inkboard 작업 규칙

강의 중에 쓰는 화면 판서 앱(Rust, Windows 10 2004 이상·11, macOS 14 이상)입니다. 멈추거나 판서를 잃지 않는 것이 가장 중요합니다.

1. 고치기 전에 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)의 "지켜야 할 것"을 읽습니다.
2. 함수나 자료형을 바꾸기 전에 `codegraph sync`와 `codegraph impact 이름`으로 영향받는 곳을 봅니다. 색인이 없으면 `codegraph init`을 먼저 돌립니다.
3. 고친 뒤에는 `cargo test --release`, `cargo clippy --release --all-targets`, `cargo check --target aarch64-apple-darwin --bins`를 돌립니다. 창이나 입력을 고쳤으면 `python -X utf8 tests/smoke/run.py`도 돌립니다.
4. 버그를 고치면 그 버그를 잡는 시험을 함께 넣습니다.
5. 폐기된(deprecated) 시스템 함수와 관리가 끊긴 라이브러리는 쓰지 않습니다. 라이브러리를 바꾸면 `installer/THIRD_PARTY_LICENSES.txt`도 고칩니다.
6. 레이저 포인터와 사라지는 펜은 일부러 뺀 기능입니다. 시계와 카운트다운 화면에는 설명 글자를 넣지 않습니다.
7. 주석과 문구는 쉬운 우리말로 씁니다. README는 소개와 다운로드만 짧게 두고, 사용법과 자세한 설명은 `docs`에 적습니다. `docs/*.md`를 main에 올리면 GitHub 위키에 자동으로 반영되므로 위키는 직접 고치지 않습니다. 새 문서는 `docs/Home.md` 목록에 넣고 `python -X utf8 tools/wiki.py`로 끊어진 링크를 확인합니다.
