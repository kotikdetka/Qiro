// The laptop: built in code with three.js (no model file). On the first
// visit its lid opens and the camera comes closer; after that the camera
// moves a little on every step. The app on its display is real HTML
// (#scr): each frame its four corners are projected and a matrix3d puts the
// element exactly on the glass, so text stays sharp and selectable by CSS.
// It draws only while something moves. Without WebGL or the library the page
// shows the same app in a flat frame (html.flat).
const root = document.documentElement;
const canvas = document.getElementById("laptop"), scr = document.getElementById("scr");
const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;

// beside the text, or above it on a phone: the same condition as in styles.css
const isWide = () => !matchMedia("(max-width: 860px) and (max-aspect-ratio: 3/2)").matches;

// one unit is a decimetre
const W = 3.12, D = 2.2, T = .1;              // body
const SW = 2.96, SH = SW / 1.6;               // display, 16:10
const LH = D - .012, LT = .045;               // lid: flush with the body when shut
const TILT = -.3;                             // the open lid leans back
const SHUT = Math.PI / 2;

// Where the camera stands: turn and height in radians, the display's width
// as a part of the free area's width, and a shift of the picture in that area.
const POSES = {
  far: { yaw: .75, pitch: .74, fit: .34, x: 0, y: .02 },
  welcome: { yaw: .4, pitch: .2, fit: .82, x: 0, y: -.03 },
  inline: { yaw: .17, pitch: .1, fit: .95, x: -.012, y: -.05 },
  commands: { yaw: .24, pitch: .14, fit: .95, x: -.012, y: -.03 },
  links: { yaw: .1, pitch: .07, fit: .95, x: -.012, y: .01 },
  streamer: { yaw: .28, pitch: .1, fit: .94, x: -.012, y: 0 },
  privacy: { yaw: .13, pitch: .16, fit: .96, x: -.012, y: -.02 },
  compare: { yaw: .16, pitch: .16, fit: .86, x: .025, y: -.03 },
  install: { yaw: .16, pitch: .1, fit: .95, x: -.012, y: -.01 },
  early: { yaw: .2, pitch: .16, fit: .88, x: .02, y: -.03 },
};

