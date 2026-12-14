/* Forja: interfaz de la app de escritorio.
   Habla con el backend de Rust (Tauri) con invoke() y escucha sus eventos.
   Todo el texto que viene del servidor se pinta con textContent (nunca innerHTML). */

const $ = (s, el = document) => el.querySelector(s);
const $$ = (s, el = document) => [...el.querySelectorAll(s)];
const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
const fmtGB = (n) => `${(Math.round(n * 10) / 10).toLocaleString("en-US")} GB`;
const half = (n) => Math.floor(n * 2) / 2;

/* ---------------- Puente con Tauri (o datos de prueba fuera de la app) ---------------- */
const T = window.__TAURI__;
const api = T
  ? { invoke: T.core.invoke, listen: T.event.listen }
  : mockApi();

function mockApi() {
  // Solo para revisar la interfaz en un navegador normal. En la app real no se usa.
  const servers = [];
  const handlers = {};
  const emit = (ev, payload) => (handlers[ev] || []).forEach((h) => h({ payload }));
  let running = null;
  return {
    listen: async (ev, h) => { (handlers[ev] ||= []).push(h); },
    invoke: async (cmd, args = {}) => {
      switch (cmd) {
        case "system_info":
          return { totalGb: 15.6, usedGb: 7.2, threads: 16, apps: [{ name: "Windows", gb: 3.4 }, { name: "Chrome", gb: 2.1 }, { name: "Discord", gb: 0.6 }], java: { found: true, major: 25, version: "25.0.5" } };
        case "list_servers": return servers.map((s) => ({ ...s, running: running === s.id }));
        case "bundled_plugins":
          return [["Geyser", "MIT"], ["Floodgate", "MIT"], ["HuskHomes", "Apache-2.0"], ["Chunky", "GPL-3.0-only"], ["LuckPerms", "MIT"], ["ViaVersion", "GPL-3.0-or-later"], ["ViaBackwards", "GPL-3.0-only"], ["AuthMe Reloaded", "GPL-3.0-only"], ["SkinsRestorer", "GPL-3.0-only"], ["GrimAC", "GPL-3.0-or-later"]].map(([name, license]) => ({ name, license, version: "x" }));
        case "create_server": {
          for (let p = 0; p <= 100; p += 10) { emit("create-progress", { pct: p, msg: `Descargando paper ${args.opts.version} · ${p}%` }); await new Promise((r) => setTimeout(r, 60)); }
          const meta = { ...args.opts, id: args.opts.name.toLowerCase().replace(/[^a-z0-9]+/g, "-"), build: "277", created: new Date().toISOString() };
          servers.unshift(meta);
          return meta;
        }
        case "start_server":
          running = args.id;
          setTimeout(() => emit("console", { id: args.id, line: "[12:00:00 INFO]: Done (8.1s)! For help, type \"help\"" }), 300);
          setTimeout(() => emit("console", { id: args.id, line: "[12:00:05 INFO]: Steve joined the game" }), 600);
          return null;
        case "stop_server": running = null; setTimeout(() => emit("server-exit", { id: args.id, line: "El servidor se ha apagado." }), 300); return null;
        case "server_stats": return { running: running === args.id, ramUsedGb: running ? 2.4 : 0, ramMaxGb: 4, uptimeSecs: running ? 754 : 0, players: running ? ["Steve", ".AlexBedrock"] : [], maxPlayers: 10 };
        case "addresses": return { localIp: "192.168.1.34", javaPort: 25565, bedrockPort: 19132, voicePort: null };
        case "public_ip": return "203.0.113.7";
        case "backup_server": return "copia-2026-12-14.zip";
        default: return null;
      }
    },
  };
}

const call = async (cmd, args) => {
  try {
    return await api.invoke(cmd, args);
  } catch (e) {
    toast(typeof e === "string" ? e : "Algo salió mal.");
    throw e;
  }
};

/* ---------------- Navegación ---------------- */
let currentView = "servers";
function showView(name) {
  currentView = name;
  $$(".view").forEach((v) => v.classList.toggle("is-shown", v.dataset.view === name));
  $$(".nav-item").forEach((b) => {
    const on = b.dataset.view === name;
    b.classList.toggle("is-active", on);
    if (on) b.setAttribute("aria-current", "page"); else b.removeAttribute("aria-current");
  });
  $("#main").scrollTop = 0;
  $("#main").focus({ preventScroll: true });
  if (name === "wizard") refreshSystem();
  if (name === "servers") loadServers();
}
$$(".nav-item").forEach((b) => b.addEventListener("click", () => showView(b.dataset.view)));
document.addEventListener("click", (e) => {
  const go = e.target.closest("[data-go]");
  if (go) showView(go.dataset.go);
  const a = e.target.closest("a[href^='https://']");
  if (a) {
    e.preventDefault();
    if (T) call("open_url", { url: a.href }).catch(() => {});
    else window.open(a.href, "_blank", "noopener");
  }
});

