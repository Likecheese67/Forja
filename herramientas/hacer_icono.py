"""Genera el icono de Forja (bloque de hierba en píxeles, dibujo propio) como PNG de 1024x1024 sin dependencias.

Uso: python -I hacer_icono.py <salida.png>
"""
import struct
import sys
import zlib

G, GH, D, DD, T = (0x7c, 0xcf, 0x5a), (0x9b, 0xe0, 0x7a), (0x8a, 0x5a, 0x3b), (0x6e, 0x45, 0x29), None

# 16x16: hierba arriba con borde irregular, tierra abajo con motas
ART = [
    "HHHHHHHHHHHHHHHH",
    "GGGGHGGGGGGHGGGG",
    "GGGGGGGGGGGGGGGG",
    "GGGGGGGGGGGGGGGG",
    "GGGGGGGGGGGGGGGG",
    "GDGGGGDDGGGGGDGG",
    "DDGGDDDDDGGGDDDG",
    "DDDDDdDDDDDDDDDD",
    "DDDDDDDDDdDDDDDD",
    "DdDDDDDDDDDDDdDD",
    "DDDDDDdDDDDDDDDD",
    "DDDDDDDDDDDdDDDD",
    "DDDdDDDDDDDDDDDD",
    "DDDDDDDDdDDDDDdD",
    "DDDDDDDDDDDDDDDD",
    "DdDDDDDDDDDdDDDD",
]
PAL = {"H": GH, "G": G, "D": D, "d": DD}
SIZE, PAD = 1024, 64          # margen transparente para que respire en la barra de tareas
CELL = (SIZE - 2 * PAD) // 16  # 56 px por píxel


def main(out):
    rows = []
    for y in range(SIZE):
        row = bytearray([0])
        for x in range(SIZE):
            cx, cy = (x - PAD) // CELL, (y - PAD) // CELL
            if 0 <= cx < 16 and 0 <= cy < 16 and x >= PAD and y >= PAD:
                r, g, b = PAL[ART[cy][cx]]
                row += bytes((r, g, b, 255))
            else:
                row += b"\x00\x00\x00\x00"
        rows.append(bytes(row))
    raw = zlib.compress(b"".join(rows), 9)

    def chunk(tag, data):
        c = struct.pack(">I", len(data)) + tag + data
        return c + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0)) + chunk(b"IDAT", raw) + chunk(b"IEND", b"")
    with open(out, "wb") as f:
        f.write(png)


if __name__ == "__main__":
    main(sys.argv[1])
