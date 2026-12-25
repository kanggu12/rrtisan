// Lines, dots and circles of a fixed width in pixels. Each carries the moment at which it appears and the one at
// which it goes; the graphics card compares them with the moment that is shown, so that a time bar can jump
// anywhere without a single buffer being written again.
import * as THREE from "three";

// What every mark shares, set once per picture.
export const shared = {
  size: { value: new THREE.Vector2(1, 1) },
  dpr: { value: 1 },
  // The moment that is shown.
  now: { value: 1e9 },
  // Seconds on maps with motion, and how fast things fade with the distance in time; 0 for no fading.
  clock: { value: 0 },
  fade: { value: 0 },
  // The box of the map; boxed lines end at it.
  low: { value: new THREE.Vector3(-1e30, -1e30, -1e30) },
  high: { value: new THREE.Vector3(1e30, 1e30, 1e30) },
};

// The moment from which marks of a passing kind are kept; the others stay from the beginning.
export const since = { value: -1 };

const LINE_V = /* glsl */ `
attribute vec4 a, b;
attribute vec3 life;
uniform vec2 size;
uniform float dpr, now, since, width, cap, lift, clock, fade, fresh;
varying float along, across, len, glow, when;
varying vec3 place;
void main() {
  if (life.x > now || life.y <= now || life.x <= since) { gl_Position = vec4(2., 2., 2., 1.); return; }
  mat4 m = projectionMatrix * modelViewMatrix;
  vec4 p = m * vec4(a.xyz, 1.), q = m * vec4(b.xyz, 1.);
  // A line that runs behind the eye is cut in front of it.
  float near = 1e-4;
  if (p.w < near && q.w < near) { gl_Position = vec4(2., 2., 2., 1.); return; }
  if (p.w < near) p = mix(p, q, (near - p.w) / (q.w - p.w));
  if (q.w < near) q = mix(q, p, (near - q.w) / (p.w - q.w));
  vec2 half_ = size * .5;
  vec2 s = p.xy / p.w * half_, e = q.xy / q.w * half_;
  vec2 d = e - s;
  len = length(d);
  d = len > 1e-3 ? d / len : vec2(1., 0.);
  float w = width * dpr * .5 + 1.;
  float over = position.x * 2. - 1.;
  vec2 at = mix(s, e, position.x) + d * over * w * cap + vec2(-d.y, d.x) * position.y * w;
  along = position.x * len + over * w * cap;
  across = position.y * w;
  vec4 c = position.x < .5 ? p : q;
  gl_Position = vec4(at / half_ * c.w, c.z - lift * c.w, c.w);
  glow = fresh > 0. ? clamp(1. - (now - life.x) / fresh, 0., 1.) : 0.;
  when = mix(a.w, b.w, position.x);
  place = (modelMatrix * vec4(mix(a.xyz, b.xyz, position.x), 1.)).xyz;
}`;

const LINE_F = /* glsl */ `
precision highp float;
uniform vec3 color, bright;
uniform float dpr, width, alpha, clock, fade, dash, passed, least, boxed;
uniform vec3 low, high;
varying float along, across, len, glow, when;
varying vec3 place;
void main() {
  if (boxed > 0. && (any(lessThan(place, low)) || any(greaterThan(place, high)))) discard;
  float d = length(vec2(along - clamp(along, 0., len), across));
  float w = width * dpr * .5;
  float o = alpha * clamp(w + .5 - d, 0., 1.);
  if (dash > 0. && fract(along / (dash * dpr)) > .55) discard;
  if (fade > 0.) o *= mix(least, 1., exp(-abs(when - clock) / fade));
  // The part of the way that lies behind the vehicle.
  if (passed > 0. && when < clock) o *= 1. - passed;
  o = mix(o, min(1., o * 2.4), glow);
  if (o < .004) discard;
  gl_FragColor = vec4(mix(color, bright, glow), o);
  #include <colorspace_fragment>
}`;

