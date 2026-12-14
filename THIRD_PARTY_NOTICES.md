# Avisos de terceros

Forja se distribuye bajo licencia MIT (ver `LICENSE`). El instalador incluye, sin modificar,
los siguientes plugins de Minecraft como archivos separados (agregación). Cada uno conserva su
propia licencia y su código fuente está disponible en el enlace indicado.

| Plugin | Versión | Licencia | Código fuente | Huella |
|---|---|---|---|---|
| Geyser | 2.12.2-b1335 | MIT | https://github.com/GeyserMC/Geyser/ | SHA-512 `81cc82dcde6fb895…` |
| Floodgate | 2.2.5-b141 | MIT | https://github.com/GeyserMC/Floodgate | SHA-256 `21570aff9ce17d69…` |
| HuskHomes | 4.11.2 | Apache-2.0 | https://github.com/WiIIiam278/HuskHomes/ | SHA-512 `a1a516c30ce1996a…` |
| Chunky | 1.5.120 | GPL-3.0-only | https://github.com/pop4959/Chunky | SHA-512 `27437952d829682f…` |
| LuckPerms | v5.5.95-bukkit | MIT | https://github.com/lucko/LuckPerms | SHA-512 `4d9fab157dafa710…` |
| ViaVersion | 5.13.0 | GPL-3.0-or-later | https://github.com/ViaVersion/ViaVersion | SHA-512 `9d43d3664a01412a…` |
| ViaBackwards | 5.13.0 | GPL-3.0-only | https://github.com/ViaVersion/ViaBackwards | SHA-512 `d4eafb0f69c1d342…` |
| AuthMeReloaded | 6.0.1 | GPL-3.0-only | https://github.com/AuthMe/AuthMeReloaded | SHA-512 `e9a3e70883add9d2…` |
| SkinsRestorer | 15.12.7 | GPL-3.0-only | https://github.com/SkinsRestorer/SkinsRestorer | SHA-512 `d1c94139236f5a43…` |
| Grim Anticheat | 2.3.74 | GPL-3.0-or-later | https://github.com/GrimAnticheat/Grim | SHA-512 `3ac8793dccccc05b…` |

Las licencias GPL-3.0 exigen ofrecer el código fuente de esos plugins: está en los enlaces de
arriba, sin cambios. Forja no modifica ni enlaza su código; solo copia los .jar a la carpeta
`plugins` del servidor que creas.

## Lo que no se incluye

- **Servidor de Minecraft (Mojang)**: lo descarga Paper la primera vez que enciendes un servidor.
  Su uso está sujeto a la EULA de Minecraft (https://aka.ms/MinecraftEULA), que acepta cada usuario.
- **Paper / Folia** (GPL-3.0, https://github.com/PaperMC): se descargan de https://fill.papermc.io
  al crear un servidor, comprobando su SHA-256.
- **Simple Voice Chat** (todos los derechos reservados): solo se descarga de Modrinth si activas el
  chat de voz, comprobando su SHA-512. No se redistribuye.
- **Fuentes** Pixelify Sans y Figtree: SIL Open Font License 1.1.
