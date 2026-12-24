# /// script
# requires-python = ">=3.10"
# dependencies = ["fonttools==4.60.1", "skia-pathops==0.9.2"]
# ///
"""Writes crates/asterism-fonts/fonts: the font files Astryx's themes name.

    uv run tools/fonts/fetch.py             # from the files sources.json pins
    uv run tools/fonts/fetch.py --update    # pin Google Fonts' current ones first

Astryx's theme packages ship these families as web fonts cut up by Unicode
range, which GPUI cannot put back together. These are the same releases of
the same fonts, whole, from Google Fonts. They are copied unmodified, which
the reserved names of Sarina and UnifrakturMaguntia require. Some, whose
licenses reserve no name, are changed or added to:

- Fraunces: its letters change with their size (its `opsz` axis), and GPUI
  sets no font axis, so it is cut into a static family for each size Chocolate
  draws it at.
- Playwrite US Trad, which gains a bold. It has none, and Matcha's headings
  ask for one: a browser makes it up, GPUI does not.
- The themes' text families (SLANTED), which gain italics. Astryx ships their
  upright files alone, even of those that have italics, and a browser slants
  them. GPUI would draw them upright.
"""

import hashlib
import io
import json
import math
import pathlib
import sys
import urllib.parse
import urllib.request

import pathops
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

OUT = pathlib.Path(__file__).parents[2] / "crates/asterism-fonts/fonts"
SOURCES = pathlib.Path(__file__).with_name("sources.json")

WEIGHTS = {"Regular": 400, "Medium": 500, "SemiBold": 600, "Bold": 700}
TEXT = list(WEIGHTS)
FAMILIES = {
    "Albert Sans": TEXT,
    "Crimson Text": ["Regular", "SemiBold", "Bold"],
    "DM Sans": TEXT,
    "Figtree": TEXT,
    "Fustat": TEXT,
    "JetBrains Mono": TEXT,
    "Manufacturing Consent": ["Regular"],
    "Montserrat": TEXT,
    "Outfit": TEXT,
    "Playwrite US Trad": ["Regular"],
    "Poppins": TEXT,
    "Sarina": ["Regular"],
    "UnifrakturMaguntia": ["Regular"],
}
SLANTED = ["Albert Sans", "DM Sans", "Figtree", "Fustat", "Outfit", "Poppins"]
# How far a browser slants an upright letter, to its height
# (`FontPlatformData` in Blink).
SLANT = 0.25
# Chocolate's heading and display sizes, which are also the values of the
# axis: CSS sets it to the font size in pixels.
FRAUNCES_SIZES = [10, 12, 14, 17, 20, 24, 29, 35, 42]
FRAUNCES = "Fraunces-VariableFont_SOFT,WONK,opsz,wght.ttf"


def get(url):
    with urllib.request.urlopen(url) as response:
        return response.read()


def manifest(family):
    """The family's license and the URLs of its files by name."""
    text = get(f"https://fonts.google.com/download/list?family={urllib.parse.quote(family)}").decode()
    # A line that keeps the JSON from running as a script comes first.
    listing = json.loads(text[text.index("{"):])["manifest"]
    [license] = [f["contents"] for f in listing["files"] if f["filename"] == "OFL.txt"]
    urls = {pathlib.PurePosixPath(f["filename"]).name: f["url"] for f in listing["fileRefs"]}
    return license, urls


def cut(variable, size, weight, style):
    font = instancer.instantiateVariableFont(
        TTFont(io.BytesIO(variable), recalcTimestamp=False),
        {"opsz": size, "wght": weight, "SOFT": 0, "WONK": 0},
    )
    return named(font, f"Fraunces {size}pt", weight, style)


def embolden(regular):
    """The bold Chrome draws for a family that has none: Skia strokes the
    letters it fills, by 1/32 of their size from 36 device pixels up and
    slightly more below, and leaves their advances alone."""
    font = TTFont(io.BytesIO(regular), recalcTimestamp=False)
    glyphs = font.getGlyphSet()
    width = font["head"].unitsPerEm / 32
    bold = {}
    for name in font.getGlyphOrder():
        fill = pathops.Path()
        glyphs[name].draw(fill.getPen(glyphSet=glyphs))
        stroke = pathops.Path(fill)
        # SkPaint's own cap, join and miter limit.
        stroke.stroke(width, pathops.LineCap.BUTT_CAP, pathops.LineJoin.MITER_JOIN, 4)
        outline = pathops.op(fill, stroke, pathops.PathOp.UNION)
        outline.convertConicsToQuads()
        pen = TTGlyphPen(None)
        outline.draw(pen)
        bold[name] = pen.glyph()
    for name, glyph in bold.items():
        font["glyf"][name] = glyph
        glyph.recalcBounds(font["glyf"])
        advance, _ = font["hmtx"][name]
        font["hmtx"][name] = (advance, getattr(glyph, "xMin", 0))
    return font


