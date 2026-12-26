// Qiro product page: the story steps, the live app pieces on each step and
// the install helper. Without JS every step is shown, one under another.
(() => {
  const $ = (s, r = document) => r.querySelector(s);
  const REPO = "https://github.com/kotikdetka/Qiro";
  const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;

  const steps = [...document.querySelectorAll(".step")];
  const story = steps.filter((s) => s.id !== "faq" && s.id !== "early");
  const byId = (id) => steps.find((s) => s.id === id);

  // --- scenes: one owned timer each, running only while its step is on ---
  const runners = new Map(); // step -> [{ start, stop }]
  const scene = (el, tick) => {
    let timer = 0;
    const r = {
      start() { clearTimeout(timer); const run = () => { timer = setTimeout(run, tick()); }; run(); },
      stop() { clearTimeout(timer); timer = 0; },
    };
    const st = el.closest(".step");
    runners.set(st, [...(runners.get(st) || []), r]);
  };
  const onEnter = new Map(); // step -> callback when it comes on
  const each = (st, k) => (runners.get(st) || []).forEach((r) => r[k]());

  // --- tab bar ---
  const ind = $(".topbar-ind"), tabs = [...document.querySelectorAll(".topbar [data-tab]")];
  const placeInd = () => {
    const a = tabs.find((t) => t.getAttribute("aria-current") === "page");
    if (!a) return;
    ind.style.left = `${a.offsetLeft}px`; ind.style.width = `${a.offsetWidth}px`;
  };

  // --- step switching ---
  let current = null, leaving = null, leaveTimer = 0;
  const go = (id, first) => {
    const next = byId(id);
    if (!next || next === current) return;
    const hadFocus = current && current.contains(document.activeElement);
    clearTimeout(leaveTimer);
    if (leaving) leaving.classList.remove("leaving");
    if (current) {
      each(current, "stop");
      current.classList.remove("on");
      leaving = current;
      leaving.classList.add("leaving");
      leaveTimer = setTimeout(() => { leaving.classList.remove("leaving"); leaving = null; }, 380);
    }
    current = next;
    current.classList.add("on");
    current.scrollTop = 0;
    each(current, "start");
    (onEnter.get(current) || (() => {}))();
    const tab = story.includes(current) ? "story" : current.id;
    tabs.forEach((t) => { if (t.dataset.tab === tab) t.setAttribute("aria-current", "page"); else t.removeAttribute("aria-current"); });
    placeInd();
    if (!first) history.replaceState(null, "", `#${id}`);
    document.dispatchEvent(new CustomEvent("qiro:step", { detail: { id, index: steps.indexOf(current) } }));
    if (hadFocus) { const h = $("h1, h2", current); h.tabIndex = -1; h.focus({ preventScroll: true }); }
  };

  document.addEventListener("click", (e) => {
    const a = e.target.closest('a[href^="#"]');
    if (!a || !byId(a.getAttribute("href").slice(1))) return;
    e.preventDefault();
    go(a.getAttribute("href").slice(1));
  });
  document.addEventListener("keydown", (e) => {
    if (e.altKey || e.ctrlKey || e.metaKey || !current) return;
    if (e.target.closest("input, textarea, select, [role=tablist]")) return;
    const i = story.indexOf(current);
    if (i < 0) return;
    if (e.key === "ArrowRight" && i < story.length - 1) go(story[i + 1].id);
    if (e.key === "ArrowLeft" && i > 0) go(story[i - 1].id);
  });

  // progress pills and staggered copy
  const feat = story.slice(1);
  feat.forEach((st, k) => {
    const p = $(".progress", st);
    if (p) p.innerHTML = feat.map((_, j) => `<span${j === k ? ' class="on"' : ""}></span>`).join("");
  });
  steps.forEach((st) => [...$(".copy", st).children].forEach((c, i) => c.style.setProperty("--i", i)));

  // the object leans after the pointer
  if (!reduced) addEventListener("pointermove", (e) => {
    const root = document.documentElement.style;
    root.setProperty("--ry", `${((e.clientX / innerWidth) - .5) * 8}deg`);
    root.setProperty("--rx", `${(.5 - (e.clientY / innerHeight)) * 6}deg`);
  }, { passive: true });

  // --- bubbles ---
  const bubble = (box, who, html, tail = true) => {
    const b = document.createElement("div");
    b.className = `bubble ${who}${tail ? " tail" : ""} pop`;
    b.innerHTML = html;
    const prev = box.lastElementChild;
    if (prev && prev.classList.contains(who)) prev.classList.remove("tail");
    box.append(b);
    return b;
  };
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];

  // --- ghost: switches turn on, the other side stops seeing you ---
  {
    const sws = $$("#ghost .sw"), seen = $("#ghostSeen"), check = $("#ghostCheck");
    const show = (k) => {
      sws.forEach((s, j) => s.classList.toggle("on", j < k));
      seen.textContent = k >= 3 ? "был(а) недавно" : "в сети";
      check.classList.toggle("one", k >= 2);
    };
    if (reduced) show(5);
    else { let k = 0; scene(seen, () => { k = (k + 1) % 8; show(Math.min(k, 5)); return k === 0 ? 1200 : k >= 5 ? 1400 : 700; }); }
  }

  // --- deleted: the message stays with a mark; the old text under the time ---
  {
    const del = $("#deleted .del-msg"), ed = $("#deleted .edit-msg");
    if (reduced) { del.classList.add("gone"); ed.classList.add("peek"); }
    else {
      let k = 0;
      scene(del, () => {
        k = (k + 1) % 4;
        del.classList.toggle("gone", k >= 1);
        ed.classList.toggle("peek", k === 2);
        return [1400, 1600, 2600, 1800][k];
      });
    }
  }

  // --- inline answers: typed, answered, Tab puts the answer in ---
  {
    const draft = $("#calcDraft"), ans = $("#calcAnswer"), hint = $("#calcHint");
    const EX = [["2+2*3", "8"], ["5 km to mi", "3.10685596119 mi"], ["100c в f", "212 f"], ["18:00 msk to berlin", "16:00 Berlin"]];
    if (reduced) { draft.textContent = EX[1][0]; ans.textContent = `= ${EX[1][1]}`; ans.classList.add("show"); hint.classList.add("show"); }
    else {
      let e = 0, c = 0, phase = 0;
      scene(draft, () => {
        const [q, a] = EX[e];
        if (phase === 0) { // typing
          draft.textContent = q.slice(0, ++c);
          if (c < q.length) return 70 + Math.random() * 60;
          phase = 1; return 300;
        }
        if (phase === 1) { ans.textContent = `= ${a}`; ans.classList.add("show"); hint.classList.add("show"); phase = 2; return 1800; }
        if (phase === 2) { ans.classList.toggle("show", false); hint.classList.toggle("show", false); draft.textContent = `${q} = ${a}`; phase = 3; return 1400; }
        draft.textContent = ""; c = 0; phase = 0; e = (e + 1) % EX.length; return 500;
      });
    }
  }

  // --- dot commands: typed one by one, its line lights up ---
  {
    const draft = $("#cmdDraft"), rows = $$("#cmdList .cmd");
    const CMDS = rows.map((r) => r.querySelector("code").textContent);
    if (reduced) { draft.textContent = CMDS[0]; rows[0].classList.add("hot"); }
    else {
      let e = 0, c = 0;
      scene(draft, () => {
        const q = CMDS[e];
        if (c < q.length) { draft.textContent = q.slice(0, ++c); rows.forEach((r, j) => r.classList.toggle("hot", j === e && c > 1)); return 90 + Math.random() * 50; }
        if (c === q.length) { c++; return 1500; }
        draft.textContent = ""; c = 0; e = (e + 1) % CMDS.length; return 400;
      });
    }
  }

  // --- streamer mode: on, and your data turns into dots ---
  {
    const sw = $("#streamSw"), secrets = $$("#streamer .secret");
    secrets.forEach((el) => { el.dataset.real = el.textContent; });
    let swap = 0;
    const set = (on) => {
      sw.classList.toggle("on", on);
      secrets.forEach((el) => el.classList.add("hid"));
      clearTimeout(swap);
      swap = setTimeout(() => secrets.forEach((el) => { el.textContent = on ? el.dataset.dots : el.dataset.real; el.classList.toggle("hid", false); }), reduced ? 0 : 220);
    };
    if (reduced) set(true);
    else { let on = false; scene(sw, () => { on = !on; set(on); return on ? 3200 : 2000; }); }
  }

  // --- data-centre ping: bars fill as each answer comes back ---
  {
    const rows = $$("#ping .dc");
    // shortcut: demo values, the app measures real ones from the user's network
    const MS = [[150, 190], [40, 70], [210, 260]];
    const fill = () => rows.forEach((r, j) => {
      const [a, b] = MS[j], ms = Math.round(a + Math.random() * (b - a));
      r.querySelector("em").style.width = `${Math.max(12, 100 - ms / 3)}%`;
      r.querySelector("b").textContent = `${ms} мс`;
    });
    const clear = () => rows.forEach((r) => { r.querySelector("em").style.width = "0"; r.querySelector("b").textContent = "…"; });
    if (reduced) fill();
    else { let k = 0; scene(rows[0], () => { k = (k + 1) % 2; if (k) { fill(); return 3600; } clear(); return 700; }); }
  }

  // --- install helper ---
  const OS = {
    win: { asset: "qiro-windows-x86_64-setup.exe", label: "для Windows", steps: [
      "Скачайте установщик: белая кнопка на этой странице.",
      "Запустите файл. Если Windows покажет синее окно, нажмите «Подробнее», затем «Выполнить в любом случае».",
      "Откройте Qiro и войдите: по QR-коду с телефона или по номеру.",
      "Готово. Обновления Qiro будет ставить сам." ] },
    mac: { asset: "qiro-macos-aarch64.dmg", label: "для Mac", steps: [
      "Скачайте образ: белая кнопка на этой странице. Нужен Mac на Apple Silicon.",
      "Перетащите Qiro в «Программы».",
      "Первый раз откройте через правый щелчок и «Открыть»: сборка не подписана сертификатом Apple.",
      "Войдите по QR-коду с телефона или по номеру." ] },
    linux: { asset: "qiro-linux-x86_64-bundle.tar.gz", label: "для Linux", steps: [
      "Скачайте архив: белая кнопка на этой странице. Для ARM есть сборка aarch64 на странице выпуска.",
      "Распакуйте его в удобную папку.",
      "Запустите qiro из распакованной папки.",
      "Войдите по QR-коду с телефона или по номеру." ] },
  };
  const sizes = {};
  const btn = $("#installBtn"), file = $("#installFile"), box = $("#installMsgs"), hero = $("#heroDownload");
  const mb = (n) => `${Math.round(n / 1048576)} МБ`;
  const ua = navigator.userAgent;
  let os = /Mac/.test(ua) ? "mac" : /Linux|X11/.test(ua) && !/Android/.test(ua) ? "linux" : "win";
  let k = 0;
  scene(box, () => {
    const o = OS[os];
    if (k >= o.steps.length) return 60000;
    const b = bubble(box, "in", o.steps[k++]);
    if (reduced) b.classList.remove("pop");
    return reduced ? 0 : 700;
  });
  // The Mac build can be missing from the newest release: then the link names
  // the newest release that has one.
  let macTag, noMac = false;
  const assetUrl = (key) => key !== "mac" || !noMac ? `${REPO}/releases/latest/download/${OS[key].asset}`
    : macTag ? `${REPO}/releases/download/${macTag}/${OS.mac.asset}` : `${REPO}/releases`;
  const installRun = () => runners.get(byId("install"))[0];
  const showOs = (key) => {
    os = key;
    const o = OS[key];
    document.querySelectorAll(".seg button").forEach((b) => b.setAttribute("aria-selected", String(b.dataset.os === key)));
    btn.href = assetUrl(key);
    btn.textContent = `Скачать ${o.label}`;
    file.textContent = sizes[o.asset] ? `${o.asset}, ${mb(sizes[o.asset])}` : o.asset;
    box.replaceChildren(); k = 0;
    if (current === byId("install")) installRun().start();
  };
  onEnter.set(byId("install"), () => { box.replaceChildren(); k = 0; });
  document.querySelectorAll(".seg button").forEach((b) => b.addEventListener("click", () => showOs(b.dataset.os)));
  hero.href = assetUrl(os);
  hero.textContent = `Скачать ${OS[os].label}`;
  showOs(os);

  // release data written at deploy time (scripts/site-release-data.py)
  fetch("data/release.json").then((r) => r.ok ? r.json() : null).then((d) => {
    const rel = d && d.release;
    if (!rel) return;
    for (const a of rel.assets || []) sizes[a.name] = a.size;
    noMac = !sizes[OS.mac.asset];
    $("#heroVersion").textContent = `Версия ${rel.tag.replace(/^v/, "")} · ${noMac ? "Windows, Linux" : "Windows, macOS, Linux"} · бесплатно`;
    macTag = d.mac_tag;
    btn.href = hero.href = assetUrl(os);
    if (sizes["qiro-linux-x86_64.AppImage"])
      OS.linux.steps[0] = "Скачайте архив: белая кнопка на этой странице. Есть и AppImage, один файл без установки, но обновлять его нужно вручную. Он и сборки для ARM лежат на странице выпуска.";
    const o = OS[os];
    if (sizes[o.asset]) file.textContent = `${o.asset}, ${mb(sizes[o.asset])}`;
  }).catch(() => { /* the static links still work */ });

  // --- start ---
  document.documentElement.classList.add("no-ind");
  go(byId(location.hash.slice(1)) ? location.hash.slice(1) : "welcome", true);
  requestAnimationFrame(() => requestAnimationFrame(() => document.documentElement.classList.remove("no-ind")));
  addEventListener("hashchange", () => go(location.hash.slice(1) || "welcome"));
  addEventListener("resize", placeInd);
  if (document.fonts) document.fonts.ready.then(placeInd);
})();
