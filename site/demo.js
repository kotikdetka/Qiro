// What plays on the laptop's display: Qiro itself, laid out from its real
// window (DESIGN.md, the offline screenshot demos), and one short scene per
// step. A scene is an async function; starting another one drops the timer
// the old one waits on, so it never comes back.
window.QiroDemo = (() => {
  const $ = (s, r = document) => r.querySelector(s);
  const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const scr = $("#scr"), app = $("#app"), list = $("#aList"), pill = $("#aPill"), title = $("#aTitle"), status = $("#aStatus"),
    msgs = $("#aMsgs"), draft = $("#aDraft"), answer = $("#aAnswer"), field = $("#aField"), act = $("#aAct"), over = $("#aOver"), toast = $("#aToast"), pop = $("#aPop");

  // --- time ---
  let timer = 0;
  const wait = (ms) => new Promise((go) => { clearTimeout(timer); if (reduced) go(); else timer = setTimeout(go, ms); });
  // the moment a scene is about: with reduced motion it stays there for good
  const hold = (ms) => reduced ? new Promise(() => {}) : wait(ms);
  const el = (html) => { const t = document.createElement("template"); t.innerHTML = html.trim(); return t.content.firstChild; };

  // --- chats ---
  const CHATS = {
    anya: { name: "Аня", ava: "А", c: 6, status: "в сети", time: "18:42", last: "Уже выхожу", log: [["in", "Привет! Сегодня всё в силе?", "17:55"], ["out", "Привет, конечно", "17:58"], ["out", "Билеты у меня", "17:58"], ["in", "Отлично, тогда в семь у входа", "18:02"], ["in", "Ты скоро?", "18:40"], ["out", "Через десять минут", "18:41"], ["in", "Уже выхожу", "18:42"]] },
    team: { name: "Команда", ava: "К", c: 5, status: "8 участников", time: "18:39", last: "Лена: Кто посмотрит макет?", badge: 3, group: 1, log: [["in", '<b class="nm" data-a="О">Олег</b>Выкладываю новую сборку', "18:20"], ["out", "Давай, я проверю", "18:22"], ["in", '<b class="nm" data-a="О">Олег</b>Сборка прошла', "18:31"], ["in", '<b class="nm two" data-a="Л">Лена</b>Кто посмотрит макет?', "18:39"]] },
    misha: { name: "Миша", ava: "М", c: 3, status: "был недавно", time: "17:20", last: "Глянешь потом?", log: [["in", "Начал собирать презентацию", "15:40"], ["out", "Здорово, сколько слайдов?", "15:48"], ["in", "Пока двенадцать", "15:49"], ["out", "Как успехи?", "17:12"], ["in", "Почти всё готово", "17:20"], ["in", "Глянешь потом?", "17:20"]] },
    news: { name: "Новости Qiro", ava: "Q", c: 0, channel: 1, status: "канал", time: "16:05", last: "Вышла новая версия", log: [["in", "Вышла новая версия", "16:05"]] },
    dad: { name: "Папа", ava: "П", c: 1, status: "был вчера", time: "вчера", last: "Позвони вечером", log: [["in", "Позвони вечером", "20:14"]] },
    saved: { name: "Мама", ava: "М", c: 4, status: "была недавно", time: "пн", last: "Купи хлеба", log: [["in", "Купи хлеба", "12:00"]] },
    help: { name: "Qiro", ava: "Q", c: 0, status: "помощник установки", time: "сейчас", last: "Установка", log: [] },
    dev: { name: "@fame_kotik", ava: "K", c: 2, status: "разработчик Qiro", time: "сейчас", last: "Напишите мне", log: [["in", "Ранний доступ к новым версиям", "18:42"], ["in", "Возможность предлагать функции", "18:42"], ["in", "Прямое общение с разработчиком", "18:42"], ["in", "Участие в тестировании", "18:42"]] },
  };
  const now = () => "18:43"; // the day on the screen stands still
  const bubble = (who, text, time = now(), extra = "") =>
    el(`<div class="mb ${who} ${extra}"><span>${text}</span><time>${time}${who === "out" ? '<i class="ic read"></i>' : ""}</time></div>`);
  const tails = () => [...msgs.children].forEach((m, i, all) => m.classList.toggle("tail", !all[i + 1] || all[i + 1].classList.contains("in") !== m.classList.contains("in")));
  const say = (who, text, extra = "") => { const b = bubble(who, text, undefined, `pop ${extra}`); msgs.append(b); tails(); return b; };

  let order = [], open = "";
  const rows = (ids) => {
    order = ids;
    list.replaceChildren(...ids.map((id) => {
      const c = CHATS[id];
      return el(`<div class="cr" data-id="${id}"><span class="av g${c.c}">${c.ava}</span><span class="ct"><span class="cn">${c.channel ? '<i class="ic channel"></i>' : ""}<b>${c.name}</b><i class="ic mute"></i><time>${c.time}</time></span>
        <span class="cp"><small>${c.last}</small>${c.badge ? `<em>${c.badge}</em>` : ""}</span></span></div>`);
    }));
  };
  const show = (id, instant) => {
    const c = CHATS[id];
    open = id;
    app.classList.toggle("still", !!instant);
    pill.style.transform = `translateY(${order.indexOf(id) * 62}px)`;
    [...list.children].forEach((r) => { const on = r.dataset.id === id; r.classList.toggle("on", on); if (on) $("em", r)?.remove(); });
    title.textContent = c.name; status.textContent = c.status;
    msgs.classList.toggle("grp", !!c.group);
    msgs.replaceChildren(...c.log.map(([who, text, time]) => bubble(who, text, time, instant ? "" : "pop")));
    tails();
    if (instant) { void app.offsetWidth; app.classList.remove("still"); }
  };
  const preview = (text) => { const r = $(".cr.on", list); if (r) { $("small", r).textContent = text; $("time", r).textContent = now(); } };

  // --- the field ---
  const put = (text) => { draft.textContent = text; field.classList.toggle("has", !!text); act.classList.toggle("send", !!text); };
  const reply = (text) => { answer.textContent = text ? ` = ${text}` : ""; answer.classList.toggle("on", !!text); };
  const type = async (text, pace = 62) => {
    if (reduced) { put(text); return; }
    for (let i = 1; i <= text.length; i++) { put(text.slice(0, i)); await wait(pace + Math.random() * 46); }
  };
  const send = () => { const t = draft.textContent; put(""); reply(""); preview(t); return say("out", t); };
  const press = async (node) => { node.classList.add("down"); await wait(150); node.classList.remove("down"); };
  const note = (text) => { toast.textContent = text; toast.classList.add("on"); };
  const unnote = () => toast.classList.remove("on");
  const banner = (text, who = "Аня") => { $("b", pop).textContent = who; $(".av", pop).className = `av ${who === "Аня" ? "g6" : "g0"}`; $("small", pop).textContent = text; pop.classList.add("on"); };

  // --- windows over the app ---
  const box = (html, kind = "") => {
    over.replaceChildren(el(`<div class="bx ${kind}">${html}</div>`));
    void over.offsetWidth;
    over.classList.add("on");
    return over.firstChild;
  };
  const unbox = () => over.classList.remove("on");
  const head = (name) => `<div class="bh"><i class="rb"><i class="ic back"></i></i><b>${name}</b><i class="rb"><i class="ic search"></i></i><i class="rb"><i class="ic close"></i></i></div>`;
  const row = (name, on, about = "", cls = "") => `<div class="sr ${cls}"><span>${name}${about ? `<small>${about}</small>` : ""}</span><i class="tg ${on ? "on" : ""}"></i></div>`;

  const MAIN = ["anya", "team", "misha", "news", "dad", "saved"];
  const reset = (id, ids = MAIN) => {
    clearTimeout(timer);
    put(""); reply(""); unnote(); unbox(); pop.classList.remove("on"); app.classList.remove("muted"); status.classList.remove("ty");
    rows(ids); show(id, true);
  };

  // --- scenes, by step ---
  const SCENES = {
    async welcome() {
      for (;;) {
        reset("anya");
        await hold(3400);
        await type("Встречу у метро"); await wait(260); send();
        await wait(900); status.textContent = "печатает…"; status.classList.add("ty");
        await wait(1500); status.textContent = "в сети"; status.classList.remove("ty");
        say("in", "Супер, бегу"); preview("Супер, бегу");
        await wait(1900); show("team"); await wait(1700);
        await type("Я посмотрю"); await wait(240); send(); await wait(1900);
        show("misha"); await wait(2300);
      }
    },

    async inline() {
      const EX = [["2+2*3", "8"], ["5 km to mi", "3.10685596119 mi"], ["18:00 msk to berlin", "16:00 Berlin"], ["100c в f", "212 f"]];
      reset("misha");
      await wait(700);
      for (let n = 0; ; n = (n + 1) % EX.length) {
        const [q, a] = EX[n];
        if (!n) show("misha", true);
        await type(q, 78); await wait(260); reply(a);
        await hold(2100);
        put(a); reply(""); field.classList.add("in"); await wait(900); field.classList.remove("in");
        send(); await wait(1300);
      }
    },

    async commands() {
      for (;;) {
        reset("team");
        await wait(800);
        await type(".mute 2h", 95); await wait(500);
        put(""); $(".cr.on", list).classList.add("muted"); app.classList.add("muted");
        await hold(2200);
        for (const t of ["Ой, не туда", "Это в другой чат", "Извините"]) { put(t); send(); await wait(420); }
        await wait(700);
        await type(".del 3", 105); await wait(500); put("");
        const mine = [...msgs.querySelectorAll(".mb.out")].slice(-3);
        for (const b of mine) { b.style.height = `${b.offsetHeight}px`; void b.offsetWidth; b.classList.add("gone"); await wait(70); }
        await wait(400); mine.forEach((b) => b.remove()); tails(); preview("Лена: Кто посмотрит макет?");
        await wait(2400);
      }
    },

    async links() {
      const LINK = "https://www.tiktok.com/@qiro/video/7300000000000000000";
      for (;;) {
        reset("anya");
        await wait(700); put(LINK); await wait(900);
        const b = box(`<div class="bh mid"><i class="rb"><i class="ic close"></i></i><b>Скачать по ссылке</b></div>
          <p class="lk">${LINK}</p><p class="lb">Формат</p><div class="sg two"><i class="sl"></i><span class="on">Видео</span><span>Звук</span></div>
          <p class="lb">Качество</p><div class="sg five"><i class="sl"></i><span class="on">Лучшее</span><span>1080</span><span>720</span><span>480</span><span>360</span></div>
          <p class="nt">TikTok, Instagram, YouTube, X, VK, Pinterest, SoundCloud и Twitch. Сервер Qiro получает только саму ссылку.</p>
          <div class="bb"><span class="b2">Отправить ссылкой</span><span class="b1">Скачать</span></div>`, "link");
        await hold(1900);
        const five = $(".five", b), pick = async (g, i) => { g.style.setProperty("--at", i); [...g.querySelectorAll("span")].forEach((s, j) => s.classList.toggle("on", j === i)); await wait(900); };
        await pick(five, 1);
        await press($(".b1", b)); unbox(); put(""); note("Скачиваю по ссылке…");
        await wait(1700); unnote();
        say("out", '<i class="vd"><i class="pl"></i><u>0:24</u></i>', "media"); preview("Видео");
        await wait(1500); say("in", "Ха, точно мы"); preview("Ха, точно мы");
        await wait(2600);
      }
    },

    async streamer() {
      const HIDE = [["Номер телефона", 1], ["Имя пользователя", 1], ["Имя", 0], ["Текст уведомлений", 1], ["Окно от захвата экрана", 1]];
      for (;;) {
        reset("misha");
        await wait(500); banner("Код от домофона 4815");
        await wait(2100); pop.classList.remove("on"); await wait(300);
        const b = box(`${head("Режим стримера")}<div class="cd">${row("Режим стримера", 0)}</div><p class="nt">Прячет ваши данные, пока вы стримите или показываете экран.</p>
          <p class="lb up">Скрывать</p><div class="cd">${HIDE.map(([n]) => row(n, 0)).join("")}</div>`);
        const t = [...b.querySelectorAll(".tg")];
        await wait(1100); t[0].classList.add("on");
        for (const [i, [, on]] of HIDE.entries()) if (on) { await wait(90); t[i + 1].classList.add("on"); }
        await wait(700); banner("У вас новое сообщение", "Qiro");
        await hold(3600);
      }
    },

    async privacy() {
      const KEYS = [["Номер телефона", "Никто"], ["Время захода", "Никто"], ["Фото профиля", "Контакты"], ["Звонки", "Контакты"], ["Приглашения", "Никто"]];
      const page = () => box(`${head("Конфиденциальность")}<div class="cd">${KEYS.map(([n]) => `<div class="sr"><span>${n}</span><b class="vl">Все</b></div>`).join("")}</div>`);
      const LOCKS = ["Скрыть номер телефона от всех", "Скрыть время захода", "Фото профиля только контактам", "Звонить мне могут только контакты"];
      for (;;) {
        reset("anya");
        await wait(400); page(); await wait(2000);
        let b = box(`${head("Приватность")}<p class="lb up">Приватный режим</p><div class="cd">${row("Приватный режим", 0, "Закрывает отмеченное ниже одним нажатием и возвращает прежние значения при выключении.")}${LOCKS.map((n) => row(n, 1)).join("")}</div>`, "page");
        await wait(1500); $(".tg", b).classList.add("on"); await wait(1200);
        b = page(); b.classList.add("page");
        await wait(500);
        for (const [i, v] of [...b.querySelectorAll(".vl")].entries()) { v.classList.add("sw"); await wait(110); v.textContent = KEYS[i][1]; v.classList.remove("sw"); v.classList.add("lk"); }
        await hold(3400);
      }
    },

    async compare() {
      const S = [["palette", "#34c759", "Кастомизация"], ["lock", "#8e8e93", "Приватность"], ["shield", "#32ade6", "Безопасность"], ["chat", "#34c759", "Чаты"], ["music", "#5e5ce6", "Музыка"],
        ["gauge", "#5e5ce6", "Производительность"], ["monitor", "#5e5ce6", "Система"], ["gear", "#a8a9ab", "Инструменты"], ["cmds", "#34c759", "Быстрые команды"], ["eyeoff", "#af52de", "Режим стримера"]];
      reset("anya");
      const b = box(`${head("Настройки Qiro")}<div class="cd">${S.map(([i, c, n]) => `<div class="sr go"><i class="ti" style="background:${c}"><i class="ic ${i}"></i></i><span>${n}</span><i class="ic next"></i></div>`).join("")}</div>`);
      const all = [...b.querySelectorAll(".sr")];
      if (reduced) return;
      await wait(1200);
      for (const order_ = [8, 9, 1, 7, 3]; ;) for (const i of order_) { all.forEach((r, j) => r.classList.toggle("hot", j === i)); b.scrollTo({ top: all[i].offsetTop - b.clientHeight / 2, behavior: "smooth" }); await wait(1100); }
    },

    async install(o) {
      reset("help", ["help", ...MAIN.slice(0, 5)]);
      for (const t of o.steps) { say("in", t, "wide"); await wait(900); }
    },

    async early() {
      reset("dev", ["dev", ...MAIN.slice(0, 5)]);
      msgs.replaceChildren();
      for (const [, t] of CHATS.dev.log) { say("in", t); await wait(420); }
      await wait(700); await type("Привет! Хочу стать одним из первых"); await hold(1e9);
    },
  };

  const stop = () => { clearTimeout(timer); app.classList.remove("muted"); };
  const play = (id, data) => { stop(); scr.dataset.scene = id; if (SCENES[id]) SCENES[id](data); };
  return { play, stop };
})();
