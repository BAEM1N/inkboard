# 동작 시험

보이지 않는 데스크톱에서 Inkboard를 실제로 띄워 조작합니다(Windows). 사용자의 화면, 설정, 클립보드는 건드리지 않습니다. Python 3과 Pillow가 필요합니다.

```
python -X utf8 tests/smoke/run.py              # 빌드하고 모두 돌린다. 시험만 1분쯤 걸린다
python -X utf8 tests/smoke/run.py --no-build   # 앞서 만든 실행 파일로 돌린다
```

- `smoke.py`: A 판서·글자·설정·재생·대화 상자, B 효과·시계·창 순서·캡처, C PDF·판서 담은 PDF·모든 쪽 지우기·재실행·지난 판서·모니터·오래 쓰기
- `viewer_check.py`: PDF 뷰어만 띄워 본다. 옮기거나 바꾼 PDF를 알아보는지도 본다. 배포할 실행 파일로도 돌릴 수 있다: `python -X utf8 tests/smoke/viewer_check.py 파일.exe`
- `setup_check.py`: 설치 프로그램으로 새로 설치, 켜 둔 채 업데이트, 제거를 해 본다. `run.py`를 먼저 돌려야 하고 Inno Setup이 필요하다. 등록 번호가 다른 시험용이라 설치해 둔 Inkboard와 섞이지 않는다
- `doc_shots.py`: 설명서 그림(`docs/inkboard-*.png`)을 실제 앱 화면에서 다시 만든다. 화면 모양을 바꿨으면 `run.py` 다음에 돌린다. 예시 PDF는 `lesson.html`을 Edge로 바꿔 쓴다
- `demo.py`: 기능 데모(`docs/demo`)의 GIF와 장면 그림을 한국어(`ko`)나 영어(`en`)로 만든다. 예시 PDF는 `demo-lesson.html`이고, 설명은 `docs/기능-데모.md`와 `docs/Demo-in-English.md`에 있다. PyMuPDF와 ffmpeg가 더 필요하다
- 시험용 실행 파일은 `--features smoke`로 만들고 `src/smoke.rs`의 갈고리를 켠다. 모니터는 늘 세 대로 꾸미고, 확대는 회색 그림으로 대신한다.
- 결과와 그림은 `target/smoke-out`에 남는다.
- `layout.tsv`는 버튼 자리표다. 배치를 바꾸면 단위 시험이 다시 만들라고 알려 준다.
- "클립보드를 건드리지 않음"은 시험하는 동안 다른 프로그램에서 복사해도 실패한다.
