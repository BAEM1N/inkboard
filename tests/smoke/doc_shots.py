"""설명서에 넣을 그림을 실제 앱 화면에서 만든다. 숨은 데스크톱에서 돌아서 사용자의 화면과 설정은 건드리지 않는다.
사용: python -X utf8 tests/smoke/doc_shots.py [그림 폴더]   폴더를 주지 않으면 docs. run.py로 시험용 실행 파일을 먼저 만든다"""

import math, os, subprocess, sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

here = os.path.dirname(os.path.abspath(__file__))
root = Path(here).parents[1]
docs = Path(sys.argv[1] if len(sys.argv) > 1 else root / 'docs').resolve()
sys.argv = [sys.argv[0], str(root / 'target/smoke/release/inkboard.exe'), 'D']
src = open(os.path.join(here, 'smoke.py'), encoding='utf-8').read()
exec(compile(src[: src.index('\napp = start()')], 'smoke.py', 'exec'))
# 켜 둔 Inkboard와 단축키가 겹쳐 충돌로 보이지 않게 비운다
put('shortcuts.txt', ''.join(f'{i}=0\n' for i in range(1, 60)))

EDGE = r'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe'
pdf = os.path.join(HOME, '일차함수.pdf')
page = Path(here, 'lesson.html').as_uri()
subprocess.run([EDGE, '--headless=new', '--disable-gpu', f'--user-data-dir={HOME}\\edge', '--no-pdf-header-footer', f'--print-to-pdf={pdf}', page], capture_output=True, timeout=40)
assert os.path.exists(pdf), '예시 PDF를 만들지 못함'


class REGION(C.Structure):
    _fields_ = [('base', C.c_size_t), ('alloc', C.c_size_t), ('p0', C.c_size_t), ('size', C.c_size_t), ('state', W.DWORD), ('protect', W.DWORD), ('type', W.DWORD)]


k.VirtualQueryEx.argtypes = [W.HANDLE, C.c_size_t, C.c_void_p, C.c_size_t]
k.ReadProcessMemory.argtypes = [W.HANDLE, C.c_size_t, C.c_void_p, C.c_size_t, C.c_void_p]


def layer(h):
    """반투명 창의 그림. PrintWindow는 투명도를 빼고 주므로, 우리가 띄운 앱의 메모리에서 색이 같은 원본을 찾는다"""
    seen, at = grab(h)
    want = seen.convert('RGB').tobytes()
    n = seen.width * seen.height * 4
    a, m = 0, REGION()
    while k.VirtualQueryEx(app.p, a, C.byref(m), C.sizeof(m)):
        if m.state == 0x1000 and m.protect == 4 and n <= m.size < n + 0x10000:
            buf = C.create_string_buffer(n)
            if k.ReadProcessMemory(app.p, m.base, buf, n, None):
                if Image.frombuffer('RGB', seen.size, buf.raw, 'raw', 'BGRX', 0, 1).tobytes() == want:
                    return Image.frombuffer('RGBa', seen.size, buf.raw, 'raw', 'BGRa', 0, 1).convert('RGBA'), at
        a = m.base + m.size
    raise SystemExit(f'창의 원본 그림을 찾지 못함 {rect(h)}')


def grab(h):
    """창이 그린 그림"""
    l, t, r_, b = rect(h)
    w_, h_ = r_ - l, b - t
    dc = u.GetDC(h)
    m = g.CreateCompatibleDC(dc)
    hdr = (C.c_int32 * 10)(40, w_, -h_, 1 | 32 << 16, 0, 0, 0, 0, 0, 0)
    bm = g.CreateCompatibleBitmap(dc, w_, h_)
    old = g.SelectObject(m, bm)
    u.PrintWindow(h, m, 2)
    g.SelectObject(m, old)
    buf = C.create_string_buffer(w_ * h_ * 4)
    g.GetDIBits(m, bm, 0, h_, buf, hdr, 0)
    g.DeleteObject(bm)
    g.DeleteDC(m)
    u.ReleaseDC(h, dc)
    return Image.frombuffer('RGB', (w_, h_), buf.raw, 'raw', 'BGRX', 0, 1), (l, t)


g.CreateRectRgn.restype = W.HANDLE
g.GetRegionData.argtypes = [W.HANDLE, W.DWORD, C.c_void_p]
u.GetWindowRgn.argtypes = [W.HWND, W.HANDLE]


