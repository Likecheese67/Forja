# Forja

Crea tu propio servidor de Minecraft en tu PC, sin tocar archivos ni comandos.

- **Java y Bedrock**: con Geyser y Floodgate, los amigos de móvil y consola entran al mismo servidor.
- **Premium o no premium**: en modo no premium añade AuthMe (contraseña) y SkinsRestorer (skins).
- **RAM recomendada según tu PC**: mira cuánta memoria usa Windows en ese momento y te dice cuánta darle.
- **Mundo a tu gusto**: semilla, supervivencia, creativo o aventura, dificultad y trucos.
- **Plugins incluidos**: HuskHomes (/home, /tpa, /rtp, /warp), Chunky, LuckPerms, Grim, ViaVersion...
- **Fácil**: un botón para encender, la IP lista para copiar y los jugadores conectados con botones para
  darles admin, cambiarles el modo, echarlos o banearlos.
- **Chat de voz** opcional (Simple Voice Chat, se descarga de Modrinth al activarlo).

## Instalar

1. Descarga `Forja_x.y.z_x64-setup.exe` desde [Releases](../../releases).
2. Necesitas **Java 25** o superior (por ejemplo, [Temurin 25](https://adoptium.net/)).
3. Abre Forja → **Crear servidor** → sigue los 6 pasos → **Encender**.

Los servidores se guardan en `Documentos\Forja`.

## Para que entren tus amigos

- **En tu casa (mismo WiFi):** la IP que muestra Forja en "Cómo entrar".
- **Desde fuera:** abre el puerto TCP 25565 (Java) y UDP 19132 (Bedrock) en tu router, o usa un túnel
  como [playit.gg](https://playit.gg/). Forja nunca cambia tu router.

## Compilar desde el código

Requisitos: Node.js 20+, Rust (rustup), Visual Studio Build Tools con C++ y Python 3.

```powershell
python -I herramientas/bajar_plugins.py src-tauri/resources/plugins
python -I herramientas/bajar_floodgate.py src-tauri/resources/plugins
npm install
npm run build
```

El instalador queda en `src-tauri/target/release/bundle/nsis/`.

## Seguridad y privacidad

- Sin cuentas, sin telemetría. Solo se conecta a PaperMC y Modrinth al crear un servidor, y a
  api.ipify.org si pulsas "Ver mi IP pública".
- Cada descarga se comprueba con su huella (SHA-256 / SHA-512) y solo desde una lista fija de hosts.
- La interfaz no puede ejecutar comandos del sistema ni leer rutas libres: todo pasa por comandos de
  Rust que validan cada dato.
- La EULA de Minecraft la acepta cada usuario en la app; Forja nunca la acepta por él.

## Licencias

Forja: MIT (ver `LICENSE`). Los plugins incluidos conservan sus licencias: ver `THIRD_PARTY_NOTICES.md`.
Minecraft es una marca de Mojang/Microsoft. Forja no está afiliada a Mojang ni a Microsoft.
