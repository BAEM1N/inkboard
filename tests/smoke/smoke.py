"""보이지 않는 데스크톱에서 Inkboard를 실제로 띄워 조작한다. 사용자의 화면과 설정은 건드리지 않는다."""

import ctypes as C, os, sys, time, json, glob, shutil
from ctypes import wintypes as W

u = C.WinDLL('user32', use_last_error=True)
k = C.WinDLL('kernel32', use_last_error=True)
ps = C.WinDLL('psapi')
HERE = os.path.dirname(os.path.abspath(__file__))
EXE = sys.argv[1]
PART = sys.argv[2]
ROUNDS = int(sys.argv[3]) if len(sys.argv) > 3 else 15
OUT = os.path.join(HERE, '..', '..', 'target', 'smoke-out')
OUT = os.path.abspath(OUT)
HOME = os.path.join(OUT, 'home' + PART)
CFG = os.path.join(HOME, 'Inkboard')
SHOTS = os.path.join(HOME, 'shots')
shutil.rmtree(HOME, ignore_errors=True)
os.makedirs(CFG)
os.makedirs(SHOTS)


def put(n, t):
    open(os.path.join(CFG, n), 'w', encoding='utf-8').write(t)


put('debug', '')
put('capture_dir.txt', SHOTS)
put('monitor.txt', '0,0,2560,1440')
LR = C.c_ssize_t
u.CreateDesktopW.restype = W.HANDLE
u.CreateDesktopW.argtypes = [W.LPCWSTR, C.c_void_p, C.c_void_p, W.DWORD, W.DWORD, C.c_void_p]
u.SetThreadDesktop.argtypes = [W.HANDLE]
u.FindWindowW.restype = W.HWND
u.FindWindowW.argtypes = [W.LPCWSTR, W.LPCWSTR]
u.FindWindowExW.restype = W.HWND
u.FindWindowExW.argtypes = [W.HWND, W.HWND, W.LPCWSTR, W.LPCWSTR]
u.SendMessageTimeoutW.restype = LR
u.SendMessageTimeoutW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM, W.UINT, W.UINT, C.POINTER(C.c_size_t)]
u.PostMessageW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM]
u.GetPropW.restype = W.HANDLE
u.GetPropW.argtypes = [W.HWND, W.LPCWSTR]
u.IsWindowVisible.argtypes = [W.HWND]
u.IsWindow.argtypes = [W.HWND]
u.IsWindowEnabled.argtypes = [W.HWND]
u.GetDpiForWindow.argtypes = [W.HWND]
u.GetWindowRect.argtypes = [W.HWND, C.POINTER(W.RECT)]
u.GetClassNameW.argtypes = [W.HWND, W.LPWSTR, C.c_int]
u.GetWindowTextW.argtypes = [W.HWND, W.LPWSTR, C.c_int]
u.EnumDesktopWindows.argtypes = [W.HANDLE, C.c_void_p, W.LPARAM]
u.GetGuiResources.argtypes = [W.HANDLE, W.DWORD]
u.GetWindowThreadProcessId.argtypes = [W.HWND, C.POINTER(W.DWORD)]
u.SetWindowPos.argtypes = [W.HWND, W.HWND, C.c_int, C.c_int, C.c_int, C.c_int, W.UINT]
u.SetProcessDpiAwarenessContext.argtypes = [C.c_void_p]
u.SetProcessDpiAwarenessContext(C.c_void_p(-4 & (2**64 - 1)))
desk = u.CreateDesktopW('InkSmoke' + PART, None, None, 0, 0x10000000, None)
assert desk
assert u.SetThreadDesktop(desk), C.get_last_error()


class SI(C.Structure):
    _fields_ = (
        [('cb', W.DWORD), ('r', W.LPWSTR), ('desk', W.LPWSTR), ('t', W.LPWSTR)]
        + [(f'a{i}', W.DWORD) for i in range(8)]
        + [('sw', W.WORD), ('cb2', W.WORD), ('r2', C.c_void_p), ('i', W.HANDLE), ('o', W.HANDLE), ('e', W.HANDLE)]
    )


class PI(C.Structure):
    _fields_ = [('p', W.HANDLE), ('t', W.HANDLE), ('pid', W.DWORD), ('tid', W.DWORD)]


class MEM(C.Structure):
    _fields_ = [('cb', W.DWORD), ('pf', W.DWORD)] + [
        (n, C.c_size_t) for n in ('pws', 'ws', 'qpp', 'qp', 'qpn', 'qn', 'pfu', 'ppfu', 'priv')
    ]


k.CreateProcessW.argtypes = [W.LPCWSTR, W.LPWSTR, C.c_void_p, C.c_void_p, W.BOOL, W.DWORD, C.c_void_p, W.LPCWSTR, C.c_void_p, C.c_void_p]
ps.GetProcessMemoryInfo.argtypes = [W.HANDLE, C.c_void_p, W.DWORD]
k.GetExitCodeProcess.argtypes = [W.HANDLE, C.POINTER(W.DWORD)]
k.WaitForSingleObject.argtypes = [W.HANDLE, W.DWORD]
k.TerminateProcess.argtypes = [W.HANDLE, W.UINT]
env = dict(os.environ, APPDATA=HOME, INK_SMOKE_ID=PART)
env.pop('INK_SMOKE_CLIPBOARD', None)
CLIP = u.GetClipboardSequenceNumber()
block = C.create_unicode_buffer('\0'.join(f'{a}={b}' for a, b in env.items()) + '\0\0')


def start(args='', **more):
    block = C.create_unicode_buffer('\0'.join(f'{a}={b}' for a, b in {**env, **more}.items()) + '\0\0')
    si = SI()
    si.cb = C.sizeof(SI)
    si.desk = 'InkSmoke' + PART
    pi = PI()
    assert k.CreateProcessW(
        EXE, C.create_unicode_buffer(f'"{EXE}" {args}'), None, None, False, 0x400, block, OUT, C.byref(si), C.byref(pi)
    ), C.get_last_error()
    return pi


def code(pi):
    c = W.DWORD()
    k.GetExitCodeProcess(pi.p, C.byref(c))
    return c.value


def find(c):
    return u.FindWindowW(c, None)


def wait(f, t=6, what=''):
    end = time.time() + t
    while time.time() < end:
        r = f()
        if r:
            return r
        time.sleep(0.02)
    return None


fails = []


def check(ok, what):
    print(('  통과 ' if ok else '  실패 ') + what, flush=True)
    if not ok:
        fails.append(what)


def send(h, m, w=0, l=0, t=8000):
    r = C.c_size_t()
    ok = u.SendMessageTimeoutW(h, m, w, l, 0, t, C.byref(r))
    if not ok:
        fails.append(f'응답 없음 msg={m:x}')
        d = dialog()
        print('  응답 없음', hex(m), w, l, C.get_last_error(), d and (d[2], texts(d[0])), flush=True)
    return r.value


def lp(x, y):
    return (int(y) & 0xFFFF) << 16 | (int(x) & 0xFFFF)


def rect(h):
    r = W.RECT()
    u.GetWindowRect(h, C.byref(r))
    return r.left, r.top, r.right, r.bottom


L = {}
for l in open(os.path.join(HERE, 'layout.tsv'), encoding='utf-8'):
    p, n, x, y = l.rstrip('\n').split('\t')
    L[p, n] = (float(x), float(y))


def tb(n, post=False):
    s = (rect(T)[2] - rect(T)[0]) / 64
    x, y = L['tb', n]
    f = u.PostMessageW if post else send
    f(T, 0x201, 1, lp(x * s, y * s))
    f(T, 0x202, 0, lp(x * s, y * s))


