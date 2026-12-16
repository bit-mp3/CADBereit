"""Rebuild single-line DXF text origins before conversion to DWG.

Use the actual TrueType files assigned to the drawing's text styles. Only
the insertion point is adjusted, leaving the intended anchor, style, text
and editability intact. A DWG writer or PDF driver may use either point.

    python tools/spds_text.py model.dxf print.dxf --font AP=GOST_B_Italic.ttf \
        --font AP_GOST_A=GOST2304A.ttf
"""

import argparse
from math import radians, tan
from pathlib import Path, PureWindowsPath
from shutil import copyfileobj
from tempfile import TemporaryDirectory

import ezdxf
from ezdxf.math import Vec3
from fontTools.pens.boundsPen import BoundsPen
from fontTools.ttLib import TTFont, TTLibError


class _Metrics:
    def __init__(self, path, style):
        filename = PureWindowsPath(style.dxf.font).name
        if path.suffix.lower() != ".ttf" or filename.casefold() != path.name.casefold():
            raise ValueError(f"{style.dxf.name} requires {filename}, got {path.name}")
        with TTFont(path) as face:
            family = style.get_extended_font_data()[0]
            names = face["name"]
            if family and family.casefold() not in {
                name.toUnicode().casefold() for name in names.names if name.nameID in (1, 4, 6, 16)
            }:
                raise ValueError(f"{path.name} does not match the style family {family}")
            self.cmap = face.getBestCmap()
            self.advance = face["hmtx"].metrics
            self.shapes = face.getGlyphSet()
            self.bounds = {}
            self.italic = face["post"].italicAngle != 0
            self.cap = getattr(face["OS/2"], "sCapHeight", 0)
            if self.cap <= 0 and ord("H") in self.cmap:
                self.cap = face["glyf"][self.cmap[ord("H")]].yMax
            if self.cap <= 0:
                raise ValueError(f"Cannot determine the cap height of {path.name}")
            self.descent = abs(face["OS/2"].sTypoDescender) / self.cap

    def origin(self, entity):
        t = entity.dxf
        advance, left, right = 0, None, None
        # Decode DXF symbols such as %%c, %%p and %%d for measurement only.
        for ch in entity.plain_text():
            key = self.cmap.get(ord(ch))
            if key is None:
                raise ValueError(f"{t.style} lacks U+{ord(ch):04X} for handle {t.handle}")
            if self.italic:
                if key not in self.bounds:
                    pen = BoundsPen(self.shapes)
                    self.shapes[key].draw(pen)
                    self.bounds[key] = pen.bounds
                box = self.bounds[key]
                if box is not None:
                    lo, hi = advance + box[0], advance + box[2]
                    left = lo if left is None else min(left, lo)
                    right = hi if right is None else max(right, hi)
            advance += self.advance[key][0]

        # Slanted glyphs can extend beyond their advance. Centre the visible
        # strokes of a bubble number or a heading around its alignment point.
        middle = advance / 2 if left is None else (left + right) / 2
        x = (0, middle, advance if right is None else right)[t.halign]
        x *= t.height * t.width / self.cap
        y = (0, -self.descent, .5, 1)[t.valign] * t.height
        if t.halign:
            x += tan(radians(t.oblique)) * t.height / 2
        if t.text_generation_flag & 2:
            x = -x
        if t.text_generation_flag & 4:
            y = -y
        return t.align_point - Vec3(x, y, 0).rotate_deg(t.rotation)


def _origins(doc, fonts):
    if not fonts:
        raise ValueError("Supply at least one style and font")
    metrics = {}
    for name, path in fonts.items():
        key = name.casefold()
        if key in metrics:
            raise ValueError(f"Duplicate style {name}")
        metrics[key] = _Metrics(Path(path), doc.styles.get(name))

    # doc.query traverses model space, paper layouts and block definitions,
    # including anonymous dimension blocks. INSERT owns its ATTRIB sequence.
    for item in doc.query("TEXT ATTDEF ATTRIB INSERT"):
        for entity in item.attribs if item.dxftype() == "INSERT" else (item,):
            t = entity.dxf
            metric = metrics.get(t.style.casefold())
            if metric is None or not t.text or getattr(entity, "has_embedded_mtext_entity", False):
                continue
            # Left-baseline, FIT and ALIGNED need their actual insertion point.
            # Legacy MIDDLE uses different vertical metrics from MIDDLE_CENTER.
            if t.halign > 2 or not (t.halign or t.valign) or t.align_point is None:
                continue
            yield entity, metric.origin(entity)


def align_text(doc, fonts):
    """Apply a mapping of style names to TTF paths. Return the number processed."""
    # Finish validation and measurements before modifying any entity.
    changes = list(_origins(doc, fonts))
    for entity, point in changes:
        entity.dxf.insert = point
    return len(changes)


def verify_text(doc, fonts, tolerance=1e-6):
    """Check a reopened DXF without moving text. Return the number checked."""
    count = 0
    for entity, point in _origins(doc, fonts):
        if not point.isclose(entity.dxf.insert, abs_tol=tolerance, rel_tol=0):
            raise ValueError(f"Incorrect {entity.dxftype()} origin at handle {entity.dxf.handle}")
        count += 1
    return count


def align_file(source, output, fonts):
    """Write a separate, verified DXF. Existing paths are never overwritten."""
    source, output = Path(source), Path(output)
    if source.suffix.lower() != ".dxf" or output.suffix.lower() != ".dxf":
        raise ValueError("Input and output must be DXF files")
    if output.exists():
        raise FileExistsError(output)
    doc = ezdxf.readfile(source)
    count = align_text(doc, fonts)
    with TemporaryDirectory() as folder:
        candidate = Path(folder) / "aligned.dxf"
        doc.saveas(candidate)
        saved = ezdxf.readfile(candidate)
        audit = saved.audit()
        if audit.errors or audit.fixes:
            raise ValueError((audit.errors + audit.fixes)[0].message)
        if verify_text(saved, fonts) != count:
            raise ValueError("Text count changed after saving the DXF")
        with candidate.open("rb") as src, output.open("xb") as dst:
            copyfileobj(src, dst)
    return count


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--font", metavar="STYLE=FILE.ttf", required=True, action="append")
    args = parser.parse_args()
    fonts = {}
    for entry in args.font:
        name, _, filename = entry.partition("=")
        if not name or not filename or name in fonts:
            parser.error("Use --font STYLE=FILE.ttf once per style")
        fonts[name] = Path(filename)
    try:
        count = align_file(args.source, args.output, fonts)
    except (OSError, ValueError, TTLibError, ezdxf.DXFError) as error:
        parser.error(str(error))
    print(f"Verified {count} text origins in {args.output}")


if __name__ == "__main__":
    main()
