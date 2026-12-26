import pathlib
import sys

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

PIXEL = 100
CELL_WIDTH = 6
GLYPH_WIDTH = 5
GLYPH_HEIGHT = 7
CELL_HEIGHT = 8

fonts = pathlib.Path(__file__).parent / "src" / "fonts"


def pixel_runs(bits):
    column = 0
    while column < GLYPH_WIDTH:
        start = column
        while column < GLYPH_WIDTH and bits & 1 << (GLYPH_WIDTH - 1 - column):
            column += 1
        if column > start:
            yield start, column
        column += 1


def outline(rows):
    pen = TTGlyphPen(None)
    for index, bits in enumerate(rows):
        top = (GLYPH_HEIGHT - index) * PIXEL
        bottom = top - PIXEL
        for start, end in pixel_runs(bits):
            left, right = start * PIXEL, end * PIXEL
            pen.moveTo((left, bottom))
            pen.lineTo((left, top))
            pen.lineTo((right, top))
            pen.lineTo((right, bottom))
            pen.closePath()
    return pen.glyph()


def main():
    glyphs = {".notdef": outline([0] * GLYPH_HEIGHT)}
    names = {}
    for line in (fonts / "glyphs.txt").read_text().splitlines():
        code, *rows = map(int, line.split())
        names[code] = f"u{code:04X}"
        glyphs[names[code]] = outline(rows)

    font = FontBuilder(CELL_HEIGHT * PIXEL, isTTF=True)
    font.setupGlyphOrder(list(glyphs))
    font.setupCharacterMap(names)
    font.setupGlyf(glyphs)
    bearings = {name: (CELL_WIDTH * PIXEL, glyph.xMin if glyph.numberOfContours else 0) for name, glyph in glyphs.items()}
    font.setupHorizontalMetrics(bearings)
    ascent, descent = GLYPH_HEIGHT * PIXEL, (GLYPH_HEIGHT - CELL_HEIGHT) * PIXEL
    font.setupHorizontalHeader(ascent=ascent, descent=descent)
    font.setupOS2(sTypoAscender=ascent, sTypoDescender=descent, sTypoLineGap=0, usWinAscent=ascent, usWinDescent=-descent)
    font.setupNameTable({"familyName": "Pikutracker", "styleName": "Regular"})
    font.setupPost(isFixedPitch=1)
    font.font.recalcTimestamp = False
    font.font["head"].created = font.font["head"].modified = 0
    font.font.flavor = "woff2"
    font.save(fonts / "pikutracker.woff2")


sys.exit(main())