def hover(n):
    s = (rect(T)[2] - rect(T)[0]) / 64
    x, y = L['tb', n]
    send(T, 0x200, 0, lp(x * s, y * s))


def fly(p, n, post=False):
    s = (rect(T)[2] - rect(T)[0]) / 64
    x, y = L[p, n]
    F = find('InkboardFlyout')
    if not u.IsWindowVisible(F):
        fails.append(f'패널이 안 열림 {p} {n}')
        print('  패널이 안 열림', p, n)
        return
    f = u.PostMessageW if post else send
    f(F, 0x201, 1, lp(x * s, y * s))
    f(F, 0x202, 0, lp(x * s, y * s))


def key(i, post=False):
    (u.PostMessageW if post else send)(T, 0x312, i, 0)


def stroke(pts, gap=0.004):
    send(O, 0x201, 1, lp(*pts[0]))
    time.sleep(0.014)
    for p in pts[1:]:
        send(O, 0x200, 1, lp(*p))
    if gap:
        time.sleep(gap)
    send(O, 0x202, 0, lp(*pts[-1]))


def wave(x, y, n=40):
    import math

    return [(x + i * 6, y + 30 * math.sin(i * 0.4)) for i in range(n)]


def log():
    f = sorted(glob.glob(os.path.join(CFG, 'logs', 'input-*.log')))
    return open(f[-1], encoding='utf-8', errors='replace').read() if f else ''


def stage(name):
    d = dialog()
    if d:
        fails.append(f'{name} 앞에서 알림 창: {texts(d[0]) or d[2]}')
        print('  알림 창이 떠 있음:', d[2], texts(d[0]))
        dismiss(d)
        wait(lambda: not dialog(), 3)
    print(f'[{name}]', usage(app), flush=True)


def windows():
    out = []

    @C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
    def cb(h, _):
        c = C.create_unicode_buffer(128)
        t = C.create_unicode_buffer(256)
        u.GetClassNameW(h, c, 128)
        u.GetWindowTextW(h, t, 256)
        p = W.DWORD()
        u.GetWindowThreadProcessId(h, C.byref(p))
        out.append((h, c.value, t.value, bool(u.IsWindowVisible(h)), p.value))
        return True

    u.EnumDesktopWindows(desk, cb, 0)
    return out


def dialog():
    return next((w for w in windows() if w[1] in ('#32770', 'InkboardAlert') and w[3]), None)


def dismiss(d):
    """취소하거나 닫는다. 시스템 대화 상자와 앱의 알림 창 모두"""
    if d[1] == '#32770':
        u.PostMessageW(d[0], 0x111, 2, 0)
    else:
        u.PostMessageW(d[0], 0x10, 0, 0)


def press_yes(d):
    """알림 창의 맨 오른쪽 버튼을 마우스로 누른다"""
    l, t, r_, b = rect(d[0])
    s = u.GetDpiForWindow(d[0]) / 96
    at = lp(r_ - l - 72 * s, b - t - 45 * s)
    for m, w in ((0x200, 0), (0x201, 1), (0x202, 0)):
        u.PostMessageW(d[0], m, w, at)


def texts(h):
    t = C.create_unicode_buffer(1024)
    u.GetClassNameW(h, t, 128)
    if t.value == 'InkboardAlert':
        u.GetWindowTextW(h, t, 1024)
        return t.value
    out = []
    c = None
    while True:
        c = u.FindWindowExW(h, c, 'Static', None)
        if not c:
            return ' / '.join(out)
        t = C.create_unicode_buffer(512)
        u.GetWindowTextW(c, t, 512)
        if t.value:
            out.append(t.value.replace('\n', ' '))


def usage(pi):
    m = MEM()
    m.cb = C.sizeof(m)
    ps.GetProcessMemoryInfo(pi.p, C.byref(m), m.cb)
    return dict(gdi=u.GetGuiResources(pi.p, 0), user=u.GetGuiResources(pi.p, 1), mb=round(m.priv / 2**20, 1))


def make_pdf(path, n):
    objs = [
        '<</Type/Catalog/Pages 2 0 R>>',
        '<</Type/Pages/Count %d/Kids[%s]>>' % (n, ' '.join(f'{4 + 2 * i} 0 R' for i in range(n))),
        '<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>',
    ]
    for i in range(n):
        s = f'BT /F1 60 Tf 80 250 Td (Page {i + 1}) Tj ET'
        objs += [
            '<</Type/Page/Parent 2 0 R/MediaBox[0 0 800 450]/Resources<</Font<</F1 3 0 R>>>>/Contents %d 0 R>>' % (5 + 2 * i),
            f'<</Length {len(s)}>>stream\n{s}\nendstream',
        ]
    b = b'%PDF-1.4\n'
    off = []
    for i, o in enumerate(objs):
        off.append(len(b))
        b += f'{i + 1} 0 obj\n{o}\nendobj\n'.encode()
    x = len(b)
    b += f'xref\n0 {len(objs) + 1}\n0000000000 65535 f \n'.encode() + b''.join(f'{o:010} 00000 n \n'.encode() for o in off)
    b += f'trailer<</Size {len(objs) + 1}/Root 1 0 R>>\nstartxref\n{x}\n%%EOF'.encode()
    open(path, 'wb').write(b)


k.GlobalAlloc.restype = C.c_void_p
k.GlobalAlloc.argtypes = [W.UINT, C.c_size_t]
k.GlobalLock.restype = C.c_void_p
k.GlobalLock.argtypes = [C.c_void_p]
k.GlobalUnlock.argtypes = [C.c_void_p]


def drop(h, path):
    """파일을 끌어다 놓은 것과 같은 메시지"""
    b = (20).to_bytes(4, 'little') + bytes(12) + (1).to_bytes(4, 'little') + (path + '\0\0').encode('utf-16-le')
    m = k.GlobalAlloc(0x2042, len(b))
    C.memmove(k.GlobalLock(m), b, len(b))
    k.GlobalUnlock(m)
    if not u.PostMessageW(h, 0x233, m, 0):
        fails.append('파일을 놓지 못함')


u.GetTopWindow.restype = W.HWND
u.GetTopWindow.argtypes = [W.HWND]
u.GetWindow.restype = W.HWND
u.GetWindow.argtypes = [W.HWND, W.UINT]


def order():
    """보이는 우리 창을 아래에서 위로"""
    out = []
    h = u.GetTopWindow(None)
    p = W.DWORD()
    c = C.create_unicode_buffer(128)
    while h:
        u.GetWindowThreadProcessId(h, C.byref(p))
        u.GetClassNameW(h, c, 128)
        if (
            p.value == app.pid
            and u.IsWindowVisible(h)
            and (c.value.startswith('Inkboard') and c.value != 'InkboardStage' or c.value == '#32770')
        ):
            out.append(c.value)
        h = u.GetWindow(h, 2)
    return out[::-1]


RANK = {'InkboardOverlay': 0, 'InkboardShade': 1, 'InkboardPicture': 1, 'InkboardTime': 2}


def stacked(what, *need):
    n = order()
    r = [RANK.get(x, 3) for x in n]
    miss = [x for x in need if x not in n]
    check(r == sorted(r) and not miss, f'{what}: {" < ".join(x.replace("Inkboard", "") for x in n)}' + (f' (없음 {miss})' if miss else ''))


def close_panel():
    if u.IsWindowVisible(find('InkboardFlyout')):
        tb('More')
    if u.IsWindowVisible(find('InkboardFlyout')):
        tb('More')


g = C.WinDLL('gdi32')
for f in ('CreateCompatibleDC', 'CreateCompatibleBitmap', 'SelectObject'):
    getattr(g, f).restype = W.HANDLE
