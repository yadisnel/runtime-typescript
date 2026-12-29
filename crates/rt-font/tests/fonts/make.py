"""Makes the fonts of the tests, with fontTools and brotli: python3 make.py, from this folder.

Every outline is a box of its own size, so the glyphs are told apart by it."""

from fontTools.colorLib.builder import buildCOLR, buildCPAL
from fontTools.feaLib.builder import addOpenTypeFeaturesFromString
from fontTools.fontBuilder import FontBuilder
from fontTools.misc.psCharStrings import T2CharString
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont
from fontTools.ttLib.tables.TupleVariation import TupleVariation
from fontTools.ttLib.tables import otTables
from fontTools.ttLib.woff2 import WOFF2FlavorData
from fontTools.varLib.hvar import add_HVAR

# The first second of 2024, from the one of 1904 that fonts count from.
MOMENT = 3786912000
GLYPHS = [".notdef", "space", "a", "f", "i", "f_i", "a.sc", "acute", "aacute", "z", "face", "eye", "mouth", "a.alt",
          "sun", "ray", "z.sc"]
CHARACTERS = {0x20: "space", 0x61: "a", 0x66: "f", 0x69: "i", 0xE1: "aacute", 0x7A: "z", 0x1F600: "face", 0x2600: "sun"}
FEATURES = """
feature liga { sub f i by f_i; } liga;
feature smcp { sub a by a.sc; sub z by z.sc; } smcp;
feature kern { pos f a -40; } kern;
"""
# Each rule of a position has a number of its own, so the test sees which of them a cut font keeps.
POSITIONS = """
markClass acute <anchor 10041 0> @TOP;
markClass eye <anchor 10044 0> @OVER;
@LETTER = [f i];
table GDEF {
  GlyphClassDef [a f i z], [f_i], [acute eye], ;
  LigatureCaretByPos f_i 10091;
} GDEF;
feature liga { sub f i by f_i; } liga;
feature smcp { sub a by a.sc; sub z by z.sc; } smcp;
feature ccmp { sub face by eye mouth; sub sun by ray eye; } ccmp;
feature salt { sub a from [a.sc a.alt]; sub z from [z.sc]; } salt;
feature cpsp { pos a <0 0 10001 0>; pos z <0 0 10002 0>; } cpsp;
feature kern { pos f i 10011; pos f a 10012; pos z i (wght=400:10013 wght=900:10513); pos a z (wght=400:10014 wght=900:10714); } kern;
feature dist { pos @LETTER [a] 10021; pos @LETTER [z] 10022; pos [a] [z] 10023; } dist;
feature curs {
  pos cursive f <anchor 10031 0> <anchor 10032 0>;
  pos cursive z <anchor 10033 0> <anchor NULL>;
} curs;
feature mark {
  pos base a <anchor 10042 0> mark @TOP;
  pos base z <anchor 10043 0> mark @TOP;
  pos ligature f_i <anchor 10051 0> mark @TOP ligComponent <anchor 10052 0> mark @TOP;
} mark;
feature mkmk { pos mark acute <anchor 10061 0> mark @OVER; } mkmk;
"""


def box(size, curve=False):
    pen = TTGlyphPen(None)
    pen.moveTo((10, 0))
    pen.lineTo((10, 40 * size))
    if curve:
        pen.qCurveTo((300, 900), (30 * size, 40 * size))
    else:
        pen.lineTo((30 * size, 40 * size))
    pen.lineTo((30 * size, 0))
    pen.closePath()
    return pen.glyph()


def parts(*names):
    pen = TTGlyphPen({name: None for name in GLYPHS})
    for place, name in enumerate(names):
        pen.addComponent(name, (1, 0, 0, 1, 0, 300 * place))
    return pen.glyph()


def start(is_true_type):
    builder = FontBuilder(1000, isTTF=is_true_type)
    builder.setupGlyphOrder(GLYPHS)
    builder.setupCharacterMap(CHARACTERS, uvs=[(0x61, 0xFE00, "a.alt")])
    return builder


def finish(builder, features=FEATURES):
    builder.setupHorizontalMetrics({name: (400 + place, 0 if name == "space" else 10) for place, name in enumerate(GLYPHS)})
    builder.setupHorizontalHeader(ascent=800, descent=-200)
    builder.setupNameTable({"familyName": "Boxes", "styleName": "Regular"})
    builder.setupOS2()
    builder.setupPost()
    addOpenTypeFeaturesFromString(builder.font, features)
    builder.font["head"].created = builder.font["head"].modified = MOMENT
    builder.font.recalcTimestamp = False