let toastTimer;
function toast(msg) {
  const t = $("#toast");
  t.textContent = msg;
  t.hidden = false;
  t.classList.remove("is-hiding");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    t.classList.add("is-hiding");
    setTimeout(() => (t.hidden = true), 400);
  }, 3200);
}

/* ---------------- Paisajes en píxeles (dibujo propio) ---------------- */
function rng(seedStr) {
  let h = 1779033703 ^ seedStr.length;
  for (let i = 0; i < seedStr.length; i++) {
    h = Math.imul(h ^ seedStr.charCodeAt(i), 3432918353);
    h = (h << 13) | (h >>> 19);
  }
  return () => {
    h = Math.imul(h ^ (h >>> 16), 2246822507);
    h = Math.imul(h ^ (h >>> 13), 3266489909);
    return ((h ^= h >>> 16) >>> 0) / 4294967296;
  };
}
const BIOMES = {
  plains: { top: "#7ccf5a", top2: "#9be07a", sub: "#8a5a3b", sub2: "#6e4529" },
  desert: { top: "#e3cf8e", top2: "#f0e0a8", sub: "#cdb576", sub2: "#b59d62" },
  snow: { top: "#eef3f6", top2: "#ffffff", sub: "#8a5a3b", sub2: "#6e4529" },
};
const ORES = ["#5fd3d0", "#f2c14e", "#e5483d", "#d8b48c", "#2b2a2e"];
function drawWorld(canvas, { cols = 120, rows = 44, sky = true } = {}) {
  const r = rng(canvas.dataset.seed || "x");
  const biome = canvas.dataset.biome || "plains";
  const b = BIOMES[biome] || BIOMES.plains;
  canvas.width = cols;
  canvas.height = rows;
  const c = canvas.getContext("2d");
  const g = c.createLinearGradient(0, 0, 0, rows);
  g.addColorStop(0, "#0b0f1a");
  g.addColorStop(0.6, "#151a26");
  c.fillStyle = g;
  c.fillRect(0, 0, cols, rows);
  if (sky) {
    c.fillStyle = "#f1ece2";
    for (let i = 0; i < cols / 5; i++) c.fillRect(Math.floor(r() * cols), Math.floor(r() * rows * 0.35), 1, 1);
    c.fillStyle = "#e8e3cf";
    c.fillRect(Math.floor(cols * 0.78), Math.floor(rows * 0.1), 4, 4);
  }
  const base = rows * 0.5;
  let h = base, v = 0;
  const heights = [];
  for (let x = 0; x < cols; x++) {
    v += (r() - 0.5) * 0.9;
    v *= 0.82;
    h += v;
    h = Math.max(rows * 0.32, Math.min(rows * 0.66, h + (base - h) * 0.04));
    heights.push(Math.round(h));
  }
  for (let x = 0; x < cols; x++) {
    const top = heights[x];
    for (let y = top; y < rows; y++) {
      const d = y - top;
      let col;
      if (d === 0) col = r() < 0.25 ? b.top2 : b.top;
      else if (d < 4) col = r() < 0.2 ? b.sub2 : b.sub;
      else if (y > rows - 6) col = r() < 0.3 ? "#3c3c43" : "#46464e";
      else {
        col = r() < 0.18 ? "#5d5f66" : "#6c6e75";
        if (r() < 0.035 && d > 6) col = ORES[Math.floor(r() * ORES.length)];
      }
      c.fillStyle = col;
      c.fillRect(x, y, 1, 1);
    }
    if (biome !== "desert" && r() < 0.045 && x > 2 && x < cols - 3) {
      c.fillStyle = "#6e4529";
      c.fillRect(x, top - 4, 1, 4);
      c.fillStyle = biome === "snow" ? "#2f6b4a" : "#3f8f3a";
      c.fillRect(x - 2, top - 7, 5, 3);
      c.fillRect(x - 1, top - 8, 3, 1);
    }
  }
}
function drawHero() {
  const hero = $("#world");
  if (hero && hero.clientHeight) {
    const rows = 60;
    drawWorld(hero, { rows, cols: Math.round((rows * hero.clientWidth) / hero.clientHeight) });
  }
}
let worldTimer;
new ResizeObserver(() => { clearTimeout(worldTimer); worldTimer = setTimeout(drawHero, 120); }).observe($("#world"));

