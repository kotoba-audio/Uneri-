// =============================================================================
// Kotoba Uneri — interface web.
//
// Tout le contenu (effets, réglages, styles) vient du catalogue envoyé par Rust :
// ajouter un effet côté Rust l'ajoute automatiquement ici.
//
// Rust → JS : OR.receive({type: "state" | "meters", ...})
// JS → Rust : window.ipc.postMessage(JSON.stringify({type: ..., ...}))
// Sans `window.ipc` (ouverture dans un navigateur), on charge dev-mock.js.
// =============================================================================
"use strict";

const S = { catalog: null, settings: null, style: null, audio: null, metronome: null };
const ui = { knobs: new Map(), pedals: new Map(), segs: new Map() };
let built = false;

const OR = (window.OR = { receive });

function send(msg) {
  if (window.ipc) window.ipc.postMessage(JSON.stringify(msg));
  else mock.send(msg);
}

function receive(msg) {
  if (msg.type === "state") {
    S.catalog = msg.catalog;
    for (const a of S.catalog.artists) [a.color, a.color2] = GENRE_COLORS[a.genre] || GENRE_COLORS.Rock;
    S.settings = msg.settings;
    S.style = msg.style;
    S.audio = msg.audio;
    S.metronome = msg.metronome;
    S.instrument = msg.instrument || "bass";
    applySkin(msg.skin || "rack", false);
    if (!built) build();
    syncAll();
  } else if (msg.type === "meters") {
    onMeters(msg);
  }
}

// ----------------------------------------------------------------- utilitaires

const $ = (id) => document.getElementById(id);
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
function h(tag, cls, html) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (html != null) e.innerHTML = html;
  return e;
}

/** Lumière du rack par famille d'artistes : [principale, secondaire]. */
const GENRE_COLORS = {
  Rock: ["#ff7a2e", "#d0245c"], Blues: ["#5aa8ff", "#2b3fd0"], Metal: ["#ff4a30", "#7a1fd0"],
  Grunge: ["#a6e04a", "#1f8f7a"], Indie: ["#ffb14a", "#2f6bff"], "New wave": ["#4fe3d0", "#5a35e0"],
  Planant: ["#9a8cff", "#c23fd8"], Funk: ["#ffd23f", "#e0457a"],
};

const findPreset = (id) => S.catalog.styles.find((s) => s.id === id) || S.catalog.artists.find((a) => a.id === id);
const fxDef = (id) => S.catalog.fx.find((f) => f.id === id);
const fxState = (id) => S.settings.fx[id];

// Mêmes conversions que `ParamSpec` côté Rust.
function norm(p, v) {
  v = clamp(v, p.min, p.max);
  return p.log ? Math.log(v / p.min) / Math.log(p.max / p.min) : (v - p.min) / (p.max - p.min);
}
function denorm(p, n) {
  n = clamp(n, 0, 1);
  const v = p.log ? p.min * Math.pow(p.max / p.min, n) : p.min + n * (p.max - p.min);
  return p.choices.length ? Math.round(v) : v;
}
function fmt(p, v) {
  if (p.choices.length) return p.choices[Math.round(v)] ?? "?";
  switch (p.unit) {
    case "%": return `${Math.round(v * 100)} %`;
    case "": return v.toFixed(1);
    case "st": return `${v >= 0 ? "+" : ""}${Math.round(v)} st`;
    default: return Math.abs(v) >= 100 ? `${Math.round(v)} ${p.unit}` : `${v.toFixed(1)} ${p.unit}`;
  }
}

// ----------------------------------------------------------- info-bulle valeur

const tip = (() => {
  const el = h("div", "value-tip");
  el.hidden = true;
  document.body.appendChild(el);
  return {
    show(target, text) {
      const r = target.getBoundingClientRect();
      el.style.left = `${r.left + r.width / 2}px`;
      el.style.top = `${r.top}px`;
      el.textContent = text;
      el.hidden = false;
    },
    hide() { el.hidden = true; },
  };
})();

// --------------------------------------------------------------------- potard

/** Potard rotatif : glisser verticalement, molette, Maj = fin, double-clic = défaut. */
function knob({ spec, value, cls = "", label, onChange }) {
  const el = h("div", `knob ${cls}`);
  el.innerHTML = `
    <div class="knob-dial">
      <svg class="knob-ring" viewBox="0 0 100 100">
        <circle class="track" cx="50" cy="50" r="45" pathLength="100" stroke-dasharray="75 100"/>
        <circle class="value" cx="50" cy="50" r="45" pathLength="100" stroke-dasharray="0 100"/>
      </svg>
      <div class="knob-cap"></div>
    </div>
    <div class="knob-value"></div>
    <div class="knob-name"></div>`;
  const ring = el.querySelector(".value");
  const cap = el.querySelector(".knob-cap");
  const valueEl = el.querySelector(".knob-value");
  el.querySelector(".knob-name").textContent = label ?? spec.name;
  el.title = "Glisser · molette · Maj = fin · double-clic = défaut";

  let cur = value;
  let pos = norm(spec, value); // position continue (utile pour les pas discrets)

  function render() {
    const n = norm(spec, cur);
    ring.setAttribute("stroke-dasharray", `${(75 * n).toFixed(2)} 100`);
    cap.style.transform = `rotate(${-135 + 270 * n}deg)`;
    valueEl.textContent = fmt(spec, cur);
  }
  function apply(n, emit) {
    pos = clamp(n, 0, 1);
    const v = denorm(spec, pos);
    if (v !== cur) {
      cur = v;
      render();
      if (emit) onChange(v);
    }
  }

  el.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) return;
    e.preventDefault();
    el.setPointerCapture(e.pointerId);
    el.classList.add("active");
    pos = norm(spec, cur);
    let lastY = e.clientY;
    tip.show(el, fmt(spec, cur));
    const move = (ev) => {
      const dy = lastY - ev.clientY;
      lastY = ev.clientY;
      apply(pos + dy / (ev.shiftKey ? 900 : 180), true);
      tip.show(el, fmt(spec, cur));
    };
    const up = () => {
      el.classList.remove("active");
      tip.hide();
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("pointercancel", up);
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", up);
  });
  el.addEventListener("dblclick", () => {
    pos = norm(spec, spec.default);
    cur = spec.default;
    render();
    onChange(cur);
  });
  el.addEventListener(
    "wheel",
    (e) => {
      e.preventDefault();
      pos = norm(spec, cur);
      apply(pos - Math.sign(e.deltaY) * (e.shiftKey ? 0.004 : 0.025), true);
      tip.show(el, fmt(spec, cur));
      clearTimeout(el._tipTimer);
      el._tipTimer = setTimeout(tip.hide, 700);
    },
    { passive: false },
  );

  render();
  return {
    el,
    set(v) {
      cur = v;
      pos = norm(spec, v);
      render();
    },
  };
}

// --------------------------------------------------------------- sélecteurs

