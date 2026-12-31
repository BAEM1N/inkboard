"""설치 프로그램으로 새로 설치, 업데이트, 되돌리기, 제거를 해 본다. 이름과 등록 번호가 다른 시험용이라 설치해 둔 Inkboard는 건드리지 않는다.
사용: python -X utf8 tests/smoke/setup_check.py   (run.py를 먼저 돌려 시험용 실행 파일을 만들어 둔다)"""

import os, subprocess, sys, winreg

here = os.path.dirname(os.path.abspath(__file__))
root = os.path.abspath(os.path.join(here, '..', '..'))
exe = os.path.join(root, 'target', 'smoke', 'release', 'inkboard.exe')
sys.argv = [sys.argv[0], exe, 'S']
src = open(os.path.join(here, 'smoke.py'), encoding='utf-8').read()
exec(compile(src[: src.index('\napp = start()')], 'smoke.py', 'exec'))

GUID = '11111111-7B4F-4E21-9A3C-DD0CA1E70001'
KEY = r'Software\Microsoft\Windows\CurrentVersion\Uninstall\{%s}_is1' % GUID
RUN = r'Software\Microsoft\Windows\CurrentVersion\Run'
NAME = 'Inkboard Smoke'
APP = os.path.join(HOME, 'app')
LINK = os.path.join(APP, 'desktop', NAME + '.lnk')
INSTALLED = os.path.join(APP, 'Inkboard.exe')
real = os.path.join(OUT, 'real')
os.makedirs(real, exist_ok=True)
join = os.path.join(HOME, 'joined')
subprocess.run(['cmd', '/c', 'mklink', '/J', join, real], check=True, stdout=subprocess.DEVNULL)


def value(key, name):
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, key) as h:
            return winreg.QueryValueEx(h, name)[0]
    except OSError:
        return None


def build(version, old=False):
    """`old`면 1.2.1까지처럼 켜져 있을 때 막는 기록(AppMutex)을 남기는 설치 파일"""
    stage_ = os.path.join(HOME, 'stage' + version)
    os.makedirs(stage_)
    shutil.copy(exe, os.path.join(stage_, 'Inkboard.exe'))
    open(os.path.join(stage_, 'THIRD_PARTY_LICENSES.txt'), 'w').write(version)
    script = os.path.join(root, 'installer', 'inkboard.iss')
    if old:
        s = open(script, encoding='utf-8-sig').read().replace('..\\assets', os.path.join(root, 'assets')).replace('[Setup]\n', '[Setup]\nAppMutex={#Mutexes}\n')
        script = os.path.join(HOME, 'old.iss')
        open(script, 'w', encoding='utf-8-sig').write(s)
    iscc = os.path.join(os.environ['LOCALAPPDATA'], 'Programs', 'Inno Setup 6', 'ISCC.exe')
    defs = dict(AppVersion=version, AppName=NAME, Guid=GUID, Mutexes='Local\\InkboardSmokeS', Menu='{app}\\menu', Desktop='{app}\\desktop', Stage=stage_)
    cmd = [iscc, '/Q', '/O' + HOME, '/F' + 'setup' + version, *[f'/D{a}={b}' for a, b in defs.items()], script]
    return subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)


def run(path, *more, temp=None):
    """숨은 데스크톱에서 조용히 돌리고 끝난 코드를 돌려준다"""
    global EXE
    keep, EXE = EXE, path
    try:
        p = start(' '.join(('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER', *more)), **({'TEMP': temp, 'TMP': temp} if temp else {}))
    finally:
        EXE = keep
    if k.WaitForSingleObject(p.p, 60000):
        k.TerminateProcess(p.p, 9)
        return '끝나지 않음'
    return code(p)


def setup(version, *more, **o):
    log_ = os.path.join(HOME, f'setup{version}.log')
    return run(os.path.join(HOME, f'setup{version}.exe'), f'/DIR="{APP}"', f'/LOG="{log_}"', *more, **o)


def open_app():
    global EXE
    keep, EXE = EXE, INSTALLED
    p = start()
    EXE = keep
    T = wait(lambda: find('InkboardToolbar'))
    wait(lambda: u.IsWindowVisible(T))
    d = wait(dialog, 1.5)  # 다른 시험이나 켜 둔 앱과 단축키가 겹치면 뜬다
    if d:
        dismiss(d)
        wait(lambda: not dialog(), 3)
    return p


def running():
    return next((w[4] for w in windows() if w[1] == 'InkboardToolbar'), None)


def leave():
    pid = running()
    if pid:
        u.PostMessageW(find('InkboardToolbar'), 0x10, 0, 0)
        wait(lambda: not running(), 8)
        time.sleep(0.5)


check(value(KEY, 'DisplayVersion') is None, '시험용 설치가 남아 있지 않음')
jobs = [build('1.0.0', True), build('1.0.1'), build('1.0.2')]
for b in jobs:
    out = b.communicate()[0]
    check(b.returncode == 0, '설치 파일 만들기 ' + out.decode('mbcs', 'replace')[-400:])
