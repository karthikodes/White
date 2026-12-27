"""One-off: makes the fonts of the two looks and the width table that page and program share.
Run it only to change a font:

  python3 tools/fonts.py <folder>

The folder holds the open-licence sources: br.woff2 and br-ext.woff2 (Bricolage Grotesque), nr.woff2 (Newsreader),
InstrumentSerif-Regular.ttf. Hand and code (Kalam, JetBrains Mono) were cut the same way before and are only measured.
Letters are cut down to European ones, without kerning or ligatures, so that a line is as wide as its letters. They get
new names, as changed fonts should.

Python because fontTools, the library that does the work, is Python."""
import io, json, math, pathlib, sys
from fontTools.merge import Merger
from fontTools.misc.transform import Transform
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

root = pathlib.Path(__file__).resolve().parent.parent
wanted = [*range(0x20, 0x7F), *range(0xA0, 0x180), 0x2013, 0x2014, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2026, 0x20AC, 0x2190, 0x2191, 0x2192, 0x2193, 0x2212, 0x2713]
# Name, files, its place on the axes, a little more or less room after each letter, how far it leans.
FACES = {
    "glass-400": (["br.woff2", "br-ext.woff2"], {"opsz": 15, "wght": 400}, 0, 0),
    "glass-500": (["br.woff2", "br-ext.woff2"], {"opsz": 15, "wght": 560}, 0, 0),
    "glass-700": (["br.woff2", "br-ext.woff2"], {"opsz": 16, "wght": 680}, 0, 0),
    "head-500": (["br.woff2", "br-ext.woff2"], {"opsz": 29, "wght": 560}, -0.0138, 0),
    "title-400": (["InstrumentSerif-Regular.ttf"], {}, -0.0087, 0),
    "print-400": (["nr.woff2"], {"opsz": 16, "wght": 400}, 0, 0),
    "print-700": (["nr.woff2"], {"opsz": 16, "wght": 680}, 0, 0),
    "slant-400": (["nr.woff2"], {"opsz": 16, "wght": 400}, 0, 14),
}

def make(name, folder):
    files, axes, room, lean = FACES[name]
    parts = []
    for f in files:
        font = TTFont(folder / f)
        font.flavor = None
        if axes:
            font = instantiateVariableFont(font, axes)
        options = Options()
        options.layout_features, options.hinting, options.name_IDs, options.notdef_outline = [], False, [0, 1, 2, 13, 14], True
        options.drop_tables += ["GSUB", "GPOS", "GDEF", "kern", "DSIG", "STAT", "MVAR", "HVAR", "avar"]
        cut = Subsetter(options)
        cut.populate(unicodes=wanted)
        cut.subset(font)
        raw = io.BytesIO()
        font.save(raw)
        raw.seek(0)
        parts.append(raw)
    font = Merger().merge(parts) if len(parts) > 1 else TTFont(parts[0])
    em, weight = font["head"].unitsPerEm, int(name[-3:])
    if lean:
        glyphs, order = font.getGlyphSet(), font.getGlyphOrder()
        turned = {}
        for g in order:
            pen = TTGlyphPen(None)
            from fontTools.pens.recordingPen import DecomposingRecordingPen
            flat = DecomposingRecordingPen(glyphs)
            glyphs[g].draw(flat)
            flat.replay(TransformPen(pen, Transform(1, 0, math.tan(math.radians(lean)), 1, 0, 0)))
            turned[g] = pen.glyph()
        for g in order:
            font["glyf"][g] = turned[g]
            turned[g].recalcBounds(font["glyf"])
            wide = font["hmtx"][g][0]
            font["hmtx"][g] = (wide, getattr(turned[g], "xMin", 0) or 0)
    if room:
        for g, (wide, left) in list(font["hmtx"].metrics.items()):
            font["hmtx"][g] = (max(0, wide + round(room * em)) if wide else 0, left)
    family = "White " + name[:-4].capitalize()
    for name_id, words in ((1, family), (2, "Regular"), (4, f"{family} {weight}"), (6, f"{family.replace(' ', '')}-{weight}"), (16, family)):
        font["name"].setName(words, name_id, 3, 1, 0x409)
    font["name"].names = [r for r in font["name"].names if r.platformID == 3]
    font["OS/2"].usWeightClass = weight
    font["OS/2"].fsSelection = 64
    font.save(root / "assets" / "fonts" / f"{name}.ttf")

folder = pathlib.Path(sys.argv[1])
for name in FACES:
    make(name, folder)
# One list of letters, and for each font how wide they are in thousandths of the letter size. 0: it has none.
faces = {}
letters = [c for c in wanted]
for name in [*FACES, "hand-500", "hand-700", "code-500", "code-700"]:
    path = root / "assets" / "fonts" / f"{name}.ttf"
    font = TTFont(path)
    em, cmap, up, down = font["head"].unitsPerEm, font.getBestCmap(), font["hhea"].ascent, -font["hhea"].descent
    wide = [round(font["hmtx"][cmap[c]][0] / em * 1000) if c in cmap else 0 for c in letters]
    # In a code font every letter is as wide as the next.
    faces[name] = {"up": round(up / em, 4), "down": round(down / em, 4), **({"every": wide[33]} if name.startswith("code") else {"wide": wide})}
    print(path, path.stat().st_size, "bytes", sum(w > 0 for w in wide), "letters")
# How wide the letters are that people who write SVG count on: those of Arial. Only the widths are here, not the font.
faces |= {k: v for k, v in json.loads((root / "shared" / "metrics.json").read_text())["faces"].items() if k.startswith("svg-")}
(root / "shared" / "metrics.json").write_text(json.dumps({"letters": "".join(map(chr, letters)), "faces": faces}, ensure_ascii=True, separators=(",", ":")) + "\n")
