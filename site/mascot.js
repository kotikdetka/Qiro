// The Qiro mascot on the first step: a soft, fabric-white message bubble
// with two eyes, built in code with three.js (no model file). It floats,
// blinks, looks after the pointer and spins round when clicked. If WebGL or
// the library is not there, mascot.webp stays. That picture is this model's own
// first frame, so the 3D one takes its place without a visible swap: after a
// change to the model, lights or camera, save the first frame there again.
const box = document.getElementById("mascot");
const step = box && box.closest(".step");
const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;

const fabric = (THREE) => {
  // fine knit: grain noise plus soft diagonal threads, used as a bump map
  const N = 256, cv = document.createElement("canvas");
  cv.width = cv.height = N;
  const g = cv.getContext("2d"), img = g.createImageData(N, N);
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
    const v = 128 + (Math.random() - .5) * 70 + Math.sin((x + y) * .9) * 18 + Math.sin((x - y) * .9) * 18;
    const i = (y * N + x) * 4;
    img.data[i] = img.data[i + 1] = img.data[i + 2] = v; img.data[i + 3] = 255;
  }
  g.putImageData(img, 0, 0);
  const t = new THREE.CanvasTexture(cv);
  t.wrapS = t.wrapT = THREE.RepeatWrapping;
  t.repeat.set(3, 3);
  return t;
};

const bubbleGeometry = (THREE) => {
  const geo = new THREE.SphereGeometry(1, 160, 120);
  const p = geo.attributes.position, v = new THREE.Vector3();
  const tail = new THREE.Vector3(-.62, -.78, .12).normalize();
  for (let i = 0; i < p.count; i++) {
    v.fromBufferAttribute(p, i);
    const n = v.clone();
    // a rounded square from the front, a pillow from the side
    const r = Math.hypot(n.x, n.y), k = r > 1e-6 ? r / Math.pow(Math.abs(n.x) ** 3.2 + Math.abs(n.y) ** 3.2, 1 / 3.2) : 1;
    const q = 1 + (k - 1) * r * r; // eased in from the centre, so there is no crease
    v.set(n.x * q * 1.2, n.y * q * .92, n.z * .74);
    // the tail: a soft lobe pulled out at the bottom left
    const w = Math.pow(Math.max(0, n.dot(tail)), 10);
    v.addScaledVector(tail, w * .42);
    p.setXYZ(i, v.x, v.y, v.z);
    geo.attributes.uv.setXY(i, v.x * .4, v.y * .4); // cloth laid flat from the front: no pinch at the poles
  }
  geo.computeVertexNormals();
  return geo;
};