/* ---------------- Sistema ---------------- */
let sys = { totalGb: 16, usedGb: 8, apps: [], threads: 4, java: { found: false, major: 0 } };
const MARGIN = 1.5;
const hardMax = () => Math.max(2, half(sys.totalGb - 3));
const freeGb = () => Math.max(0, sys.totalGb - sys.usedGb);

async function refreshSystem() {
  try {
    sys = await api.invoke("system_info");
  } catch { return; }
  $("#sys-ram").textContent = fmtGB(sys.totalGb);
  $("#sys-threads").textContent = sys.threads;
  const j = sys.java;
  $("#sys-java").textContent = j.found ? (j.major >= 25 ? `Java ${j.major} listo` : `Java ${j.major}: necesitas 25`) : "Sin Java";
  $("#about-java").textContent = j.found ? `Java ${j.version} de tu PC` : "No encontrado: instala Java 25 (adoptium.net)";
  updateRam();
}

/* ---------------- Asistente ---------------- */
const PLUGINS = [
  { id: "geyser", name: "Geyser", desc: "Deja entrar a jugadores de Bedrock", lic: "MIT", when: "bedrock", icon: "GY", color: "#5fd3d0" },
  { id: "floodgate", name: "Floodgate", desc: "Bedrock sin cuenta de Java", lic: "MIT", when: "bedrock", icon: "FG", color: "#5fd3d0" },
  { id: "authme", name: "AuthMe", desc: "Contraseña para cuentas no premium", lic: "GPL-3.0", when: "offline", icon: "AM", color: "#f2c14e" },
  { id: "skins", name: "SkinsRestorer", desc: "Skins en modo no premium", lic: "GPL-3.0", when: "offline", icon: "SR", color: "#f2c14e" },
  { id: "voicechat", name: "Simple Voice Chat", desc: "Chat de voz (se baja de Modrinth)", lic: "Todos los derechos", when: "voice", icon: "SV", color: "#e5483d" },
  { id: "huskhomes", name: "HuskHomes", desc: "/home, /tpa, /rtp y /warp", lic: "Apache-2.0", on: true, icon: "HH", color: "#7ccf5a" },
  { id: "chunky", name: "Chunky", desc: "Pregenera el mapa para que no haya lag", lic: "GPL-3.0", on: true, icon: "CH", color: "#7ccf5a" },
  { id: "luckperms", name: "LuckPerms", desc: "Rangos y permisos", lic: "MIT", on: true, icon: "LP", color: "#7ccf5a" },
  { id: "grim", name: "Grim", desc: "Anticheat", lic: "GPL-3.0", on: true, icon: "GR", color: "#7ccf5a" },
  { id: "viaversion", name: "ViaVersion", desc: "Entrar con versiones más nuevas", lic: "GPL-3.0", on: false, icon: "VV", color: "#a39d91" },
  { id: "viabackwards", name: "ViaBackwards", desc: "Entrar con versiones más viejas", lic: "GPL-3.0", on: false, icon: "VB", color: "#a39d91" },
];
const chosen = new Set(PLUGINS.filter((p) => p.on).map((p) => p.id));
let step = 1;
const STEPS = 6;
let ramTouched = false;

function opts() {
  const f = $("#wizard");
  return {
    name: $("#f-name").value.trim(),
    version: $("#f-version").value,
    kind: f.type.value,
    gamemode: f.gamemode.value,
    difficulty: $("#f-difficulty").value,
    seed: $("#f-seed").value.trim(),
    cheats: $("#f-cheats").checked,
    players: Number($("#f-players").value),
    ramGb: Number($("#f-ram").value),
    bedrock: $("#f-bedrock").checked,
    online: f.auth.value === "online",
    voice: $("#f-voice").checked,
    whitelist: $("#f-whitelist").checked,
    plugins: [...chosen],
    eula: $("#f-eula").checked,
  };
}
const autoPlugins = (o) => PLUGINS.filter((p) => (p.when === "bedrock" && o.bedrock) || (p.when === "offline" && !o.online) || (p.when === "voice" && o.voice));

function neededRam(o) {
  let r = 2 + o.players / 10;
  if (o.kind === "folia") r += 1;
  if (o.bedrock) r += 0.5;
  if (o.voice) r += 0.25;
  r += (chosen.size + autoPlugins(o).length) * 0.1;
  return Math.max(2, Math.ceil(r * 2) / 2);
}
function recommendation(o) {
  const need = neededRam(o);
  const safe = half(freeGb() - MARGIN);
  return { need, safe, rec: Math.max(2, Math.min(need, safe, hardMax())), limited: need > safe };
}
const topApps = () => [...sys.apps].sort((a, b) => b.gb - a.gb).slice(0, 3);

