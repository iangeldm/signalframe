"""Comprueba que los enlaces internos de la documentación lleven a algo.

    python scripts/check-docs.py

Mira los .md del repositorio (menos vendor/ y las skills de website/.claude/): archivos, imágenes y secciones
(#ancla). No visita páginas web.
En el contenido de la web (website/src/content/) también sigue los enlaces /docs/… y /blog/….
"""

import re
import subprocess
import sys
from pathlib import Path
from urllib.parse import unquote

ROOT = Path(__file__).resolve().parent.parent
CONTENT = ROOT / "website" / "src" / "content"
LINK = re.compile(r"!?\[[^\]]*\]\(([^)\s]+)\)|(?:href|src)=\"([^\"]+)\"")
FENCE = re.compile(r"^ *```.*?^ *```", re.M | re.S)


def without_code(text: str) -> str:
    return re.sub(r"`[^`\n]*`", "", FENCE.sub("", text))


def anchors(path: Path) -> set[str]:
    """Las anclas que GitHub da a los títulos de un documento."""
    text = FENCE.sub("", path.read_text("utf-8"))
    found = set(re.findall(r"<\w+[^>]*? (?:id|name)=\"([^\"]+)\"", text))
    for title in re.findall(r"^#+ +(.+?) *$", text, re.M):
        title = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", title).lower()
        slug = re.sub(r"[^\w\- ]", "", title).replace(" ", "-")
        name, n = slug, 0
        while name in found:
            n += 1
            name = f"{slug}-{n}"
        found.add(name)
    return found


def locate(doc: Path, target: str) -> Path:
    """El archivo al que lleva un enlace. En el contenido de la web, /docs/x y /es/docs/x son páginas."""
    page = re.fullmatch(r"/(es/)?(docs|blog)(?:/(.+))?", target)
    if not (page and CONTENT in doc.parents):
        return (doc.parent / target).resolve() if target else doc
    lang, kind, slug = page[1] or "", page[2], page[3]
    if kind == "blog":
        folder = CONTENT / "blog" / (lang.strip("/") or "en")
        return folder / f"{slug}.md" if slug else folder
    return CONTENT / "docs" / lang / "docs" / f"{slug or 'index'}.md"


def main() -> int:
    files = subprocess.run(
        ["git", "ls-files", "-z", "*.md"], cwd=ROOT, capture_output=True, check=True, text=True, encoding="utf-8"
    ).stdout.split("\0")
    broken = checked = 0
    for name in files:
        if not name or name.startswith(("vendor/", "website/.claude/")) or not (ROOT / name).exists():
            continue
        doc = ROOT / name
        for match in LINK.finditer(without_code(doc.read_text("utf-8"))):
            link = match[1] or match[2]
            if re.match(r"[a-z][a-z0-9+.-]*:", link, re.I):
                continue
            checked += 1
            target, _, anchor = unquote(link).partition("#")
            path = locate(doc, target)
            if not path.exists():
                problem = "no existe"
            elif anchor and path.suffix == ".md" and anchor not in anchors(path):
                problem = "no tiene esa sección"
            else:
                continue
            broken += 1
            print(f"{name}: {link} {problem}")
    print(f"{checked} enlaces internos, {broken} rotos")
    return 1 if broken else 0


if __name__ == "__main__":
    sys.exit(main())
