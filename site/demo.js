// What the laptop's display shows: frames of the real Qiro window, taken by
// its offline screenshot demos (how to retake them: the orbit-site-style
// skill). A step is a short list of frames; the view moves closer to the
// part of the window the step is about.
window.QiroDemo = (() => {
  const view = document.getElementById("view");
  const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const phone = matchMedia("(max-width: 860px) and (max-aspect-ratio: 3/2)");

  // where to look: the centre in the window (0..1), zoom on a wide page and on a phone
  const ALL = [.5, .5, 1, 1], FIELD = [.46, 1, 1.75, 2.5], TOP = [.42, 0, 1.75, 2.2];
  // [frame, how long it stays, where to look, "cut" for typing]
  const SCENES = {
    welcome: [["welcome", 0, ALL]],
    inline: [["welcome", 900, ALL], ["welcome", 900, FIELD], ["inline-1", 420, FIELD, "cut"], ["inline-2", 420, FIELD, "cut"], ["inline-3", 2400, FIELD, "cut"], ["inline-4", 0, FIELD]],
    commands: [["welcome", 900, ALL], ["welcome", 900, FIELD], ["commands-1", 420, FIELD, "cut"], ["commands-2", 420, FIELD, "cut"], ["commands-3", 1700, FIELD, "cut"], ["commands-4", 0, TOP]],
    links: [["welcome", 900, ALL], ["welcome", 900, FIELD], ["links-1", 1500, FIELD, "cut"], ["links-2", 0, [.5, .5, 1.45, 2.3]]],
    streamer: [["streamer-1", 1900, [.5, .4, 1.3, 2.1]], ["streamer-2", 0, [.5, .4, 1.3, 2.1]]],
    privacy: [["privacy-1", 1100, ALL], ["privacy-1", 1500, [.1, .67, 2, 2.5]], ["privacy-2", 0, [.1, .67, 2, 2.5]]],
    compare: [["compare", 0, ALL]],
    install: [["install", 0, [.5, .42, 1.15, 1.7]]],
    early: [["early", 0, ALL]],
  };

  const frames = new Map(); // name -> its image, once it is decoded
  const load = (name) => {
    if (!frames.has(name)) {
      const img = new Image(1120, 700);
      img.alt = ""; img.src = `shots/${name}.webp`;
      frames.set(name, img.decode().then(() => img, () => { frames.delete(name); return null; }));
    }
    return frames.get(name);
  };

  const look = ([x, y, wide, narrow]) => {
    const z = phone.matches ? narrow : wide;
    const at = (c) => Math.min(0, Math.max(1 - z, .5 - c * z)) * 100; // never past the window's edge
    view.style.transform = `translate(${at(x)}%, ${at(y)}%) scale(${z})`;
  };
  const put = (img, cut) => {
    if (!img || view.lastElementChild === img) return;
    img.className = cut || reduced ? "" : "fade";
    view.append(img);
    while (view.children.length > 2) view.firstElementChild.remove(); // the one below shows through the fade
  };

  let run = 0, now = ALL;
  const play = async (id) => {
    const scene = SCENES[id], mine = ++run;
    if (!scene) return;
    for (const [name, ms, at, cut] of reduced ? scene.slice(-1) : scene) {
      const img = await load(name);
      if (mine !== run) return;
      put(img, cut); look(now = at);
      if (ms) await new Promise((go) => setTimeout(go, ms));
      if (mine !== run) return;
    }
    // the next step's frames, while this one is being read
    const ids = Object.keys(SCENES);
    for (const [name] of SCENES[ids[ids.indexOf(id) + 1]] || []) load(name);
  };
  phone.addEventListener("change", () => look(now));
  return { play };
})();
