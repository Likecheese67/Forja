"""Baja Floodgate (Spigot/Paper) desde la API oficial de GeyserMC y verifica su SHA-256.

Uso: python -I bajar_floodgate.py <carpeta_destino>
"""
import hashlib
import json
import os
import sys
import urllib.request

UA = {"User-Agent": "forja-build/0.1 (build script)"}
BASE = "https://download.geysermc.org/v2/projects/floodgate/versions/latest/builds/latest"


def main(dest):
    with urllib.request.urlopen(urllib.request.Request(BASE, headers=UA), timeout=30) as r:
        info = json.load(r)
    dl = info["downloads"]["spigot"]
    with urllib.request.urlopen(urllib.request.Request(BASE + "/downloads/spigot", headers=UA), timeout=120) as r:
        data = r.read()
    got = hashlib.sha256(data).hexdigest()
    if got != dl["sha256"]:
        sys.exit("SHA-256 no coincide")
    with open(os.path.join(dest, "Floodgate.jar"), "wb") as f:
        f.write(data)
    mpath = os.path.join(dest, "plugins.json")
    with open(mpath, encoding="utf-8") as m:
        manifest = json.load(m)
    manifest = [p for p in manifest if p["slug"] != "floodgate"]
    manifest.insert(1, {
        "slug": "floodgate",
        "name": "Floodgate",
        "file": "Floodgate.jar",
        "version": f"{info['version']}-b{info['build']}",
        "license": "MIT",
        "license_url": "https://github.com/GeyserMC/Floodgate/blob/master/LICENSE",
        "source_url": "https://github.com/GeyserMC/Floodgate",
        "page": "https://geysermc.org/download",
        "sha256": got,
        "size": len(data),
    })
    with open(mpath, "w", encoding="utf-8") as m:
        json.dump(manifest, m, ensure_ascii=False, indent=2)
    print(f"ok floodgate {info['version']}-b{info['build']} {len(data)/1048576:.2f} MB")


if __name__ == "__main__":
    main(sys.argv[1])