function explainRam(o, r) {
  const parts = ["2 GB de base", `${(o.players / 10).toLocaleString("en-US", { maximumFractionDigits: 1 })} GB por ${o.players} jugadores`];
  if (o.kind === "folia") parts.push("1 GB por Folia");
  if (o.bedrock) parts.push("0.5 GB por Geyser");
  parts.push("un poco por plugin");
  let txt = `Necesita unos ${fmtGB(r.need)}: ${parts.join(" + ")}.`;
  if (r.safe < 2) txt += ` Ahora mismo solo quedan ${fmtGB(freeGb())} libres: cierra alguna app antes de encender el servidor.`;
  else if (r.limited) {
    const big = topApps().find((a) => a.name !== "Windows" && a.name !== "Forja");
    txt += ` Con lo que tienes abierto puedes darle ${fmtGB(r.safe)} sin que Windows se ahogue.` + (big ? ` Si cierras ${big.name} (${fmtGB(big.gb)}) tendrías más.` : "");
  } else txt += ` Te sobran ${fmtGB(Math.max(0, half(freeGb() - MARGIN - r.rec)))} libres, así que va holgado.`;
  return txt;
}

function renderBlocks(ram) {
  const wrap = $("#ram-blocks");
  const total = Math.round(sys.totalGb / 0.5);
  if (wrap.children.length !== total) {
    wrap.replaceChildren(...Array.from({ length: total }, () => Object.assign(document.createElement("span"), { className: "blk" })));
  }
  const used = Math.round(sys.usedGb / 0.5);
  const server = Math.round(ram / 0.5);
  const margin = Math.round(MARGIN / 0.5);
  [...wrap.children].forEach((el, i) => {
    let cls = "blk";
    if (i < used) cls += " used";
    else if (i < used + server) cls += i - used < total - used - margin ? " server" : " over";
    else if (i < used + server + margin) cls += " margin";
    el.className = cls;
  });
  wrap.setAttribute("aria-label", `Tu PC usa ${fmtGB(sys.usedGb)} de ${fmtGB(sys.totalGb)}. El servidor tendría ${fmtGB(ram)}.`);
}

function updateRam() {
  const o = opts();
  const r = recommendation(o);
  const input = $("#f-ram");
  input.max = hardMax();
  if (!ramTouched) input.value = r.rec;
  const ram = Number(input.value);
  $("#o-players").textContent = o.players;
  $("#ram-rec").textContent = r.rec.toLocaleString("en-US");
  $("#ram-why").textContent = explainRam(o, r);
  $("#o-ram").textContent = fmtGB(ram);
  $("#now-used").textContent = fmtGB(sys.usedGb);
  $("#now-total").textContent = fmtGB(sys.totalGb);
  $("#now-free").textContent = fmtGB(freeGb());
  $("#now-apps").textContent = topApps().map((a) => `${a.name} ${fmtGB(a.gb)}`).join(" · ");
  $("#btn-use-rec").hidden = ram === r.rec;
  renderBlocks(ram);
  const warn = $("#ram-warn");
  if (ram > r.safe && ram > 2) {
    warn.textContent = `Con lo que tienes abierto, ${fmtGB(ram)} es más de lo que queda libre. Windows empezará a usar el disco y habrá lag. Baja a ${fmtGB(Math.max(2, r.safe))} o cierra apps.`;
    warn.hidden = false;
  } else if (ram < r.need - 0.75) {
    warn.textContent = `Con ${fmtGB(ram)} puede ir corto para ${o.players} jugadores (necesita unos ${fmtGB(r.need)}).`;
    warn.hidden = false;
  } else if (ram > r.need * 2 && ram > 6) {
    warn.textContent = "Más RAM de la necesaria no quita el lag. Si va lento, pregenera el mundo con Chunky.";
    warn.hidden = false;
  } else warn.hidden = true;
}

function renderPlugins() {
  const o = opts();
  const auto = autoPlugins(o);
  const list = $("#plugin-list");
  const items = [...auto, ...PLUGINS.filter((p) => !p.when)].map((p) => {
    const li = document.createElement("li");
    li.className = "plugin";
    const icon = document.createElement("span");
    icon.className = "plugin-icon";
    icon.textContent = p.icon;
    icon.style.background = p.color + "26";
    icon.style.color = p.color;
    const body = document.createElement("span");
    const n = document.createElement("span");
    n.className = "plugin-name";
    n.textContent = p.name;
    const d = document.createElement("span");
    d.className = "plugin-desc";
    d.textContent = `${p.desc} · ${p.lic}`;
    body.append(n, d);
    li.append(icon, body);
    if (p.when) {
      const tag = document.createElement("span");
      tag.className = "plugin-lic";
      tag.textContent = "Automático";
      li.append(tag);
    } else {
      const sw = document.createElement("input");
      sw.type = "checkbox";
      sw.className = "switch";
      sw.checked = chosen.has(p.id);
      sw.setAttribute("aria-label", `Incluir ${p.name}`);
      sw.addEventListener("change", () => { sw.checked ? chosen.add(p.id) : chosen.delete(p.id); updateRam(); });
      li.append(sw);
    }
    return li;
  });
  list.replaceChildren(...items);
}

