"""Genera THIRD_PARTY_NOTICES.md a partir de resources/plugins/plugins.json.

Uso: python -I hacer_avisos.py <plugins.json> <salida.md>
"""
import json
import sys


def main(src, out):
    with open(src, encoding="utf-8") as f:
        plugins = json.load(f)
    lines = [
        "# Avisos de terceros",
        "",
        "Forja se distribuye bajo licencia MIT (ver `LICENSE`). El instalador incluye, sin modificar,",
        "los siguientes plugins de Minecraft como archivos separados (agregación). Cada uno conserva su",
        "propia licencia y su código fuente está disponible en el enlace indicado.",
        "",
        "| Plugin | Versión | Licencia | Código fuente | Huella |",
        "|---|---|---|---|---|",
    ]
    for p in plugins:
        h = p.get("sha512") or p.get("sha256") or ""
        algo = "SHA-512" if p.get("sha512") else "SHA-256"
        src_url = p.get("source_url") or p.get("page")
        lines.append(f"| {p['name']} | {p['version']} | {p.get('license') or 'ver proyecto'} | {src_url} | {algo} `{h[:16]}…` |")
    lines += [
        "",
        "Las licencias GPL-3.0 exigen ofrecer el código fuente de esos plugins: está en los enlaces de",
        "arriba, sin cambios. Forja no modifica ni enlaza su código; solo copia los .jar a la carpeta",
        "`plugins` del servidor que creas.",
        "",
        "## Lo que no se incluye",
        "",
        "- **Servidor de Minecraft (Mojang)**: lo descarga Paper la primera vez que enciendes un servidor.",
        "  Su uso está sujeto a la EULA de Minecraft (https://aka.ms/MinecraftEULA), que acepta cada usuario.",
        "- **Paper / Folia** (GPL-3.0, https://github.com/PaperMC): se descargan de https://fill.papermc.io",
        "  al crear un servidor, comprobando su SHA-256.",
        "- **Simple Voice Chat** (todos los derechos reservados): solo se descarga de Modrinth si activas el",
        "  chat de voz, comprobando su SHA-512. No se redistribuye.",
        "- **Fuentes** Pixelify Sans y Figtree: SIL Open Font License 1.1.",
        "",
    ]
    with open(out, "w", encoding="utf-8") as f:
        f.write("\n".join(lines))


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