g.CreateCompatibleDC.argtypes = [W.HANDLE]
g.CreateCompatibleBitmap.argtypes = [W.HANDLE, C.c_int, C.c_int]
g.SelectObject.argtypes = [W.HANDLE, W.HANDLE]
g.DeleteObject.argtypes = [W.HANDLE]
g.DeleteDC.argtypes = [W.HANDLE]
g.GetDIBits.argtypes = [W.HANDLE, W.HANDLE, W.UINT, W.UINT, C.c_void_p, C.c_void_p, W.UINT]
u.GetDC.restype = W.HANDLE
u.GetDC.argtypes = [W.HWND]
u.ReleaseDC.argtypes = [W.HWND, W.HANDLE]
u.PrintWindow.argtypes = [W.HWND, W.HANDLE, W.UINT]


def shot(h, path):
    """창이 스스로 그린 그림을 파일로"""
    from PIL import Image

    l, t, r_, b = rect(h)
    w_, h_ = r_ - l, b - t
    dc = u.GetDC(h)
    m = g.CreateCompatibleDC(dc)
    bm = g.CreateCompatibleBitmap(dc, w_, h_)
    old = g.SelectObject(m, bm)
    ok = u.PrintWindow(h, m, 0)
    g.SelectObject(m, old)
    hdr = (C.c_int32 * 10)(40, w_, -h_, 1 | 32 << 16, 0, 0, 0, 0, 0, 0)
    buf = C.create_string_buffer(w_ * h_ * 4)
    g.GetDIBits(m, bm, 0, h_, buf, hdr, 0)
    g.DeleteObject(bm)
    g.DeleteDC(m)
    u.ReleaseDC(h, dc)
    Image.frombuffer('RGB', (w_, h_), buf.raw, 'raw', 'BGRX', 0, 1).resize((w_ // 4, h_ // 4)).save(path)
    print('   그림', os.path.basename(path), w_, h_, '성공' if ok else '실패')


app = start()
viewer = None
try:
    t0 = time.time()
    T = wait(lambda: find('InkboardToolbar'))
    O = wait(lambda: find('InkboardOverlay'))
    F = wait(lambda: find('InkboardFlyout'))
    u.SetPropW.argtypes = [W.HWND, W.LPCWSTR, W.HANDLE]
    u.RemovePropW.argtypes = [W.HWND, W.LPCWSTR]
    u.RemovePropW.restype = W.HANDLE

    def cursor(x, y):
        u.SetPropW(O, 'InkSmoke.Cursor', C.c_void_p(((x & 0xFFFFFFFF) << 32) | (y & 0xFFFFFFFF)))

    cursor(-1280, 3600)
    check(bool(T and O and F), '창이 만들어짐')
    wait(lambda: u.IsWindowVisible(T))
    print(f'  시작까지 {time.time() - t0:.2f}초')
    check(rect(O) == (0, 0, 2560, 1440), f'판서 화면 위치 {rect(O)}')
    r = rect(T)
    check(r[2] <= 2560 and r[0] > 2360 and 0 <= r[1], f'툴바 위치 {r}')
    send(T, 0)
    d = wait(dialog, 1.5)
    if d:
        check('충돌' in texts(d[0]), '다른 Inkboard가 켜져 있어 단축키 충돌 알림')
        dismiss(d)
        wait(lambda: not dialog(), 3)
    if PART == 'A':
        stage('판서')
        for i in range(12):
            stroke(wave(200 + (i % 4) * 320, 150 + (i // 4) * 120))
        n = log().count('stroke committed')
        check(n == 12, f'획 12개 중 {n}개 기록')
        for _ in range(5):
            tb('Undo')
        for _ in range(3):
            tb('Redo')
        for grp, p, names in [
            ('LineGroup', 'Line', ['Tool:Line', 'Tool:Dashed', 'Tool:Arrow']),
            ('ShapeGroup', 'Shape', ['Tool:Rect', 'Tool:Ellipse']),
            ('PenGroup', 'Pen', ['Tool:Highlighter', 'Tool:Pen']),
        ]:
            for i, t in enumerate(names):
                hover(grp)
                fly(p, t)
                hover('Clear')
                stroke([(300 + i * 200, 700), (340 + i * 200, 740), (420 + i * 200, 800)])
        n2 = log().count('stroke committed')
        check(n2 == n + 7, f'도구 7가지로 그음 {n2 - n}')
        tb('Tool:Eraser')
        stroke([(150, 150), (300, 150), (700, 170), (1400, 150)])
        tb('Tool:Select')
        stroke([(330, 720), (500, 600), (600, 620)])
        key(14)
        key(12)
        key(4)
        key(5)
        check(dialog() is None, '지우개, 선택, 색과 굵기 바꾸기')
        for c in range(8):
            tb(f'Color:{c}')
        fly('Color', 'Preset:5')
        s = (rect(T)[2] - rect(T)[0]) / 64
        for n_ in ('Sv', 'Hue'):
            x, y = L['Color', n_]
            send(F, 0x201, 1, lp(x * s, y * s))
            send(F, 0x200, 1, lp(x * s + 20, y * s + 10))
            send(F, 0x202, 0, lp(x * s + 20, y * s + 10))
        check(os.path.exists(os.path.join(CFG, 'palette.txt')), '고른 색 저장')
        tb('Color:7')
        tb('Color:7') if u.IsWindowVisible(F) else None
        stage('글자')
        hover('PenGroup')
        fly('Pen', 'Tool:Text')
        send(O, 0x201, 1, lp(500, 500))
        send(O, 0x202, 0, lp(500, 500))
        B = wait(lambda: find('InkboardTextBox'), 2)
        check(bool(B), '글자 상자 열림')
        if B:
            E = u.FindWindowExW(B, None, 'EDIT', None)
            for c in '판서 abc ★':
                send(E, 0x102, ord(c))
            send(O, 0x201, 1, lp(900, 900))
            send(O, 0x202, 0, lp(900, 900))
            B2 = find('InkboardTextBox')
            check(bool(B2) and B2 != B, '다른 곳을 눌러 확정하고 새 상자')
            if B2:
                E = u.FindWindowExW(B2, None, 'EDIT', None)
                send(E, 0x102, ord('x'))
                u.PostMessageW(E, 0x100, 0x1B, 0)
                check(wait(lambda: not find('InkboardTextBox'), 2), 'Esc로 닫힘')
        def box(x, y):
            send(O, 0x201, 1, lp(x, y))
            send(O, 0x202, 0, lp(x, y))
            b = wait(lambda: find('InkboardTextBox'), 2)
            return u.FindWindowExW(b, None, 'EDIT', None) if b else None
        def written(e):
            t = C.create_unicode_buffer(256)
            C.windll.user32.SendMessageW(W.HWND(e), 0x0D, 256, t)
            return t.value
        def close(e):
            u.PostMessageW(e, 0x100, 0x1B, 0)
            return wait(lambda: not find('InkboardTextBox'), 2)
        source = '**근** $\\frac{1}{2}$ \\#'
        E = box(300, 700)
        for c in source:
            send(E, 0x102, ord(c))
        close(E)
        E = box(306, 712)
        check(bool(E) and written(E) == source, '쓴 글을 누르면 원문을 고침')
        if E:
            send(E, 0x102, ord('!'))
            close(E)
        E = box(306, 712)
        check(bool(E) and written(E) == source + '!', '고친 글이 남음')
        if E:
            close(E)
        stage('설정 패널')
        tb('PenGroup')
        tb('More')
        check(bool(u.IsWindowVisible(F)), '패널 열림')
        for i in (0, 4, 3, 1, 2):
            fly('More', f'UiScale:{i}')
        check(open(os.path.join(CFG, 'toolbar_scale.txt')).read() == '2', '툴바 크기 저장')
        big = rect(F)
        t = time.time()
        fly('More', 'FontMenu')
        dt = time.time() - t
        check(dt < 1.5, f'글꼴 목록 여는 데 {dt * 1000:.0f} ms')
        small = rect(F)
        check(small != big and small[0] == big[0] and small[2] == big[2], f'글꼴 목록이 설정과 같은 자리에 같은 폭으로 열림 {big} {small}')
        fly('Font', 'Back')
        check(rect(F) == big, '돌아가기를 누르면 설정이 제자리에 다시 열림')
        fly('More', 'FontMenu')
        check(rect(F) == small, '글꼴 목록 다시 열기')
        fly('Font', 'Font:1')
        check('Malgun' in open(os.path.join(CFG, 'font.txt'), encoding='utf-8').read(), '글꼴 고르기')
        fly('Font', 'Font:0')
        check(not os.path.exists(os.path.join(CFG, 'font.txt')), '기본 글꼴로')
        tb('More')
        for m, want in [(1, None), (2, None), (0, None)]:
            tb('More')
            fly('More', f'Monitor:{m}')
            r = rect(O)
            t = rect(T)
            check(r[0] <= t[2] and t[2] <= r[2] + 40 and r[1] - 40 <= t[1], f'화면 {m + 1} 로 옮김 판서 {r} 툴바 {t}')
            stroke(wave(400, 400))
        mons = []
        for m in (0, 1, 2):
            tb('More')
            fly('More', f'Monitor:{m}') if m or True else None
            mons.append(rect(O))
            if rect(O) == (0, 0, 2560, 1440):
                break
        check(rect(O) == (0, 0, 2560, 1440), '원래 화면으로')
        if u.IsWindowVisible(F):
            tb('More')
        stage('판서 재생')
        notice = lambda: any(c == 'InkboardPicture' and v for _, c, _, v, _ in windows())
        key(29)
        hover('PenGroup')
        fly('Pen', 'Tool:Pen')
        stroke(wave(300, 300))
        time.sleep(0.3)
        stroke(wave(300, 500))
        check(notice(), '녹화 알림')
        key(29)
        check(not notice(), '녹화를 끄면 알림이 사라짐')
        tb('More')
        fly('More', 'Lesson:30')
        check(notice() and u.IsWindowVisible(F), '설정을 연 채 재생')
        check(wait(lambda: not notice(), 6), '재생이 끝나면 알림이 사라짐')
        fly('More', 'Lesson:30')
        check(notice(), '다시 재생')
        fly('More', 'Lesson:30')
        check(not notice(), '한 번 더 누르면 멈춤')
        fly('More', 'Lesson:30')
        stroke(wave(600, 600))
        check(not notice() and not u.IsWindowVisible(F), '재생 중에 그으면 멈추고 설정이 닫힘')
        stage('대화 상자')
        for n_, p in [('OpenPdf', 'More'), ('PickFolder', 'More'), ('Shortcuts', 'More')]:
            tb('More')
            fly(p, n_, post=True)
            if n_ == 'Shortcuts':
                w = wait(lambda: find('InkboardShortcuts'), 8)
                check(bool(w), '단축키 창 열림')
                if w:
                    # 둘째 줄을 고르고 F9를 누르면 바로 저장된다
                    for vk in (0x28, 0x28, 0x78):
                        send(w, 0x100, vk, 0)
                    keys = os.path.join(CFG, 'shortcuts.txt')
                    check(os.path.exists(keys) and '120' in open(keys).read(), '누른 단축키 저장')
                    send(w, 0x100, 0x28, 0)
                    send(w, 0x100, 0x08, 0)
                    check(bool(find('InkboardShortcuts')), '해제해도 창은 그대로')
                    u.PostMessageW(w, 0x10, 0, 0)
                    check(wait(lambda: not find('InkboardShortcuts'), 3), '단축키 창 닫힘')
            else:
                d = wait(dialog, 15)
                check(bool(d), f'{n_} 창 열림: {d[2] if d else ""}')
                if d:
                    time.sleep(0.3)
                    dismiss(d)
                    check(wait(lambda: not dialog(), 4), f'{n_} 창 닫힘')
            send(T, 0)
        stage('툴바 크기')
        mid = lambda: (rect(T)[1] + rect(T)[3]) // 2
        was = mid()
        tb('More')
        for i in (4, 0, 2):
            fly('More', f'UiScale:{i}')
            check(abs(mid() - was) <= 2 and rect(T)[1] >= 26, f'크기를 바꿔도 가운데 높이에 있고 제목줄을 가리지 않음 {rect(T)}')
        tb('More')
        stage('글꼴 목록')
        tb('More')
        fly('More', 'FontMenu')
        fly('Font', 'FontPick')
        fly('Fonts', 'FontPage:1')
        send(F, 0x20A, (-120 & 0xFFFF) << 16, 0)
        s = (rect(T)[2] - rect(T)[0]) / 64
        x, y = L['Fonts', 'Back']
        for m in (0x201, 0x202):
            send(F, m, 0, lp(x * s, (y + 43) * s))
        check(os.path.exists(os.path.join(CFG, 'font.txt')), '고른 글꼴 저장')
        fly('Fonts', 'Back')
        fly('Font', 'Back')
        stage('화면 공유')
        fly('More', 'ShareMenu')
        fly('Share', 'ShareOn')
        fly('Shared', 'SharePin')
        port = u.GetPropW(O, 'InkSmoke.Port')
        check(bool(port), f'공유 시작 {port}')
        if port:
            import urllib.request as web

            at = f'http://127.0.0.1:{port}/'
            page = web.urlopen(at, timeout=5).read().decode()
            check('<canvas>' in page, '보는 페이지')
            try:
                web.urlopen(at + 'frame?after=0&id=smoke', timeout=10)
                check(False, '암호 없이 화면이 보임')
            except web.HTTPError as e:
                check(e.code == 403, f'암호를 켜면 암호 없이는 볼 수 없음 {e.code}')
            check(json.load(open(os.path.join(CFG, 'capture.json')))['pin'], '암호를 묻는 설정이 남음')
            fly('Shared', 'SharePin')
            r = web.urlopen(at + 'frame?after=0&id=smoke', timeout=10)
            check(r.headers['X-Frame'].split(',')[1:] == ['2560', '1440'] and r.read(10)[8:] == b'\xff\xd8', '화면 그림')
            fly('Shared', 'ShareCopy')
            fly('Shared', 'ShareBig')
            w = find('InkboardTime')
            check(bool(w and u.IsWindowVisible(w)), '전체 화면 안내')
            l, t, r_, b = rect(w)
            send(w, 0x201, 1, lp((r_ - l) / 2, (b - t) * 0.13))
            box = find('InkboardNoteBox')
            check(bool(box and u.IsWindowVisible(box)), '과정명 입력 상자')
            if box:
                edit = u.FindWindowExW(W.HWND(box), None, 'Edit', None)
                for c in '과정 A':
                    send(edit, 0x102, ord(c), 0)
                send(edit, 0x100, 0x1B, 0)
                check(bool(wait(lambda: not find('InkboardNoteBox'), 3)), 'Esc로 입력 끝')
                notes = os.path.join(CFG, 'screen_notes.json')
                check(bool(wait(lambda: os.path.exists(notes) and '과정 A' in open(notes, encoding='utf-8').read(), 3)), '과정명 저장')
                check(bool(u.IsWindowVisible(w)), '입력을 마쳐도 안내는 그대로')
            send(w, 0x100, 0x1B, 0)
            check(not u.IsWindowVisible(w), 'Esc로 안내 닫힘')
            tb('More')
            fly('More', 'ShareMenu')
            fly('Shared', 'ShareOn')

            def closed():
                try:
                    web.urlopen(at, timeout=1)
                except OSError:
                    return True

            check(bool(wait(closed, 4)), '끄면 더 볼 수 없음')
        send(T, 0)
        stage('알림 영역 메뉴')
        send(T, 0x8005, 1, 0x205)
        w = find('InkboardMenu')
        check(bool(w and u.IsWindowVisible(w)), '메뉴 열림')
        if w:
            send(w, 0x100, 0x28, 0)
            send(w, 0x100, 0x0D, 0)
            check(not find('InkboardMenu') and not u.IsWindowVisible(T), '툴바 숨기기')
            send(T, 0x8005, 1, 0x202)
            check(bool(u.IsWindowVisible(T)), '아이콘을 누르면 툴바가 나옴')
    if PART == 'B':
        stage('발표 효과')
        for i, n_ in [(17, '스포트라이트'), (18, '돋보기'), (19, '전체 확대')]:
            t = time.time()
            key(i)
            t1 = time.time() - t
            key(22)
            t = time.time()
            key(i)
            t2 = time.time() - t
            time.sleep(0.3)
            d = dialog()
            print(f'   {n_} 처음 {t1 * 1000:.0f} ms, 다시 {t2 * 1000:.0f} ms, 알림:', texts(d[0]) if d else '없음', usage(app))
            if d:
                dismiss(d)
                wait(lambda: not dialog(), 3)
            key(21)
            key(20)
            key(22)
            send(T, 0)
        stage('시계')
        key(26)
        w = wait(lambda: find('InkboardTime'), 2)
        check(bool(w and u.IsWindowVisible(w)), '시계 열림')
        key(27)
        key(28)
        time.sleep(0.3)
        key(28)
        tb('Clock')
        if w and u.IsWindowVisible(w):
            key(26)
        for _ in range(3):
            if w and u.IsWindowVisible(w):
                send(w, 0x100, 0x1B, 0)
        check(not (w and u.IsWindowVisible(w)), '시계 닫힘')
        stage('창 순서')
        stacked('처음', 'InkboardOverlay', 'InkboardToolbar')
        tb('Visible')
        tb('Visible')
        tb('More')
        stacked('판서를 껐다 켜고 패널', 'InkboardFlyout')
        close_panel()
        for id_, name, win in [
            (17, '스포트라이트', 'InkboardShade'),
            (18, '돋보기', 'InkboardPicture'),
            (19, '전체 확대', 'InkboardPicture'),
        ]:
            key(id_)
            time.sleep(0.3)
            cursor(1360, 770)
            time.sleep(0.1)
            stacked(name, win, 'InkboardToolbar')
            tb('More')
            stacked(name + '와 패널', win, 'InkboardFlyout')
            close_panel()
            hover('PenGroup')
            fly('Pen', 'Tool:Text')
            send(O, 0x201, 1, lp(500, 500))
            send(O, 0x202, 0, lp(500, 500))
            stacked(name + '와 글자 상자', win, 'InkboardTextBox')
            B = find('InkboardTextBox')
            if B:
                u.PostMessageW(u.FindWindowExW(B, None, 'EDIT', None), 0x100, 0x1B, 0)
                wait(lambda: not find('InkboardTextBox'), 2)
            tb('Visible')
            tb('Visible')
            stacked(name + ' 중에 판서를 껐다 켬', win, 'InkboardToolbar')
            send(O, 0x7E, 32, lp(2560, 1440))
            stacked(name + ' 중에 화면 변경 신호', win, 'InkboardToolbar')
            key(22)
            check(win not in order(), name + ' 끔')
        key(17)
        time.sleep(0.2)
        # 색상 칸을 오른쪽 버튼으로 누르면 그 칸의 색을 고친다
        s = (rect(T)[2] - rect(T)[0]) / 64
        x, y = L['tb', 'Color:2']
        send(T, 0x204, 2, lp(x * s, y * s))
        check(bool(u.IsWindowVisible(find('InkboardFlyout'))), '색 패널')
        stacked('스포트라이트와 색 패널', 'InkboardShade', 'InkboardFlyout')
        fly('Color', 'Preset:0')
        tb('Color:2')
        stacked('색 패널을 닫은 뒤', 'InkboardShade', 'InkboardToolbar')
        key(22)
        key(26)
        TM = find('InkboardTime')
        stacked('시계', 'InkboardTime', 'InkboardToolbar')
        for _ in range(2):
            send(O, 0x7E, 32, lp(2560, 1440))
        stacked('시계를 띄운 채 화면 변경 신호', 'InkboardTime', 'InkboardToolbar')
        send(TM, 6, 1, 0)
        stacked('시계를 다시 활성', 'InkboardTime', 'InkboardToolbar')
        key(27)
        stacked('타이머', 'InkboardTime', 'InkboardToolbar')
        tb('More')
        check(not u.IsWindowVisible(TM), '툴바를 누르면 시계가 닫힘')
        stacked('시계를 닫고 패널', 'InkboardFlyout')
        close_panel()
        key(29)
        hover('PenGroup')
        fly('Pen', 'Tool:Pen')
        stroke(wave(300, 300))
        time.sleep(0.3)
        stacked('녹화 알림', 'InkboardPicture', 'InkboardToolbar')
        key(17)
        time.sleep(0.2)
        stacked('녹화 중 스포트라이트', 'InkboardShade', 'InkboardPicture')
        key(22)
        key(26)
        stacked('녹화 중 시계', 'InkboardTime')
        key(26)
        key(29)
        key(16)
        key(16)
        stacked('모두 숨겼다 다시', 'InkboardOverlay', 'InkboardToolbar')
        stage('캡처와 GIF')
        tb('Clear')
        hover('BoardGroup')
        fly('Board', 'Board:W')
        key(29)
        hover('PenGroup')
        fly('Pen', 'Tool:Pen')
        for i in range(3):
            stroke(wave(300 + i * 300, 300, 45), 0.05)
        key(1)
        g = wait(lambda: glob.glob(SHOTS + '/*.gif') and glob.glob(SHOTS + '/*.png'), 8)
        check(bool(g), 'PNG와 GIF 저장')
        wait(lambda: not dialog(), 0.5)
        toast = find('InkboardToast')
        check(wait(lambda: u.IsWindowVisible(toast), 3) is not None, '캡처 썸네일')
        key(30)
        time.sleep(0.4)
        key(30)
        stroke(wave(300, 500))
        key(31)
        w = wait(lambda: find('InkboardRegion'), 4)
        check(bool(w), '영역 선택 창')
        if w:
            send(w, 0x201, 1, lp(250, 220))
            for i in range(8):
                send(w, 0x200, 1, lp(250 + i * 100, 220 + i * 50))
            send(w, 0x202, 0, lp(1000, 600))
            check(wait(lambda: len(glob.glob(SHOTS + '/*.png')) == 2, 5) is not None, '영역 캡처 저장')
            from PIL import Image

            f = max(glob.glob(SHOTS + '/*.png'), key=os.path.getmtime)
            check(Image.open(f).size == (750, 380), f'영역 크기 {Image.open(f).size}')
            check(not find('InkboardRegion') or not u.IsWindowVisible(find('InkboardRegion')), '영역 선택 창 닫힘')
        check(bool(u.IsWindowVisible(T)), '캡처 뒤 툴바 다시 보임')
        wait(lambda: len(glob.glob(SHOTS + '/*.gif')) == 2, 5)
        key(29)
    if PART == 'C':
        stage('PDF')
        hover('BoardGroup')
        fly('Board', 'Board:T')
        tb('Clear')
        stroke(wave(300, 300))
        hover('Undo')
        hover('Clear')
        check(not u.IsWindowVisible(F), '휴지통에 마우스를 올려도 패널이 없음')
        tb('More')
        fly('More', 'ClearDoc')
        check(dialog() is None and u.IsWindowVisible(F), 'PDF를 보지 않을 때는 모든 쪽 판서 지우기를 눌러도 그대로')
        tb('More')
        check(not u.IsWindowVisible(F), '설정 닫힘')
        pdf = os.path.join(HOME, '강의 자료.pdf')
        make_pdf(pdf, 5)
        viewer = start(f'--pdf "{pdf}" --at -1280 3600')
        V = wait(lambda: find('InkboardPdf'), 6)
        check(bool(V), '뷰어 창')
        prop = lambda: (u.GetPropW(V, 'Inkboard.Page.v2') or 0)
        check(bool(wait(lambda: prop() >> 32 == 1, 8)), f'1쪽 알림 {prop() >> 32}')
        check(-10 <= rect(V)[0] < 2560 and -10 <= rect(V)[1] < 1440, f'뷰어가 판서 화면에 뜸 {rect(V)}')
        time.sleep(0.4)

        def notes():
            for n in range(20):
                try:
                    return {
                        os.path.basename(f): len(json.load(open(f, encoding='utf-8'))['shapes']) for f in glob.glob(CFG + '/notes/*/*.json')
                    }
                except (PermissionError, FileNotFoundError):  # 앱이 파일을 바꿔 넣는 순간과 겹침
                    if n == 19:
                        raise
                    time.sleep(0.02)

        stroke(wave(700, 500))
        stroke(wave(700, 700))
        check(wait(lambda: notes().get('1.json') == 2, 3), f'1쪽 판서 저장 {notes()}')
        send(V, 0x100, 0x27, 0)
        check(wait(lambda: prop() >> 32 == 2, 5), '2쪽으로')
        time.sleep(0.25)
        stroke(wave(900, 600))
        check(wait(lambda: notes().get('2.json') == 1, 3), f'2쪽 판서 저장 {notes()}')
        stroke(wave(900, 300))
        tb('Clock')
        clock = find('InkboardTime')
        saved_under = wait(lambda: notes().get('2.json') == 2, 3)
        check(saved_under and u.IsWindowVisible(clock), f'시계를 켜 둔 동안에도 저장 {notes()}')
        send(clock, 0x10)
        tb('Undo')
        check(wait(lambda: notes().get('2.json') == 1, 3), f'시계를 닫고 되돌리면 다시 저장 {notes()}')
        for v in (0x27, 0x27, 0x25, 0x25, 0x25):
            send(V, 0x100, v, 0)
        check(wait(lambda: prop() >> 32 == 1, 5), '빠르게 넘겨 1쪽으로')
        time.sleep(0.3)
        tb('Undo')
        stroke(wave(1200, 900))
        time.sleep(0.6)
        check(notes().get('1.json') == 3 and notes().get('2.json') == 1, f'되돌리기는 다른 쪽을 건드리지 않음 {notes()}')
        old = prop()
        l_, t_, r_, b_ = rect(V)
        u.SetWindowPos(V, None, 0, 0, (r_ - l_) * 3 // 4, (b_ - t_) * 3 // 4, 0x16)
        check(bool(wait(lambda: prop() >> 32 == 1 and prop() != old, 5)), '뷰어 크기를 바꾸면 쪽 위치를 다시 알림')
        time.sleep(0.5)
        tb('Undo')
        check(wait(lambda: notes().get('1.json') == 2, 3), f'크기를 바꾼 뒤에도 되돌리기가 됨 {notes()}')
        tb('Redo')
        check(wait(lambda: notes().get('1.json') == 3, 3), f'다시 하기 {notes()}')
        l_, t_, r_, b_ = rect(V)
        w0, h0 = r_ - l_, b_ - t_
        for i in range(80):
            z = 0.8 + 0.5 * abs((i % 20) - 10) / 10
            u.SetWindowPos(V, None, 0, 0, int(w0 * z), int(h0 * z), 0x16)
            time.sleep(0.012)
        u.SetWindowPos(V, None, 0, 0, w0, h0, 0x16)
        time.sleep(0.6)
        tb('Undo')
        ok = wait(lambda: notes().get('1.json') == 2, 3)
        tb('Redo')
        check(ok and wait(lambda: notes().get('1.json') == 3, 3), f'뷰어 창을 끌어 80번 크기를 바꿔도 되돌리기 기록이 남음 {notes()}')

        def text(t):
            hover('PenGroup')
            fly('Pen', 'Tool:Text')
            send(O, 0x201, 1, lp(700, 300))
            send(O, 0x202, 0, lp(700, 300))
            B = wait(lambda: find('InkboardTextBox'), 2)
            E = u.FindWindowExW(B, None, 'EDIT', None)
            for c in t:
                send(E, 0x102, ord(c))

        text('abc')
        tb('Undo')
        check(not find('InkboardTextBox'), '글자 상자가 열린 채 되돌리면 상자가 닫힘')
        time.sleep(0.6)
        check(notes().get('1.json') == 3, f'쓰던 글자만 되돌림 {notes()}')
        tb('Redo')
        check(wait(lambda: notes().get('1.json') == 4, 3), f'쓰던 글자 되살림 {notes()}')
        hover('PenGroup')
        fly('Pen', 'Tool:Pen')
        w_ = wave(800, 400)
        send(O, 0x201, 1, lp(*w_[0]))
        [send(O, 0x200, 1, lp(*q)) for q in w_[1:20]]
        send(V, 0x100, 0x27, 0)
        wait(lambda: prop() >> 32 == 2, 5)
        tb('Clear')
        time.sleep(0.7)
        check(notes().get('1.json') == 5 and not notes().get('2.json'), f'긋는 중에 쪽을 넘기고 모두 지우면 보이는 쪽만 지움 {notes()}')
        send(O, 0x202, 0, lp(*w_[20]))
        tb('Undo')
        check(wait(lambda: notes().get('2.json') == 1, 3), f'지운 쪽 되돌리기 {notes()}')
        names = [os.path.join(HOME, f'자료 {i}.pdf') for i in range(3)]
        [make_pdf(f, 3 + i) for i, f in enumerate(names)]
        doc = lambda: u.GetPropW(V, 'Inkboard.Doc.v1') or 0
        first = doc()
        drop(V, names[2])
        check(bool(wait(lambda: doc() not in (0, first) and prop() >> 32 == 1, 6)), '끌어다 놓은 PDF 열기')
        last = doc()
        for f in (names[0], names[1], pdf, names[0], names[2]):
            drop(V, f)
        time.sleep(1.5)
        check(doc() == last and prop() >> 32 == 1, f'여러 개를 잇달아 열어도 마지막 것이 남음 {prop() >> 32}')
        send(V, 0x100, 0x23, 0)
        check(wait(lambda: prop() >> 32 == 5, 5), f'마지막 PDF의 쪽 수가 맞음 {prop() >> 32}')
        drop(V, pdf)
        check(bool(wait(lambda: doc() == first and prop() >> 32 in (1, 2), 6)), '처음 PDF로 돌아옴')
        time.sleep(0.5)
        stage('판서를 담은 PDF')
        original = open(pdf, 'rb').read()
        tb('More')
        fly('More', 'SaveDoc', post=True)
        d = wait(dialog, 15)
        made = os.path.join(SHOTS, '강의 자료 (판서).pdf')
        check(bool(d) and '저장했습니다' in texts(d[0]), f'저장 알림 {texts(d[0]) if d else "없음"}')
        if d:
            dismiss(d)
            wait(lambda: not dialog(), 3)
        out = open(made, 'rb').read() if os.path.exists(made) else b''
        check(out.count(b'/SMask') == 2, f'판서가 있는 두 쪽에만 그림을 겹침 {out.count(b"/SMask")}')
        check(open(pdf, 'rb').read() == original, '원본 PDF는 그대로')
        broken = os.path.join(HOME, '못 읽는 자료.pdf')
        open(broken, 'wb').write(b'%PDF-1.4 no')
        bad = start(f'--save-pdf "{broken}" 1 "{os.path.join(SHOTS, "x.pdf")}"')
        check(k.WaitForSingleObject(bad.p, 8000) == 0 and code(bad) == 1, f'읽지 못하는 PDF는 실패로 끝남 {code(bad)}')
        check(not os.path.exists(os.path.join(SHOTS, 'x.pdf')), '실패하면 파일을 남기지 않음')
        stage('모든 쪽 판서 지우기')

        def docs():
            return {
                os.path.basename(d): {
                    os.path.basename(f): len(json.load(open(f, encoding='utf-8'))['shapes']) for f in glob.glob(d + '/*.json')
                }
                for d in glob.glob(CFG + '/notes/*')
            }

        def go(path, id_):
            drop(V, path)
            wait(lambda: doc() == id_ if id_ else doc() not in (0, first), 6)
            time.sleep(0.5)
            return doc()

        def turn():
            n = prop() >> 32
            send(V, 0x100, 0x27, 0)
            check(wait(lambda: prop() >> 32 == n + 1, 5), f'확인 창이 떠 있어도 {n + 1}쪽으로 넘어감')
            time.sleep(0.3)

        def wipe(button, meanwhile=None):
            tb('More')
            fly('More', 'ClearDoc', post=True)
            d = wait(dialog, 5)
            check(bool(d), f'확인 창: {texts(d[0]) if d else "없음"}')
            if not d:
                return
            check(not u.IsWindowEnabled(T), '확인 창이 떠 있으면 툴바는 눌리지 않음')
            stacked('확인 창', 'InkboardToolbar', 'InkboardAlert')
            if meanwhile:
                meanwhile()
            if button == 'Enter':
                u.PostMessageW(d[0], 0x100, 0x0D, 0)
            elif button == 'Tab':
                u.PostMessageW(d[0], 0x100, 0x09, 0)
                u.PostMessageW(d[0], 0x100, 0x0D, 0)
            else:
                press_yes(d)
            check(wait(lambda: not dialog(), 4), '확인 창 닫힘')
            check(u.IsWindowEnabled(T), '닫으면 툴바가 다시 눌림')
            send(T, 0)
            time.sleep(0.5)

        two = go(names[0], None)
        stroke(wave(700, 300))
        me, other = f'{first:016x}', f'{two:016x}'
        check(wait(lambda: docs().get(other) == {'1.json': 1}, 3), f'다른 PDF에도 판서 {docs()}')
        go(pdf, first)
        was = docs()
        check(len(was[me]) > 1, f'지우기 전 {was}')
        wipe('Enter')
        check(docs() == was, 'Enter를 누르면 지우지 않음')
        wipe('마우스', turn)
        check(docs() == {other: {'1.json': 1}}, f'예를 누르면 그 PDF의 판서만 모두 지움 {docs()}')
        tb('Undo')
        stroke(wave(800, 500))
        n = prop() >> 32
        check(wait(lambda: docs().get(me) == {f'{n}.json': 1}, 3), f'지운 뒤에는 새로 쓴 것만 저장 {docs()}')
        for v in (0x25, 0x27):
            send(V, 0x100, v, 0)
            time.sleep(0.6)
        check(docs().get(me) == {f'{n}.json': 1}, f'쪽을 넘겨도 지운 판서가 되살아나지 않음 {docs()}')
        wipe('Tab', lambda: go(names[0], two))
        check(docs() == {other: {'1.json': 1}}, f'묻는 동안 다른 PDF로 넘어가면 물어본 PDF만 지움 {docs()}')
        stroke(wave(700, 600))
        check(wait(lambda: docs().get(other) == {'1.json': 2}, 3), f'넘어간 PDF의 판서는 화면에도 그대로 {docs()}')
        go(pdf, first)
        tb('More')
        fly('More', 'ClearDoc')
        check(dialog() is None and not u.IsWindowVisible(F), '지울 판서가 없으면 묻지 않음')
        send(V, 0x100, 0x23, 0)
        check(wait(lambda: prop() >> 32 == 5, 5), '마지막 쪽')
        u.PostMessageW(V, 0x112, 0xF020, 0)
        time.sleep(0.5)
        u.PostMessageW(V, 0x112, 0xF120, 0)
        time.sleep(0.5)
        check(prop() >> 32 == 5, '최소화했다 되돌려도 같은 쪽')
        stroke(wave(500, 500))
        time.sleep(0.6)
        tb('More')
        u.PostMessageW(V, 0x10, 0, 0)
        check(k.WaitForSingleObject(viewer.p, 5000) == 0 and code(viewer) == 0, '뷰어 정상 종료')
        time.sleep(0.6)
        was = docs()
        fly('More', 'ClearDoc')
        check(dialog() is None and u.IsWindowVisible(F) and docs() == was, '설정을 연 채 PDF를 닫으면 지우기가 꺼짐')
        tb('More')
        check(
            '5' in open(CFG + '/pdf_pages.txt', encoding='utf-8').read().split('\t')[-1]
            or '4' in open(CFG + '/pdf_pages.txt', encoding='utf-8').read().split('\t')[-1],
            '마지막 쪽 기억',
        )
        tb('Undo')
        stage('그릴 수 없는 쪽')
        path = os.path.join(HOME, '깨진 쪽.pdf')
        make_pdf(path, 4)
        before = set(glob.glob(CFG + '/notes/*'))
        viewer = start(f'--pdf "{path}" --at -1280 3600', INK_SMOKE_BAD_PAGE='1')
        V = wait(lambda: find('InkboardPdf'), 6)
        check(bool(V), '뷰어 창')

        def saved():
            return {
                os.path.basename(f): len(json.load(open(f, encoding='utf-8'))['shapes'])
                for d in set(glob.glob(CFG + '/notes/*')) - before
                for f in glob.glob(d + '/*.json')
            }

        check(bool(wait(lambda: prop() >> 32 == 1, 8)), f'1쪽 {prop() >> 32}')
        time.sleep(0.4)
        stroke(wave(700, 300))
        check(wait(lambda: saved().get('1.json') == 1, 3), f'1쪽 판서 저장 {saved()}')
        send(V, 0x100, 0x27, 0)
        check(wait(lambda: prop() == 0, 5), '그리지 못한 쪽은 알리지 않음')
        time.sleep(0.5)
        shot(V, os.path.join(OUT, 'badpage.png'))
        stroke(wave(700, 500))
        time.sleep(0.8)
        check(saved() == {'1.json': 1}, f'그리지 못한 쪽의 판서가 앞 쪽에 섞이지 않음 {saved()}')
        send(V, 0x100, 0x27, 0)
        check(wait(lambda: prop() >> 32 == 3, 6), f'다음 쪽은 정상 {prop() >> 32}')
        time.sleep(0.3)
        shot(V, os.path.join(OUT, 'nextpage.png'))
        send(V, 0x100, 0x25, 0)
        time.sleep(0.5)
        send(V, 0x100, 0x25, 0)
        check(wait(lambda: prop() >> 32 == 1, 6), f'1쪽으로 돌아옴 {prop() >> 32}')
        for _ in range(9):
            for v in (0x27, 0x27, 0x25, 0x25):
                send(V, 0x100, v, 0)
                time.sleep(0.04)
        check(wait(lambda: prop() >> 32 == 1, 6), '여러 번 넘긴 뒤에도 정상')
        check(code(viewer) == 259, '뷰어 살아 있음')
        u.PostMessageW(V, 0x10, 0, 0)
        check(k.WaitForSingleObject(viewer.p, 5000) == 0 and code(viewer) == 0, '뷰어 정상 종료')
        time.sleep(0.3)
        stage('다시 실행, 화면 변경')
        key(16)
        check(not u.IsWindowVisible(T), '툴바 숨김')
        two = start()
        check(k.WaitForSingleObject(two.p, 5000) == 0 and code(two) == 0, '두 번째 실행은 바로 끝남')
        check(wait(lambda: u.IsWindowVisible(T), 2), '숨긴 툴바가 다시 보임')
        for _ in range(3):
            send(O, 0x7E, 32, lp(2560, 1440))
        check(rect(O) == (0, 0, 2560, 1440), '화면 변경 신호 뒤에도 제자리')
        stroke(wave(300, 300))
        tb('More')
        full = rect(F)
        tb('More')
        u.SetPropW(O, 'InkSmoke.One', 1)
        send(O, 0x7E, 32, lp(2560, 1440))
        tb('More')
        one = rect(F)
        check(one[3] - one[1] < full[3] - full[1], f'모니터가 하나면 판서 화면 줄이 없음 {one}')
        u.RemovePropW(O, 'InkSmoke.One')
        send(O, 0x7E, 32, lp(2560, 1440))
        check(rect(F) == full and u.IsWindowVisible(F), f'설정을 연 채 모니터를 꽂으면 패널이 화면 안에서 다시 놓임 {rect(F)}')
        fly('More', 'Lesson:25')
        fly('More', 'Lesson:25')
        tb('More')
        check(not u.IsWindowVisible(F), '설정 닫힘')
        stage('오래 쓰기')

        def round_():
            stroke(wave(300, 400, 20), 0)
            tb('Undo')
            hover('LineGroup')
            hover('Clear')
            tb('More')
            fly('More', 'FontMenu')
            tb('More')
            key(17)
            key(22)
            key(26)
            key(26)
            hover('PenGroup')
            fly('Pen', 'Tool:Text')
            send(O, 0x201, 1, lp(500, 500))
            tb('PenGroup')
            tb('BoardGroup')

        for _ in range(10):
            round_()
        a = usage(app)
        t = time.time()
        for _ in range(ROUNDS):
            round_()
        b = usage(app)
        print(f'  {ROUNDS}번 반복 전', a, '후', b, f'{time.time() - t:.1f}초')
        check(b['gdi'] - a['gdi'] < 8 and b['user'] - a['user'] < 4, '창과 그림 자원이 늘지 않음')
        check(dialog() is None, '남은 알림 창 없음')
        stage('확인 창을 띄운 채 종료')
        viewer = start(f'--pdf "{pdf}" --at -1280 3600')
        V = wait(lambda: find('InkboardPdf'), 6)
        wait(lambda: prop() >> 32 > 0, 8)
        time.sleep(0.5)
        was = docs().get(me)
        stroke(wave(600, 600))
        check(wait(lambda: docs().get(me) not in (None, was), 3), f'PDF에 판서 {docs()}')
        was = docs()
        tb('More')
        fly('More', 'ClearDoc', post=True)
        check(bool(wait(dialog, 5)), '확인 창')
        u.PostMessageW(T, 0x16, 1, 0)
        check(k.WaitForSingleObject(app.p, 6000) == 0 and code(app) == 0, f'PC 끄기 신호로 정상 종료 (코드 {code(app)})')
        check(docs() == was, f'답하지 않고 끝나면 지우지 않음 {docs()}')
        u.PostMessageW(V, 0x10, 0, 0)
        check(k.WaitForSingleObject(viewer.p, 5000) == 0 and code(viewer) == 0, '뷰어 정상 종료')

        def again():
            global app, T, O, F
            app = start()
            T, O, F = [wait(lambda: find(n)) for n in ('InkboardToolbar', 'InkboardOverlay', 'InkboardFlyout')]
            wait(lambda: u.IsWindowVisible(T))
            cursor(-1280, 3600)
            send(T, 0)

        def board(name):
            f = os.path.join(CFG, name)
            return len(json.load(open(f, encoding='utf-8'))['shapes']) if os.path.exists(f) else None

        again()
        print('[지난 판서]')
        stroke(wave(300, 300))
        stroke(wave(300, 600))
        check(bool(wait(lambda: board('board.json') == 2, 4)), f'쓰는 동안 저장 {board("board.json")}')
        k.TerminateProcess(app.p, 9)
        k.WaitForSingleObject(app.p, 3000)
        again()
        check(board('last-board.json') == 2 and board('board.json') is None, '갑자기 꺼진 뒤에도 지난 판서가 남음')
        tb('Undo')
        tb('More')
        fly('More', 'OldLoad')
        check(board('board.json') == 2 and board('last-board.json') is None, '불러오면 지금 판서가 됨')
        tb('Undo')
        check(bool(wait(lambda: board('board.json') == 0, 4)), '불러온 것을 되돌릴 수 있음')
        tb('Redo')
        u.PostMessageW(T, 0x10, 0, 0)
        check(k.WaitForSingleObject(app.p, 6000) == 0, '바로 꺼도 저장하고 끝남')
        again()
        check(board('last-board.json') == 2, f'정상 종료 뒤에도 남음 {board("last-board.json")}')
        tb('More')
        fly('More', 'OldErase', post=True)
        d = wait(dialog, 5)
        check(bool(d), f'지우기 전에 물음 {texts(d[0]) if d else "없음"}')
        if d:
            press_yes(d)
            wait(lambda: not dialog(), 4)
        send(T, 0)
        check(board('last-board.json') is None and not os.path.exists(os.path.join(CFG, 'last-recording.json')), '지난 판서와 재생 기록을 지움')
        tb('More')
        fly('More', 'OldErase')
        check(dialog() is None, '지울 것이 없으면 묻지 않음')
        tb('More')
    if code(app) == 259:
        stage('종료')
        if u.IsWindowVisible(find('InkboardFlyout')):
            tb('More')
        stroke(wave(300, 300))
        u.PostMessageW(T, 0x16, 1, 0)
        check(k.WaitForSingleObject(app.p, 6000) == 0 and code(app) == 0, f'PC 끄기 신호로 정상 종료 (코드 {code(app)})')
finally:
    for p in (viewer, app):
        if p and code(p) == 259:
            print('강제 종료', p.pid)
            k.TerminateProcess(p.p, 9)
now = u.GetClipboardSequenceNumber()
check(now == CLIP, f'클립보드를 건드리지 않음 {CLIP}→{now}')
crash = os.path.join(CFG, 'logs', 'crash.log')
check(not os.path.exists(crash), '오류 기록 없음')
if os.path.exists(crash):
    print(open(crash, encoding='utf-8').read())
sl = [l for l in log().splitlines() if 'slow:' in l]
print('느린 처리', len(sl), sl[:12])
print('파일', sorted(os.path.relpath(f, CFG) for f in glob.glob(CFG + '/**/*', recursive=True) if os.path.isfile(f)))
print('\n결과:', '모두 통과' if not fails else f'{len(fails)}개 실패: ' + '; '.join(fails))
