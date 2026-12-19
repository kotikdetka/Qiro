// Qiro product page: accent picker, the live chat in the hero, the
// feature scenes and the install helper. Everything works without it.
(() => {
  const $ = (s, r = document) => r.querySelector(s);
  const HEART = '<svg viewBox="0 0 24 24" class="rx" aria-hidden="true"><path fill="#ff4d6d" d="M12 21s-7.5-4.6-9.6-9.2C.9 8.4 3 4.5 6.7 4.5c2.1 0 3.6 1.1 5.3 3 1.7-1.9 3.2-3 5.3-3 3.7 0 5.8 3.9 4.3 7.3C19.5 16.4 12 21 12 21z"/></svg>';
  const REPO = "https://github.com/kotikdetka/Qiro";
  const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;

  // --- accent: Qiro Dark's own choices (app_theme/embedded.rs) ---
  const ACCENTS = [
    ["#0a84ff", "Синий"], ["#6a6cff", "Индиго"], ["#34c27a", "Зелёный"], ["#9b7bff", "Фиолетовый"],
    ["#ff6fa8", "Розовый"], ["#f2a93b", "Оранжевый"], ["#3fc6d0", "Бирюзовый"], ["#ff5f57", "Красный"],
  ];
  const onColor = (hex) => {
    const n = parseInt(hex.slice(1), 16), lin = (v) => { v /= 255; return v <= .03928 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4; };
    const L = .2126 * lin(n >> 16) + .7152 * lin((n >> 8) & 255) + .0722 * lin(n & 255);
    return (1.05 / (L + .05)) >= 4.5 ? "#fff" : "#000";
  };
  const setAccent = (hex, save) => {
    const root = document.documentElement.style;
    root.setProperty("--accent", hex);
    root.setProperty("--on-accent", onColor(hex));
    document.querySelectorAll(".swatch").forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.c === hex)));
    if (save) try { localStorage.setItem("qiro-accent", hex); } catch (e) { /* private mode */ }
  };
  const row = $("#accentRow");
  let saved = "#0a84ff";
  try { saved = localStorage.getItem("qiro-accent") || saved; } catch (e) { /* ignore */ }
  for (const [c, name] of ACCENTS) {
    const b = document.createElement("button");
    b.type = "button"; b.className = "swatch"; b.dataset.c = c; b.style.setProperty("--c", c);
    b.setAttribute("aria-label", name);
    b.addEventListener("click", () => setAccent(c, true));
    row.append(b);
  }
  setAccent(ACCENTS.some(([c]) => c === saved) ? saved : "#0a84ff", false);

  // --- one owned timer per scene, paused while off screen ---
  const scene = (el, step) => {
    let timer = 0, live = false;
    const run = () => { if (!live) return; const wait = step(); timer = setTimeout(run, wait); };
    const io = new IntersectionObserver(([e]) => {
      if (e.isIntersecting && !live) { live = true; run(); }
      else if (!e.isIntersecting && live) { live = false; clearTimeout(timer); }
    }, { threshold: .2 });
    io.observe(el);
  };

  const bubble = (box, who, html, tail = true) => {
    const b = document.createElement("div");
    b.className = `bubble ${who}${tail ? " tail" : ""} pop`;
    b.innerHTML = html;
    const prev = box.lastElementChild;
    if (prev && prev.classList.contains(who)) prev.classList.remove("tail");
    box.append(b);
    return b;
  };
  const typing = (box) => {
    const t = document.createElement("div");
    t.className = "bubble in tail typing pop"; t.innerHTML = "<i></i><i></i><i></i>";
    box.append(t); return t;
  };

  // --- hero chat ---
  const msgs = $("#heroMsgs"), status = $("#chatStatus"), preview = $("#rowPreview");
  const SCRIPT = [
    ["in", "Привет! Ты уже поставил Qiro?", "12:38"],
    ["out", "Да, вчера вечером", "12:39"],
    ["out", "Тёмный, всё скруглено, окно открывается сразу", "12:39"],
    ["in", "Хочу тоже. Скинь ссылку", "12:41"],
    ["out", "<span class=\"link\">github.com/kotikdetka/Qiro</span>", "12:41", "react"],
    ["in", "Спасибо, ставлю", "12:42"],
  ];
  const time = (t, out) => `<time>${t}${out ? "<span class=\"check read\"></span>" : ""}</time>`;
  if (reduced) {
    for (const [who, text, t] of SCRIPT) bubble(msgs, who, text + time(t, who === "out")).classList.remove("pop");
  } else {
    let i = 0, phase = 0, typer = null;
    scene(msgs, () => {
      if (i >= SCRIPT.length) {
        if (phase === 0) { phase = 1; return 4200; }
        msgs.replaceChildren(); i = 0; phase = 0; return 600;
      }
      const [who, text, t, extra] = SCRIPT[i];
      if (who === "in" && !typer) { typer = typing(msgs); status.textContent = "печатает…"; return 1300; }
      if (typer) { typer.remove(); typer = null; status.textContent = "в сети"; }
      const b = bubble(msgs, who, text + time(t, who === "out"));
      preview.textContent = text.replace(/<[^>]+>/g, "");
      i++;
      if (extra === "react") setTimeout(() => {
        const chip = document.createElement("span");
        chip.className = "chip pop"; chip.innerHTML = HEART + "1";
        b.insertBefore(chip, b.querySelector("time"));
      }, 900);
      return who === "out" ? 1100 : 1500;
    });
  }

  // --- feature tiles: CSS loops run only while visible ---
  const tiles = new IntersectionObserver((es) => es.forEach((e) => e.target.classList.toggle("is-on", e.isIntersecting)), { threshold: .25 });
  document.querySelectorAll(".tile").forEach((t) => tiles.observe(t));

  // voice waveform with a moving playhead
  const wave = $("#wave"), vtime = $(".vtime");
  const H = [6, 10, 16, 22, 14, 8, 18, 26, 30, 20, 12, 8, 14, 24, 32, 26, 16, 10, 6, 12, 20, 28, 22, 14, 10, 16, 24, 18, 12, 8, 14, 22, 30, 24, 16, 10, 8, 12, 18, 10];
  wave.innerHTML = H.map((h) => `<i style="height:${h}px"></i>`).join("");
  const bars = [...wave.children];
  if (reduced) bars.forEach((b) => b.classList.add("on"));
  else {
    let p = 0;
    scene(wave, () => {
      p = (p + 1) % (bars.length + 12);
      bars.forEach((b, k) => b.classList.toggle("on", k < p));
      const s = Math.min(12, Math.round((p / bars.length) * 12));
      vtime.textContent = `0:${String(s).padStart(2, "0")}`;
      return 150;
    });
  }

  // call timer
  const ct = $("#callTimer");
  if (!reduced) {
    let s = 0;
    scene(ct, () => { s++; ct.textContent = `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`; return 1000; });
  } else ct.textContent = "1:24";

  // --- install helper ---
  const OS = {
    win: { asset: "qiro-windows-x86_64-setup.exe", label: "для Windows", steps: [
      "Скачайте установщик: кнопка «Скачать» на этой странице.",
      "Запустите файл. Если Windows покажет синее окно, нажмите «Подробнее», затем «Выполнить в любом случае».",
      "Откройте Qiro и войдите: по QR-коду с телефона или по номеру.",
      "Готово. Обновления Qiro будет ставить сам." ] },
    mac: { asset: "qiro-macos-aarch64.dmg", label: "для Mac (Apple Silicon)", steps: [
      "Скачайте образ: кнопка «Скачать» на этой странице. Нужен Mac на Apple Silicon.",
      "Перетащите Qiro в «Программы».",
      "Первый раз откройте через правый щелчок и «Открыть»: сборка не подписана сертификатом Apple.",
      "Войдите по QR-коду с телефона или по номеру." ] },
    linux: { asset: "qiro-linux-x86_64-bundle.tar.gz", label: "для Linux (x86_64)", steps: [
      "Скачайте архив: кнопка «Скачать» на этой странице. Для ARM есть сборка aarch64 на странице выпуска.",
      "Распакуйте его в удобную папку.",
      "Запустите qiro из распакованной папки.",
      "Войдите по QR-коду с телефона или по номеру." ] },
  };
  const sizes = {};
  const btn = $("#installBtn"), file = $("#installFile"), box = $("#installMsgs"), hero = $("#heroDownload");
  let osTimer = 0;
  const mb = (n) => `${Math.round(n / 1048576)} МБ`;
  const showOs = (key, animate) => {
    const o = OS[key];
    document.querySelectorAll(".seg button").forEach((b) => b.setAttribute("aria-selected", String(b.dataset.os === key)));
    btn.href = `${REPO}/releases/latest/download/${o.asset}`;
    btn.textContent = `Скачать ${o.label}`;
    file.textContent = sizes[o.asset] ? `${o.asset}, ${mb(sizes[o.asset])}` : o.asset;
    clearTimeout(osTimer);
    box.replaceChildren();
    let k = 0;
    const next = () => {
      if (k >= o.steps.length) return;
      const b = bubble(box, "in", o.steps[k]);
      if (!animate || reduced) b.classList.remove("pop");
      k++;
      if (animate && !reduced) osTimer = setTimeout(next, 700); else next();
    };
    next();
  };
  document.querySelectorAll(".seg button").forEach((b) => b.addEventListener("click", () => showOs(b.dataset.os, true)));
  const ua = navigator.userAgent;
  const guess = /Mac/.test(ua) ? "mac" : /Linux|X11/.test(ua) && !/Android/.test(ua) ? "linux" : "win";
  hero.href = `${REPO}/releases/latest/download/${OS[guess].asset}`;
  hero.textContent = `Скачать ${OS[guess].label}`;
  let shown = false;
  new IntersectionObserver(([e], io) => { if (e.isIntersecting && !shown) { shown = true; showOs(guess, true); io.disconnect(); } }, { threshold: .3 }).observe(box);
  showOs(guess, false);
  shown = false; box.replaceChildren();

  // release data written at deploy time (scripts/site-release-data.py)
  fetch("data/release.json").then((r) => r.ok ? r.json() : null).then((d) => {
    const rel = d && d.release;
    if (!rel) return;
    for (const a of rel.assets || []) sizes[a.name] = a.size;
    $("#heroVersion").textContent = `Версия ${rel.tag.replace(/^v/, "")}`;
    const cur = document.querySelector(".seg button[aria-selected=\"true\"]");
    const o = OS[cur ? cur.dataset.os : guess];
    if (sizes[o.asset]) file.textContent = `${o.asset}, ${mb(sizes[o.asset])}`;
  }).catch(() => { /* the static links still work */ });

  // --- section entrances, staggered ---
  if (!reduced) {
    const parts = document.querySelectorAll(".hero-copy > *, .tile, .install-copy > *, .install .win, .faq h2, .qa details, .foot-cols, .word");
    parts.forEach((p) => p.classList.add("rise"));
    const io = new IntersectionObserver((es) => es.forEach((e) => {
      if (!e.isIntersecting) return;
      const sibs = [...e.target.parentElement.children].filter((c) => c.classList.contains("rise"));
      e.target.style.transitionDelay = `${Math.min(sibs.indexOf(e.target), 6) * 70}ms`;
      e.target.classList.add("in"); io.unobserve(e.target);
    }), { threshold: .12 });
    parts.forEach((p) => io.observe(p));
  }
})();