/** Boutons segmentés. `options` = [[valeur, libellé], ...]. */
function seg(el, options, onPick) {
  el.innerHTML = "";
  const buttons = options.map(([value, label]) => {
    const b = h("button", "", label);
    b.type = "button";
    b.addEventListener("click", (e) => {
      e.preventDefault();
      onPick(value);
    });
    el.appendChild(b);
    return [value, b];
  });
  return {
    set(v) {
      for (const [value, b] of buttons) b.classList.toggle("on", value === v);
    },
    enable(v, on) {
      for (const [value, b] of buttons) if (value === v) b.disabled = !on;
    },
  };
}

// ------------------------------------------------------------- fader vertical

function fader(el, { label, min, max, onChange }) {
  el.innerHTML = `
    <div class="fader-label">${label}</div>
    <div class="fader-body">
      <div class="fader-slot"></div>
      <div class="fader-leds">${"<i></i>".repeat(18)}</div>
      <div class="fader-thumb"></div>
    </div>
    <div class="fader-value"></div>`;
  const body = el.querySelector(".fader-body");
  const thumb = el.querySelector(".fader-thumb");
  const valueEl = el.querySelector(".fader-value");
  const leds = [...el.querySelectorAll(".fader-leds i")];
  leds.forEach((l, i) => {
    if (i >= 15) l.classList.add("r");
    else if (i >= 12) l.classList.add("w");
  });
  let cur = 0;

  function render() {
    const n = (cur - min) / (max - min);
    thumb.style.top = `${(1 - n) * 100}%`;
    valueEl.textContent = `${cur >= 0 ? "+" : ""}${cur.toFixed(1)} dB`;
  }
  function fromY(clientY) {
    const r = body.getBoundingClientRect();
    const n = clamp(1 - (clientY - r.top) / r.height, 0, 1);
    cur = Math.round((min + n * (max - min)) * 2) / 2;
    render();
    onChange(cur);
  }
  body.addEventListener("pointerdown", (e) => {
    body.setPointerCapture(e.pointerId);
    fromY(e.clientY);
    const move = (ev) => fromY(ev.clientY);
    const up = () => {
      body.removeEventListener("pointermove", move);
      body.removeEventListener("pointerup", up);
    };
    body.addEventListener("pointermove", move);
    body.addEventListener("pointerup", up);
  });
  body.addEventListener("dblclick", () => {
    cur = 0;
    render();
    onChange(cur);
  });

  return {
    set(v) {
      cur = v;
      render();
    },
    /** Voyant de saturation : reste allumé 1,5 s. */
    clip() {
      el.classList.add("clip");
      el.querySelector(".fader-label").textContent = "CLIP";
      clearTimeout(el._clipTimer);
      el._clipTimer = setTimeout(() => {
        el.classList.remove("clip");
        el.querySelector(".fader-label").textContent = label;
      }, 1500);
    },
    level(n) {
      const lit = Math.round(n * leds.length);
      leds.forEach((l, i) => l.classList.toggle("on", i < lit));
    },
  };
}

// =============================================================================
// Construction de l'interface (une seule fois, à partir du catalogue)
// =============================================================================

function build() {
  buildTopbar();
  buildTuner();
  buildMetronome();
  buildDrum();
  buildPanels();
  buildChain();
  buildFaders();
  buildAmp();
  buildBoard();
  buildSettings();
  built = true;
}

function setParam(fx, param, value) {
  fxState(fx).params[param] = value;
  send({ type: "set_param", fx, param, value });
  syncPreset();
}

function setEnabled(fx, enabled) {
  fxState(fx).enabled = enabled;
  send({ type: "set_enabled", fx, enabled });
  syncPedal(fx);
  syncAmp();
  syncStages();
  syncPreset();
}

// --------------------------------------------------------------------- skins

/** Les thèmes : disposition commune dans rack.css, habillage Vista dans vista.css. */
const SKINS = [
  { id: "rack", name: "Uneri", desc: "Rack photoréaliste, lumière selon le preset", swatch: "url(rack/rack.webp) 12% 88% / 620%" },
  { id: "vista", name: "Vista", desc: "Verre Aero, aurore et orbe, sans retenue", swatch: "linear-gradient(180deg, #ffffff99, #ffffff22 48%, #00000055 50%, transparent), linear-gradient(120deg, #0a3f7c, #1fa8d6 55%, #7be06a)" },
];

/** La scène fait toujours 1360×880 points ; --fit l'adapte à la fenêtre. */
function setupFit() {
  const fit = () => document.documentElement.style.setProperty("--fit", Math.min(innerWidth / 1360, innerHeight / 880).toFixed(4));
  fit();
  window.addEventListener("resize", fit);
}

function applySkin(id, persist) {
  if (!SKINS.some((s) => s.id === id)) id = SKINS[0].id; // thème retiré depuis
  document.documentElement.dataset.skin = id;
  for (const b of document.querySelectorAll(".skin-item")) b.classList.toggle("on", b.dataset.skin === id);
  if (persist) send({ type: "set_skin", id });
}

function buildSkins() {
  const list = $("skin-list");
  for (const s of SKINS) {
    const b = h("button", "skin-item", `<div class="skin-swatch"></div><div><strong>${s.name}</strong><span>${s.desc}</span></div>`);
    b.dataset.skin = s.id;
    b.querySelector(".skin-swatch").style.background = s.swatch;
    b.addEventListener("click", () => {
      applySkin(s.id, true);
    });
    list.appendChild(b);
  }
  applySkin(document.documentElement.dataset.skin, false);
}

// ------------------------------------------------------------------ en-tête