const GM = { survival: "Supervivencia", creative: "Creativo", adventure: "Aventura" };
const DIFF = { peaceful: "Pacífico", easy: "Fácil", normal: "Normal", hard: "Difícil" };
function renderSummary() {
  const o = opts();
  const ports = ["TCP 25565 (Java)"];
  if (o.bedrock) ports.push("UDP 19132 (Bedrock)");
  if (o.voice) ports.push("UDP 24454 (voz)");
  const rows = [
    ["Nombre", o.name],
    ["Servidor", `${o.kind === "folia" ? "Folia" : "Paper"} ${o.version}`],
    ["Mundo", `${GM[o.gamemode]} · ${DIFF[o.difficulty]} · ${o.cheats ? "con trucos" : "sin trucos"}`],
    ["Semilla", o.seed || "Al azar"],
    ["Jugadores", `Hasta ${o.players}`],
    ["RAM", fmtGB(o.ramGb)],
    ["Quién entra", `${o.bedrock ? "Java + Bedrock" : "Solo Java"} · ${o.online ? "solo premium" : "también no premium"}${o.whitelist ? " · lista blanca" : ""}`],
    ["Plugins", [...autoPlugins(o), ...PLUGINS.filter((p) => chosen.has(p.id))].map((p) => p.name).join(", ")],
    ["Puertos", ports.join(" · ")],
    ["Carpeta", "Documentos\\Forja (una carpeta por servidor)"],
  ];
  $("#summary").replaceChildren(...rows.flatMap(([k, v]) => {
    const dt = document.createElement("dt");
    dt.textContent = k;
    const dd = document.createElement("dd");
    dd.textContent = v;
    return [dt, dd];
  }));
}

const validName = (n) => n.length >= 1 && n.length <= 32 && /^[\p{L}\p{N} _-]+$/u.test(n);
const validSeed = (s) => s.length <= 32 && /^[A-Za-z0-9_-]*$/.test(s);

function goStep(n) {
  step = Math.max(1, Math.min(STEPS, n));
  $$(".step").forEach((s) => s.classList.toggle("is-shown", Number(s.dataset.step) === step));
  $$("[data-step-dot]").forEach((d) => {
    const k = Number(d.dataset.stepDot);
    d.classList.toggle("is-current", k === step);
    d.classList.toggle("is-done", k < step);
  });
  $("#btn-back").disabled = step === 1;
  $("#btn-next").textContent = step === STEPS ? "Crear servidor" : "Siguiente";
  if (step === 3) { refreshSystem(); updateRam(); }
  if (step === 5) renderPlugins();
  if (step === 6) renderSummary();
  $("#main").scrollTop = 0;
}

$("#btn-back").addEventListener("click", () => goStep(step - 1));
$("#btn-next").addEventListener("click", async () => {
  if (step === 1) {
    const ok = validName($("#f-name").value.trim());
    $("#err-name").hidden = ok;
    $("#f-name").setAttribute("aria-invalid", String(!ok));
    if (!ok) return $("#f-name").focus();
  }
  if (step === 2) {
    const ok = validSeed($("#f-seed").value.trim());
    $("#err-seed").hidden = ok;
    $("#f-seed").setAttribute("aria-invalid", String(!ok));
    if (!ok) return $("#f-seed").focus();
  }
  if (step < STEPS) return goStep(step + 1);
  if (!$("#f-eula").checked) {
    $("#err-eula").hidden = false;
    return $("#f-eula").focus();
  }
  $("#err-eula").hidden = true;
  await createServer();
});
$("#f-eula").addEventListener("change", () => { if ($("#f-eula").checked) $("#err-eula").hidden = true; });
$("#f-players").addEventListener("input", updateRam);
$("#f-ram").addEventListener("input", () => { ramTouched = true; updateRam(); });
$("#btn-use-rec").addEventListener("click", () => { ramTouched = false; updateRam(); });
$$('input[name="type"], #f-bedrock, #f-voice').forEach((el) => el.addEventListener("change", updateRam));
$$('input[name="auth"]').forEach((el) => el.addEventListener("change", () => { $("#offline-note").hidden = $("#wizard").auth.value === "online"; updateRam(); }));
$("#f-voice").addEventListener("change", () => ($("#voice-note").hidden = !$("#f-voice").checked));
$("#f-version").addEventListener("change", () => {
  const folia = $('input[name="type"][value="folia"]');
  const v44 = $("#f-version").value === "26.4";
  folia.disabled = v44;
  if (v44 && folia.checked) $('input[name="type"][value="paper"]').checked = true;
});
setInterval(() => {
  if (!document.hidden && currentView === "wizard" && step === 3) refreshSystem();
}, 3000);

