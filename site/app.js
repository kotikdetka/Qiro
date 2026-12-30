// Qiro product page: the story steps and the install helper. What plays on the
// laptop's display is in demo.js, the laptop itself in laptop.js. Without JS
// every step is shown, one under another.
(() => {
  const $ = (s, r = document) => r.querySelector(s);
  const REPO = "https://github.com/kotikdetka/Qiro";

  const steps = [...document.querySelectorAll(".step")];
  const story = steps.filter((s) => s.id !== "faq" && s.id !== "early");
  const byId = (id) => steps.find((s) => s.id === id);

  const onEnter = new Map(); // step -> what its scene is given
  const tabs = [...document.querySelectorAll(".top [data-tab]")];

  // --- step switching ---
  let current = null, leaving = null, leaveTimer = 0;
  const go = (id, first) => {
    const next = byId(id);
    if (!next || next === current) return;
    const hadFocus = current && current.contains(document.activeElement);
    clearTimeout(leaveTimer);
    if (leaving) leaving.classList.remove("leaving");
    if (current) {
      current.classList.remove("on");
      leaving = current;
      leaving.classList.add("leaving");
      leaveTimer = setTimeout(() => { leaving.classList.remove("leaving"); leaving = null; }, 380);
    }
    current = next;
    current.classList.add("on");
    current.scrollTop = 0;
    document.documentElement.classList.toggle("at-faq", id === "faq");
    QiroDemo.play(id, onEnter.get(id)?.());
    tabs.forEach((t) => { if (t.dataset.tab === id) t.setAttribute("aria-current", "page"); else t.removeAttribute("aria-current"); });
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
    if (e.target.closest("input, textarea, select")) return;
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

  // --- install helper ---
  const OS = {
    win: { asset: "qiro-windows-x86_64-setup.exe", label: "для Windows", steps: [
      "Скачайте установщик: чёрная кнопка на этой странице.",
      "Запустите файл. Если Windows покажет синее окно, нажмите «Подробнее», затем «Выполнить в любом случае».",
      "Откройте Qiro и войдите: по QR-коду с телефона или по номеру.",
      "Готово. Обновления Qiro будет ставить сам." ] },
    mac: { asset: "qiro-macos-aarch64.dmg", label: "для Mac", steps: [
      "Скачайте образ: чёрная кнопка на этой странице. Нужен Mac на Apple Silicon.",
      "Перетащите Qiro в «Программы».",
      "Первый раз откройте через правый щелчок и «Открыть»: сборка не подписана сертификатом Apple.",
      "Войдите по QR-коду с телефона или по номеру." ] },
    linux: { asset: "qiro-linux-x86_64-bundle.tar.gz", label: "для Linux", steps: [
      "Скачайте архив: чёрная кнопка на этой странице. Для ARM есть сборка aarch64 на странице выпуска.",
      "Распакуйте его в удобную папку.",
      "Запустите qiro из распакованной папки.",
      "Войдите по QR-коду с телефона или по номеру." ] },
  };
  const sizes = {};
  const btn = $("#installBtn"), file = $("#installFile"), how = $("#installHow"), hero = $("#heroDownload");
  const mb = (n) => `${Math.round(n / 1048576)} МБ`;
  const ua = navigator.userAgent;
  let os = /Mac/.test(ua) ? "mac" : /Linux|X11/.test(ua) && !/Android/.test(ua) ? "linux" : "win";
  // The Mac build can be missing from the newest release: then the link names
  // the newest release that has one.
  let macTag, noMac = false;
  const assetUrl = (key) => key !== "mac" || !noMac ? `${REPO}/releases/latest/download/${OS[key].asset}`
    : macTag ? `${REPO}/releases/download/${macTag}/${OS.mac.asset}` : `${REPO}/releases`;
  const showOs = (key) => {
    os = key;
    const o = OS[key];
    document.querySelectorAll(".seg button").forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.os === key)));
    btn.href = assetUrl(key);
    btn.textContent = `Скачать ${o.label}`;
    file.textContent = sizes[o.asset] ? `${o.asset}, ${mb(sizes[o.asset])}` : o.asset;
    how.replaceChildren(...o.steps.map((t) => { const li = document.createElement("li"); li.textContent = t; return li; }));
    if (current && current.id === "install") QiroDemo.play("install", o);
  };
  onEnter.set("install", () => OS[os]);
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
      OS.linux.steps[0] = "Скачайте архив: чёрная кнопка на этой странице. Есть и AppImage, один файл без установки, но обновлять его нужно вручную. Он и сборки для ARM лежат на странице выпуска.";
    const o = OS[os];
    if (sizes[o.asset]) file.textContent = `${o.asset}, ${mb(sizes[o.asset])}`;
  }).catch(() => { /* the static links still work */ });

  // --- start ---
  go(byId(location.hash.slice(1)) ? location.hash.slice(1) : "welcome", true);
  addEventListener("hashchange", () => go(location.hash.slice(1) || "welcome"));
})();
