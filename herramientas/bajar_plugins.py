"""Baja los plugins que Forja lleva dentro del instalador, desde la API oficial de Modrinth.

Uso: python -I bajar_plugins.py <carpeta_destino>

- Solo usa api.modrinth.com y cdn.modrinth.com.
- Elige la versión estable más nueva que declare soporte para 26.3 o 26.4 (si no hay, la más nueva estable).
- Comprueba el SHA-512 que publica Modrinth antes de guardar el archivo.
- Escribe plugins.json con versión, licencia, fuente y huella de cada plugin (para los avisos de licencia).
"""
import hashlib
import json
import os
import sys
import urllib.parse
import urllib.request

UA = {"User-Agent": "forja-build/0.1 (build script)"}
TARGET = ("26.3", "26.4")
LOADERS = ["paper", "spigot", "bukkit", "folia"]

# slug de Modrinth -> nombre de archivo final
PLUGINS = {
    "geyser": "Geyser.jar",
    "floodgate": "Floodgate.jar",
    "huskhomes": "HuskHomes.jar",
    "chunky": "Chunky.jar",
    "luckperms": "LuckPerms.jar",
    "spark": "spark.jar",
    "viaversion": "ViaVersion.jar",
    "viabackwards": "ViaBackwards.jar",
    "authmereloaded": "AuthMe.jar",
    "skinsrestorer": "SkinsRestorer.jar",
    "grimac": "Grim.jar",
}


def get_json(url):
    with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=30) as r:
        return json.load(r)


def pick(versions):
    rel = [v for v in versions if v.get("version_type") == "release"] or versions
    for v in rel:
        if any(g in TARGET for g in v.get("game_versions", [])):
            return v
    return rel[0] if rel else None


def main(dest):
    os.makedirs(dest, exist_ok=True)
    manifest = []
    for slug, fname in PLUGINS.items():
        proj = get_json(f"https://api.modrinth.com/v2/project/{slug}")
        q = urllib.parse.quote(json.dumps(LOADERS))
        versions = get_json(f"https://api.modrinth.com/v2/project/{slug}/version?loaders={q}")
        v = pick(versions)
        if not v:
            print(f"!! {slug}: sin versiones")
            continue
        files = [f for f in v["files"] if f.get("primary")] or v["files"]
        f = files[0]
        if not f["url"].startswith("https://cdn.modrinth.com/"):
            print(f"!! {slug}: URL fuera de Modrinth, se omite")
            continue
        with urllib.request.urlopen(urllib.request.Request(f["url"], headers=UA), timeout=120) as r:
            data = r.read()
        got = hashlib.sha512(data).hexdigest()
        if got != f["hashes"]["sha512"]:
            print(f"!! {slug}: SHA-512 no coincide, se descarta")
            continue
        with open(os.path.join(dest, fname), "wb") as out:
            out.write(data)
        lic = proj.get("license") or {}
        manifest.append({
            "slug": slug,
            "name": proj.get("title"),
            "file": fname,
            "version": v["version_number"],
            "game_versions": v.get("game_versions", [])[-4:],
            "license": lic.get("id"),
            "license_url": lic.get("url"),
            "source_url": proj.get("source_url"),
            "page": f"https://modrinth.com/plugin/{slug}",
            "sha512": got,
            "size": len(data),
        })
        print(f"ok {slug} {v['version_number']} {len(data)/1048576:.2f} MB {lic.get('id')}")
    with open(os.path.join(dest, "plugins.json"), "w", encoding="utf-8") as m:
        json.dump(manifest, m, ensure_ascii=False, indent=2)


if __name__ == "__main__":
    main(sys.argv[1])