def true_type():
    builder = start(True)
    outlines = {name: box(place + 2, place % 2 == 1) for place, name in enumerate(GLYPHS)}
    outlines["space"] = TTGlyphPen(None).glyph()
    outlines["aacute"] = parts("a", "acute")
    builder.setupGlyf(outlines)
    finish(builder)
    solid = {"Format": otTables.PaintFormat.PaintSolid, "PaletteIndex": 0, "Alpha": 1.0}
    painted = lambda name: {"Format": otTables.PaintFormat.PaintGlyph, "Paint": solid, "Glyph": name}
    moved = {"Format": otTables.PaintFormat.PaintTranslate, "Paint": painted("ray"), "dx": 5, "dy": 5}
    builder.font["COLR"] = buildCOLR({
        "face": [("eye", 0), ("mouth", 1)],
        "sun": {"Format": otTables.PaintFormat.PaintColrLayers, "Layers": [painted("mouth"), moved]},
    })
    builder.font["CPAL"] = buildCPAL([[(0, 0, 0, 1), (1, 0, 0, 1)]])
    builder.setupFvar([("wght", 400, 400, 900, "Weight")], [])
    points = {name: len(outlines[name].getCoordinates(builder.font["glyf"])[0]) + 4 for name in GLYPHS}
    move = lambda place, name: [(place, 3)] * points[name]
    builder.setupGvar({name: [TupleVariation({"wght": (0, 1, 1)}, move(place, name))]
                       for place, name in enumerate(GLYPHS) if name != "space"})
    return builder.font


def positions():
    """A font whose widths vary too, each by a number of its own."""
    builder = start(True)
    outlines = {name: box(place + 2) for place, name in enumerate(GLYPHS)}
    builder.setupGlyf(outlines)
    builder.setupNameTable({"familyName": "Boxes"})
    builder.setupFvar([("wght", 400, 400, 900, "Weight")], [])
    finish(builder, POSITIONS)
    still = [(0, 0)] * 4
    builder.setupGvar({name: [TupleVariation({"wght": (0, 1, 1)}, still + [(0, 0), (700 + 7 * place, 0), (0, 0), (0, 0)])]
                       for place, name in enumerate(GLYPHS)})
    add_HVAR(builder.font)
    return builder.font


def post_script():
    builder = start(False)
    programs = {}
    for place, name in enumerate(GLYPHS):
        # The local subroutine 0 draws `a`, the 1 draws `z`; the global one, after 0, ends the outline of both.
        call = {"a": [-107, "callsubr"], "z": [-106, "callsubr"]}.get(name)
        size = 30 * (place + 2)
        programs[name] = T2CharString(program=[10, 0, "rmoveto"] + (call or [size, "hlineto", size, "vlineto"]) + ["endchar"])
    programs["i"] = T2CharString(program=[0, 20, "hstemhm", 30, 20, "vstem", "hintmask", b"\xc0", 10, 0, "rmoveto",
                                          -107, "callgsubr", "endchar"])
    builder.setupCFF("Boxes-Regular", {"FullName": "Boxes"}, programs, {})
    top = builder.font["CFF "].cff
    from fontTools.cffLib import SubrsIndex
    private = top.topDictIndex[0].Private
    private.Subrs = SubrsIndex(isCFF2=False)
    for size in (77, 88):
        private.Subrs.append(T2CharString(program=[size, "hlineto", -107, "callgsubr", "return"]))
    for size in (99, 66):
        top.GlobalSubrs.append(T2CharString(program=[size, "vlineto", "return"]))
    finish(builder)
    return builder.font


made = (
    (true_type(), "boxes.ttf", ("woff", "woff2")),
    (positions(), "positions.ttf", ()),
    (post_script(), "boxes.otf", ()),
)
for font, name, flavors in made:
    font.save(name)
    for flavor in flavors:
        packed = TTFont(name, recalcTimestamp=False)
        packed.flavor = flavor
        if flavor == "woff2":
            packed.flavorData = WOFF2FlavorData(transformedTables={"glyf", "loca", "hmtx"})
        packed.save(f"boxes.{flavor}")
