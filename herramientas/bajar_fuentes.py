"""Baja Pixelify Sans y Figtree (licencia SIL OFL 1.1) de Google Fonts, solo el subconjunto latino.

Uso: python -I bajar_fuentes.py <carpeta_destino>
Escribe los .woff2 y fonts.css con @font-face locales.
"""
import os
import re
import sys
import urllib.request

UA = {"User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130 Safari/537.36"}
URL = "https://fonts.googleapis.com/css2?family=Figtree:wght@400;500;600;700&family=Pixelify+Sans:wght@500;600;700&display=swap"


def main(dest):
    os.makedirs(dest, exist_ok=True)
    with urllib.request.urlopen(urllib.request.Request(URL, headers=UA), timeout=30) as r:
        css = r.read().decode()
    out = []
    # Cada bloque va precedido de un comentario /* latin */, /* latin-ext */...
    for subset, block in re.findall(r"/\*\s*([\w-]+)\s*\*/\s*(@font-face\s*{[^}]+})", css):
        if subset != "latin":
            continue
        fam = re.search(r"font-family:\s*'([^']+)'", block).group(1)
        wght = re.search(r"font-weight:\s*(\d+)", block).group(1)
        src = re.search(r"url\((https://fonts\.gstatic\.com/[^)]+\.woff2)\)", block).group(1)
        name = f"{fam.replace(' ', '')}-{wght}.woff2"
        path = os.path.join(dest, name)
        if not os.path.exists(path):
            with urllib.request.urlopen(urllib.request.Request(src, headers=UA), timeout=30) as r:
                data = r.read()
            with open(path, "wb") as f:
                f.write(data)
        rng = re.search(r"unicode-range:\s*([^;]+);", block).group(1)
        out.append(
            "@font-face{font-family:'%s';font-style:normal;font-weight:%s;font-display:swap;src:url('%s') format('woff2');unicode-range:%s}"
            % (fam, wght, name, rng)
        )
        print("ok", name)
    with open(os.path.join(dest, "fonts.css"), "w", encoding="utf-8") as f:
        f.write("/* Pixelify Sans y Figtree: SIL Open Font License 1.1 */\n" + "\n".join(out) + "\n")


if __name__ == "__main__":
    main(sys.argv[1])