def shade(h):
    """스포트라이트 창: 투명도 166인 검정에서 창 모양대로 원을 뚫은 것(presenter.rs)"""
    l, t, r_, b = rect(h)
    area = g.CreateRectRgn(0, 0, 0, 0)
    assert u.GetWindowRgn(h, area) > 1
    n = g.GetRegionData(area, 0, None)
    buf = C.create_string_buffer(n)
    g.GetRegionData(area, n, buf)
    g.DeleteObject(area)
    im = Image.new('RGBA', (r_ - l, b - t))
    for i in range(int.from_bytes(buf.raw[8:12], 'little')):
        x0, y0, x1, y1 = (C.c_int32 * 4).from_buffer(buf, 32 + i * 16)
        im.paste((0, 0, 0, 166), (x0, y0, x1, y1))
    return im, (l, t)


def screen():
    """보이는 창을 아래부터 순서대로 겹친다"""
    base = Image.new('RGBA', (2560, 1440), (236, 238, 243, 255))
    wins = [V] if V else []
    byname = {w[1]: w[0] for w in windows() if w[3] and w[4] == app.pid}
    wins += [byname[n] for n in order() if n in byname]
    for h in wins:
        im, at = grab(h) if h == V else shade(h) if h == byname.get('InkboardShade') else layer(h)
        im = im.convert('RGBA')
        base.alpha_composite(im, (max(at[0], 0), max(at[1], 0)), (max(-at[0], 0), max(-at[1], 0)))
    return base.convert('RGB')