const run = async () => {
  const THREE = await import("https://cdn.jsdelivr.net/npm/three@0.170.0/build/three.module.min.js");
  const renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
  renderer.setPixelRatio(Math.min(devicePixelRatio || 1, 2));
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.05;
  box.append(renderer.domElement);

  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(30, 1, .1, 50);
  camera.position.set(0, 0, 7.2);

  scene.add(new THREE.HemisphereLight(0xffffff, 0x1a1a1a, 1.4));
  const key = new THREE.DirectionalLight(0xffffff, 2.6); key.position.set(-2.5, 3, 4); scene.add(key);
  const rim = new THREE.DirectionalLight(0xffffff, 2.2); rim.position.set(3, 1.5, -3); scene.add(rim);
  const fill = new THREE.DirectionalLight(0xffffff, .5); fill.position.set(3, -1, 3); scene.add(fill);

  const tex = fabric(THREE);
  const body = new THREE.Mesh(bubbleGeometry(THREE), new THREE.MeshPhysicalMaterial({
    color: 0xf2f2f2, roughness: .92, sheen: 1, sheenRoughness: .45, sheenColor: new THREE.Color(0xffffff),
    bumpMap: tex, bumpScale: 1.4, roughnessMap: tex,
  }));
  const mascot = new THREE.Group();
  mascot.add(body);

  // eyes sit on the surface where a ray from the front meets it
  const ray = new THREE.Raycaster(), eyes = new THREE.Group();
  const eyeGeo = new THREE.CapsuleGeometry(.1, .2, 8, 24);
  const eyeMat = new THREE.MeshStandardMaterial({ color: 0x0c0c0c, roughness: .22 });
  for (const x of [-.3, .3]) {
    ray.set(new THREE.Vector3(x, .1, 5), new THREE.Vector3(0, 0, -1));
    const hit = ray.intersectObject(body)[0];
    if (!hit) continue;
    const n = hit.face.normal.clone();
    const eye = new THREE.Mesh(eyeGeo, eyeMat);
    eye.position.copy(hit.point).addScaledVector(n, -.03);
    eye.lookAt(hit.point.clone().add(n));
    eye.scale.set(1, 1, .6); // upright, pressed into the cloth
    eyes.add(eye);
  }
  mascot.add(eyes);
  mascot.rotation.set(.05, -.25, 0);
  scene.add(mascot);

  const size = () => {
    // layout size: the step comes on scaled, and a measured box would keep that
    const w = renderer.domElement.offsetWidth, h = renderer.domElement.offsetHeight;
    if (!w) return;
    renderer.setSize(w, h, false);
    camera.aspect = w / h; camera.updateProjectionMatrix();
    renderer.render(scene, camera); // a resize clears the canvas: without this it blinks empty
  };
  new ResizeObserver(size).observe(renderer.domElement);
  size();

  // pointer, blink and spin
  let px = 0, py = 0, tx = 0, ty = 0, hover = 0, hoverT = 0;
  addEventListener("pointermove", (e) => { tx = (e.clientX / innerWidth - .5) * 2; ty = (e.clientY / innerHeight - .5) * 2; }, { passive: true });
  box.addEventListener("pointerenter", () => { hoverT = 1; });
  box.addEventListener("pointerleave", () => { hoverT = 0; });
  let spin0 = -1e9, blink0 = 0, nextBlink = 1800;
  box.addEventListener("click", () => { spin0 = performance.now() - t0; blink0 = spin0 + 500; });

  const easeOutBack = (x) => { const c = 1.6; return 1 + (c + 1) * Math.pow(x - 1, 3) + c * Math.pow(x - 1, 2); };
  const frame = (t) => {
    px += (tx - px) * .06; py += (ty - py) * .06; hover += (hoverT - hover) * .1;
    const s = Math.min(1, (t - spin0) / 1200), spin = s < 1 ? easeOutBack(s) * Math.PI * 2 : 0;
    mascot.rotation.y = -.25 + px * .5 + spin;
    mascot.rotation.x = .05 + py * .28;
    mascot.rotation.z = Math.sin(t * .0007) * .04;
    mascot.position.y = Math.sin(t * .0011) * .07 + (s < 1 ? Math.sin(s * Math.PI) * .35 : 0);
    const squash = s < 1 ? 1 - Math.sin(s * Math.PI * 3) * .05 * (1 - s) : 1;
    mascot.scale.set((1 + hover * .04) / squash, (1 + hover * .04) * squash, 1 + hover * .04);
    eyes.position.set(px * .05, -py * .04, 0);
    // a blink lasts 180 ms; sometimes twice
    if (t > nextBlink) { blink0 = t; nextBlink = t + 2400 + Math.random() * 3200 + (Math.random() < .25 ? -2200 : 0); }
    const b = (t - blink0) / 180, open = b >= 0 && b < 1 ? Math.abs(b - .5) * 2 : 1;
    eyes.children.forEach((e) => { e.scale.y = Math.max(.12, open); });
    renderer.render(scene, camera);
  };

  let raf = 0, t0 = 0; // time runs from the first frame, the pose in mascot.webp
  const loop = (t) => { t0 ||= t; frame(t - t0); raf = requestAnimationFrame(loop); };
  const sync = () => {
    cancelAnimationFrame(raf);
    const on = step.classList.contains("on") || step.classList.contains("leaving");
    if (!on || document.hidden) return;
    if (reduced) frame(0); else raf = requestAnimationFrame(loop);
  };
  new MutationObserver(sync).observe(step, { attributes: true, attributeFilter: ["class"] });
  document.addEventListener("visibilitychange", sync);
  frame(0);
  box.classList.add("live");
  sync();
};

if (box && step) run().catch(() => { /* the picture stays */ });