def slant(upright):
    """The italic Chrome draws for a family that has none: its letters
    slanted about the baseline, unhinted, with their advances left alone."""
    font = TTFont(io.BytesIO(upright), recalcTimestamp=False)
    glyphs = font.getGlyphSet()
    slanted = {}
    for name in font.getGlyphOrder():
        letter = DecomposingRecordingPen(glyphs)
        glyphs[name].draw(letter)
        pen = TTGlyphPen(None)
        letter.replay(TransformPen(pen, (1, 0, SLANT, 1, 0, 0)))
        slanted[name] = pen.glyph()
    for name, glyph in slanted.items():
        font["glyf"][name] = glyph
        glyph.recalcBounds(font["glyf"])
        advance, _ = font["hmtx"][name]
        font["hmtx"][name] = (advance, getattr(glyph, "xMin", 0))
    for table in ("fpgm", "prep", "cvt ", "gasp", "hdmx", "LTSH", "VDMX"):
        if table in font:
            del font[table]
    font["post"].italicAngle = -math.degrees(math.atan(SLANT))
    return font


def named(font, family, weight, style):
    postscript = f"{family.replace(' ', '')}-{style.replace(' ', '')}"
    italic = style.endswith("Italic")
    # Only these share a family in the oldest name records.
    basic = style in ("Regular", "Bold", "Italic", "Bold Italic")
    names = font["name"]
    # The variable font's own.
    for name_id in (21, 22, 25):
        names.removeNames(nameID=name_id)
    for name_id, value in {
        1: family if basic else f"{family} {style}",
        2: style if basic else "Regular",
        3: f"gpui-asterism;{postscript}",
        4: f"{family} {style}",
        6: postscript,
        16: family,
        17: style,
    }.items():
        names.setName(value, name_id, 3, 1, 0x409)
    # The axis names it holds went with the axes.
    if "STAT" in font:
        del font["STAT"]
    os2 = font["OS/2"]
    os2.usWeightClass = weight
    bold = weight == 700
    regular = not bold and not italic
    os2.fsSelection = os2.fsSelection & ~0b110_0001 | regular << 6 | bold << 5 | int(italic)
    font["head"].macStyle = italic << 1 | int(bold)
    return font


def directory(family):
    return OUT / family.lower().replace(" ", "-")


def update():
    """Pins Google Fonts' current files, and takes their licenses."""
    pinned = {}
    for family, styles in {**FAMILIES, "Fraunces": []}.items():
        license, urls = manifest(family)
        names = [f"{family.replace(' ', '')}-{style}.ttf" for style in styles] or [FRAUNCES]
        pinned[family] = {
            name: {"url": urls[name], "sha256": hashlib.sha256(get(urls[name])).hexdigest()} for name in names
        }
        directory(family).mkdir(parents=True, exist_ok=True)
        (directory(family) / "OFL.txt").write_text(license)
    SOURCES.write_text(json.dumps(pinned, indent=2) + "\n")


def main():
    if sys.argv[1:] == ["--update"]:
        update()
    elif sys.argv[1:]:
        sys.exit(__doc__)
    files = {}
    for family, sources in json.loads(SOURCES.read_text()).items():
        for name, source in sources.items():
            data = get(source["url"])
            if hashlib.sha256(data).hexdigest() != source["sha256"]:
                sys.exit(f"{source['url']} is not the {name} that {SOURCES.name} pins")
            files[family, name] = data

    for old in OUT.glob("*/*.ttf"):
        old.unlink()
    for (family, name), data in files.items():
        if family != "Fraunces":
            (directory(family) / name).write_bytes(data)
    family = "Playwrite US Trad"
    bold = embolden(files[family, "PlaywriteUSTrad-Regular.ttf"])
    named(bold, family, 700, "Bold").save(directory(family) / "PlaywriteUSTrad-Bold.ttf")
    for family in SLANTED:
        prefix = family.replace(" ", "")
        for style, weight in WEIGHTS.items():
            italic = "Italic" if style == "Regular" else f"{style} Italic"
            font = named(slant(files[family, f"{prefix}-{style}.ttf"]), family, weight, italic)
            font.save(directory(family) / f"{prefix}-{italic.replace(' ', '')}.ttf")
    for size in FRAUNCES_SIZES:
        for style, weight in WEIGHTS.items():
            font = cut(files["Fraunces", FRAUNCES], size, weight, style)
            font.save(directory("Fraunces") / f"Fraunces{size}pt-{style}.ttf")


main()