def save(im, name, width=None):
    if width and im.width > width:
        im = im.resize((width, round(im.height * width / im.width)), Image.LANCZOS)
    im.save(docs / name, optimize=True)
    print('  그림', name, im.size, (docs / name).stat().st_size // 1024, 'KB', flush=True)


def pen(p, t):
    hover({'Pen': 'PenGroup', 'Line': 'LineGroup', 'Shape': 'ShapeGroup'}[p])
    fly(p, 'Tool:' + t)
    hover('Clear')


def at(x, y):
    """PDF 쪽(1280×720)의 자리를 화면 자리로"""
    return X + x * Z, Y + y * Z


def draw(*pts):
    """점들을 부드럽게 잇는 획"""
    p = [pts[0], *pts, pts[-1]]
    out = []
    for i in range(1, len(p) - 2):
        a, b, c, d = p[i - 1 : i + 3]
        for n in range(8):
            t = n / 8
            out.append(tuple(0.5 * (2 * b[j] + (c[j] - a[j]) * t + (2 * a[j] - 5 * b[j] + 4 * c[j] - d[j]) * t * t + (3 * b[j] - a[j] - 3 * c[j] + d[j]) * t**3) for j in (0, 1)))
    stroke([at(*q) for q in out + [pts[-1]]])


HAND = {
    '0': [[(5, 0), (1, 4), (0, 11), (3, 18), (8, 17), (11, 10), (9, 3), (5, 0)]],
    '1': [[(2, 4), (6, 0), (6, 18)]],
    '2': [[(0, 4), (4, 0), (9, 2), (9, 7), (4, 13), (0, 18), (5, 17), (11, 18)]],
    '3': [[(1, 2), (6, 0), (9, 4), (4, 8), (10, 12), (7, 18), (0, 16)]],
    '4': [[(6, 0), (0, 11), (11, 11)], [(8, 6), (8, 19)]],
    '6': [[(8, 0), (2, 7), (1, 14), (5, 18), (10, 14), (7, 9), (2, 12)]],
    '9': [[(9, 3), (4, 0), (0, 5), (4, 9), (9, 4), (9, 10), (7, 19)]],
    'x': [[(0, 7), (4, 10), (9, 18)], [(9, 7), (4, 13), (0, 18)]],
    '=': [[(0, 8), (10, 7)], [(0, 13), (10, 12)]],
    '-': [[(0, 10), (9, 10)]],
    '+': [[(0, 10), (10, 10)], [(5, 5), (5, 15)]],
}


def write(text, x, y, k=1.7):
    for c in text:
        for s in HAND.get(c, []):
            draw(*[(x + a * k, y + b * k) for a, b in s])
        x += (16 if c != ' ' else 7) * k


def ring(x, y, rx, ry):
    draw(*[(x + rx * math.cos(a), y + ry * math.sin(a)) for a in [-2 + i * 0.42 for i in range(16)]])


def turn(n):
    send(V, 0x100, 0x27 if n > prop() >> 32 else 0x25, 0)
    check(bool(wait(lambda: prop() >> 32 == n, 5)), f'{n}쪽')
    time.sleep(0.5)


def prop():
    return u.GetPropW(V, 'Inkboard.Page.v2') or 0


NAMES = [
    ('Visible', '판서 보이기 / 숨기기'), ('PointerMenu', '발표 도구'), ('Clock', '시계와 타이머'), ('Tool:Cursor', '커서: 아래 프로그램 조작'), ('Tool:Select', '선택, 이동, 크기 조절'),
    ('PenGroup', '펜, 형광펜, 글자'), ('LineGroup', '직선, 점선, 화살표'), ('ShapeGroup', '사각형, 원'), ('SizeBtn', '굵기'), ('BoardGroup', '투명, 화이트보드, 다크보드'),
    ('Undo', '되돌리기'), ('Redo', '다시 실행'), ('Tool:Eraser', '지우개'), ('Clear', '전체 삭제'), ('Capture', '캡처'), ('Color:3', '색상'), ('More', '설정, PDF 열기, 화면 공유'),
]  # fmt: skip
INK, BACK, SOFT = (29, 36, 51), (244, 246, 250), (148, 158, 178)


def font(size):
    return ImageFont.truetype(r'C:\Windows\Fonts\malgun.ttf', size)


def on(im, back=BACK):
    base = Image.new('RGBA', im.size, back + (255,))
    base.alpha_composite(im)
    return base


V = viewer = None
app = start()
try:
    T = wait(lambda: find('InkboardToolbar'))
    O = wait(lambda: find('InkboardOverlay'))
    F = wait(lambda: find('InkboardFlyout'))
    u.SetPropW.argtypes = [W.HWND, W.LPCWSTR, W.HANDLE]

    def cursor(x, y):
        u.SetPropW(O, 'InkSmoke.Cursor', C.c_void_p(((int(x) & 0xFFFFFFFF) << 32) | (int(y) & 0xFFFFFFFF)))

    cursor(900, 700)
    wait(lambda: u.IsWindowVisible(T))
    send(T, 0)
    d = wait(dialog, 1.5)
    if d:  # 켜 둔 Inkboard와 단축키가 겹친다는 알림
        dismiss(d)
        wait(lambda: not dialog(), 3)

    # 툴바: 버튼마다 이름을 붙인다
    im = layer(T)[0]
    s = im.width / 64
    out = Image.new('RGBA', (round(im.width + 330 * s), im.height), BACK + (255,))
    out.alpha_composite(im, (0, 0))
    dr = ImageDraw.Draw(out)
    for n, name in NAMES:
        y = L['tb', n][1] * s if n != 'Color:3' else 615 * s
        dr.line([(im.width, y), (im.width + 20 * s, y)], fill=SOFT, width=2)
        dr.text((im.width + 28 * s, y), name, INK, font(round(14 * s)), anchor='lm')
    save(out.crop((0, 0, round(im.width + 260 * s), out.height)).convert('RGB'), 'inkboard-toolbar.png')

    # 펼침 메뉴
    rows = []
    for b, name in [('PointerMenu', '발표 도구'), ('PenGroup', '펜'), ('LineGroup', '선'), ('ShapeGroup', '도형'), ('SizeBtn', '굵기'), ('BoardGroup', '보드'), ('Capture', '캡처')]:
        hover(b)
        check(bool(wait(lambda: u.IsWindowVisible(F), 2)), f'{name} 메뉴')
        time.sleep(0.05)
        rows.append((name, layer(F)[0]))
    tb('Color:7')
    wait(lambda: u.IsWindowVisible(F), 2)
    color = layer(F)[0]
    tb('Color:7')
    label, w_ = round(90 * s), max(i.width for _, i in rows)
    high = max(sum(i.height for _, i in rows), color.height + round(40 * s))
    out = Image.new('RGBA', (label + w_ + round(40 * s) + color.width + round(16 * s), high), BACK + (255,))
    dr = ImageDraw.Draw(out)
    y = 0
    for name, i in rows:
        dr.text((round(16 * s), y + i.height / 2), name, INK, font(round(14 * s)), anchor='lm')
        out.alpha_composite(i, (label, y))
        y += i.height
    dr.text((label + w_ + round(56 * s), round(22 * s)), '자유 색상', INK, font(round(14 * s)), anchor='lm')
    out.alpha_composite(color, (label + w_ + round(40 * s), round(40 * s)))
    save(out.convert('RGB'), 'inkboard-menus.png')

    # 설정 패널
    tb('More')
    wait(lambda: u.IsWindowVisible(F), 2)
    save(on(layer(F)[0]).convert('RGB'), 'inkboard-settings.png')
    fly('More', 'UiScale:0')  # 화면 전체를 찍을 때는 툴바를 작게 둔다
    close_panel()

    # PDF를 열고 쪽의 자리를 찾는다
    viewer = start(f'--pdf "{pdf}" --at 900 700')
    V = wait(lambda: find('InkboardPdf'), 8)
    check(bool(V and wait(lambda: prop() >> 32 == 1, 8)), 'PDF 열림')
    u.ShowWindow(V, 9)
    # 창 둘레의 보이지 않는 테두리는 화면 밖으로 보낸다
    u.SetWindowPos(V, None, -13, 0, 2586, 1453, 0x14)
    time.sleep(1)
    im, (vx, vy) = grab(V)
    mid = [y for y in range(im.height) if im.getpixel((im.width // 2, y)) == (255, 255, 255)]
    row = (mid[0] + mid[-1]) // 2
    edge = [x for x in range(im.width) if im.getpixel((x, mid[0] + 8)) == (255, 255, 255)]
    X, Y, Z = vx + edge[0], vy + mid[0], (edge[-1] - edge[0]) / 1280
    print('  쪽 자리', X, Y, round(Z, 3), flush=True)

    # 1쪽 판서
    pen('Pen', 'Highlighter')
    tb('Color:4')
    draw((740, 266), (830, 264), (915, 266))
    pen('Pen', 'Pen')
    tb('Color:2')
    ring(300, 480, 20, 20)
    write('0 = 2x + 2', 800, 575)
    write('x = -1', 800, 628)
    draw((800, 672), (850, 669), (905, 673))
    time.sleep(0.7)
    save(screen(), 'inkboard-pdf.png', 1600)

    # 설정에서 PDF 열기
    tb('More')
    wait(lambda: u.IsWindowVisible(F), 2)
    s = (rect(T)[2] - rect(T)[0]) / 64
    x, y = L['More', 'OpenPdf']
    send(F, 0x200, 0, lp(x * s, y * s))
    full = screen()
    save(full.crop((1280, 0, 2560, 1440)), 'inkboard-pdf-open.png', 900)
    close_panel()

    # 2쪽과 돌아온 1쪽
    turn(2)
    tb('Color:6')
    write('9 - 3', 100, 480)
    draw((100, 523), (150, 521), (205, 523))
    write('4 - 1', 100, 535)
    write('= 2', 220, 505)
    time.sleep(0.7)
    two = screen()
    turn(1)
    one = screen()
    pair = Image.new('RGB', (2560 * 2 + 60, 1440), BACK)
    pair.paste(one, (0, 0))
    pair.paste(two, (2620, 0))
    save(pair, 'inkboard-pdf-pages.png', 1800)

    # 발표 효과와 시계
    cursor(*at(860, 280))
    key(17)
    time.sleep(0.4)
    save(screen(), 'inkboard-spotlight.png', 1280)
    key(22)
    key(26)
    TM = wait(lambda: find('InkboardTime'), 2)
    time.sleep(0.4)
    save(screen(), 'inkboard-clock.png', 1000)
    key(27)
    time.sleep(0.4)
    save(screen(), 'inkboard-timer.png', 1000)
    send(TM, 0x10)

    # 모든 쪽 판서 지우기 확인 창
    tb('More')
    x, y = L['More', 'ClearDoc']
    u.PostMessageW(F, 0x201, 1, lp(x * s, y * s))
    u.PostMessageW(F, 0x202, 0, lp(x * s, y * s))
    d = wait(dialog, 3)
    check(bool(d), '지우기 확인 창')
    if d:
        time.sleep(0.3)
        save(on(layer(d[0])[0]).convert('RGB'), 'inkboard-pdf-clear.png')
        dismiss(d)
        wait(lambda: not dialog(), 3)
finally:
    for p in (viewer, app):
        if p and code(p) == 259:
            k.TerminateProcess(p.p, 0)
print('결과:', '모두 통과' if not fails else fails)
sys.exit(bool(fails))
