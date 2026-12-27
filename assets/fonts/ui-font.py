"""설정 패널에 쓰는 글꼴 InkboardUI-Medium.ttf를 만든다. IBM Plex Sans KR에서 소스의 문구에 나오는 글자만 뽑는다.
문구에 새 글자를 넣었으면 다시 만든다. 사용: python ui-font.py <IBMPlexSansKR-Medium.ttf 또는 .woff2>   (fonttools, brotli 필요)"""
import pathlib, re, sys
from fontTools import subset
from fontTools.ttLib import TTFont

here = pathlib.Path(__file__).resolve().parent
chars = {chr(c) for c in range(0x20, 0x7F)}
for path in (here.parents[1] / "src").rglob("*.rs"):
    code = path.read_text(encoding="utf-8").replace("'\"'", "")
    chars |= {c for words in re.findall(r'"(?:[^"\\]|\\.)*"', code) for c in words if ord(c) > 0x7F}

font = TTFont(sys.argv[1], recalcTimestamp=False)
font.flavor = None
opts = subset.Options()
opts.layout_features = []
opts.drop_tables += ["GPOS", "GSUB", "GDEF", "vhea", "vmtx"]
opts.name_IDs = [0, 1, 2, 3, 4, 5, 6, 7, 13, 14]
opts.notdef_outline = True
opts.hinting = False
cut = subset.Subsetter(opts)
cut.populate(unicodes=[ord(c) for c in chars])
cut.subset(font)
# "Plex"는 예약된 이름이라 고친 글꼴에는 쓰지 못한다
for n in font["name"].names:
    new = {1: "Inkboard UI", 3: "Inkboard UI Medium", 4: "Inkboard UI", 6: "InkboardUI-Medium"}.get(n.nameID)
    if new: n.string = new
out = here / "InkboardUI-Medium.ttf"
font.save(out)
print(out.name, out.stat().st_size, "바이트,", len(font.getBestCmap()), "자")