const run = async () => {
  // a blocked or crawling CDN must not leave the page without the app
  const THREE = await Promise.race([
    import("https://cdn.jsdelivr.net/npm/three@0.170.0/build/three.module.min.js"),
    new Promise((_, no) => setTimeout(no, 8000, new Error("three.js did not load in time"))),
  ]);
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true });
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1;
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFShadowMap;
  const aniso = renderer.capabilities.getMaxAnisotropy();

  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(26, 1, .1, 80);

  // --- light: a photo studio with soft boxes, reflected in the metal ---
  {
    const room = new THREE.Scene();
    const wall = (c, side = THREE.BackSide) => new THREE.MeshBasicMaterial({ color: c, side });
    room.add(new THREE.Mesh(new THREE.BoxGeometry(20, 12, 20), wall(0x6d7075)));
    const box = (w, h, x, y, z, power) => {
      const m = new THREE.Mesh(new THREE.PlaneGeometry(w, h), wall(new THREE.Color().setScalar(power), THREE.DoubleSide));
      m.position.set(x, y, z); m.lookAt(0, 0, 0); room.add(m);
    };
    box(9, 5, 0, 5.8, 1, 7);      // over the desk
    box(3, 8, -9, 2, 2, 5);       // left strip
    box(2, 7, 9, 2, -1, 3.4);     // right strip
    box(10, 2, 0, 3, -9.5, 2.4);  // behind, for the rim
    const pm = new THREE.PMREMGenerator(renderer);
    scene.environment = pm.fromScene(room, .025).texture;
    pm.dispose();
  }
  const sun = new THREE.DirectionalLight(0xffffff, 1.5);
  sun.position.set(-1.5, 6.4, 2.6);
  sun.castShadow = true;
  sun.shadow.mapSize.set(1024, 1024);
  Object.assign(sun.shadow.camera, { left: -3, right: 3, top: 3, bottom: -3, near: 1, far: 14 });
  sun.shadow.radius = 14; sun.shadow.bias = -.0004; sun.shadow.normalBias = .006;
  scene.add(sun);

  // --- helpers ---
  const paint = (w, h, draw) => {
    const cv = document.createElement("canvas"); cv.width = w; cv.height = h;
    draw(cv.getContext("2d"), w, h);
    const t = new THREE.CanvasTexture(cv);
    t.colorSpace = THREE.SRGBColorSpace; t.anisotropy = aniso;
    return t;
  };
  const rrect = (w, h, r) => {
    const s = new THREE.Shape(), x = -w / 2, y = -h / 2;
    s.moveTo(x + r, y); s.lineTo(x + w - r, y); s.absarc(x + w - r, y + r, r, -Math.PI / 2, 0);
    s.lineTo(x + w, y + h - r); s.absarc(x + w - r, y + h - r, r, 0, Math.PI / 2);
    s.lineTo(x + r, y + h); s.absarc(x + r, y + h - r, r, Math.PI / 2, Math.PI);
    s.lineTo(x, y + r); s.absarc(x + r, y + r, r, Math.PI, Math.PI * 1.5);
    return s;
  };
  // a slab with rounded corners and soft edges, its thickness along z, back at 0
  const slab = (w, h, t, r, bevel, segments = 5) => {
    const g = new THREE.ExtrudeGeometry(rrect(w - bevel * 2, h - bevel * 2, Math.max(.001, r - bevel)),
      { depth: t - bevel * 2, bevelEnabled: true, bevelThickness: bevel, bevelSize: bevel, bevelSegments: segments, curveSegments: 14 });
    g.translate(0, 0, bevel);
    return g;
  };
  const flat = (w, h, r) => new THREE.ShapeGeometry(rrect(w, h, r), 12);
  const add = (to, geo, mat, x = 0, y = 0, z = 0) => { const m = new THREE.Mesh(geo, mat); m.position.set(x, y, z); to.add(m); return m; };
  // things that lie on the keyboard deck: x to the right, z to the viewer
  const lay = (geo) => geo.rotateX(-Math.PI / 2);

  // anodised aluminium: a fine grain in the roughness
  const grain = paint(256, 256, (g, w, h) => {
    const img = g.createImageData(w, h);
    for (let i = 0; i < img.data.length; i += 4) { const v = 205 + Math.random() * 50; img.data[i] = img.data[i + 1] = img.data[i + 2] = v; img.data[i + 3] = 255; }
    g.putImageData(img, 0, 0);
  });
  grain.colorSpace = THREE.NoColorSpace; grain.wrapS = grain.wrapT = THREE.RepeatWrapping; grain.repeat.set(3, 3);
  const metal = new THREE.MeshStandardMaterial({ color: 0xa4a7ad, metalness: 1, roughness: .42, roughnessMap: grain });
  const metalDark = new THREE.MeshStandardMaterial({ color: 0x3b3d41, metalness: .9, roughness: .5 });
  const hole = new THREE.MeshStandardMaterial({ color: 0x08080a, roughness: .7 });
  const rubber = new THREE.MeshStandardMaterial({ color: 0x141416, roughness: .85 });
  const decal = (map, opts = {}) => new THREE.MeshBasicMaterial({ map, transparent: true, depthWrite: false, toneMapped: false, polygonOffset: true, polygonOffsetFactor: -2, ...opts });

  const laptop = new THREE.Group();
  scene.add(laptop);

  // --- body: x across, z from the hinge (0) to the front edge (D), deck at y 0 ---
  const body = new THREE.Group();
  body.position.z = 0;
  laptop.add(body);
  add(body, slab(W, D, T, .12, .022, 6).rotateX(-Math.PI / 2), metal, 0, -T, D / 2);
  for (const x of [-1.3, 1.3]) for (const z of [.2, D - .2]) add(body, new THREE.CylinderGeometry(.07, .065, .022, 24), rubber, x, -T - .01, z);
  add(body, new THREE.CylinderGeometry(.034, .034, 2.5, 24).rotateZ(Math.PI / 2), metalDark, 0, .002, .03); // hinge
  add(body, flat(.46, .032, .015), metalDark, 0, -.018, D + .0008); // the notch a finger opens the lid by

  // ports
  for (const [side, z, w] of [[-1, .28, .15], [-1, .52, .085], [-1, .68, .085], [1, .3, .15], [1, .54, .085], [1, .78, .24]]) {
    const port = new THREE.Group();
    add(port, flat(w + .014, .044, .022), metalDark, 0, 0, .0006);
    add(port, flat(w, .03, .015), hole, 0, 0, .0012);
    if (w < .1) add(port, flat(w * .6, .006, .003), metal, 0, 0, .0016);
    port.rotation.y = side * Math.PI / 2;
    port.position.set(side * W / 2, -T / 2, z);
    body.add(port);
  }

  // --- keyboard ---
  const U = .1785, KEY = .154, KX = -14.5 * U / 2, KZ = .24;
  add(body, lay(flat(14.5 * U + .05, 6 * U + .04, .05)), hole, 0, .0008, KZ + 3 * U - .005);
  const ROWS = [
    ["esc:1.5", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "⏻"],
    ["` Ё", "1 !", "2 @", "3 #", "4 $", "5 %", "6 ^", "7 &", "8 *", "9 (", "0 )", "- _", "= +", "⌫:1.5"],
    ["tab:1.5", "Q Й", "W Ц", "E У", "R К", "T Е", "Y Н", "U Г", "I Ш", "O Щ", "P З", "[ Х", "] Ъ", "\\ /"],
    ["caps:1.75", "A Ф", "S Ы", "D В", "F А", "G П", "H Р", "J О", "K Л", "L Д", "; Ж", "' Э", "enter:1.75"],
    ["shift:2.25", "Z Я", "X Ч", "C С", "V М", "B И", "N Т", "M Ь", ", Б", ". Ю", "/ .", "shift:2.25"],
    ["fn", "ctrl", "win", "alt:1.25", " :5", "alt:1.25", "ctrl", "◂", "▴▾", "▸"],
  ];
  const keys = []; // { x, z, w, d, label }
  ROWS.forEach((row, r) => {
    let u = 0;
    for (const k of row) {
      const at = k.lastIndexOf(":"), w = at > 0 ? +k.slice(at + 1) : 1, label = at > 0 ? k.slice(0, at) : k;
      const x = KX + (u + w / 2) * U, z = KZ + (r + .5) * U, kw = w * U - (U - KEY);
      if (label === "▴▾") { // half-height arrows
        keys.push({ x, z: z - KEY / 4 - .003, w: kw, d: KEY / 2 - .006, label: "▴" }, { x, z: z + KEY / 4 + .003, w: kw, d: KEY / 2 - .006, label: "▾" });
      } else keys.push({ x, z, w: kw, d: KEY, label });
      u += w;
    }
  });
  const KH = .022, keyMat = new THREE.MeshStandardMaterial({ color: 0x17181a, roughness: .58, metalness: .05 });
  const sizes = Map.groupBy ? Map.groupBy(keys, (k) => `${k.w.toFixed(3)}x${k.d.toFixed(3)}`)
    : keys.reduce((m, k) => { const id = `${k.w.toFixed(3)}x${k.d.toFixed(3)}`; m.set(id, [...(m.get(id) || []), k]); return m; }, new Map());
  const at = new THREE.Matrix4();
  for (const same of sizes.values()) {
    const m = new THREE.InstancedMesh(slab(same[0].w, same[0].d, KH, .02, .005, 2).rotateX(-Math.PI / 2), keyMat, same.length);
    same.forEach((k, i) => m.setMatrixAt(i, at.makeTranslation(k.x, .001, k.z)));
    body.add(m);
  }
  // all legends are one picture over the caps
  {
    const kw = 14.5 * U, kd = 6 * U, S = 2600 / kw;
    const map = paint(2600, Math.round(kd * S), (g) => {
      g.fillStyle = "#e9eaec"; g.textAlign = "center"; g.textBaseline = "middle";
      for (const k of keys) {
        const x = (k.x - KX) * S, y = (k.z - KZ) * S, w = k.w * S, h = k.d * S, two = k.label.split(" ");
        if (k.label === "win") { for (const [i, j] of [[-1, -1], [0, -1], [-1, 0], [0, 0]]) g.fillRect(x + i * 17 + 1.5, y + j * 17 + 1.5, 14, 14); }
        else if (two.length === 2 && two[0]) {
          g.font = "500 42px Manrope, system-ui, sans-serif"; g.fillText(two[0], x - w * .2, y - h * .19);
          g.globalAlpha = .82; g.font = "500 36px Manrope, system-ui, sans-serif"; g.fillText(two[1], x + w * .2, y + h * .2); g.globalAlpha = 1;
        } else if (k.label.trim()) {
          const word = k.label.length > 1;
          g.font = `500 ${word ? 29 : 36}px Manrope, system-ui, sans-serif`;
          const left = word && k.w > KEY * 1.3, right = left && k.x > 0;
          g.textAlign = right ? "right" : left ? "left" : "center";
          g.fillText(k.label, right ? x + w / 2 - 20 : left ? x - w / 2 + 20 : x, left ? y + h * .24 : y);
          g.textAlign = "center";
        }
      }
    });
    add(body, lay(new THREE.PlaneGeometry(kw, kd)), decal(map), 0, .001 + KH + .0006, KZ + kd / 2);
  }

  // speaker grilles beside the keys
  {
    const map = paint(128, 1024, (g, w, h) => {
      g.fillStyle = "rgba(10,10,12,.88)";
      for (let y = 8, r = 0; y < h - 4; y += 12, r++) for (let x = 8 + (r % 2) * 6; x < w - 4; x += 12) { g.beginPath(); g.arc(x, y, 3, 0, 7); g.fill(); }
    });
    for (const x of [-1, 1]) add(body, lay(new THREE.PlaneGeometry(.132, 1.056)), decal(map), x * 1.432, .0008, KZ + 3 * U);
  }

  // trackpad: glass in a hairline gap
  add(body, lay(flat(1.24, .74, .05)), rubber, 0, .0006, 1.77);
  add(body, lay(flat(1.232, .732, .047)), new THREE.MeshStandardMaterial({ color: 0x9b9ea4, metalness: .85, roughness: .34 }), 0, .0014, 1.77);

  // --- lid: turns round the hinge; its front faces +z when it stands ---
  const lid = new THREE.Group();
  lid.position.set(0, .012, .012);
  laptop.add(lid);
  add(lid, slab(W, LH, LT, .12, .016, 5), metal, 0, LH / 2, -LT + .004);
  const glass = new THREE.MeshPhysicalMaterial({ color: 0x050506, roughness: .16, metalness: 0, clearcoat: 1, clearcoatRoughness: .06, envMapIntensity: .55 });
  add(lid, flat(W - .035, LH - .035, .105), glass, 0, LH / 2, .0052);
  const SY = LH - .07 - SH / 2, SZ = .0062; // the display's centre on the lid
  const lens = new THREE.Group();
  add(lens, new THREE.CircleGeometry(.014, 24), new THREE.MeshStandardMaterial({ color: 0x101216, roughness: .3 }));
  add(lens, new THREE.CircleGeometry(.007, 20), new THREE.MeshPhysicalMaterial({ color: 0x1b2b4a, roughness: .05, clearcoat: 1 }), 0, 0, .0004);
  lens.position.set(0, LH - .036, .0058);
  lid.add(lens);
  // the Qiro mark on the outside, upright for whoever faces the shut laptop
  {
    const map = paint(512, 512, (g) => {
      g.scale(512 / 560, 512 / 560); g.translate(-230, -231);
      g.fillStyle = "#f4f4f5";
      g.fill(new Path2D("M755 636A273.5 273.5 0 1 0 510 785H782A142 143 0 0 0 640 642H512A137.5 137.5 0 1 1 552 636Z"));
    });
    const mark = add(lid, new THREE.PlaneGeometry(.46, .46), new THREE.MeshStandardMaterial({ map, transparent: true, metalness: .3, roughness: .22, polygonOffset: true, polygonOffsetFactor: -2 }), 0, LH / 2, -LT + .0032);
    mark.rotation.set(0, Math.PI, Math.PI);
  }
  laptop.traverse((m) => { if (m.isMesh) { m.castShadow = !m.material.transparent; m.receiveShadow = true; } });

  // --- the desk: only shadows, the page is the desk ---
  const floorY = -T - .022;
  const floor = add(scene, lay(new THREE.PlaneGeometry(30, 30)), new THREE.ShadowMaterial({ opacity: .13 }), 0, floorY, 0);
  floor.receiveShadow = true;
  const contact = paint(512, 400, (g) => { // the dark, soft line right under the body
    g.shadowColor = "#0b0d12"; g.shadowBlur = 46; g.shadowOffsetX = 2000; g.fillStyle = "#000";
    g.fillRect(-2000 + 90, 90, 332, 220);
  });
  add(scene, lay(new THREE.PlaneGeometry(W * 512 / 332, D * 400 / 220)), new THREE.MeshBasicMaterial({ map: contact, transparent: true, opacity: .62, depthWrite: false, toneMapped: false }), 0, floorY + .001, D / 2);

  // --- camera ---
  const lerp = (a, b, k) => a + (b - a) * k;
  const mix = (a, b, k) => Object.fromEntries(Object.keys(a).map((n) => [n, lerp(a[n], b[n], k)]));
  const ease = (k) => 1 - (1 - k) ** 4;
  const soft = (k) => k * k * (3 - 2 * k);
  const clamp = (k) => Math.min(1, Math.max(0, k));

  let vw = 1, vh = 1, wide = true;
  let from = POSES.far, to = POSES.far, pose = from, t0 = 0, dur = 1;
  let open = 0, intro = false, visible = true, step = "welcome";
  let px = 0, py = 0, tx = 0, ty = 0; // pointer, -1..1

  const target = new THREE.Vector3(), look = new THREE.Vector3(), corner = new THREE.Vector3();
  const place = () => {
    lid.rotation.x = lerp(SHUT - .004, TILT, open);
    // while the lid is shut the camera looks at the body, then at the display
    look.set(0, .1, D / 2);
    target.set(0, SY, SZ).applyEuler(lid.rotation).add(lid.position);
    target.lerpVectors(look, target, open);
    laptop.updateMatrixWorld();

    // the area the laptop has: right of the text, or above it on a phone
    const area = wide ? { x: vw * .385, y: 56, w: vw * .6, h: vh - 120 } : { x: 0, y: 56, w: vw, h: vh * .38 - 60 };
    // on a low, wide window the height is what limits it
    const width = Math.min(area.w * pose.fit, (area.h * (wide ? .84 : .98)) * 1.6 * Math.min(1, pose.fit + .06));
    const half = Math.tan(THREE.MathUtils.degToRad(camera.fov / 2));
    const dist = (SW * vh) / (2 * half * width);
    const yaw = pose.yaw + px * .07, pitch = pose.pitch + py * .035;
    camera.position.set(Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch)).multiplyScalar(dist).add(target);
    camera.lookAt(target);
    const cx = area.x + area.w * (.5 + pose.x), cy = area.y + area.h * (.5 + pose.y);
    camera.setViewOffset(vw, vh, vw / 2 - cx, vh / 2 - cy, vw, vh);
    camera.updateMatrixWorld();
  };

  // the matrix that takes the element's rectangle to four points on the page
  const onto = (w, h, [a, b, c, d]) => { // top left, top right, bottom right, bottom left
    const dx1 = b[0] - c[0], dx2 = d[0] - c[0], dy1 = b[1] - c[1], dy2 = d[1] - c[1];
    const sx = a[0] - b[0] + c[0] - d[0], sy = a[1] - b[1] + c[1] - d[1], det = dx1 * dy2 - dx2 * dy1;
    const g = (sx * dy2 - dx2 * sy) / det, i = (dx1 * sy - sx * dy1) / det;
    return `matrix3d(${[
      (b[0] - a[0] + g * b[0]) / w, (b[1] - a[1] + g * b[1]) / w, 0, g / w,
      (d[0] - a[0] + i * d[0]) / h, (d[1] - a[1] + i * d[1]) / h, 0, i / h,
      0, 0, 1, 0, a[0], a[1], 0, 1].map((n) => +n.toFixed(9)).join()})`;
  };
  const CORNERS = [[-1, 1], [1, 1], [1, -1], [-1, -1]];
  let sw = 0, sh = 0;
  const draw = () => {
    place();
    const lit = clamp((open - .72) / .28);
    renderer.render(scene, camera);
    scr.style.opacity = lit;
    if (!lit) return;
    scr.style.transform = onto(sw, sh, CORNERS.map(([x, y]) => {
      corner.set(x * SW / 2, SY + y * SH / 2, SZ).applyMatrix4(lid.matrixWorld).project(camera);
      return [(corner.x + 1) / 2 * vw, (1 - corner.y) / 2 * vh];
    }));
  };

  // --- time: frames run only while the camera, the lid or the pointer move ---
  let raf = 0;
  const loop = (now) => {
    raf = 0;
    const k = clamp((now - t0) / dur);
    if (intro) {
      open = soft(clamp((now - t0 - 350) / 1500));
      pose = mix(from, to, soft(clamp((now - t0 - 500) / (dur - 500))));
    } else {
      pose = mix(from, to, ease(k));
      if (open < 1) open = Math.max(open, soft(k));
    }
    px += (tx - px) * .07; py += (ty - py) * .07;
    draw();
    if (k < 1 || Math.abs(tx - px) + Math.abs(ty - py) > .002) wake(); else intro = false;
  };
  const wake = () => { if (!raf && visible && !document.hidden) raf = requestAnimationFrame(loop); };
  const move = (id, ms) => {
    from = pose; to = POSES[id] || POSES.welcome; t0 = performance.now(); dur = ms; intro = false;
    if (reduced) { pose = from = to; open = 1; draw(); } else wake();
  };

  const size = () => {
    vw = innerWidth; vh = innerHeight; wide = isWide();
    renderer.setPixelRatio(Math.min(devicePixelRatio || 1, 2));
    renderer.setSize(vw, vh, false);
    camera.aspect = vw / vh;
    sw = scr.offsetWidth; sh = scr.offsetHeight;
    draw();
  };

  document.addEventListener("qiro:step", (e) => {
    step = e.detail.id;
    visible = step !== "faq";
    if (visible) move(step, 1100);
  });
  document.addEventListener("visibilitychange", wake);
  if (!reduced && matchMedia("(hover: hover)").matches) addEventListener("pointermove", (e) => {
    tx = e.clientX / innerWidth * 2 - 1; ty = e.clientY / innerHeight * 2 - 1; wake();
  }, { passive: true });
  canvas.addEventListener("webglcontextlost", () => { visible = false; flat(); });

  step = document.querySelector(".step.on")?.id || "welcome";
  visible = step !== "faq";
  root.classList.add("three");
  if (reduced) { pose = from = to = POSES[step] || POSES.welcome; open = 1; }
  size();
  addEventListener("resize", size);
  if (!reduced && step === "welcome") { to = POSES.welcome; t0 = performance.now(); dur = 3000; intro = true; wake(); }
  else if (!reduced) move(step, 1300);
};

// no WebGL or no library: the same app in a plain frame, no camera
const flat = () => {
  root.classList.remove("three"); root.classList.add("flat");
  const fit = () => {
    const wide = isWide(), w = innerWidth * (wide ? .56 : .92);
    const k = Math.min(w / scr.offsetWidth, innerHeight * (wide ? .8 : .34) / scr.offsetHeight);
    const x = innerWidth * (wide ? .685 : .5) - scr.offsetWidth * k / 2, y = wide ? (innerHeight - scr.offsetHeight * k) / 2 + 20 : 60;
    scr.style.transform = `translate(${x}px, ${y}px) scale(${k})`; scr.style.opacity = 1;
  };
  fit(); addEventListener("resize", fit);
};
run().catch((e) => { console.warn("laptop:", e); flat(); });