let creating = false;
async function createServer() {
  if (creating) return;
  creating = true;
  const btn = $("#btn-next");
  btn.disabled = true;
  $("#btn-back").disabled = true;
  btn.textContent = "Creando…";
  $("#err-create").hidden = true;
  $("#create-progress").hidden = false;
  try {
    const meta = await api.invoke("create_server", { opts: opts() });
    toast(`${meta.name} creado. ¡Enciéndelo!`);
    resetWizard();
    await openServer(meta.id);
  } catch (e) {
    $("#err-create").textContent = typeof e === "string" ? e : "No se pudo crear el servidor.";
    $("#err-create").hidden = false;
  } finally {
    creating = false;
    btn.disabled = false;
    $("#btn-back").disabled = step === 1;
    btn.textContent = step === STEPS ? "Crear servidor" : "Siguiente";
  }
}
api.listen("create-progress", ({ payload }) => {
  $("#create-bar").style.width = `${payload.pct}%`;
  $("#create-msg").textContent = `${payload.pct}% · ${payload.msg}`;
});
function resetWizard() {
  $("#wizard").reset();
  ramTouched = false;
  $("#create-progress").hidden = true;
  $("#create-bar").style.width = "0";
  $("#offline-note").hidden = true;
  $("#voice-note").hidden = true;
  goStep(1);
}

/* ---------------- Lista de servidores ---------------- */
let servers = [];
const BIOME_OF = { survival: "plains", creative: "desert", adventure: "snow" };
async function loadServers() {
  try { servers = await api.invoke("list_servers"); } catch { servers = []; }
  $("#srv-count").textContent = servers.length;
  $("#srv-empty").hidden = servers.length > 0;
  const items = servers.map((s) => {
    const li = document.createElement("li");
    const b = document.createElement("button");
    b.className = "server-card";
    const cv = document.createElement("canvas");
    cv.className = "srv-world";
    cv.dataset.seed = s.id;
    cv.dataset.biome = BIOME_OF[s.gamemode] || "plains";
    cv.setAttribute("aria-hidden", "true");
    const main = document.createElement("span");
    main.className = "srv-main";
    const n = document.createElement("span");
    n.className = "srv-name";
    n.textContent = s.name;
    const m = document.createElement("span");
    m.className = "srv-meta";
    m.textContent = `${s.kind === "folia" ? "Folia" : "Paper"} ${s.version} · ${s.bedrock ? "Java + Bedrock" : "Solo Java"} · ${s.online ? "Premium" : "No premium"} · ${fmtGB(s.ramGb)}`;
    main.append(n, m);
    const stats = document.createElement("span");
    stats.className = "srv-stats";
    stats.textContent = `${GM[s.gamemode] || "Supervivencia"} · hasta ${s.players}`;
    const pill = document.createElement("span");
    pill.className = s.running ? "pill pill-on" : "pill";
    pill.textContent = s.running ? "Encendido" : "Apagado";
    b.append(cv, main, stats, pill);
    b.addEventListener("click", () => openServer(s.id));
    li.append(b);
    drawWorld(cv, { cols: 48, rows: 30, sky: false });
    return li;
  });
  $("#server-list").replaceChildren(...items);
  const on = servers.find((s) => s.running);
  $("#side-dot").classList.toggle("is-on", !!on);
  $("#side-status").textContent = on ? `${on.name} encendido` : "Ningún servidor encendido";
}
$("#btn-open-root").addEventListener("click", () => call("open_folder", { id: null }).catch(() => {}));

/* ---------------- Mi servidor ---------------- */
let current = null; // meta del servidor abierto
let isRunning = false;
let lastLines = [];

