"""docs의 문서를 GitHub 위키 페이지로 바꾼다. 원본은 늘 docs이고, 위키에서 직접 고친 내용은 다음에 덮어쓴다.
사용: python -X utf8 tools/wiki.py [위키 폴더]   폴더를 주지 않으면 끊어진 링크만 찾는다"""

import os
import re
import sys
from pathlib import Path
from urllib.parse import quote, unquote

ROOT = Path(__file__).resolve().parents[1]
DOCS = ROOT / 'docs'
REPO = os.environ.get('GITHUB_REPOSITORY', 'BAEM1N/inkboard')
LINK = re.compile(r'(\]\(|(?:src|href)=")([^)"\s]+)')
broken = []


def target(page, m, wiki):
    """링크 하나를 위키에서 열리는 주소로 바꾼다"""
    head, link = m.groups()
    path, _, anchor = link.partition('#')
    if not path or re.match(r'[a-z]+:', path):
        return m.group(0)
    file = (page.parent / unquote(path)).resolve()
    if not file.exists() or ROOT not in file.parents:
        broken.append(f'{page.relative_to(ROOT)}: {link}')
        return m.group(0)
    if not wiki:
        return m.group(0)
    anchor = '#' + anchor if anchor else ''
    if file.parent == DOCS and file.suffix == '.md':
        name = '' if file.stem == 'Home' else '/' + quote(file.stem)
        return f'{head}https://github.com/{REPO}/wiki{name}{anchor}'
    where = quote(file.relative_to(ROOT).as_posix())
    if file.suffix in ('.svg', '.png', '.gif', '.jpg'):
        return f'{head}https://raw.githubusercontent.com/{REPO}/main/{where}'
    return f'{head}https://github.com/{REPO}/blob/main/{where}{anchor}'


def convert(page, wiki=True):
    return LINK.sub(lambda m: target(page, m, wiki), page.read_text(encoding='utf-8'))


def title(page):
    return re.search(r'^# (.+)', page.read_text(encoding='utf-8'), re.M)[1]


def sidebar(pages):
    """Home에 적힌 순서로 늘어놓고, 적지 않은 문서는 뒤에 붙인다"""
    home = (DOCS / 'Home.md').read_text(encoding='utf-8')
    order = [unquote(name) for name in re.findall(r'\]\(([^)/]+\.md)\)', home)]
    pages = sorted((p for p in pages if p.stem != 'Home'), key=lambda p: (order.index(p.name) if p.name in order else len(order), p.name))
    lines = [f'- [{title(p)}](https://github.com/{REPO}/wiki/{quote(p.stem)})' for p in pages]
    return '\n'.join([f'**[Inkboard](https://github.com/{REPO}/wiki)**', '', *lines]) + '\n'


pages = sorted(DOCS.glob('*.md'))
if len(sys.argv) > 1:
    out = Path(sys.argv[1])
    made = {p.name: convert(p) for p in pages}
    made['_Sidebar.md'] = sidebar(pages)
    made['_Footer.md'] = f'이 위키는 저장소의 [docs](https://github.com/{REPO}/tree/main/docs)에서 자동으로 만들어집니다. 고칠 곳이 있으면 docs의 문서를 고쳐 주세요.\n'
    if not broken:
        for old in out.glob('*.md'):
            old.unlink()
        for name, text in made.items():
            (out / name).write_text(text, encoding='utf-8', newline='\n')
else:
    for p in [ROOT / 'README.md', ROOT / 'AGENTS.md', *pages]:
        convert(p, wiki=False)
if broken:
    sys.exit('끊어진 링크\n' + '\n'.join(broken))
print(f'문서 {len(pages)}개, 끊어진 링크 없음')
