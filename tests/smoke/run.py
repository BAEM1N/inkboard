"""동작 시험을 한 번에 돌린다. 사용: python -X utf8 tests/smoke/run.py [--no-build]"""

import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, '..', '..'))
TARGET = os.path.join(ROOT, 'target', 'smoke')
OUT = os.path.join(ROOT, 'target', 'smoke-out')
EXE = os.path.join(TARGET, 'release', 'inkboard.exe')

sys.stdout.reconfigure(encoding='utf-8')
os.makedirs(OUT, exist_ok=True)
if '--no-build' not in sys.argv:
    build = ['cargo', 'build', '--release', '--locked', '--bin', 'inkboard', '--features', 'smoke', '--target-dir', TARGET]
    if subprocess.run(build, cwd=ROOT).returncode:
        sys.exit('빌드하지 못함')

env = dict(os.environ, PYTHONUTF8='1')
runs = {}
for name in ('A', 'B', 'C', 'viewer'):
    script = ['viewer_check.py', EXE] if name == 'viewer' else ['smoke.py', EXE, name]
    log = open(os.path.join(OUT, f'{name}.txt'), 'w', encoding='utf-8')
    cmd = [sys.executable, os.path.join(HERE, script[0]), *script[1:]]
    runs[name] = (subprocess.Popen(cmd, stdout=log, stderr=subprocess.STDOUT, env=env), log)

bad = False
for name, (run, log) in runs.items():
    try:
        run.wait(150)
    except subprocess.TimeoutExpired:
        run.kill()
    log.close()
    text = open(log.name, encoding='utf-8').read()
    good = '모두 통과' in text
    bad |= not good
    print(f'{name}: 통과 {text.count("  통과 ")}, 실패 {text.count("  실패 ")}{"" if good else "  → " + log.name}')
    if not good:
        print('\n'.join(line for line in text.splitlines() if line.startswith(('  실패', '결과', 'Traceback')) or 'Error' in line))
sys.exit(bad)