mine = value(RUN, 'Inkboard')
app = None
try:
    print('[새로 설치]')
    check(setup('1.0.0', '/TASKS="desktopicon,startup"') == 0 and value(KEY, 'DisplayVersion') == '1.0.0', '1.0.0 설치')
    check(os.path.exists(LINK) and INSTALLED in (value(RUN, NAME) or ''), '바탕화면 바로가기와 자동 실행')
    check(not running(), '꺼져 있었으면 켜지 않음')
    print('[켜 둔 채 업데이트]')
    app = open_app()
    check(setup('1.0.1', temp=join) == 0 and value(KEY, 'DisplayVersion') == '1.0.1', '임시 폴더가 연결 폴더여도 1.0.1로 업데이트')
    check(k.WaitForSingleObject(app.p, 0) == 0 and code(app) == 0, f'켜져 있던 앱이 스스로 끝남 (코드 {code(app)})')
    check(open(os.path.join(APP, 'THIRD_PARTY_LICENSES.txt')).read() == '1.0.1', '파일이 새것으로 바뀜')
    check(bool(wait(lambda: running() not in (None, app.pid), 8)), '끝난 뒤 앱을 다시 켬')
    check(os.path.exists(LINK) and value(RUN, NAME), '바로가기와 자동 실행은 그대로')
    leave()
    print('[바로가기를 지운 뒤 업데이트]')
    os.remove(LINK)
    check(setup('1.0.2') == 0 and value(KEY, 'DisplayVersion') == '1.0.2', '1.0.2로 업데이트')
    check(not os.path.exists(LINK), '지운 바로가기를 되살리지 않음')
    check(not running(), '꺼져 있었으면 켜지 않음')
    print('[예전 버전 설치]')
    check(setup('1.0.0') != 0 and value(KEY, 'DisplayVersion') == '1.0.2', '조용한 설치로는 예전 버전으로 되돌리지 않음')
    print('[저장하지 못한 판서가 있을 때 업데이트]')
    app = open_app()
    O, T = find('InkboardOverlay'), find('InkboardToolbar')
    u.EnableWindow(T, True)
    pdf = os.path.join(HOME, 'a.pdf')
    make_pdf(pdf, 2)
    keep, EXE = EXE, INSTALLED
    viewer = start(f'--pdf "{pdf}" --at 100 100')
    EXE = keep
    V = wait(lambda: find('InkboardPdf'), 8)
    u.SetPropW.argtypes = [W.HWND, W.LPCWSTR, W.HANDLE]
    wait(lambda: (u.GetPropW(V, 'Inkboard.Page.v2') or 0) >> 32, 8)
    # 실제 모니터 배치와 관계없이 판서 화면을 덮게 한다
    u.SetWindowPos(V, None, 0, 0, 2560, 1440, 0x14)
    time.sleep(0.6)
    notes = os.path.join(CFG, 'notes')
    shutil.rmtree(notes, ignore_errors=True)
    open(notes, 'w').close()  # 폴더 자리에 파일을 두면 저장하지 못한다
    stroke(wave(500, 500))
    d = wait(dialog, 8)
    check(bool(d), f'저장하지 못함을 알림: {texts(d[0]) if d else ""}')
    if d:
        dismiss(d)
        wait(lambda: not dialog(), 3)
    stroke(wave(600, 600))
    time.sleep(0.8)
    check(setup('1.0.2') != 0 and running() == app.pid, '설치를 멈추고 앱은 그대로 둠')
    check(bool(dialog()), f'앱이 이유를 알림: {texts(dialog()[0]) if dialog() else ""}')
    u.PostMessageW(find('InkboardToolbar'), 0x16, 1, 0)
    k.WaitForSingleObject(app.p, 5000)
    os.remove(notes)
    print('[켜 둔 채 제거]')
    app = open_app()
    check(run(os.path.join(APP, 'unins000.exe'), temp=join) == 0, '제거')
    wait(lambda: value(KEY, 'DisplayVersion') is None and not os.path.exists(INSTALLED), 15)
    check(value(KEY, 'DisplayVersion') is None and not os.path.exists(INSTALLED) and value(RUN, NAME) is None, '파일과 등록이 모두 지워짐')
    check(k.WaitForSingleObject(app.p, 5000) == 0 and code(app) == 0, f'켜져 있던 앱이 스스로 끝남 (코드 {code(app)})')
    check(os.path.exists(CFG), '설정은 남음')
    check(value(RUN, 'Inkboard') == mine, '설치해 둔 Inkboard의 자동 실행은 그대로')
finally:
    leave()
    if value(KEY, 'DisplayVersion'):
        run(os.path.join(APP, 'unins000.exe'))
    os.rmdir(join)
print('결과:', '모두 통과' if not fails else fails)
sys.exit(bool(fails))
