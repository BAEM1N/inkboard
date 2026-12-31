"""기능 데모(docs/demo)의 GIF와 장면 그림을 실제 앱 화면에서 만든다. 숨은 데스크톱에서 돌아서 사용자의 화면과 설정은 건드리지 않는다.
사용: python -X utf8 tests/smoke/demo.py ko|en [그림 폴더]   폴더를 주지 않으면 docs/demo. 단축키가 겹치므로 Inkboard를 끄고 한 언어씩 돌린다. run.py로 시험용 실행 파일을 먼저 만든다
Pillow, PyMuPDF, ffmpeg, Edge가 필요하다. 숨은 데스크톱에서는 화면을 읽을 수 없어 돋보기, 화면 확대, 공유받는 화면은 앱과 같은 계산으로 합성하고 마우스 포인터도 그려 넣는다."""

import glob, math, os, re, shutil, subprocess, sys
from pathlib import Path

import pymupdf
from PIL import Image, ImageChops, ImageDraw, ImageFont

here = os.path.dirname(os.path.abspath(__file__))
root = Path(here).parents[1]
KO = sys.argv[1] == 'ko'
LANG = 'ko' if KO else 'en'
docs = Path(sys.argv[2] if len(sys.argv) > 2 else root / 'docs/demo').resolve()
sys.argv = [sys.argv[0], str(root / 'target/smoke/release/inkboard.exe'), 'Demo' + LANG]
src = open(os.path.join(here, 'smoke.py'), encoding='utf-8').read()
exec(compile(src[: src.index('\napp = start()')], 'smoke.py', 'exec'))
src = open(os.path.join(here, 'doc_shots.py'), encoding='utf-8').read()
exec(compile(src[src.index('class REGION') : src.index('NAMES = [')], 'doc_shots.py', 'exec'))
HAND['k'] = [[(1, 0), (1, 18)], [(9, 7), (2, 12), (10, 18)]]
put('toolbar_scale.txt', '1')


def two(ko, en):
    return ko if KO else en


EDGE = r'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe'
pdf = os.path.join(HOME, two('RAG와 Agent.pdf', 'RAG and Agents.pdf'))
lesson = Path(HOME, 'lesson.html')
text = Path(here, 'demo-lesson.html').read_text(encoding='utf-8')
lesson.write_text(re.sub(r'\[\[(.*?)\|(.*?)\]\]', lambda m: two(*m.groups()), text), encoding='utf-8')
subprocess.run([EDGE, '--headless=new', '--disable-gpu', f'--user-data-dir={HOME}\\edge', '--no-pdf-header-footer', f'--print-to-pdf={pdf}', lesson.as_uri()], capture_output=True, timeout=40)
assert os.path.exists(pdf), '예시 PDF를 만들지 못함'
original = open(pdf, 'rb').read()

FRAMES = Path(HOME, 'frames')
FRAMES.mkdir()
(docs / LANG).mkdir(parents=True, exist_ok=True)
for old in (docs / LANG).glob('*.png'):
    old.unlink()
frames, title, mouse = [], ['', ''], [1300, 700]
V = viewer = app = None
X, Y, Z = 0, 0, 2  # 보드에서는 화면을 1280×720으로 본다
zoom, hide, looking = None, None, (0, 0)


# 화면 만들기


def ours():
    """보이는 우리 창을 아래부터"""
    out, c, p = [], C.create_unicode_buffer(128), W.DWORD()
    h = u.GetTopWindow(None)
    while h:
        u.GetWindowThreadProcessId(h, C.byref(p))
        u.GetClassNameW(h, c, 128)
        if p.value == app.pid and u.IsWindowVisible(h) and c.value.startswith('Inkboard') and c.value != 'InkboardStage':
            out.append((h, c.value))
        h = u.GetWindow(h, 2)
    return out[::-1]


def lens(base, h):
    """확대 창의 회색 자리를 커서를 중심으로 늘린 화면으로 채운다. 창의 자리와 모양은 앱이 만든 것이다"""
    im, (l, t) = layer(h)
    x, y = looking
    big = base.convert('RGB').transform(im.size, Image.AFFINE, (1 / zoom, 0, x + (l - x) / zoom, 0, 1 / zoom, y + (t - y) / zoom), Image.BILINEAR)
    gray = ImageChops.difference(im.convert('RGB'), Image.new('RGB', im.size, (128, 128, 128))).convert('L').point(lambda v: 255 * (v < 6))
    im.paste(big, (0, 0), gray)
    return im, (l, t)


