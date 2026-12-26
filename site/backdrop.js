// The wall behind the stage: a deep colour covered with small message bubbles.
// Slow swells pass through them; near the pointer they grow and open their
// eyes. Each step has its own colour, and on a step change the new colour
// spreads from the centre as a ripple. Without WebGL2 the page keeps the
// plain colour, which fades from step to step in CSS.
(() => {
  // one colour per step; white text on each has a contrast of at least 7:1
  const COLORS = {
    welcome: "#0a3fb5", ghost: "#3a3466", deleted: "#8a1f2b", inline: "#075763", commands: "#0c5434",
    streamer: "#741660", tools: "#6f3d05", install: "#0a3fb5", early: "#4a2c82", faq: "#1d1f26",
  };
  const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const cv = document.getElementById("backdrop"), theme = document.querySelector('meta[name="theme-color"]');
  const rgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);
  const RIPPLE = 1100; // ms

  let from = rgb(COLORS.welcome), to = from, t0 = -1e9, start = () => {};
  document.addEventListener("qiro:step", (e) => {
    const c = COLORS[e.detail.id] || COLORS.welcome, first = t0 < 0;
    document.body.style.backgroundColor = c;
    theme.content = c;
    from = to; to = rgb(c);
    if (first) from = to; // the page opened on this step: no ripple
    t0 = performance.now();
    start();
  });

  const gl = cv.getContext("webgl2", { antialias: false, alpha: false, powerPreference: "low-power" });
  if (!gl) { cv.remove(); return; }

  const VS = `#version 300 es
void main() { vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2)); gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0); }`;
  // all lengths are CSS pixels from the centre of the screen, y up
  const FS = `#version 300 es
precision highp float;
uniform vec2 uRes, uMouse; uniform float uDpr, uTime, uRipple; uniform vec3 uFrom, uTo;
out vec4 outColor;
float h21(vec2 p) { p = fract(p * vec2(233.34, 851.73)); p += dot(p, p + 23.45); return fract(p.x * p.y); }
float vnoise(vec2 p) { vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
  return mix(mix(h21(i), h21(i + vec2(1, 0)), f.x), mix(h21(i + vec2(0, 1)), h21(i + 1.0), f.x), f.y); }
// a rounded box with a small corner at the bottom left, like a received message
float bubble(vec2 p, vec2 b) {
  float r = p.x < 0.0 && p.y < 0.0 ? b.y * 0.2 : b.y * 0.86;
  vec2 q = abs(p) - b + r;
  return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}
void main() {
  vec2 uv = (gl_FragCoord.xy - 0.5 * uRes) / uDpr, half_ = 0.5 * uRes / uDpr;
  const float CELL = 52.0;
  float row = floor(uv.y / CELL), shift = mod(row, 2.0) * 0.5;
  vec2 id = vec2(floor(uv.x / CELL + shift), row);
  vec2 c = (id + 0.5 - vec2(shift, 0.0)) * CELL, p = uv - c;

  float edge = length(uv) - uRipple, ring = exp(-pow((length(c) - uRipple) / 90.0, 2.0));
  vec3 col = mix(uTo, uFrom, smoothstep(-60.0, 60.0, edge));

  float swell = vnoise(c * 0.0045 + vec2(uTime * 0.09, -uTime * 0.05));
  float near = exp(-dot(c - uMouse, c - uMouse) / 16000.0);
  float quiet = smoothstep(0.45, 1.15, length(c / vec2(min(half_.x, 620.0), half_.y))); // calm behind the text
  float size = clamp(0.25 + 0.6 * swell + 0.35 * near + 0.45 * ring, 0.0, 1.0);
  float light = (0.03 + 0.2 * swell * swell) * quiet + 0.16 * near * mix(0.35, 1.0, quiet) + 0.22 * ring;
  float body = smoothstep(0.7, -0.7, bubble(p, vec2(21.0, 16.0) * size));
  col = mix(col, vec3(1.0), light * body);

  // eyes: open near the pointer and look at it, blink now and then
  float open_ = smoothstep(0.35, 0.75, near) * mix(0.0, 1.0, quiet);
  float blink = smoothstep(0.0, 0.03, abs(fract(uTime * 0.23 + h21(id)) - 0.5));
  vec2 look = (uMouse - c) / (length(uMouse - c) + 40.0) * 3.0;
  vec2 e = p - look - vec2(0.0, 1.5); e.x = abs(e.x) - 5.0; e.y = max(abs(e.y) - 2.5 * blink, 0.0);
  col = mix(col, uTo * 0.3, open_ * body * smoothstep(0.6, -0.6, length(e) - 1.8));

  col *= 1.0 - 0.28 * smoothstep(0.5, 1.3, length(uv / half_));
  outColor = vec4(col, 1.0);
}`;

  const sh = (type, src) => { const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s); return s; };
  const prog = gl.createProgram();
  gl.attachShader(prog, sh(gl.VERTEX_SHADER, VS)); gl.attachShader(prog, sh(gl.FRAGMENT_SHADER, FS)); gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) { cv.remove(); return; }
  gl.useProgram(prog);
  gl.bindVertexArray(gl.createVertexArray());
  const U = {};
  for (const k of ["uRes", "uMouse", "uDpr", "uTime", "uRipple", "uFrom", "uTo"]) U[k] = gl.getUniformLocation(prog, k);
  cv.addEventListener("webglcontextlost", () => cv.remove());

  let mx = 0, my = 1e4, tx = 0, ty = 1e4; // far away until the pointer moves
  addEventListener("pointermove", (e) => {
    tx = e.clientX - innerWidth / 2; ty = innerHeight / 2 - e.clientY;
    if (my > 5e3) { mx = tx; my = ty; }
  }, { passive: true });

  let dpr = 1;
  const resize = () => {
    dpr = Math.min(devicePixelRatio || 1, 1.5);
    cv.width = Math.round(innerWidth * dpr); cv.height = Math.round(innerHeight * dpr);
    gl.viewport(0, 0, cv.width, cv.height);
  };
  const draw = (t) => {
    mx += (tx - mx) * .09; my += (ty - my) * .09;
    const k = reduced ? 1 : Math.min(1, Math.max(0, (t - t0) / RIPPLE));
    const far = Math.hypot(innerWidth, innerHeight) / 2 + 300;
    gl.uniform2f(U.uRes, cv.width, cv.height);
    gl.uniform2f(U.uMouse, mx, my);
    gl.uniform1f(U.uDpr, dpr);
    gl.uniform1f(U.uTime, reduced ? 0 : t / 1000);
    gl.uniform1f(U.uRipple, from === to ? 1e5 : -80 + (far + 80) * (1 - (1 - k) ** 2));
    gl.uniform3fv(U.uFrom, from); gl.uniform3fv(U.uTo, to);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  };
  let frame = 0;
  const loop = (t) => { draw(t); frame = requestAnimationFrame(loop); };
  start = () => { cancelAnimationFrame(frame); if (document.hidden) return; if (reduced) draw(0); else frame = requestAnimationFrame(loop); };
  addEventListener("resize", () => { resize(); start(); });
  document.addEventListener("visibilitychange", start);
  resize(); start();
})();