// The corners of a line: which end, and which side. three.js draws nothing without a position.
const quad = new Float32Array([0, -1, 0, 1, -1, 0, 1, 1, 0, 0, -1, 0, 1, 1, 0, 0, 1, 0]);

export type Look = { color: string; bright?: string; width: number; alpha?: number; cap?: boolean; dash?: number; fresh?: number; lift?: number; depth?: boolean; passed?: number; least?: number; boxed?: boolean; behind?: boolean; passing?: boolean };

export class Lines extends THREE.Mesh<THREE.InstancedBufferGeometry, THREE.ShaderMaterial> {
  constructor(look: Look) {
    const g = new THREE.InstancedBufferGeometry();
    g.setAttribute("position", new THREE.BufferAttribute(quad, 3));
    g.instanceCount = 0;
    const m = new THREE.ShaderMaterial({
      vertexShader: LINE_V,
      fragmentShader: LINE_F,
      transparent: true,
      depthWrite: false,
      depthTest: look.depth ?? true,
      depthFunc: look.behind ? THREE.GreaterDepth : THREE.LessEqualDepth,
      // Two-dimensional marks have no back.
      side: THREE.DoubleSide,
      uniforms: {
        ...shared,
        since: look.passing ? since : { value: -1 },
        color: { value: new THREE.Color(look.color) },
        bright: { value: new THREE.Color(look.bright ?? look.color) },
        width: { value: look.width },
        alpha: { value: look.alpha ?? 1 },
        cap: { value: look.cap === false ? 0 : 1 },
        dash: { value: look.dash ?? 0 },
        fresh: { value: look.fresh ?? 0 },
        lift: { value: look.lift ?? 0 },
        passed: { value: look.passed ?? 0 },
        // What stays of a line far from the time that is shown.
        least: { value: look.least ?? 0.22 },
        boxed: { value: look.boxed ? 1 : 0 },
      },
    });
    super(g, m);
    this.frustumCulled = false;
  }

  // ends: x, y, z, t of both ends per line; life: birth, end and a spare number per line.
  fill(ends: Float32Array, life?: Float32Array) {
    const g = this.geometry;
    const n = ends.length / 8;
    // Attributes of another length need another buffer, and three.js keeps the old one until it is told.
    g.dispose();
    const pair = new THREE.InstancedInterleavedBuffer(ends, 8);
    g.setAttribute("a", new THREE.InterleavedBufferAttribute(pair, 4, 0));
    g.setAttribute("b", new THREE.InterleavedBufferAttribute(pair, 4, 4));
    if (!life) {
      life = new Float32Array(n * 3);
      for (let i = 0; i < n; i++) life[i * 3 + 1] = 2e9;
    }
    g.setAttribute("life", new THREE.InstancedBufferAttribute(life, 3));
    g.instanceCount = n;
    this.visible = n > 0;
  }

  // A chain of points as lines.
  chain(p: ArrayLike<number>[]) {
    this.chains([p]);
  }

  chains(list: ArrayLike<number>[][]) {
    const n = list.reduce((s, p) => s + Math.max(0, p.length - 1), 0);
    const e = new Float32Array(n * 8);
    let k = 0;
    for (const p of list)
      for (let i = 1; i < p.length; i++)
        for (const q of [p[i - 1]!, p[i]!]) {
          e.set([q[0]!, q[1]!, q[2] ?? 0, q[3] ?? 0], k);
          k += 4;
        }
    this.fill(e);
  }

  set(k: "color" | "bright", v: string): void;
  set(k: "width" | "alpha" | "fresh" | "passed" | "boxed", v: number): void;
  set(k: string, v: string | number) {
    const u = this.material.uniforms[k]!;
    if (typeof v === "string") u.value.set(v);
    else u.value = v;
  }
}