async function openServer(id) {
  await loadServers();
  current = servers.find((s) => s.id === id);
  if (!current) return;
  $("#nav-panel").hidden = false;
  $("#h-panel").textContent = current.name;
  $("#panel-meta").textContent = `${current.kind === "folia" ? "Folia" : "Paper"} ${current.version} · ${GM[current.gamemode] || "Supervivencia"} · ${fmtGB(current.ramGb)} de RAM · ${current.online ? "Premium" : "No premium"}`;
  $("#addr-bedrock-box").hidden = !current.bedrock;
  $("#addr-public").textContent = "Oculta";
  $("#console").replaceChildren();
  try {
    const a = await api.invoke("addresses", { id });
    $("#addr-java").textContent = a.localIp;
    $("#addr-bedrock").textContent = a.localIp;
    $("#addr-tip").textContent = `En este mismo PC puedes entrar con localhost.${a.voicePort ? " Chat de voz: puerto UDP 24454." : ""}`;
  } catch {}
  showView("panel");
  await pollStats();
}

function setRunning(on, starting = false) {
  isRunning = on;
  const btn = $("#btn-power");
  btn.textContent = on ? "Apagar" : "Encender";
  btn.className = on ? "btn btn-danger" : "btn btn-primary";
  const st = $("#join-state");
  st.textContent = starting ? "Arrancando…" : on ? "Encendido" : "Apagado";
  st.className = on ? "pill pill-on" : "pill";
  $("#g-state").textContent = starting ? "Arrancando" : on ? "Encendido" : "Apagado";
  $("#g-state-sub").textContent = starting ? "La primera vez tarda más" : on ? "Tus amigos ya pueden entrar" : "Pulsa Encender";
}

$("#btn-power").addEventListener("click", async () => {
  if (!current) return;
  const btn = $("#btn-power");
  btn.disabled = true;
  try {
    if (isRunning) {
      await call("stop_server", { id: current.id });
      $("#g-state").textContent = "Apagando";
      toast("Guardando el mundo y apagando…");
    } else {
      const t = Date.now();
      lastError = "";
      await call("start_server", { id: current.id });
      // Si Java ya se cerró mientras arrancaba, no se marca como encendido.
      if (lastExit < t) {
        setRunning(true, true);
        toast("Encendiendo. La primera vez tarda 1-2 minutos.");
      }
    }
  } catch {}
  btn.disabled = false;
});

$("#btn-backup").addEventListener("click", async () => {
  if (!current) return;
  const b = $("#btn-backup");
  b.disabled = true;
  b.textContent = "Copiando…";
  try {
    const name = await call("backup_server", { id: current.id });
    toast(`Copia guardada: ${name}`);
  } catch {}
  b.disabled = false;
  b.textContent = "Copia de seguridad";
});
$("#btn-folder").addEventListener("click", () => current && call("open_folder", { id: current.id }).catch(() => {}));
$("#btn-public").addEventListener("click", async () => {
  try { $("#addr-public").textContent = await call("public_ip"); } catch {}
});
$$("[data-copy]").forEach((b) => b.addEventListener("click", async () => {
  const txt = $("#" + b.dataset.copy).textContent;
  try { await navigator.clipboard.writeText(txt); toast(`Copiado: ${txt}`); } catch { toast("No se pudo copiar."); }
}));

function fmtUptime(s) {
  if (!s) return "—";
  const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60);
  return h ? `${h} h ${m} min` : `${m} min`;
}

/* Jugadores: cara en píxeles generada con su nombre + acciones de un clic */
const ACTIONS = [
  ["op", "Hacer admin"], ["deop", "Quitar admin"], ["creative", "Creativo"], ["survival", "Supervivencia"], ["whitelist", "Lista blanca"], ["kick", "Echar"], ["ban", "Banear"],
];
let lastPlayers = "";
function renderPlayers(list) {
  const key = list.join("|");
  if (key === lastPlayers) return;
  lastPlayers = key;
  $("#players-empty").hidden = list.length > 0;
  $("#player-list").replaceChildren(...list.map((name) => {
    const li = document.createElement("li");
    li.className = "player";
    const face = document.createElement("canvas");
    face.className = "player-face";
    face.width = 6; face.height = 6;
    const r = rng(name);
    const c = face.getContext("2d");
    const skin = ["#c9956a", "#a8754d", "#e3b58c", "#7a5236"][Math.floor(r() * 4)];
    c.fillStyle = skin; c.fillRect(0, 0, 6, 6);
    c.fillStyle = ["#3b2a1d", "#1f1b18", "#c9a04a", "#8a3b25"][Math.floor(r() * 4)]; c.fillRect(0, 0, 6, 2);
    c.fillStyle = "#fff"; c.fillRect(1, 3, 1, 1); c.fillRect(4, 3, 1, 1);
    c.fillStyle = "#3b5bdb"; c.fillRect(1, 3, 1, 1);
    c.fillRect(4, 3, 1, 1);
    face.setAttribute("aria-hidden", "true");
    const body = document.createElement("span");
    const n = document.createElement("span");
    n.className = "player-name";
    n.textContent = name.replace(/^\./, "");
    const tag = document.createElement("span");
    tag.className = "player-tag";
    tag.textContent = name.startsWith(".") ? "Bedrock" : "Java";
    body.append(n, tag);
    const acts = document.createElement("span");
    acts.className = "player-actions";
    for (const [action, label] of ACTIONS) {
      const b = document.createElement("button");
      b.className = action === "ban" || action === "kick" ? "btn btn-danger btn-sm" : "btn btn-ghost btn-sm";
      b.textContent = label;
      b.addEventListener("click", async () => {
        if ((action === "ban" || action === "kick") && !confirm(`¿Seguro que quieres ${label.toLowerCase()} a ${n.textContent}?`)) return;
        try {
          await call("player_action", { id: current.id, player: name, action });
          toast(`${label}: ${n.textContent}`);
        } catch {}
      });
      acts.append(b);
    }
    li.append(face, body, acts);
    return li;
  }));
}

