"""배포할 실행 파일 그대로 PDF 뷰어만 띄웠다 닫는다. 숨은 데스크톱과 임시 설정 폴더를 쓴다. 사용: python -X utf8 viewer_check.py <exe>"""

import os, sys

here = os.path.dirname(os.path.abspath(__file__))
exe = sys.argv[1]
sys.argv = [sys.argv[0], exe, 'X']
src = open(os.path.join(here, 'smoke.py'), encoding='utf-8').read()
exec(compile(src[: src.index('\napp = start()')], 'smoke.py', 'exec'))
pdf = os.path.join(HOME, '확인.pdf')
make_pdf(pdf, 3)
for n in range(2):
    v = start(f'--pdf "{pdf}" --at -1280 3600')
    V = wait(lambda: find('InkboardPdf'), 8)
    check(bool(V), f'{n + 1}번째 뷰어 창')
    prop = lambda: (u.GetPropW(V, 'Inkboard.Page.v2') or 0) >> 32
    check(bool(wait(lambda: prop() > 0, 8)), f'쪽을 그림 {prop()}')
    was = prop()
    send(V, 0x100, 0x27, 0)
    check(bool(wait(lambda: prop() == was + 1, 5)), f'다음 쪽 {prop()}')
    # Ctrl+O: 뷰어의 키 상태를 Ctrl 누름으로 두고 연다
    t = u.GetWindowThreadProcessId(V, None)
    me = k.GetCurrentThreadId()
    keys = (C.c_ubyte * 256)()
    u.AttachThreadInput(me, t, True)
    keys[0x11] = 0x80
    u.SetKeyboardState(keys)
    u.PostMessageW(V, 0x100, 0x4F, 0)
    d = wait(dialog, 8)
    check(bool(d), f'Ctrl+O로 파일 열기 창 {d and d[2]}')
    keys[0x11] = 0
    u.SetKeyboardState(keys)
    u.AttachThreadInput(me, t, False)
    if d:
        time.sleep(0.5)
        u.PostMessageW(d[0], 0x111, 2, 0)
        check(bool(wait(lambda: not dialog(), 5)), '취소하면 닫힘')
    u.PostMessageW(V, 0x10, 0, 0)
    check(k.WaitForSingleObject(v.p, 5000) == 0 and code(v) == 0, f'정상 종료 (코드 {code(v)})')
    if code(v) == 259:
        k.TerminateProcess(v.p, 9)
print('결과:', '모두 통과' if not fails else fails)
