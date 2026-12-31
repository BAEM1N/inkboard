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

# 옮기거나 바꾼 PDF. 판서는 앱이 쓰는 자리에 직접 만들어 둔다
def look(path, answer=None):
    """열어서 문서 번호를 읽고 닫는다. answer는 판서를 이어서 쓸지 묻는 창에 할 답"""
    v = start(f'--pdf "{path}" --at -1280 3600')
    V = wait(lambda: find('InkboardPdf'), 8)
    if answer:
        d = wait(dialog, 5)
        check(bool(d), f'내용이 바뀐 PDF는 묻는다: {texts(d[0]) if d else "없음"}')
        if d and answer == 'new':
            time.sleep(0.2)
            press_yes(d)
        elif d:
            u.PostMessageW(d[0], 0x100, 0x0D, 0)
    ok = wait(lambda: (u.GetPropW(V, 'Inkboard.Page.v2') or 0) >> 32 or (not answer and dialog()), 8)
    check(bool(ok) and not dialog(), f'{os.path.basename(path)} 열림')
    page, id_ = (u.GetPropW(V, 'Inkboard.Page.v2') or 0) >> 32, u.GetPropW(V, 'Inkboard.Doc.v1') or 0
    u.PostMessageW(V, 0x10, 0, 0)
    if k.WaitForSingleObject(v.p, 5000):
        k.TerminateProcess(v.p, 9)
    return id_, page


def ink(id_):
    d = os.path.join(CFG, 'notes', f'{id_:016x}')
    os.makedirs(d, exist_ok=True)
    open(os.path.join(d, '1.json'), 'w').write('{"version":1,"shapes":[{}],"faces":[]}')


first, page = look(pdf)
check(page == 3, f'마지막으로 본 쪽 {page}')
ink(first)
os.remove(os.path.join(CFG, 'documents.txt'))  # 1.3에서 올라온 것처럼
other = os.path.join(HOME, '다른 자료.pdf')
make_pdf(other, 5)
look(other)
os.makedirs(os.path.join(HOME, '2학기'))
moved = os.path.join(HOME, '2학기', '새 이름.pdf')
os.rename(pdf, moved)
check(look(moved) == (first, 3), '옮기고 이름을 바꿔도 같은 판서와 같은 쪽')
make_pdf(moved, 4)
check(look(moved, 'keep')[0] == first, 'Enter를 누르면 이어서 쓴다')
check(look(moved)[0] == first, '다시 묻지 않는다')
make_pdf(moved, 6)
new = look(moved, 'new')[0]
check(new not in (0, first) and look(moved)[0] == new, '새로 시작하면 다른 문서')
make_pdf(pdf, 4)
check(look(pdf)[0] == first, '원래 PDF를 다시 열면 앞서 쓴 판서')
print('결과:', '모두 통과' if not fails else fails)