async function pollStats() {
  if (!current) return;
  try {
    const s = await api.invoke("server_stats", { id: current.id });
    if (s.running !== isRunning || $("#g-state").textContent === "Apagado") setRunning(s.running, s.running && !booted);
    $("#g-ram").textContent = s.ramUsedGb.toFixed(1);
    $("#g-ram-max").textContent = ` / ${fmtGB(s.ramMaxGb)}`;
    $("#g-ram-bar").style.width = `${Math.min(100, (s.ramUsedGb / s.ramMaxGb) * 100)}%`;
    $("#g-players").textContent = s.players.length;
    $("#g-players-max").textContent = ` / ${s.maxPlayers}`;
    $("#g-uptime").textContent = fmtUptime(s.uptimeSecs);
    renderPlayers(s.players);
  } catch {}
}
setInterval(() => { if (currentView === "panel" && !document.hidden) pollStats(); }, 2000);

/* Consola (escondida en opciones avanzadas) */
let booted = false;
function line(text) {
  const out = $("#console");
  const p = document.createElement("p");
  if (/ERROR|Exception/.test(text)) p.className = "wa";
  else if (/Done \(/.test(text)) p.className = "ok";
  p.textContent = text;
  out.append(p);
  while (out.children.length > 800) out.firstChild.remove();
  out.scrollTop = out.scrollHeight;
}
let lastExit = 0;
let lastError = "";
api.listen("console", ({ payload }) => {
  if (!current || payload.id !== current.id) return;
  line(payload.line);
  if (/^Error|ERROR\]|Exception|Unrecognized|Could not/.test(payload.line)) lastError = payload.line;
  if (/Done \(/.test(payload.line)) {
    booted = true;
    setRunning(true);
    toast("¡Servidor listo! Ya pueden entrar tus amigos.");
  }
});
api.listen("server-exit", ({ payload }) => {
  const wasBooted = booted;
  booted = false;
  lastExit = Date.now();
  if (current && payload.id === current.id) {
    line(payload.line);
    setRunning(false);
    renderPlayers([]);
    if (!wasBooted) {
      // Se cerró antes de terminar de arrancar: se avisa y se abre la consola con el detalle.
      toast(lastError ? `El servidor no pudo arrancar: ${lastError.slice(0, 140)}` : "El servidor se cerró al arrancar. Mira el detalle en Opciones avanzadas.");
      const adv = document.querySelector("details.advanced");
      if (adv) adv.open = true;
    }
  }
  loadServers();
});
$("#console-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  const v = $("#cmd").value.trim();
  if (!v || !current) return;
  const p = document.createElement("p");
  p.className = "me";
  p.textContent = `> ${v}`;
  $("#console").append(p);
  $("#cmd").value = "";
  try { await call("send_command", { id: current.id, cmd: v }); } catch {}
});
$("#btn-clear").addEventListener("click", () => $("#console").replaceChildren());

/* ---------------- Qué incluye ---------------- */
async function loadAbout() {
  try {
    const list = await api.invoke("bundled_plugins");
    $("#about-plugins").replaceChildren(...list.map((p) => {
      const li = document.createElement("li");
      const a = document.createElement("span");
      a.textContent = `${p.name} ${p.version || ""}`.trim();
      const b = document.createElement("span");
      b.textContent = p.license || "";
      li.append(a, b);
      return li;
    }));
  } catch {}
}

/* ---------------- Inicio ---------------- */
drawHero();
if (!reduce) {
  $("#world").animate([{ clipPath: "inset(0 100% 0 0)" }, { clipPath: "inset(0 0 0 0)" }], { duration: 900, easing: "steps(20, end)", fill: "backwards", delay: 150 });
}
refreshSystem();
loadServers();
loadAbout();
updateRam();