def picture(base, h, c):
    if c == 'InkboardShade':
        return shade(h)
    if c in ('InkboardTextBox', 'InkboardNoteBox'):
        return grab(h)
    if c == 'InkboardPicture' and zoom:
        im, at = grab(h)
        if im.getpixel((im.width // 2, im.height // 2)) == (128, 128, 128):
            return lens(base, h)
    try:
        return layer(h)
    except SystemExit:
        return grab(h)


def screen():
    base = Image.new('RGBA', (2560, 1440), (236, 238, 243, 255))
    for h, c in ([(V, '')] if V else []) + ours():
        im, (l, t) = grab(h) if h == V else picture(base, h, c)
        if l < 2560 and t < 1440:
            base.alpha_composite(im.convert('RGBA'), (max(l, 0), max(t, 0)), (max(-l, 0), max(-t, 0)))
    return base.convert('RGB')


def snap(ms=110, keep=None, near=None, im=None, arrow=True):
    """GIF의 한 장면. keep이 있으면 설명서 그림으로도 남기고, near가 있으면 그 창 둘레만 남긴다"""
    im = im or screen()
    if hide:
        part = im.crop(hide)
        im.paste(part.resize((14, 14)).resize(part.size, Image.NEAREST), hide[:2])
    if arrow:
        shape = [(0, 0), (0, 17), (4, 13.5), (7, 20), (10, 18.7), (7.2, 12.3), (12.5, 12)]
        shape = [(mouse[0] + a * 1.9, mouse[1] + b * 1.9) for a, b in shape]
        d = ImageDraw.Draw(im)
        d.polygon(shape, fill=(20, 22, 28))
        d.line(shape + shape[:1], fill='white', width=3)
    if keep:
        part = im
        if near:
            l, t, r_, b = rect(near)
            h = max(630, b - t + 60)
            w = h * 16 // 9
            x = min(max((l + r_ - w) // 2, 0), 2560 - w)
            y = min(max((t + b - h) // 2, 0), 1440 - h)
            part = im.crop((x, y, x + w, y + h))
        part.resize((1200, 675), Image.LANCZOS).quantize(200, dither=0).save(docs / LANG / f'{keep}.png', optimize=True)
    out = Image.new('RGB', (1280, 776), (28, 60, 131))
    out.paste(im.resize((1280, 720), Image.LANCZOS), (0, 0))
    d = ImageDraw.Draw(out)
    bold, plain = [ImageFont.truetype(rf'C:\Windows\Fonts\{f}.ttf', n) for f, n in (('malgunbd', 26), ('malgun', 23))]
    d.text((26, 748), title[0], 'white', bold, anchor='lm')
    d.text((52 + d.textlength(title[0], bold), 748), title[1], (214, 224, 250), plain, anchor='lm')
    file = FRAMES / f'{len(frames):04}.png'
    out.save(file)
    frames.append((file.name, ms))


def scene(ko, en):
    title[:] = two(ko, en)
    print('·', title[0], flush=True)


# 조작. 누른 자리로 포인터를 옮겨 둔다


def click(h, x, y, post=False):
    l, t = rect(h)[:2]
    mouse[:] = [l + x, t + y]
    f = u.PostMessageW if post else send
    f(h, 0x201, 1, lp(x, y))
    f(h, 0x202, 0, lp(x, y))


def spot(p, n):
    s = (rect(T)[2] - rect(T)[0]) / 64
    return L[p, n][0] * s, L[p, n][1] * s


def tb(n):
    click(T, *spot('tb', n))


def fly(p, n, post=False):
    check(bool(u.IsWindowVisible(F)), f'메뉴 {n}')
    click(F, *spot(p, n), post)


def over(p, n):
    x, y = spot(p, n)
    l, t = rect(F)[:2]
    mouse[:] = [l + x, t + y]
    send(F, 0x200, 0, lp(x, y))


def choose(button, p, n, keep=None, show=True):
    """펼침 메뉴에서 고른다. 화면을 모으는 동안 메뉴가 닫힐 수 있어 그림을 먼저 받아 둔다"""

    def opened():
        hover(button)
        wait(lambda: u.IsWindowVisible(F), 2)

    if show:
        opened()
        over(p, n)
        menu, place = layer(F)
        im = screen()
        if not u.IsWindowVisible(F):
            im = im.convert('RGBA')
            im.alpha_composite(menu, place)
            im = im.convert('RGB')
        snap(650, keep, F, im)
    opened()
    fly(p, n)
    hover('Clear')


def tool(n, **more):
    group = 'Line' if n in ('Line', 'Dashed', 'Arrow') else 'Shape' if n in ('Rect', 'Ellipse') else 'Pen'
    choose(group + 'Group', group, 'Tool:' + n, **more)


def size(n):
    choose('SizeBtn', 'Size', f'Size:{n}', show=False)


def more():
    if not u.IsWindowVisible(F):
        tb('More')
    wait(lambda: u.IsWindowVisible(F), 2)
    time.sleep(0.1)


def shut():
    close_panel()
    hover('Clear')


def look(x, y):
    global looking
    looking = (int(x), int(y))
    mouse[:] = looking
    u.SetPropW(O, 'InkSmoke.Cursor', C.c_void_p((looking[0] & 0xFFFFFFFF) << 32 | looking[1] & 0xFFFFFFFF))


def ink(pts, slow=None):
    """한 획. slow를 주면 긋는 도중도 찍고, 떼기 직전을 그 이름으로 남긴다"""
    send(O, 0x201, 1, lp(*pts[0]))
    time.sleep(0.014)
    for i, p in enumerate(pts[1:]):
        send(O, 0x200, 1, lp(*p))
        mouse[:] = p
        if slow and i == len(pts) // 2:
            snap(120)
    if slow:
        snap(400, slow)
    time.sleep(0.005)
    send(O, 0x202, 0, lp(*pts[-1]))
    snap()


def stroke(pts):
    ink(pts)


def straight(a, b, slow=None):
    ink([at(a[0] + (b[0] - a[0]) * i / 14, a[1] + (b[1] - a[1]) * i / 14) for i in range(15)], slow)


def rough(x, y, w, h):
    """손으로 그린 듯 삐뚤빼뚤한 사각형"""
    top = [(x + w * i / 10, y - i % 3 * 3) for i in range(11)]
    right = [(x + w + i % 2 * 4, y + h * i / 9) for i in range(1, 9)]
    low = [(x + w - w * i / 10, y + h + i % 3 * 3) for i in range(11)]
    left = [(x - i % 2 * 3, y + h - h * i / 9) for i in range(1, 9)]
    return [at(*p) for p in top + right + low + left]


def type_text(s, x, y, keep=None):
    p = at(x, y)
    click(O, *p)
    box = wait(lambda: find('InkboardTextBox'), 2)
    edit = u.FindWindowExW(box, None, 'EDIT', None)
    for c in s:
        send(edit, 0x102, ord(c))
    if keep:
        time.sleep(0.15)
        snap(900, keep, box)
    u.PostMessageW(edit, 0x100, 0x1B, 0)
    check(bool(wait(lambda: not find('InkboardTextBox'), 2)), '글자 확정')
    mouse[:] = [p[0] - 30, p[1] + 130]
    snap(500)


def launch():
    global app, T, O, F
    app = start()
    T, O, F = [wait(lambda: find(n)) for n in ('InkboardToolbar', 'InkboardOverlay', 'InkboardFlyout')]
    wait(lambda: u.IsWindowVisible(T))
    look(1300, 760)
    send(T, 0)
    d = wait(dialog, 1)
    if d:  # 단축키가 다른 프로그램과 겹친다는 알림
        print('  알림', texts(d[0]))
        dismiss(d)
        wait(lambda: not dialog(), 3)


def toast():
    return u.IsWindowVisible(find('InkboardToast'))


def shots():
    return len(glob.glob(SHOTS + '/*.png'))


def browser(im):
    """받는 사람의 브라우저 창"""
    out = Image.new('RGB', (2560, 1440), (226, 230, 239))
    d = ImageDraw.Draw(out)
    d.rounded_rectangle((250, 110, 2310, 1330), 18, fill=(43, 46, 53))
    d.text((290, 150), two('수강생 브라우저', "Attendee's browser"), 'white', ImageFont.truetype(r'C:\Windows\Fonts\malgun.ttf', 34), anchor='lm')
    out.paste(im.convert('RGB').resize((2020, 1136), Image.LANCZOS), (270, 185))
    return out


# 장면


def on_board():
    scene(('보드', '화이트보드를 켜고 수업을 시작'), ('Whiteboard', 'Start the class on a blank board'))
    choose('BoardGroup', 'Board', 'Board:W', '01-board')
    snap(700)
    scene(('GIF 함께 저장 · 도형 자동 보정', '설정에서 켜기'), ('Record GIF · Shape correction', 'Turn them on in settings'))
    more()
    fly('More', 'Lesson:29')
    snap(500)
    fly('More', 'Lesson:25')
    snap(1000, '02-settings', F)
    scene(('글꼴', '판서에 쓸 글꼴 고르기'), ('Font', 'Pick a font for typed notes'))
    fly('More', 'FontMenu')
    time.sleep(0.2)
    fly('Font', 'Font:4')
    time.sleep(0.2)
    snap(1000, '03-font', F)
    shut()
    scene(('글자', '마크다운으로 제목 쓰기'), ('Text', 'Type a heading in Markdown'))
    tb('Color:6')
    size(4)
    tool('Text')
    type_text(two('# 오늘 배울 것: RAG와 Agent', '# Today: RAG and Agents'), 90, 50, '04-text')
    scene(('도형 자동 보정', '손으로 대충 그리면 반듯하게'), ('Shape correction', 'Rough shapes become clean'))
    size(2)
    tool('Pen')
    tb('Color:3')
    ink(rough(180, 400, 240, 120), '05-shape-a')
    snap(500, '05-shape-b')
    ink(rough(780, 400, 240, 120))
    tb('Color:5')
    ink([at(600 + 120 * math.cos(-1.6 + i * 0.157), 240 + 58 * math.sin(-1.6 + i * 0.157) + i % 3) for i in range(41)])
    scene(('화살표 · 글자', '설명 덧붙이기'), ('Arrows and text', 'Add explanations'))
    tb('Color:6')
    size(4)
    tool('Text', show=False)
    for s, x, y in (('LLM', 574, 224), ('RAG', 273, 444), ('Agent', 862, 444)):
        type_text(s, x, y)
    tb('Color:2')
    size(2)
    tool('Arrow')
    straight((525, 300), (330, 392))
    straight((675, 300), (870, 392))
    tb('Color:6')
    size(3)
    tool('Text', show=False)
    type_text(two('- 문서를 찾아서 답한다', '- Finds documents, then answers'), 180, 550)
    type_text(two('- 도구를 쓰며 일한다', '- Gets work done with tools'), 780, 550)
    time.sleep(0.5)
    snap(1400, '06-arrow')


def replay():
    """캡처하면 그때까지 쓴 것이 재생의 첫 화면이 되므로 캡처보다 먼저 한다"""
    scene(('최근 판서 재생', '쓴 순서대로 다시 보기'), ('Replay', 'Watch the notes being written again'))
    notes = (0, 100, 2400, 1440)  # 녹화 알림과 툴바는 빼고 견준다

    def same(a, b):  # 글자 가장자리의 한두 점은 다시 그릴 때 달라질 수 있다
        return bool(a and b) and sum(ImageChops.difference(a, b).convert('L').histogram()[24:]) < 40

    whole, last, n = screen().crop(notes), None, 0
    key(30)
    end = time.time() + 45
    while not same(last, whole) and time.time() < end:
        im = screen()
        if not same(im.crop(notes), last):  # 쉬는 동안은 건너뛰고 그림이 바뀔 때만 담는다
            last, n = im.crop(notes), n + 1
            snap(350, '07-replay' if n == 5 else None, im=im, arrow=False)
    check(n > 5 and same(last, whole), f'끝까지 재생 {n}')
    snap(600)


def capture():
    scene(('캡처', '화면은 PNG로, 판서 과정은 GIF로 저장'), ('Capture', 'The screen as PNG, the writing as GIF'))
    key(1)
    check(bool(wait(lambda: glob.glob(SHOTS + '/*.gif') and shots(), 10)), 'PNG와 GIF 저장')
    wait(toast, 3)
    time.sleep(0.3)
    snap(1500, '08-capture')
    wait(lambda: not toast(), 6)
    scene(('영역 캡처', '끌어서 필요한 곳만'), ('Area capture', 'Drag over the part you need'))
    n = shots()
    key(31)
    w = wait(lambda: find('InkboardRegion'), 4)
    check(bool(w), '영역 선택 창')
    a, b = at(150, 370), at(1050, 600)
    send(w, 0x201, 1, lp(*a))
    for i in range(1, 7):
        mouse[:] = [a[j] + (b[j] - a[j]) * i / 6 for j in (0, 1)]
        send(w, 0x200, 1, lp(*mouse))
        if i % 2 == 0:
            snap(200)
    snap(900, '09-area')
    send(w, 0x202, 0, lp(*b))
    check(bool(wait(lambda: shots() > n, 6)), '영역 캡처 저장')
    wait(toast, 3)
    snap(800)
    wait(lambda: not toast(), 6)
    key(29)


def restart():
    scene(('다크보드', '판서는 그대로, 바탕만 바꾸기'), ('Dark board', 'Same notes, darker background'))
    choose('BoardGroup', 'Board', 'Board:D')
    time.sleep(0.3)
    snap(1100, '10-dark')
    scene(('지난 판서', '앱을 껐다 켜도 불러오기'), ('Previous notes', 'Bring them back after a restart'))
    time.sleep(0.6)
    u.PostMessageW(T, 0x10, 0, 0)
    check(k.WaitForSingleObject(app.p, 6000) == 0, '앱 종료')
    launch()
    tb('BoardGroup')
    snap(900)
    hover('Clear')
    more()
    over('More', 'OldLoad')
    snap(900, '11-previous-a', F)
    fly('More', 'OldLoad')
    shut()
    time.sleep(0.3)
    snap(1200, '11-previous-b')
    scene(('전체 삭제', '보드를 비우고 PDF로'), ('Clear all', 'Empty the board and move to the PDF'))
    tb('Clear')
    snap(600)
    choose('BoardGroup', 'Board', 'Board:T', show=False)


def open_pdf():
    global viewer, V, X, Y, Z
    scene(('PDF 열기', '쪽마다 판서를 따로 저장'), ('Open a PDF', 'Notes are kept separately for each page'))
    more()
    over('More', 'OpenPdf')
    snap(900, '12-open-a', F)
    shut()
    viewer = start(f'--pdf "{pdf}" --at 900 700')
    V = wait(lambda: find('InkboardPdf'), 8)
    check(bool(V and wait(lambda: prop() >> 32 == 1, 8)), 'PDF 열림')
    u.ShowWindow(V, 9)
    u.SetWindowPos(V, None, -13, 0, 2586, 1453, 0x14)  # 보이지 않는 테두리는 화면 밖으로
    time.sleep(1)
    im, (l, t) = grab(V)
    white = (255, 255, 255)
    ys = [y for y in range(im.height) if im.getpixel((im.width // 2, y)) == white]
    xs = [x for x in range(im.width) if im.getpixel((x, ys[0] + 8)) == white]
    X, Y, Z = l + xs[0], t + ys[0], (xs[-1] - xs[0]) / 1280
    snap(1000, '12-open-b')


def on_rag():
    def mark(s):
        r = pymupdf.open(pdf)[0].search_for(s)[0]
        y = (r.y0 + r.y1) * 2 / 3
        straight((r.x0 * 4 / 3 + 3, y), (r.x1 * 4 / 3 - 2, y))

    scene(('형광펜', '질문과 가까운 조각 표시'), ('Highlighter', 'Mark the chunks closest to the question'))
    tool('Highlighter')
    size(4)
    tb('Color:4')
    mark(two('취업규칙 제15조 연차', 'Leave policy, Article 15'))
    mark(two('휴가 신청 방법', 'How to request leave'))
    snap(500, '13-highlighter')
    scene(('펜', '손글씨로 k = 2'), ('Pen', 'Write k = 2 by hand'))
    tool('Pen', show=False)
    size(2)
    tb('Color:2')
    write('k = 2', 1090, 485)
    snap(500, '14-pen')
    scene(('직선', '빠지는 조각 지우기'), ('Line', 'Cross out the chunk that is dropped'))
    tool('Line')
    straight((606, 581), (1050, 581))
    snap(500, '15-line')
    scene(('원', '끌어서 그리기'), ('Ellipse', 'Drag to draw'))
    tool('Ellipse')
    straight((545, 548), (775, 652))
    snap(700, '16-ellipse')
    scene(('선택 · 이동 · 크기 조절', '잘못 놓은 원을 벡터 DB로'), ('Select, move, resize', 'Move the ellipse onto the vector DB'))
    tb('Tool:Select')
    snap(400)
    ink([at(*q) for q in [(660, 652), (600, 630), (540, 608), (480, 588), (401, 562)]], '17-select')
    gap = 6 * u.GetDpiForWindow(T) / 96  # 손잡이는 도형에서 조금 떨어져 있다
    a, b = at(516, 562), at(527, 573)
    ink([(a[0] + gap + (b[0] - a[0]) * i / 8, a[1] + gap + (b[1] - a[1]) * i / 8) for i in range(9)])
    scene(('색 바꾸기', '고른 도형의 색만 바꾸기'), ('Recolor', 'Change only the selected shape'))
    tb('Color:7')
    wait(lambda: u.IsWindowVisible(F), 2)
    fly('Color', 'Preset:9')
    time.sleep(0.2)
    snap(900, '18-color')
    tb('Color:7')
    hover('Clear')
    scene(('수식', '글자 상자에 LaTeX로'), ('Math', 'Type LaTeX in a text box'))
    tool('Text', show=False)
    tb('Color:2')
    size(4)
    type_text(r'$\cos\theta=\frac{q\cdot d}{\|q\|\|d\|}$', 600, 340, '19-math-a')
    snap(500, '19-math-b')
    scene(('지우개', '닿은 획을 통째로 지우기'), ('Eraser', 'Removes every stroke it touches'))
    size(2)
    tool('Pen', show=False)
    draw((90, 380), (130, 350), (170, 390), (210, 350), (250, 390))
    snap(500, '20-erase-a')
    tb('Tool:Eraser')
    draw((170, 330), (172, 370), (170, 410))
    snap(600, '20-erase-b')
    scene(('되돌리기 · 다시 실행', '지운 획을 되살렸다가 다시 지우기'), ('Undo · Redo', 'Bring the stroke back, then remove it again'))
    tb('Undo')
    snap(800, '21-undo')
    tb('Redo')
    snap(700)
    scene(('판서 숨기기', '원래 자료만 보고, 다시 누르면 돌아오기'), ('Hide notes', 'Show the page alone, then press again'))
    tb('Visible')
    time.sleep(0.2)
    snap(1000, '22-hide')
    tb('Visible')
    snap(700)


def on_agent():
    scene(('커서', '판서는 두고 PDF 조작, 쪽 넘기기'), ('Pointer', 'Keep the notes and turn the page'))
    tb('Tool:Cursor')
    snap(400)
    look(*at(700, 400))
    snap(400)
    turn(2)
    snap(900, '23-cursor')
    scene(('Agent 실행 순서', '쪽이 바뀌면 판서도 따로'), ('How an agent runs', 'Each page has its own notes'))
    tool('Pen', show=False)
    size(2)
    tb('Color:2')
    for n, x in (('1', 397), ('2', 632), ('3', 867)):
        write(n, x, 178)
    draw((875, 326), (850, 385), (640, 405), (430, 385), (405, 328))
    draw((390, 350), (404, 326), (424, 346))
    size(4)
    tool('Text', show=False)
    type_text(two('결과를 보고 다시 계획', 'Check the result, plan again'), two(525, 490), 412)
    snap(600, '24-agent')
    scene(('사각형 · 점선', '사람이 확인할 단계 표시'), ('Rectangle · Dashed line', 'Mark the step a person approves'))
    tb('Color:6')
    size(2)
    tool('Rect')
    straight((74, 554), (600, 598))
    tool('Dashed')
    straight((604, 576), (860, 576))
    size(4)
    tool('Text', show=False)
    type_text(two('실행 전에 사람이 확인', 'A person approves first'), 872, 562)
    snap(1200, '25-rectangle')
    scene(('쪽마다 따로 저장', '1쪽으로 돌아가도 그대로'), ('Saved per page', 'Page 1 is just as you left it'))
    time.sleep(0.4)
    turn(1)
    snap(1100, '26-page')


def present():
    global zoom
    scene(('스포트라이트', '설명할 곳만 밝게'), ('Spotlight', 'Light up only what you are explaining'))
    hover('PointerMenu')
    wait(lambda: u.IsWindowVisible(F), 2)
    snap(700)
    hover('Clear')
    key(17)
    for p in ((250, 272), (405, 400), (405, 512)):
        look(*at(*p))
        time.sleep(0.15)
        snap(350, arrow=False)
    snap(900, '27-spotlight', arrow=False)
    zoom = 2.0
    scene(('돋보기', '작은 글자 크게 보기'), ('Magnifier', 'Enlarge small text'))
    key(18)
    for p in ((1140, 280), (900, 430), (680, 492)):
        look(*at(*p))
        time.sleep(0.15)
        snap(350, arrow=False)
    snap(1000, '28-magnifier', arrow=False)
    scene(('화면 확대', '화면 전체를 2배로'), ('Screen zoom', 'Double the whole screen'))
    look(*at(640, 540))
    key(19)
    time.sleep(0.3)
    snap(1300, '29-zoom', arrow=False)
    key(22)
    zoom = None


def rest():
    scene(('시계', '쉬는 시간 문구 넣기'), ('Clock', 'Add a message for the break'))
    key(26)
    w = wait(lambda: find('InkboardTime'), 2)
    time.sleep(0.3)
    snap(700)
    l, t, r_, b = rect(w)
    click(w, (r_ - l) / 2, (b - t) * 0.206)
    box = wait(lambda: find('InkboardNoteBox'), 2)
    check(bool(box), '문구 상자')
    edit = u.FindWindowExW(box, None, 'Edit', None)
    for c in two('쉬는 시간', 'Break'):
        send(edit, 0x102, ord(c))
    send(edit, 0x100, 0x1B, 0)
    wait(lambda: not find('InkboardNoteBox'), 2)
    look(1300, 1000)
    time.sleep(0.3)
    snap(1200, '30-clock')
    scene(('타이머', '5분 뒤 다시 시작'), ('Timer', 'Back in five minutes'))
    key(27)
    time.sleep(0.3)
    snap(900)
    key(28)
    time.sleep(1.2)
    snap(900, '31-timer')
    time.sleep(1)
    snap(900)
    send(w, 0x100, 0x1B, 0)
    if u.IsWindowVisible(w):
        send(w, 0x10)


def share():
    global hide
    scene(('화면 공유', '같은 망의 브라우저에서 보기'), ('Screen sharing', 'Watch from a browser on the same network'))
    more()
    over('More', 'ShareMenu')
    snap(700)
    fly('More', 'ShareMenu')
    time.sleep(0.2)
    fly('Share', 'ShareOn')
    time.sleep(0.4)
    s = (rect(T)[2] - rect(T)[0]) / 64
    l, t = rect(F)[:2]
    hide = tuple(round(v) for v in (l + 20 * s, t + 132 * s, l + 332 * s, t + 365 * s))  # 이 PC의 주소와 QR
    snap(1300, '32-share-a', F, arrow=False)
    hide = None
    port = u.GetPropW(O, 'InkSmoke.Port')
    check(bool(port), '공유 시작')
    shut()
    title[1] = two('수강생 브라우저에 보이는 화면', 'What attendees see')
    snap(1500, '32-share-b', im=browser(screen()), arrow=False)
    more()
    fly('More', 'ShareMenu')
    time.sleep(0.2)
    fly('Shared', 'SharePin')
    page = os.path.join(HOME, 'pin.png')
    subprocess.run([EDGE, '--headless=new', '--disable-gpu', f'--user-data-dir={HOME}\\edge', '--window-size=1280,720', '--hide-scrollbars', '--timeout=4000', f'--screenshot={page}', f'http://127.0.0.1:{port}/'], capture_output=True, timeout=30)
    title[1] = two('암호를 켜면 여섯 자리를 물음', 'With a code on, attendees enter six digits')
    snap(1200, '32-share-c', im=browser(Image.open(page)), arrow=False)
    fly('Shared', 'ShareOn')
    shut()


def finish():
    scene(('툴바 크기', '80%부터 130%까지'), ('Toolbar size', 'From 80% to 130%'))
    more()
    fly('More', 'UiScale:4')
    time.sleep(0.3)
    snap(900, '33-size', F)
    fly('More', 'UiScale:1')
    time.sleep(0.3)
    scene(('단축키', '원하는 조합으로 바꾸기'), ('Shortcuts', 'Set your own key combinations'))
    fly('More', 'Shortcuts', post=True)
    w = wait(lambda: find('InkboardShortcuts'), 3)
    time.sleep(0.4)
    snap(1100, '34-shortcuts', w)
    u.PostMessageW(w, 0x10, 0, 0)
    time.sleep(0.3)
    scene(('판서 담아 PDF로 저장', '원본은 그대로, 판서가 담긴 새 PDF'), ('Save PDF with notes', 'A new PDF; the original is untouched'))
    more()
    over('More', 'SaveDoc')
    snap(900, '35-save-a', F)
    fly('More', 'SaveDoc', post=True)
    d = wait(dialog, 15)
    check(bool(d) and '저장했습니다' in texts(d[0]), '저장 알림')
    time.sleep(0.3)
    snap(1300)
    dismiss(d)
    wait(lambda: not dialog(), 3)
    made = os.path.join(SHOTS, f'{Path(pdf).stem} (판서).pdf')
    check(os.path.exists(made) and open(pdf, 'rb').read() == original, '판서 PDF가 생기고 원본은 그대로')
    book = pymupdf.open(made)
    check(len(book) == 2 and two('벡터 DB', 'Vector DB') in book[0].get_text(), '원래 글자를 찾을 수 있음')
    both = Image.new('RGB', (2560, 1440), (226, 230, 239))
    for i, p in enumerate(book):
        m = p.get_pixmap(dpi=200)
        both.paste(Image.frombytes('RGB', (m.width, m.height), m.samples).resize((1220, 686), Image.LANCZOS), (40 + i * 1260, 377))
    title[1] = two('저장된 PDF', 'The saved PDF')
    snap(2000, '35-save-b', im=both, arrow=False)
    scene(('모든 쪽 판서 지우기', '지우기 전에 한 번 묻기'), ('Clear every page', 'Asks before deleting'))
    more()
    fly('More', 'ClearDoc', post=True)
    d = wait(dialog, 5)
    check(bool(d), '지우기 확인')
    time.sleep(0.3)
    snap(1800, '36-clear', d[0])
    dismiss(d)
    wait(lambda: not dialog(), 3)


u.SetPropW.argtypes = [W.HWND, W.LPCWSTR, W.HANDLE]
try:
    launch()
    for part in (on_board, replay, capture, restart, open_pdf, on_rag, on_agent, present, rest, share, finish):
        part()
finally:
    for p in (viewer, app):
        if p and code(p) == 259:
            k.TerminateProcess(p.p, 0)
text = Path(root, 'docs', two('기능-데모.md', 'Demo-in-English.md')).read_text(encoding='utf-8')
want, have = set(re.findall(rf'demo/{LANG}/([\w-]+)\.png', text)), {p.stem for p in (docs / LANG).glob('*.png')}
check(want == have, f'설명서의 그림과 맞음 {sorted(want ^ have)}')
if not fails:
    last = frames[-1][0]
    (FRAMES / 'list.txt').write_text(''.join(f"file '{f}'\nduration {ms / 1000}\n" for f, ms in frames) + f"file '{last}'\n")
    palette = 'fps=10,scale=1000:-1:flags=lanczos,split[a][b];[a]palettegen=stats_mode=full[p];[b][p]paletteuse=dither=none:diff_mode=rectangle'
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'concat', '-i', 'list.txt', '-vf', palette, str(docs / f'inkboard-demo-{LANG}.gif')], cwd=FRAMES, check=True)
print(f'{sum(ms for _, ms in frames) / 1000:.0f}초, 결과:', '모두 통과' if not fails else fails)
sys.exit(bool(fails))