const DOT_V = /* glsl */ `
attribute vec4 a;
// Birth, radius on the map (0 for a dot of a fixed size), and a shade from 0 to 1.
attribute vec3 life;
uniform vec2 size;
uniform float dpr, now, since, radius, lift, fresh, line;
varying vec2 at;
varying float r, glow, shade;
void main() {
  if (life.x > now || life.x <= since) { gl_Position = vec4(2., 2., 2., 1.); return; }
  vec4 v = modelViewMatrix * vec4(a.xyz, 1.);
  vec4 c = projectionMatrix * v;
  if (c.w < 1e-4) { gl_Position = vec4(2., 2., 2., 1.); return; }
  // The radius in pixels as the picture shows it at this depth.
  float k = projectionMatrix[1][1] / c.w * size.y * .5;
  r = life.y > 0. ? life.y * k : radius * dpr;
  float w = r + line * dpr + 1.;
  at = position.xy * w;
  gl_Position = vec4(c.xy + at / (size * .5) * c.w, c.z - lift * c.w, c.w);
  glow = fresh > 0. ? clamp(1. - (now - life.x) / fresh, 0., 1.) : 0.;
  shade = life.z;
}`;

const DOT_F = /* glsl */ `
precision highp float;
uniform vec3 color, bright;
uniform float dpr, alpha, line;
varying vec2 at;
varying float r, glow, shade;
void main() {
  float d = length(at);
  float o = line > 0. ? clamp(line * dpr * .5 + .5 - abs(d - r), 0., 1.) : clamp(r + .5 - d, 0., 1.);
  o *= mix(alpha, min(1., alpha * 2.4), glow);
  if (o < .004) discard;
  gl_FragColor = vec4(mix(color, bright, max(glow, shade)), o);
  #include <colorspace_fragment>
}`;

const square = new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, -1, 0, 1, 1, 0, -1, 1, 0]);

// Dots, and with a line circles: around a point as it is seen, which is the outline of a ball.
export class Dots extends THREE.Mesh<THREE.InstancedBufferGeometry, THREE.ShaderMaterial> {
  constructor(look: { color: string; bright?: string; radius?: number; alpha?: number; line?: number; fresh?: number; lift?: number; depth?: boolean; passing?: boolean }) {
    const g = new THREE.InstancedBufferGeometry();
    g.setAttribute("position", new THREE.BufferAttribute(square, 3));
    g.instanceCount = 0;
    super(
      g,
      new THREE.ShaderMaterial({
        vertexShader: DOT_V,
        fragmentShader: DOT_F,
        transparent: true,
        depthWrite: false,
        depthTest: look.depth ?? true,
        side: THREE.DoubleSide,
        uniforms: {
          ...shared,
          since: look.passing ? since : { value: -1 },
          color: { value: new THREE.Color(look.color) },
          bright: { value: new THREE.Color(look.bright ?? look.color) },
          radius: { value: look.radius ?? 0 },
          alpha: { value: look.alpha ?? 1 },
          line: { value: look.line ?? 0 },
          fresh: { value: look.fresh ?? 0 },
          lift: { value: look.lift ?? 0 },
        },
      }),
    );
    this.frustumCulled = false;
  }

  // at: x, y, z, t per dot; life: birth, radius and shade per dot.
  fill(at: Float32Array, life?: Float32Array) {
    const g = this.geometry;
    g.dispose();
    const n = at.length / 4;
    g.setAttribute("a", new THREE.InstancedBufferAttribute(at, 4));
    g.setAttribute("life", new THREE.InstancedBufferAttribute(life ?? new Float32Array(n * 3), 3));
    g.instanceCount = n;
    this.visible = n > 0;
  }

  set(k: "color" | "bright", v: string): void;
  set(k: "alpha" | "fresh", v: number): void;
  set(k: string, v: string | number) {
    const u = this.material.uniforms[k]!;
    if (typeof v === "string") u.value.set(v);
    else u.value = v;
  }
}