function buildTopbar() {
  setupFit();
  setupVisualizer();
  buildSkins();
  ui.instrument = seg($("instrument"), [["bass", "BASSE"], ["guitar", "GUITARE"]], selectInstrument);
  $("prev-style").addEventListener("click", () => drum.step(-1, true));
  $("next-style").addEventListener("click", () => drum.step(1, true));
  $("preset-mod").addEventListener("click", () => S.style && selectStyle(S.style));
  $("power").addEventListener("click", togglePower);
  $("open-settings").addEventListener("click", () => openOptions("audio"));
  $("orb").addEventListener("click", () => openOptions("look"));
  $("uac-ok").addEventListener("click", () => ($("uac").hidden = true));
  const clock = () => ($("clock").textContent = new Date().toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" }));
  clock();
  setInterval(clock, 5000);
}

function togglePower() {
  if (S.audio.running) send({ type: "stop" });
  else if (S.audio.input == null || S.audio.output == null) $("settings").hidden = false;
  else send({ type: "start" });
}

function selectStyle(id) {
  const st = findPreset(id);
  if (!st) return;
  const keep = S.settings;
  S.settings = structuredClone(st.settings);
  S.settings.input_gain_db = keep.input_gain_db;
  S.settings.output_gain_db = keep.output_gain_db;
  S.settings.oversampling = keep.oversampling;
  S.style = id;
  S.instrument = st.instrument;
  send({ type: "set_style", id });
  syncAll();
}

/** Passe de la basse à la guitare (ou l'inverse) : on charge le 1er preset de l'instrument. */
function selectInstrument(instrument) {
  if (instrument !== S.instrument) selectStyle(presetsFor(bank, instrument)[0].id);
}

// ---------------------------------------------------------------- accordeur

function buildTuner() {
  const g = $("tuner-ticks");
  for (let c = -50; c <= 50; c += 5) {
    const a = ((c * 1.2) * Math.PI) / 180;
    const major = c % 25 === 0;
    const r1 = major ? 68 : 73;
    const x1 = 100 + r1 * Math.sin(a), y1 = 100 - r1 * Math.cos(a);
    const x2 = 100 + 82 * Math.sin(a), y2 = 100 - 82 * Math.cos(a);
    const line = document.createElementNS("http://www.w3.org/2000/svg", "line");
    Object.entries({ x1, y1, x2, y2 }).forEach(([k, v]) => line.setAttribute(k, v.toFixed(2)));
    line.setAttribute("class", major ? "tick major" : "tick");
    g.appendChild(line);
  }
  $("tuner").classList.add("idle");
}

function updateTuner(t) {
  const el = $("tuner");
  if (!t) {
    el.classList.add("idle");
    el.classList.remove("in-tune");
    $("tuner-note").textContent = "–";
    $("tuner-oct").textContent = "";
    $("tuner-hz").textContent = S.audio?.running ? "joue une corde" : "son arrêté";
    $("tuner-needle").style.transform = "rotate(0deg)";
    return;
  }
  el.classList.remove("idle");
  el.classList.toggle("in-tune", Math.abs(t.cents) < 3);
  $("tuner-note").textContent = t.note;
  $("tuner-oct").textContent = t.octave;
  $("tuner-hz").textContent = `${t.hz.toFixed(1)} Hz · ${t.cents >= 0 ? "+" : ""}${t.cents.toFixed(0)} ct`;
  $("tuner-needle").style.transform = `rotate(${clamp(t.cents, -50, 50) * 1.2}deg)`;
}

// ---------------------------------------------------------------- métronome

const metro = { on: false, bpm: 100, volume: 0.4, taps: [], lastTick: null };

function sendMetro() {
  send({ type: "metronome", on: metro.on, bpm: metro.bpm, volume: metro.volume });
  syncMetro();
}

function buildMetronome() {
  const setBpm = (v) => {
    metro.bpm = clamp(Math.round(v), 30, 300);
    sendMetro();
  };
  $("metro-minus").addEventListener("click", () => setBpm(metro.bpm - 1));
  $("metro-plus").addEventListener("click", () => setBpm(metro.bpm + 1));
  $("metro-play").addEventListener("click", () => {
    metro.on = !metro.on;
    sendMetro();
  });
  $("metro-tap").addEventListener("click", () => {
    const now = performance.now();
    metro.taps = metro.taps.filter((t) => now - t < 2500).concat(now);
    if (metro.taps.length >= 2) {
      const gaps = metro.taps.slice(1).map((t, i) => t - metro.taps[i]);
      setBpm(60000 / (gaps.reduce((a, b) => a + b) / gaps.length));
    }
  });
  const bpmEl = $("metro-bpm");
  bpmEl.addEventListener("pointerdown", (e) => {
    bpmEl.setPointerCapture(e.pointerId);
    let lastY = e.clientY;
    let acc = metro.bpm;
    const move = (ev) => {
      acc += (lastY - ev.clientY) / 3;
      lastY = ev.clientY;
      setBpm(acc);
    };
    const up = () => {
      bpmEl.removeEventListener("pointermove", move);
      bpmEl.removeEventListener("pointerup", up);
    };
    bpmEl.addEventListener("pointermove", move);
    bpmEl.addEventListener("pointerup", up);
  });
  bpmEl.addEventListener("wheel", (e) => {
    e.preventDefault();
    setBpm(metro.bpm - Math.sign(e.deltaY));
  }, { passive: false });
}

function syncMetro() {
  $("metro-bpm").textContent = metro.bpm;
  const play = $("metro-play");
  play.classList.toggle("active", metro.on);
  play.querySelector("span").textContent = metro.on ? "Stop" : "Jouer";
  play.querySelector("svg").innerHTML = metro.on ? '<path d="M7 6h4v12H7zM13 6h4v12h-4z"/>' : '<path d="M8 5v14l11-7z"/>';
}

function flashBeat(beat) {
  const dots = [...$("metro-beats").children];
  dots.forEach((d, i) => {
    d.classList.toggle("on", i === beat);
    d.classList.toggle("accent", i === 0);
  });
  clearTimeout(flashBeat.timer);
  flashBeat.timer = setTimeout(() => dots.forEach((d) => d.classList.remove("on")), 110);
}

// ------------------------------------------------------- roue des styles (tambour)

const drum = {
  pos: 0, // position continue, en « crans » (non bornée : la roue tourne à l'infini)
  step: null,
  settleTimer: null,
};

/** Contenu de la roue : « styles » ou « artists ». */
let bank = "styles";
/** Presets de l'instrument joué, dans l'ordre du catalogue. */
const presetsFor = (bank, instrument) => S.catalog[bank].filter((s) => s.instrument === instrument);

function buildDrum() {
  const cyl = $("drum-cyl");
  // Le contenu dépend de l'instrument et de la banque.
  const itemH = 88;
  let styles = [];
  let items = [];
  let n = 1;
  let stepDeg = 360;
  let radius = 0;

  const mod = (a) => ((a % n) + n) % n;
  function render() {
    cyl.style.transform = `translateZ(${-radius}px)`;
    const sel = mod(Math.round(drum.pos));
    items.forEach((it, i) => {
      // Écart au centre, par le plus court chemin : le tambour tourne à l'infini.
      const d = mod(i - drum.pos + n / 2) - n / 2;
      it.style.transform = `rotateX(${-d * stepDeg}deg) translateZ(${radius}px)`;
      it.classList.toggle("far", Math.abs(d) * stepDeg > 75);
      it.classList.toggle("selected", i === sel);
    });
  }
  function settle() {
    drum.pos = Math.round(drum.pos);
    render();
    const id = styles[mod(drum.pos)].id;
    if (id !== S.style) selectStyle(id);
  }
  function goTo(i, commit) {
    const cur = mod(Math.round(drum.pos));
    let d = i - cur;
    if (d > n / 2) d -= n;
    if (d < -n / 2) d += n;
    drum.pos = Math.round(drum.pos) + d;
    render();
    if (commit) settle();
  }
  drum.rebuild = () => {
    const instrument = S.instrument;
    drum.key = `${bank} ${instrument}`;
    styles = presetsFor(bank, instrument);
    n = Math.max(styles.length, 1);
    // Cran borné : la roue garde la même courbure avec 5 presets ou avec 50.
    stepDeg = clamp(360 / n, 26, 30);
    radius = itemH / 2 / Math.tan(((stepDeg / 2) * Math.PI) / 180);
    cyl.innerHTML = "";
    items = styles.map((st, i) => {
      const it = h("div", "drum-item", st.name);
      it.addEventListener("click", () => {
        if (drum.dragged) return;
        goTo(i, true);
      });
      cyl.appendChild(it);
      return it;
    });
    drum.pos = Math.max(0, styles.findIndex((s) => s.id === S.style));
    render();
  };
  drum.step = (d, commit) => {
    drum.pos = Math.round(drum.pos) + d;
    render();
    clearTimeout(drum.settleTimer);
    if (commit) drum.settleTimer = setTimeout(settle, 260);
  };
  drum.show = (id) => {
    const i = styles.findIndex((s) => s.id === id);
    if (i >= 0) goTo(i, false);
  };
  drum.rebuild();

  const el = $("drum");
  el.addEventListener("wheel", (e) => {
    e.preventDefault();
    const now = performance.now();
    if (now - (drum.lastWheel || 0) < 90) return;
    drum.lastWheel = now;
    drum.step(Math.sign(e.deltaY), true);
  }, { passive: false });
  el.addEventListener("pointerdown", (e) => {
    const startY = e.clientY;
    const startPos = drum.pos;
    drum.dragged = false;
    const move = (ev) => {
      const dy = ev.clientY - startY;
      if (!drum.dragged && Math.abs(dy) > 4) {
        // On ne capture le pointeur qu'une fois le glissement commencé : un simple
        // clic doit rester un clic sur le style visé.
        drum.dragged = true;
        el.setPointerCapture(ev.pointerId);
        cyl.classList.add("dragging");
      }
      if (!drum.dragged) return;
      drum.pos = startPos - dy / itemH;
      render();
    };
    const up = () => {
      cyl.classList.remove("dragging");
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      if (drum.dragged) settle();
      setTimeout(() => (drum.dragged = false), 0);
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
  });
}

/** Remplit la roue avec les styles ou les artistes, sans changer le son. */
function setBank(id) {
  bank = id;
  drum.rebuild();
  syncBrowser();
}

// ------------------------------------------------------------ fiche et liste

const panels = { left: "card", list: true, genre: "Tous" };

function buildPanels() {
  for (const b of $("view-toggles").children) {
    b.addEventListener("click", () => {
      const id = b.dataset.panel;
      if (id === "list") panels.list = !panels.list;
      else panels.left = panels.left === id ? "" : id;
      syncPanels();
    });
  }
  $("browser-search").addEventListener("input", syncBrowser);
  syncPanels();
}

function syncPanels() {
  const root = document.documentElement.dataset;
  root.left = panels.left;
  root.list = panels.list ? "on" : "off";
  for (const b of $("view-toggles").children) {
    const on = b.dataset.panel === "list" ? panels.list : panels.left === b.dataset.panel;
    b.classList.toggle("on", on);
    b.setAttribute("aria-pressed", on);
  }
}

/** Photo d'un artiste, ou ses initiales quand aucune photo libre n'existe. */
function portrait(p) {
  if (p.photo) {
    const img = h("img", "portrait");
    img.src = `artists/${p.id}.webp`;
    img.alt = "";
    img.draggable = false;
    return img;
  }
  const el = h("span", "portrait");
  el.style.setProperty("--c", p.color);
  if (p.genre) el.textContent = p.name.split(" ").map((w) => w[0]).join("").slice(0, 2);
  return el;
}

function link(url, text) {
  const a = h("a");
  a.href = url;
  a.target = "_self"; // Rust intercepte et ouvre le navigateur
  a.textContent = text;
  return a;
}

function syncCard() {
  const p = findPreset(S.style);
  const card = $("preset-card");
  card.innerHTML = "";
  if (!p) return;
  card.appendChild(portrait(p));
  const body = h("div", "card-body");
  const add = (tag, text) => (body.appendChild(h(tag)).textContent = text);
  add("strong", p.genre || "Style");
  add("h2", "Comment ça sonne");
  add("p", p.description);
  if (p.recipe) {
    add("h2", "Comment c'est fait");
    add("p", p.recipe);
    const foot = h("p", "card-foot", "Inspiré de l'artiste, sans affiliation. ");
    foot.appendChild(link(p.source, "Source"));
    if (p.photo) {
      foot.append(". Photo recadrée : ");
      foot.appendChild(link(p.photo.page, `${p.photo.by}, ${p.photo.lic}`));
    }
    body.appendChild(foot);
  }
  card.appendChild(body);
}

/** Liste filtrée par famille et par recherche ; « Styles » donne les styles maison. */
function syncBrowser() {
  const artists = presetsFor("artists", S.instrument);
  const genres = ["Tous", ...new Set(artists.map((a) => a.genre)), "Styles"];
  if (!genres.includes(panels.genre)) panels.genre = "Tous";
  const current = bank === "styles" ? "Styles" : panels.genre === "Styles" ? "Tous" : panels.genre;
  const col = $("browser-genres");
  col.innerHTML = "";
  for (const g of genres) {
    const b = h("button", g === current ? "on" : "", g);
    b.addEventListener("click", () => {
      panels.genre = g;
      setBank(g === "Styles" ? "styles" : "artists");
    });
    col.appendChild(b);
  }
  const fold = (t) => t.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
  const q = fold($("browser-search").value.trim());
  // Une recherche porte sur tout, quelle que soit la famille affichée.
  const pool = q
    ? [...artists, ...presetsFor("styles", S.instrument)].filter((p) => fold(`${p.name} ${p.genre || ""}`).includes(q))
    : presetsFor(bank, S.instrument).filter((p) => bank === "styles" || current === "Tous" || p.genre === current);
  const rows = $("browser-rows");
  const scroll = rows.scrollTop;
  rows.innerHTML = "";
  for (const p of pool) {
    const b = h("button", p.id === S.style ? "on" : "");
    b.appendChild(portrait(p));
    b.append(p.name);
    b.addEventListener("click", () => selectStyle(p.id));
    rows.appendChild(b);
  }
  if (!pool.length) rows.appendChild(h("p", "", "Aucun résultat."));
  rows.scrollTop = scroll;
}

// -------------------------------------------------------------- chaîne du signal

function buildChain() {
  $("all-off").addEventListener("click", () => {
    for (const f of S.catalog.fx) if (fxState(f.id).enabled) setEnabled(f.id, false);
  });
  ui.quality = seg($("quality"), [[1, "1x"], [2, "2x"], [4, "4x"]], (v) => {
    S.settings.oversampling = v;
    send({ type: "set_global", key: "oversampling", value: v });
    ui.quality.set(v);
  });
}

// --------------------------------------------------------------------- faders

function buildFaders() {
  ui.faderIn = fader($("fader-in"), {
    label: "IN", min: -24, max: 24,
    onChange: (v) => {
      S.settings.input_gain_db = v;
      send({ type: "set_global", key: "input_gain_db", value: v });
    },
  });
  ui.faderOut = fader($("fader-out"), {
    label: "OUT", min: -36, max: 12,
    onChange: (v) => {
      S.settings.output_gain_db = v;
      send({ type: "set_global", key: "output_gain_db", value: v });
    },
  });
}

// ------------------------------------------------------------ tête d'ampli

/** Les deux têtes d'ampli : Shinkai (basse) et Arashi (guitare). */
const AMPS = {
  bass: { fx: "amp", cabs: [0, 1, 2] },
  guitar: { fx: "gamp", cabs: [3, 4, 5] },
};
const currentAmp = () => AMPS[S.instrument] || AMPS.bass;
/** Effets affichés sur la tête d'ampli plutôt que sur le pedalboard. */
const isPedal = (f) => !["amp", "gamp", "cab"].includes(f.id);

function buildAmp() {
  const amp = $("amp");
  amp.innerHTML = `
    <div class="amp-plate">
      <div class="amp-left">
        <div class="toggle-wrap">
          <button class="toggle" id="amp-power" title="Ampli : marche / arrêt"></button>
        </div>
      </div>
      <div class="amp-knobs" id="amp-knobs-amp"></div>
      <div class="amp-knobs" id="amp-knobs-gamp"></div>
      <div class="amp-right">
        <div class="amp-caption amp-channel">CANAL</div>
        <div class="seg amp-channel" id="amp-channel"></div>
        <div class="amp-caption">BAFFLE</div>
        <div class="seg" id="cab-model"></div>
        <div class="amp-caption">CAB SIM</div>
        <div class="toggle-wrap">
          <div class="amp-rune" id="amp-rune" title="Simulation de baffle : marche / arrêt"><i class="kotoba-mark"></i></div>
        </div>
      </div>
    </div>`;
  $("amp-power").addEventListener("click", () => {
    const id = currentAmp().fx;
    setEnabled(id, !fxState(id).enabled);
  });
  $("amp-rune").addEventListener("click", () => setEnabled("cab", !fxState("cab").enabled));
  $("amp-rune").style.cursor = "pointer";

  // Potards des deux amplis (on n'affiche que ceux de l'instrument joué).
  for (const id of ["amp", "gamp"]) {
    const wrap = $(`amp-knobs-${id}`);
    for (const p of fxDef(id).params) {
      if (p.choices.length) continue; // le canal de Arashi est un sélecteur
      const k = knob({
        spec: p, value: fxState(id).params[p.id], cls: "amp-knob",
        onChange: (v) => setParam(id, p.id, v),
      });
      ui.knobs.set(`${id}.${p.id}`, k);
      wrap.appendChild(k.el);
    }
  }

  const channel = fxDef("gamp").params.find((p) => p.id === "channel");
  ui.ampChannel = seg($("amp-channel"), channel.choices.map((c, i) => [i, c.toUpperCase()]), (v) => {
    setParam("gamp", "channel", v);
    ui.ampChannel.set(v);
  });
  ui.segs.set("gamp.channel", ui.ampChannel);

  ui.cabChoices = fxDef("cab").params.find((p) => p.id === "model").choices;
}

function syncAmp() {
  const a = currentAmp();
  const on = fxState(a.fx).enabled;
  $("amp").classList.toggle("off", !on);
  $("amp").dataset.instrument = S.instrument;
  $("amp-power").classList.toggle("on", on);
  $("amp-knobs-amp").hidden = a.fx !== "amp";
  $("amp-knobs-gamp").hidden = a.fx !== "gamp";
  for (const el of document.querySelectorAll(".amp-channel")) el.hidden = a.fx !== "gamp";

  // Baffles proposés selon l'instrument (basse : 4x10/8x10/1x15, guitare : 4x12/2x12/1x12).
  if (ui.cabFor !== S.instrument) {
    ui.cabFor = S.instrument;
    ui.cabModel = seg($("cab-model"), a.cabs.map((i) => [i, ui.cabChoices[i]]), (v) => {
      setParam("cab", "model", v);
      ui.cabModel.set(v);
    });
  }
  ui.cabModel.set(Math.round(fxState("cab").params.model));
  const cabOn = fxState("cab").enabled;
  $("amp-rune").style.opacity = cabOn ? 1 : 0.35;
  $("amp-rune").title = `Simulation de baffle : ${cabOn ? "active" : "coupée"} (cliquer pour changer)`;
}

// ------------------------------------------------------------------ pedalboard

/** Effets placés avant l'ampli, ampli, effets placés après. */
const STAGES = [["pre", "Avant ampli"], ["amp", "Ampli"], ["post", "Après ampli"]];
let stage = "amp";
const stageOf = (id) => {
  const order = S.catalog.fx.map((f) => f.id);
  return order.indexOf(id) < order.indexOf("amp") ? "pre" : "post";
};

function buildBoard() {
  for (const [id, label] of STAGES) {
    const b = h("button", "", `${label}<span class="count"></span>`);
    b.dataset.stage = id;
    b.addEventListener("click", () => {
      stage = id;
      syncStages();
      $("pedals-scroll").scrollLeft = 0;
    });
    $("stages").appendChild(b);
  }

  const wrap = $("pedals");
  for (const f of S.catalog.fx) {
    if (!isPedal(f)) continue; // amplis et baffle : sur la tête d’ampli
    const el = h("div", "pedal");
    el.title = f.description;
    el.innerHTML = `
      <div class="pedal-knobs"></div>
      <div class="pedal-plate">
        <div class="pedal-name">${f.name}</div>
      </div>
      <button class="footswitch" title="Activer / couper"></button>`;

    const knobs = f.params.filter((p) => !p.choices.length);
    const grid = el.querySelector(".pedal-knobs");
    for (const p of knobs) {
      const k = knob({ spec: p, value: fxState(f.id).params[p.id], onChange: (v) => setParam(f.id, p.id, v) });
      ui.knobs.set(`${f.id}.${p.id}`, k);
      grid.appendChild(k.el);
    }
    for (const p of f.params.filter((p) => p.choices.length)) {
      const box = h("div", "pedal-choice");
      const segEl = h("div", "seg");
      box.appendChild(segEl);
      grid.after(box);
      const s = seg(segEl, p.choices.map((c, i) => [i, c]), (v) => {
        setParam(f.id, p.id, v);
        s.set(v);
      });
      ui.segs.set(`${f.id}.${p.id}`, s);
    }
    const toggle = () => setEnabled(f.id, !fxState(f.id).enabled);
    el.querySelector(".footswitch").addEventListener("click", toggle);
    ui.pedals.set(f.id, el);
    wrap.appendChild(el);
  }

  // Molette verticale → défilement horizontal du pedalboard (hors potards).
  $("pedals-scroll").addEventListener("wheel", (e) => {
    if (e.target.closest(".knob")) return;
    if (Math.abs(e.deltaY) > Math.abs(e.deltaX)) {
      e.preventDefault();
      $("pedals-scroll").scrollLeft += e.deltaY;
    }
  }, { passive: false });
}

function syncPedal(id) {
  const el = ui.pedals.get(id);
  if (el) el.classList.toggle("on", fxState(id).enabled);
}

function syncStages() {
  document.documentElement.dataset.stage = stage;
  for (const b of $("stages").children) {
    const id = b.dataset.stage;
    b.classList.toggle("on", id === stage);
    b.setAttribute("aria-pressed", id === stage);
    const active = S.catalog.fx.filter((f) => isPedal(f) && stageOf(f.id) === id && fxState(f.id).enabled).length;
    b.querySelector(".count").textContent = active || "";
  }
  for (const [id, el] of ui.pedals) el.classList.toggle("hidden", stageOf(id) !== stage);
}

// --------------------------------------------------------------- réglages audio

const RATES = [44100, 48000, 96000];
const BUFFERS = [null, 64, 128, 256, 512, 1024];

/** Ouvre la fenêtre Options sur l'onglet « audio » ou « look ». */
function openOptions(tab) {
  $("tab-audio").hidden = tab !== "audio";
  $("tab-look").hidden = tab !== "look";
  ui.optionTabs.set(tab);
  $("settings").hidden = false;
}

function buildSettings() {
  ui.optionTabs = seg($("option-tabs"), [["audio", "Audio"], ["look", "Apparence"]], openOptions);
  $("close-settings").addEventListener("click", () => ($("settings").hidden = true));
  $("settings").addEventListener("click", (e) => {
    if (e.target === $("settings")) $("settings").hidden = true;
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      $("settings").hidden = true;
    }
  });
  const push = () =>
    send({
      type: "audio_config",
      input: S.audio.input,
      output: S.audio.output,
      channel: S.audio.channel,
      sample_rate: S.audio.sample_rate,
      buffer: S.audio.buffer,
    });
  $("in-device").addEventListener("change", (e) => {
    S.audio.input = +e.target.value;
    push();
  });
  $("out-device").addEventListener("change", (e) => {
    S.audio.output = +e.target.value;
    push();
  });
  ui.channel = seg($("in-channel"), [[0, "Entrée 1 (G)"], [1, "Entrée 2 (D)"]], (v) => {
    S.audio.channel = v;
    push();
    syncSettings();
  });
  ui.rate = seg($("sample-rate"), RATES.map((r) => [r, `${r / 1000} kHz`]), (v) => {
    S.audio.sample_rate = v;
    push();
    syncSettings();
  });
  ui.buffer = seg($("buffer-size"), BUFFERS.map((b) => [b, b ?? "auto"]), (v) => {
    S.audio.buffer = v;
    push();
    syncSettings();
  });
  $("refresh-devices").addEventListener("click", () => send({ type: "refresh_devices" }));
  $("modal-power").addEventListener("click", () => send({ type: S.audio.running ? "stop" : "start" }));
}

function fillSelect(sel, names, current) {
  sel.innerHTML = "";
  if (current == null) sel.appendChild(h("option", "", "— choisir —"));
  names.forEach((n, i) => {
    const o = h("option", "", "");
    o.value = i;
    o.textContent = n;
    o.selected = i === current;
    sel.appendChild(o);
  });
}

function syncSettings() {
  const a = S.audio;
  fillSelect($("in-device"), a.inputs, a.input);
  fillSelect($("out-device"), a.outputs, a.output);
  // Carte mono : un seul canal, la basse est forcément sur l'entrée 1.
  const mono = a.input_channels === 1;
  ui.channel.enable(1, !mono);
  ui.channel.set(mono ? 0 : a.channel);
  ui.rate.set(a.sample_rate);
  ui.buffer.set(a.buffer);
  const st = $("modal-status");
  st.className = "modal-status";
  if (a.error) {
    st.textContent = a.error;
    st.classList.add("err");
  } else if (a.running) {
    st.textContent = `Son en marche — ${a.status}`;
    st.classList.add("ok");
  } else {
    st.textContent = "Son arrêté.";
  }
  const p = $("modal-power");
  p.textContent = a.running ? "Arrêter" : "Démarrer";
  p.className = `pill-btn ${a.running ? "danger" : "primary"}`;
}

// =============================================================================
// Synchronisation complète (après un changement d'état côté Rust)
// =============================================================================

function syncPreset() {
  const st = findPreset(S.style);
  $("preset-name").textContent = st ? st.name : "Personnalisé";
  const same = st && JSON.stringify(st.settings.fx) === JSON.stringify(S.settings.fx);
  $("preset-mod").hidden = !st || same;
}

function syncStatus() {
  const a = S.audio;
  const el = $("status");
  el.classList.toggle("running", a.running);
  el.classList.toggle("error", !!a.error && !a.running);
  $("status-text").textContent = a.running ? a.status : a.error ? "Erreur audio" : "Son arrêté";
  el.title = a.error || "";
  $("power").classList.toggle("on", a.running);
}

function syncAll() {
  for (const [key, k] of ui.knobs) {
    const [fx, p] = key.split(".");
    k.set(fxState(fx).params[p]);
  }
  for (const [key, s] of ui.segs) {
    const [fx, p] = key.split(".");
    s.set(Math.round(fxState(fx).params[p]));
  }
  for (const id of ui.pedals.keys()) syncPedal(id);
  ui.faderIn.set(S.settings.input_gain_db);
  ui.faderOut.set(S.settings.output_gain_db);
  ui.quality.set(S.settings.oversampling);
  const preset = findPreset(S.style);
  if (preset) {
    bank = preset.genre ? "artists" : "styles";
    const root = document.documentElement.style;
    root.setProperty("--hot", preset.color);
    root.setProperty("--cool", preset.color2 || `color-mix(in oklab, ${preset.color} 35%, #2436e0)`);
  }
  if (drum.key !== `${bank} ${S.instrument}`) drum.rebuild();
  if (S.style) drum.show(S.style);
  syncCard();
  syncBrowser();
  ui.instrument?.set(S.instrument);
  metro.on = S.metronome.on;
  metro.bpm = Math.round(S.metronome.bpm);
  metro.volume = S.metronome.volume;
  syncMetro();
  syncAmp();
  syncStages();
  syncPreset();
  syncSettings();
  syncStatus();
}

// =============================================================================
// Vu-mètres, accordeur, métronome (~30 fois par seconde)
// =============================================================================

const meters = { in: 0, out: 0 };

/** Alerte du thème Vista, au plus une fois par minute. */
function warnClipping() {
  const now = performance.now();
  if (document.documentElement.dataset.skin !== "vista" || now < (warnClipping.next || 0)) return;
  warnClipping.next = now + 60_000;
  $("uac").hidden = false;
}

const toLevel = (peak) => clamp((20 * Math.log10(Math.max(peak, 1e-6)) + 60) / 60, 0, 1);

function onMeters(m) {
  meters.in = Math.max(toLevel(m.in), meters.in * 0.86);
  meters.out = Math.max(toLevel(m.out), meters.out * 0.86);
  ui.faderIn?.level(meters.in);
  ui.faderOut?.level(meters.out);
  if (m.in >= 0.99) {
    ui.faderIn?.clip();
    warnClipping();
  }
  if (m.limited > 0.3) ui.faderOut?.clip(); // plus de 3 dB rabotés par le limiteur
  // « Rage » : la lumière du rack réagit au volume joué (--rage de 0 à 1).
  // 0 sous -9 dBFS (jeu normal), 1 à -1 dBFS (grosses attaques).
  const outDb = meters.out * 60 - 60;
  const rage = clamp((outDb + 9) / 8, 0, 1);
  document.documentElement.style.setProperty("--rage", rage.toFixed(3));
  updateTuner(m.tuner);
  if (viz.active) {
    viz.data = m.viz || null;
    viz.tuner = m.tuner;
  }
  if (m.tick !== metro.lastTick) {
    if (metro.lastTick !== null && metro.on) flashBeat(m.beat);
    metro.lastTick = m.tick;
  }
}

// =============================================================================
// Visualiseur : veille animée après une minute sans souris ni clavier
// =============================================================================

const VIZ_IDLE_MS = 60_000;
const viz = {
  active: false,
  lastActivity: performance.now(),
  shownAt: 0,
  pointerAtShow: null,
  data: null, // { bands, wave } envoyés par Rust
  tuner: null,
  bands: new Float32Array(64),
  particles: [],
  bassAvg: 0,
  raf: 0,
  colors: null,
};

function cssColor(name, fallback) {
  const v = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  return v || fallback;
}

/** Convertit une couleur CSS, même mélangée (color-mix), en [r, g, b]. */
function rgbOf(color) {
  const c = document.createElement("canvas").getContext("2d");
  c.fillStyle = color;
  c.fillRect(0, 0, 1, 1);
  return [...c.getImageData(0, 0, 1, 1).data.slice(0, 3)];
}

function showViz() {
  if (viz.active) return;
  viz.active = true;
  viz.shownAt = performance.now();
  viz.pointerAtShow = null;
  viz.colors = {
    bg: rgbOf(cssColor("--bg", "#0b0d12")),
    a: rgbOf(cssColor("--frost", "#6fd8ff")),
    b: rgbOf(cssColor("--ember", "#ff7a3d")),
    text: cssColor("--text", "#e9edf3"),
  };
  const st = S.catalog && findPreset(S.style);
  $("viz-style").textContent = st ? st.name : "";
  const el = $("viz");
  el.hidden = false;
  requestAnimationFrame(() => el.classList.add("on"));
  send({ type: "visualizer", on: true });
  viz.raf = requestAnimationFrame(drawViz);
}

function hideViz() {
  if (!viz.active) return;
  viz.active = false;
  cancelAnimationFrame(viz.raf);
  const el = $("viz");
  el.classList.remove("on");
  setTimeout(() => {
    if (!viz.active) el.hidden = true;
  }, 700);
  viz.data = null;
  send({ type: "visualizer", on: false });
}

function setupVisualizer() {
  const activity = (e) => {
    if (viz.active) {
      // Petits tremblements de souris ignorés juste après l'apparition.
      if (e.type === "pointermove") {
        if (!viz.pointerAtShow) viz.pointerAtShow = [e.clientX, e.clientY];
        const [x, y] = viz.pointerAtShow;
        if (Math.hypot(e.clientX - x, e.clientY - y) < 12) return;
      }
      if (performance.now() - viz.shownAt < 400) return;
      hideViz();
    }
    viz.lastActivity = performance.now();
  };
  for (const ev of ["pointermove", "pointerdown", "keydown", "wheel"]) {
    window.addEventListener(ev, activity, { passive: true, capture: true });
  }
  // Touche V : lancer le visualiseur tout de suite.
  window.addEventListener("keyup", (e) => {
    if ((e.key === "v" || e.key === "V") && !e.target.closest("input, select, textarea")) showViz();
  });
  setInterval(() => {
    const busy = !$("settings").hidden;
    if (!viz.active && !busy && performance.now() - viz.lastActivity > VIZ_IDLE_MS) showViz();
  }, 1000);
}

function drawViz(now) {
  if (!viz.active) return;
  viz.raf = requestAnimationFrame(drawViz);
  const canvas = $("viz-canvas");
  const dpr = window.devicePixelRatio || 1;
  const W = Math.round(canvas.clientWidth * dpr);
  const H = Math.round(canvas.clientHeight * dpr);
  if (canvas.width !== W || canvas.height !== H) {
    canvas.width = W;
    canvas.height = H;
  }
  const ctx = canvas.getContext("2d");
  const t = now / 1000;
  const { bg, a, b } = viz.colors;
  const n = viz.bands.length;

  // 1. Spectre lissé (montée rapide, retombée douce). Sans son : respiration lente.
  const target = viz.data?.bands;
  for (let i = 0; i < n; i++) {
    const goal = target ? target[i] ?? 0 : 0.12 + 0.08 * Math.sin(t * 0.8 + i * 0.35);
    const cur = viz.bands[i];
    viz.bands[i] = cur + (goal - cur) * (goal > cur ? 0.55 : 0.12);
  }
  const avg = (from, to) => {
    let s = 0;
    for (let i = from; i < to; i++) s += viz.bands[i];
    return s / (to - from);
  };
  const bass = avg(0, 10);
  const energy = avg(0, n);

  // 2. Fond : traînées (on n'efface pas tout, l'image précédente s'estompe).
  ctx.globalCompositeOperation = "source-over";
  ctx.fillStyle = `rgba(${bg[0]},${bg[1]},${bg[2]},0.24)`;
  ctx.fillRect(0, 0, W, H);

  const cx = W / 2;
  const cy = H / 2;
  const m = Math.min(W, H);
  const R = m * 0.16 * (1 + bass * 0.22);
  const mix = (k) => `${Math.round(a[0] + (b[0] - a[0]) * k)},${Math.round(a[1] + (b[1] - a[1]) * k)},${Math.round(a[2] + (b[2] - a[2]) * k)}`;

  // 3. Halo central qui pulse avec les basses.
  const halo = ctx.createRadialGradient(cx, cy, R * 0.2, cx, cy, R * 2.6);
  halo.addColorStop(0, `rgba(${mix(0.2)},${0.04 + bass * 0.14})`);
  halo.addColorStop(1, `rgba(${mix(0.2)},0)`);
  ctx.fillStyle = halo;
  ctx.fillRect(0, 0, W, H);

  // 4. Barres du spectre en couronne, symétriques gauche/droite, qui tournent lentement.
  const rot = t * 0.06;
  const barW = Math.max(2 * dpr, ((Math.PI * R) / n) * 0.55);
  ctx.lineCap = "round";
  ctx.lineWidth = barW;
  ctx.shadowBlur = 10 * dpr;
  for (let i = 0; i < n; i++) {
    const v = viz.bands[i];
    const len = 6 * dpr + Math.pow(v, 1.8) * m * 0.24;
    const color = `rgba(${mix(i / n)},${0.3 + v * 0.6})`;
    ctx.strokeStyle = color;
    ctx.shadowColor = color;
    for (const side of [1, -1]) {
      const ang = rot - Math.PI / 2 + side * ((i + 0.5) / n) * Math.PI;
      const c = Math.cos(ang);
      const s = Math.sin(ang);
      ctx.beginPath();
      ctx.moveTo(cx + c * (R + 4 * dpr), cy + s * (R + 4 * dpr));
      ctx.lineTo(cx + c * (R + len), cy + s * (R + len));
      ctx.stroke();
    }
  }
  ctx.shadowBlur = 0;

  // 5. Anneau et oscilloscope circulaire (forme d'onde réelle quand le son tourne).
  ctx.globalCompositeOperation = "source-over";
  ctx.lineWidth = 2 * dpr;
  ctx.strokeStyle = `rgba(${mix(0)},0.75)`;
  ctx.beginPath();
  ctx.arc(cx, cy, R, 0, Math.PI * 2);
  ctx.stroke();
  const wave = viz.data?.wave;
  const pts = 180;
  ctx.beginPath();
  for (let k = 0; k <= pts; k++) {
    const ang = (k / pts) * Math.PI * 2 - Math.PI / 2;
    const w = wave?.length ? wave[Math.floor((k / pts) * (wave.length - 1))] : 0.04 * Math.sin(k * 0.25 + t * 2);
    const r = R * 0.78 + clamp(w, -1, 1) * R * 0.32;
    const x = cx + Math.cos(ang) * r;
    const y = cy + Math.sin(ang) * r;
    if (k === 0) ctx.moveTo(x, y);
    else ctx.lineTo(x, y);
  }
  ctx.strokeStyle = `rgba(${mix(0.6)},${0.45 + energy * 0.5})`;
  ctx.lineWidth = 1.6 * dpr;
  ctx.stroke();

  // 6. Étincelles projetées sur les attaques de basse.
  if (bass > 0.3 && bass > viz.bassAvg * 1.25 && viz.particles.length < 400) {
    const count = Math.round(10 + bass * 30);
    for (let p = 0; p < count; p++) {
      const ang = Math.random() * Math.PI * 2;
      const speed = (2 + Math.random() * 6 * bass) * dpr;
      viz.particles.push({
        x: cx + Math.cos(ang) * R, y: cy + Math.sin(ang) * R,
        vx: Math.cos(ang) * speed, vy: Math.sin(ang) * speed,
        life: 1, k: Math.random(),
      });
    }
  }
  viz.bassAvg = viz.bassAvg * 0.94 + bass * 0.06;
  ctx.globalCompositeOperation = "lighter";
  viz.particles = viz.particles.filter((p) => p.life > 0);
  for (const p of viz.particles) {
    p.x += p.vx;
    p.y += p.vy;
    p.vx *= 0.985;
    p.vy *= 0.985;
    p.life -= 0.012;
    ctx.fillStyle = `rgba(${mix(0.5 + p.k * 0.5)},${p.life})`;
    ctx.beginPath();
    ctx.arc(p.x, p.y, (1 + p.k * 2) * dpr, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.globalCompositeOperation = "source-over";

  // 7. Note jouée au centre (accordeur).
  const tn = viz.tuner;
  $("viz-note").innerHTML = tn ? `${tn.note}<sub>${tn.octave}</sub>` : "";
}

// =============================================================================
// Mode maquette (ouverture directe dans un navigateur, sans Rust)
// =============================================================================

const mock = {
  send(msg) {
    console.debug("[maquette] →", msg);
    if (msg.type === "start") Object.assign(S.audio, { running: true, status: "48 kHz · buffer auto · ~30 ms", error: null });
    if (msg.type === "stop") S.audio.running = false;
    if (msg.type === "start" || msg.type === "stop") syncAll();
  },
  run() {
    let t = 0, tick = 0;
    setInterval(() => {
      t += 0.033;
      const playing = Math.sin(t * 1.3) > -0.3;
      if (metro.on && Math.floor(t * metro.bpm / 60) !== tick) tick = Math.floor(t * metro.bpm / 60);
      // Spectre factice : basses dominantes, attaques régulières (~ 2 par seconde).
      const hit = Math.max(0, Math.sin(t * Math.PI * 2 * 1.1)) ** 8;
      const fakeViz = viz.active && {
        bands: Array.from({ length: 64 }, (_, i) =>
          clamp(0.72 - (i / 64) * 0.5 + 0.1 * Math.sin(t * 3 + i * 0.45) + hit * (1 - i / 64) * 0.35 + 0.05 * Math.random(), 0, 1)),
        wave: Array.from({ length: 160 }, (_, k) => 0.5 * (0.4 + hit) * Math.sin(k * 0.16 + t * 9) + 0.15 * Math.sin(k * 0.47)),
      };
      receive({
        type: "meters",
        in: playing ? 0.25 + 0.15 * Math.random() : 0.01,
        out: playing ? 0.35 + 0.2 * Math.random() : 0.01,
        tuner: playing ? { note: "E", octave: 1, cents: 8 * Math.sin(t * 0.7), hz: 41.2 } : null,
        beat: tick % 4,
        tick,
        underruns: 0,
        viz: fakeViz || null,
      });
    }, 33);
  },
};

function boot() {
  if (window.ipc) {
    send({ type: "ready" });
    return;
  }
  // Paramètres d'URL du mode maquette (captures d'écran) :
  // ?skin=vista&style=borland&demo=1
  const params = new URLSearchParams(location.search);
  const s = document.createElement("script");
  s.src = "dev-mock.js";
  s.onload = () => {
    const state = window.OR_MOCK_STATE;
    if (params.has("skin")) state.skin = params.get("skin");
    if (params.has("demo")) Object.assign(state.audio, { running: true, status: "48 kHz · buffer auto", error: null });
    receive(state);
    if (params.has("style")) selectStyle(params.get("style"));
    mock.run();
    if (params.has("viz")) showViz();
    if (params.has("panel")) document.querySelector(`[data-panel=${params.get("panel")}]`).click();
    if (params.has("options")) openOptions(params.get("options"));
  };
  s.onerror = () => console.warn("dev-mock.js absent : lance `kotoba-uneri --dump-ui-mock app/ui/dev-mock.js`");
  document.head.appendChild(s);
}

boot();
