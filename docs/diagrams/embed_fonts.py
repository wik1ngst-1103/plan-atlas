"""Embed subset Geist / Geist Mono into exported README SVGs.

GitHub shows README SVGs through <img>, where web fonts cannot load and the
fallback faces mangle Vietnamese marks. This subsets the app's own woff2 files
to the characters each SVG uses and inlines them as data URIs.

Usage: python3 docs/diagrams/embed_fonts.py docs/images/architecture.svg ...
Needs: pip install fonttools brotli
"""
import base64
import io
import re
import sys
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

FONTS = Path(__file__).resolve().parents[2] / "web/src/assets/fonts"
FAMILIES = {
    "Geist": ["geist-latin", "geist-latin-ext", "geist-vietnamese"],
    "Geist Mono": ["geist-mono-latin", "geist-mono-latin-ext", "geist-mono-vietnamese"],
}
TEXT_RE = re.compile(r"<text\b([^>]*)>(.*?)</text>", re.S)


def unescape(s: str) -> str:
    return s.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")


def used_chars(svg: str) -> dict[str, set[str]]:
    chars = {fam: set() for fam in FAMILIES}
    for attrs, body in TEXT_RE.findall(svg):
        fam = "Geist Mono" if "Geist Mono" in attrs else "Geist"
        chars[fam].update(unescape(body))
    return chars


def subset_face(name: str, text: str) -> bytes | None:
    font = TTFont(FONTS / f"{name}.woff2")
    cmap = font.getBestCmap()
    keep = "".join(ch for ch in text if ord(ch) in cmap)
    if not keep.strip():
        return None
    opts = subset.Options()
    opts.flavor = "woff2"
    opts.layout_features = ["*"]
    sub = subset.Subsetter(opts)
    sub.populate(text=keep)
    sub.subset(font)
    buf = io.BytesIO()
    font.flavor = "woff2"
    font.save(buf)
    return buf.getvalue()


def embed(path: Path) -> None:
    svg = path.read_text(encoding="utf-8")
    svg = re.sub(r"\s*/\* embedded fonts \*/.*?/\* end fonts \*/", "", svg, flags=re.S)
    faces = []
    for fam, text in used_chars(svg).items():
        for name in FAMILIES[fam]:
            data = subset_face(name, "".join(sorted(text)))
            if data:
                b64 = base64.b64encode(data).decode()
                faces.append(
                    f"@font-face {{ font-family: '{fam}'; font-weight: 100 900; "
                    f"src: url(data:font/woff2;base64,{b64}) format('woff2'); }}"
                )
    block = "\n      /* embedded fonts */ " + " ".join(faces) + " /* end fonts */"
    svg, n = re.subn(r"(<defs>\s*<style>)", lambda m: m.group(1) + block, svg, count=1)
    if not n:
        sys.exit(f"{path}: no <defs><style> to embed into")
    path.write_text(svg, encoding="utf-8")
    print(f"{path}: {len(faces)} faces, {path.stat().st_size // 1024} KB")


if __name__ == "__main__":
    for arg in sys.argv[1:]:
        embed(Path(arg))
