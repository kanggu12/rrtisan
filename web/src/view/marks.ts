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
  // The height at which bodies are cut off. Of what is above it only a trace of the edges stays.
  cut: { value: Infinity },
};

// The moment from which marks of a passing kind are kept; the others stay from the beginning.
export const since = { value: -1 };

const LINE_V = /* glsl */ `
attribute vec4 a, b;
attribute vec3 life;
uniform vec2 size;
uniform float dpr, now, since, width, cap, lift, clock, fade, fresh;
varying float along, across, len, glow, when, face;
varying vec3 place;
void main() {
  face = life.z;
  if (life.x > now || life.y <= now || life.x <= since) { gl_Position = vec4(2., 2., 2., 1.); return; }
  mat4 m = projectionMatrix * modelViewMatrix;
  vec4 p = m * vec4(a.xyz, 1.), q = m * vec4(b.xyz, 1.);
  // A line that runs behind the eye is cut in front of it.
  // The near plane of an eye. Closer to the eye a point would lie millions of pixels away, and the numbers would be too
  // coarse for a line of a few.
  float near = projectionMatrix[2][3] < 0. ? projectionMatrix[3][2] / (projectionMatrix[2][2] - 1.) : 1e-4;
  if (p.w < near && q.w < near) { gl_Position = vec4(2., 2., 2., 1.); return; }
  // Where a line is cut its time and its place are those of the cut.
  vec2 ends = vec2(0., 1.);
  if (p.w < near) { ends.x = (near - p.w) / (q.w - p.w); p = mix(p, q, ends.x); }
  if (q.w < near) { ends.y = 1. - (near - q.w) / (p.w - q.w); q = mix(p, q, ends.y); }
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
  float at_ = mix(ends.x, ends.y, position.x);
  when = mix(a.w, b.w, at_);
  place = (modelMatrix * vec4(mix(a.xyz, b.xyz, at_), 1.)).xyz;
}`;

const LINE_F = /* glsl */ `
precision highp float;
uniform vec3 color, bright;
uniform float dpr, width, alpha, clock, fade, dash, passed, least, boxed, relief, cut, whole;
uniform vec3 low, high;
varying float along, across, len, glow, when, face;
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
  if (relief > whole && place.z > cut) o *= .16;
  if (o < .004) discard;
  // An edge that faces the light shines, and one that lies away from it is nearly gone.
  float shine = mix(1., mix(.3, 1.7, face), relief);
  gl_FragColor = vec4(mix(color, bright, max(glow, relief * face * .5)), min(1., o * shine));
  #include <colorspace_fragment>
}`;

// The corners of a line: which end, and which side. three.js draws nothing without a position.
const quad = new Float32Array([0, -1, 0, 1, -1, 0, 1, 1, 0, 0, -1, 0, 1, 1, 0, 0, 1, 0]);

export type Look = {
  color: string;
  bright?: string;
  width: number;
  alpha?: number;
  cap?: boolean;
  dash?: number;
  fresh?: number;
  lift?: number;
  depth?: boolean;
  passed?: number;
  least?: number;
  boxed?: boolean;
  relief?: boolean;
  behind?: boolean;
  passing?: boolean;
};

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
        // Whether the third number of each line says how much of the light it gets.
        relief: { value: look.relief ? 1 : 0 },
        // Whether an edge stays as it is above the cut.
        whole: { value: 0 },
      },
    });
    super(g, m);
    this.frustumCulled = false;
  }

  // ends: x, y, z, t of both ends per line; life: birth, end and, for a line with relief, its share of the light.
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
  set(k: "width" | "alpha" | "fresh" | "passed" | "boxed" | "whole", v: number): void;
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
uniform float dpr, now, since, radius, lift, fresh, line, level;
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
  // A circle that lies level at the height of its point, measured in units of the map.
  if (level > .5 && life.y > 0.) {
    r = life.y;
    at = position.xy * (r + (line * dpr + 1.) / k * 3.);
    gl_Position = projectionMatrix * modelViewMatrix * vec4(a.xy + at, a.z, 1.);
    gl_Position.z -= lift * gl_Position.w;
  }
  glow = fresh > 0. ? clamp(1. - (now - life.x) / fresh, 0., 1.) : 0.;
  shade = life.z;
}`;

const DOT_F = /* glsl */ `
precision highp float;
uniform vec3 color, bright;
uniform float dpr, alpha, line, wash, level;
varying vec2 at;
varying float r, glow, shade;
void main() {
  // Pixels off the circle; a level one is seen from the side, so a pixel is as much of the map as it covers there.
  float d = length(at) - r;
  if (level > .5) d /= max(length(vec2(dFdx(d), dFdy(d))), 1e-9);
  float o = line > 0. ? clamp(line * dpr * .5 + .5 - abs(d), 0., 1.) : clamp(.5 - d, 0., 1.);
  o *= mix(alpha, min(1., alpha * 2.4), glow);
  o = max(o, wash * clamp(.5 - d, 0., 1.));
  if (o < .004) discard;
  gl_FragColor = vec4(mix(color, bright, max(glow, shade)), o);
  #include <colorspace_fragment>
}`;

const square = new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, -1, 0, 1, 1, 0, -1, 1, 0]);

// Dots, and with a line circles: around a point as it is seen, which is the outline of a ball.
export class Dots extends THREE.Mesh<THREE.InstancedBufferGeometry, THREE.ShaderMaterial> {
  constructor(look: {
    color: string;
    bright?: string;
    radius?: number;
    alpha?: number;
    line?: number;
    fresh?: number;
    lift?: number;
    depth?: boolean;
    passing?: boolean;
    wash?: number;
    level?: boolean;
  }) {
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
          // How much of the inside of a circle is filled.
          wash: { value: look.wash ?? 0 },
          // 1 for circles that lie level instead of facing the eye.
          level: { value: look.level ? 1 : 0 },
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

// ---- the path

// A chain of points as one beam of light: a bright core, a glow that fades to both sides, and the room that the vehicle
// takes along it. Every pixel belongs to the part of the chain that is nearest to it, so nothing is painted twice
// where two parts meet.
const BEAM_V = /* glsl */ `
attribute vec4 o, a, b, p;
attribute vec2 arc;
uniform vec2 size;
uniform float dpr, core, halo, reach, margin, lift;
flat varying vec2 s0, s1, s2, s3;
flat varying vec3 has;
varying float when, share, room, more;
vec2 screen(vec4 c) { return (c.xy / c.w * .5 + .5) * size; }
void main() {
  mat4 m = projectionMatrix * modelViewMatrix;
  vec4 c0 = m * vec4(o.xyz, 1.), c1 = m * vec4(a.xyz, 1.), c2 = m * vec4(b.xyz, 1.), c3 = m * vec4(p.xyz, 1.);
  // The near plane of an eye. Closer to the eye a point would lie millions of pixels away, and the numbers would be too
  // coarse for a line of a few.
  float near = projectionMatrix[2][3] < 0. ? projectionMatrix[3][2] / (projectionMatrix[2][2] - 1.) : 1e-4;
  if (c1.w < near && c2.w < near) { gl_Position = vec4(2., 2., 2., 1.); return; }
  // Neighbors count only where they are seen as well.
  has = vec3(step(near, c0.w) * step(near, c1.w) * step(1e-12, dot(o.xyz - a.xyz, o.xyz - a.xyz)), step(near, c3.w) * step(near, c2.w) * step(1e-12, dot(p.xyz - b.xyz, p.xyz - b.xyz)), 1.);
  // Where the path is cut its time and its share of the length are those of the cut.
  vec2 ends = vec2(0., 1.);
  if (c1.w < near) { ends.x = (near - c1.w) / (c2.w - c1.w); c1 = mix(c1, c2, ends.x); }
  if (c2.w < near) { ends.y = 1. - (near - c2.w) / (c1.w - c2.w); c2 = mix(c1, c2, ends.y); }
  s0 = has.x > 0. ? screen(c0) : vec2(0.); s1 = screen(c1); s2 = screen(c2); s3 = has.y > 0. ? screen(c3) : vec2(0.);
  vec2 d = s2 - s1;
  float len = length(d);
  d = len > 1e-3 ? d / len : vec2(1., 0.);
  vec4 c = position.x < .5 ? c1 : c2;
  // The radius of the vehicle in pixels at this depth.
  float k = projectionMatrix[1][1] / c.w * size.y * .5;
  room = reach * k;
  more = (reach + margin) * k;
  float w = max(max(core * dpr * .5 + halo * dpr, more) + 2., 2.);
  float over = position.x * 2. - 1.;
  vec2 at = mix(s1, s2, position.x) + d * over * w + vec2(-d.y, d.x) * position.y * w;
  gl_Position = vec4((at / size * 2. - 1.) * c.w, c.z - lift * c.w, c.w);
  when = mix(a.w, b.w, mix(ends.x, ends.y, position.x));
  share = mix(arc.x, arc.y, mix(ends.x, ends.y, clamp((position.x * len + over * w) / max(len, 1e-3), 0., 1.)));
}`;

const BEAM_F = /* glsl */ `
precision highp float;
uniform vec3 color, bright, dark;
uniform float dpr, core, halo, glowing, spark, edge, alpha, reach, clock, fade, passed, least, head, plain;
flat varying vec2 s0, s1, s2, s3;
flat varying vec3 has;
varying float when, share, room, more;
float away(vec2 q, vec2 a, vec2 b) {
  vec2 d = b - a, r = q - a;
  return length(r - d * clamp(dot(r, d) / max(dot(d, d), 1e-6), 0., 1.));
}
// One layer over what is there already.
void over(inout vec4 c, vec3 k, float a) {
  float o = a + c.a * (1. - a);
  c = vec4(o > 0. ? (k * a + c.rgb * c.a * (1. - a)) / o : k, o);
}
void main() {
  vec2 q = gl_FragCoord.xy;
  float d = away(q, s1, s2);
  if (has.x > 0. && away(q, s0, s1) <= d + 2e-3) discard;
  if (has.y > 0. && away(q, s2, s3) < d - 2e-3) discard;
  if (share > head) discard;
  float w = core * dpr * .5;
  float o = 1.;
  if (fade > 0.) o *= mix(least, 1., exp(-abs(when - clock) / fade));
  if (passed > 0. && when < clock) o *= 1. - passed;
  float line = clamp(w + .5 - d, 0., 1.);
  vec4 c = vec4(color, 0.);
  if (plain < .5) {
    // The room of the vehicle, and beyond it that of its margin.
    if (more > w + 1.5) {
      // Seen from far it is too narrow for an outline: that would make three lines of one.
      float wide = smoothstep(5., 12., more / dpr);
      over(c, color, .12 * wide * clamp(more + .5 - d, 0., 1.));
      over(c, color, .1 * wide * clamp(room + .5 - d, 0., 1.));
      over(c, color, .55 * wide * clamp(dpr * .5 + .5 - abs(d - more), 0., 1.));
    }
    float r = max(d - w, 0.) / (halo * dpr);
    over(c, color, glowing * exp(-r * r * 4.) * (1. - smoothstep(.8, 1., r)));
    over(c, dark, edge * clamp(w + 1.25 * dpr + .5 - d, 0., 1.));
  }
  over(c, color, line);
  // The head of the light while it runs to the goal.
  float lit = head < 1. ? exp(-(head - share) * 14.) : 0.;
  float in_ = clamp(w * .42 + .5 - d, 0., 1.) * spark;
  over(c, bright, max(in_, line * lit));
  c.a *= alpha * o;
  if (c.a < .004) discard;
  gl_FragColor = c;
  #include <colorspace_fragment>
}`;

export type Shine = {
  width: number;
  halo?: number;
  glow?: number;
  spark?: number;
  edge?: number;
  alpha?: number;
  lift?: number;
  behind?: boolean;
  passed?: number;
  least?: number;
};

export class Beam extends THREE.Mesh<THREE.InstancedBufferGeometry, THREE.ShaderMaterial> {
  constructor(look: Shine) {
    const g = new THREE.InstancedBufferGeometry();
    g.setAttribute("position", new THREE.BufferAttribute(quad, 3));
    g.instanceCount = 0;
    super(
      g,
      new THREE.ShaderMaterial({
        vertexShader: BEAM_V,
        fragmentShader: BEAM_F,
        transparent: true,
        depthWrite: false,
        depthFunc: look.behind ? THREE.GreaterDepth : THREE.LessEqualDepth,
        side: THREE.DoubleSide,
        uniforms: {
          ...shared,
          color: { value: new THREE.Color("#888") },
          bright: { value: new THREE.Color("#fff") },
          dark: { value: new THREE.Color("#000") },
          core: { value: look.width },
          halo: { value: look.halo ?? 0.01 },
          glowing: { value: look.glow ?? 0 },
          spark: { value: look.spark ?? 0 },
          edge: { value: look.edge ?? 0 },
          alpha: { value: look.alpha ?? 1 },
          lift: { value: look.lift ?? 0 },
          passed: { value: look.passed ?? 0 },
          least: { value: look.least ?? 0.8 },
          // Radius and margin of the vehicle in units of the map.
          reach: { value: 0 },
          margin: { value: 0 },
          // How far the light has come, as a share of the length.
          head: { value: 1 },
          plain: { value: look.behind ? 1 : 0 },
        },
      }),
    );
    this.frustumCulled = false;
  }

  chain(p: ArrayLike<number>[]) {
    const g = this.geometry;
    g.dispose();
    const n = Math.max(0, p.length - 1);
    // Point i with one more at both ends, so that each part finds its neighbors; the outer ones repeat the ends.
    const at = new Float32Array((n + 3) * 4);
    const put = (k: number, q: ArrayLike<number>) => at.set([q[0]!, q[1]!, q[2] ?? 0, q[3] ?? 0], k * 4);
    if (n) {
      put(0, p[0]!);
      p.forEach((q, i) => put(i + 1, q));
      put(n + 2, p[n]!);
    }
    const buffer = new THREE.InstancedInterleavedBuffer(at, 4);
    // One buffer read at four places: instances step by one point.
    const four = ["o", "a", "b", "p"] as const;
    four.forEach((k, i) => {
      const own = i ? new THREE.InstancedInterleavedBuffer(at.subarray(i * 4), 4) : buffer;
      g.setAttribute(k, new THREE.InterleavedBufferAttribute(own, 4, 0));
    });
    const arc = new Float32Array(n * 2);
    let sum = 0;
    for (let i = 0; i < n; i++) {
      const [q, r] = [i * 4 + 4, i * 4 + 8];
      arc[i * 2] = sum;
      sum += Math.hypot(at[r]! - at[q]!, at[r + 1]! - at[q + 1]!, at[r + 2]! - at[q + 2]!);
      arc[i * 2 + 1] = sum;
    }
    if (sum > 0) for (let i = 0; i < arc.length; i++) arc[i] = arc[i]! / sum;
    g.setAttribute("arc", new THREE.InstancedBufferAttribute(arc, 2));
    g.instanceCount = n;
    this.visible = n > 0;
  }

  set(k: "color" | "bright" | "dark", v: string): void;
  set(k: "alpha" | "passed" | "reach" | "margin" | "head" | "glowing" | "spark" | "edge", v: number): void;
  set(k: string, v: string | number) {
    const u = this.material.uniforms[k]!;
    if (typeof v === "string") u.value.set(v);
    else u.value = v;
  }
}

// ---- start, goal and bends

const KNOT_V = /* glsl */ `
attribute vec4 a;
// The radius in pixels, and what it is: 0 a bend, 1 the light of the goal.
attribute vec2 kind;
uniform vec2 size;
uniform float dpr, lift;
varying vec2 at;
flat varying vec2 is;
void main() {
  vec4 c = projectionMatrix * modelViewMatrix * vec4(a.xyz, 1.);
  if (c.w < 1e-4 || kind.x <= 0.) { gl_Position = vec4(2., 2., 2., 1.); return; }
  // A light reaches farther than its ball.
  float w = kind.x * dpr * (kind.y > .5 ? 3.4 : 1.) + 2. * dpr;
  at = position.xy * w;
  is = vec2(kind.x * dpr, kind.y);
  gl_Position = vec4(c.xy + at / (size * .5) * c.w, c.z - lift * c.w, c.w);
}`;

const KNOT_F = /* glsl */ `
precision highp float;
uniform vec3 color, bright, dark;
uniform float dpr, glow;
varying vec2 at;
flat varying vec2 is;
void main() {
  float r = is.x, d = length(at);
  float ball = clamp(r + .5 - d, 0., 1.);
  vec4 c;
  if (is.y > .5) {
    // A ball of light: nearly white inside, the color of the path at its rim, and a soft shine around it.
    float far = max(0., d - r) / r;
    float shine = glow * exp(-far * 1.9) * clamp(1. - far / 2.4, 0., 1.);
    c = vec4(mix(bright, color, smoothstep(.25, 1., d / r)), max(ball, shine));
    c.rgb = mix(color, c.rgb, ball);
  } else {
    // A bend is a small ring in the light, open in the middle.
    float hole = clamp(r - 1.5 * dpr + .5 - d, 0., 1.);
    c = vec4(mix(bright, dark, hole), ball);
  }
  if (c.a < .004) discard;
  gl_FragColor = c;
  #include <colorspace_fragment>
}`;

export class Knots extends THREE.Mesh<THREE.InstancedBufferGeometry, THREE.ShaderMaterial> {
  constructor(look: { lift?: number; depth?: boolean }) {
    const g = new THREE.InstancedBufferGeometry();
    g.setAttribute("position", new THREE.BufferAttribute(square, 3));
    g.instanceCount = 0;
    super(
      g,
      new THREE.ShaderMaterial({
        vertexShader: KNOT_V,
        fragmentShader: KNOT_F,
        transparent: true,
        depthWrite: false,
        depthTest: look.depth ?? true,
        side: THREE.DoubleSide,
        uniforms: {
          ...shared,
          color: { value: new THREE.Color("#888") },
          bright: { value: new THREE.Color("#fff") },
          dark: { value: new THREE.Color("#000") },
          // How strong the shine around a light is.
          glow: { value: 0.5 },
          lift: { value: look.lift ?? 0 },
        },
      }),
    );
    this.frustumCulled = false;
  }

  // at: x, y, z, t per knot; kind: its radius in pixels and what it is.
  fill(at: Float32Array, kind: Float32Array) {
    const g = this.geometry;
    g.dispose();
    g.setAttribute("a", new THREE.InstancedBufferAttribute(at, 4));
    g.setAttribute("kind", new THREE.InstancedBufferAttribute(kind, 2));
    g.instanceCount = at.length / 4;
    this.visible = at.length > 0;
  }

  // Another radius for one of them; 0 hides it.
  size(i: number, h: number) {
    const k = this.geometry.getAttribute("kind") as THREE.InstancedBufferAttribute | undefined;
    if (!k || k.getX(i) === h) return;
    k.setX(i, h);
    k.needsUpdate = true;
  }

  set(k: "color" | "bright" | "dark", v: string) {
    this.material.uniforms[k]!.value.set(v);
  }
}

// The start and the goal: a hoop of light that lies level at the height of its point. The one of the start is empty, and
// the goal has the light in it. Behind a body only the hoop is seen, faint, as the path is there.
export class Hoop extends THREE.Mesh<THREE.PlaneGeometry, THREE.ShaderMaterial> {
  constructor(goal: boolean, hidden: boolean) {
    super(
      new THREE.PlaneGeometry(2, 2),
      new THREE.ShaderMaterial({
        vertexShader: /* glsl */ `
varying vec2 at;
void main() {
  at = position.xy;
  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.);
  gl_Position.z -= 6e-5 * gl_Position.w;
}`,
        fragmentShader: /* glsl */ `
precision highp float;
uniform vec3 color, bright, dark;
uniform float goal, hidden, dpr, glow, wave;
varying vec2 at;
void main() {
  // The hoop lies at half of the square; around it is room for its shine.
  float d = length(at) * 2.;
  if (d > 2.) discard;
  float p = fwidth(d);
  float line = clamp(.75 * dpr + .5 - abs(d - 1.) / p, 0., 1.);
  // Inside the ground is calm: neither the tree nor the path runs through it.
  float calm = clamp((1. - d) / p + .5, 0., 1.) * mix(.86, .62, goal);
  float shine = glow * exp(-abs(d - 1.) * 4.2) * (1. - smoothstep(1.5, 2., d)) * mix(.55, .85, goal);
  vec4 c = vec4(mix(dark, color, clamp(shine * 1.2, 0., 1.)), max(calm, shine));
  if (d > 1.) c = vec4(color, shine);
  c = mix(c, vec4(mix(color, bright, .3), 1.), line);
  // A ring that goes out when the light of a new path arrives.
  float ring = wave < 1. ? clamp(.6 * dpr + .5 - abs(d - 1. - wave * .92) / p, 0., 1.) * (1. - wave) * step(1e-4, wave) : 0.;
  c = mix(c, vec4(mix(color, bright, .3), 1.), ring);
  if (hidden > .5) c = vec4(color, line * .5);
  if (c.a < .004) discard;
  gl_FragColor = c;
  #include <colorspace_fragment>
}`,
        transparent: true,
        depthWrite: false,
        depthFunc: hidden ? THREE.GreaterDepth : THREE.LessEqualDepth,
        side: THREE.DoubleSide,
        uniforms: {
          color: { value: new THREE.Color("#888") },
          bright: { value: new THREE.Color("#fff") },
          dark: { value: new THREE.Color("#000") },
          goal: { value: goal ? 1 : 0 },
          hidden: { value: hidden ? 1 : 0 },
          glow: { value: 0.5 },
          wave: { value: 1 },
          dpr: shared.dpr,
        },
      }),
    );
    this.frustumCulled = false;
  }
}

// An upright ray of light: from the ground to its point, and from the goal also up into the air, where it fades. Seen from
// above it is nothing.
export class Ray extends THREE.Mesh<THREE.BufferGeometry, THREE.ShaderMaterial> {
  constructor() {
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.BufferAttribute(quad, 3));
    super(
      g,
      new THREE.ShaderMaterial({
        vertexShader: /* glsl */ `
uniform vec3 foot;
uniform float knot, top, dpr;
uniform vec2 size;
varying float across, up;
void main() {
  vec4 a = projectionMatrix * modelViewMatrix * vec4(foot, 1.);
  vec4 b = projectionMatrix * modelViewMatrix * vec4(foot.xy, top, 1.);
  if (a.w < 1e-4 || b.w < 1e-4) { gl_Position = vec4(2., 2., 2., 1.); return; }
  vec2 d = b.xy / b.w * size - a.xy / a.w * size;
  float l = length(d);
  if (l < 2.) { gl_Position = vec4(2., 2., 2., 1.); return; }
  vec4 c = position.x < .5 ? a : b;
  across = position.y * 7. * dpr;
  gl_Position = vec4(c.xy + vec2(-d.y, d.x) / l * across * 2. / size * c.w, c.z, c.w);
  up = mix(foot.z, top, position.x);
}`,
        fragmentShader: /* glsl */ `
precision highp float;
uniform vec3 color, foot;
uniform float knot, top, dpr, glow;
varying float across, up;
void main() {
  float x = abs(across) / dpr;
  // Brightest at the point, a little left at the ground, and nothing at the upper end.
  float s = up > knot ? (up - knot) / max(top - knot, 1e-9) : 0.;
  float a = up > knot ? (1. - s) * sqrt(1. - s) : mix(.35, .9, (up - foot.z) / max(knot - foot.z, 1e-9));
  float o = a * (.9 * clamp(1.25 - x, 0., 1.) + glow * .75 * exp(-x * .5) * (1. - smoothstep(5., 7., x)));
  if (o < .004) discard;
  gl_FragColor = vec4(color, o);
  #include <colorspace_fragment>
}`,
        transparent: true,
        depthWrite: false,
        side: THREE.DoubleSide,
        uniforms: {
          color: { value: new THREE.Color("#888") },
          foot: { value: new THREE.Vector3() },
          knot: { value: 0 },
          top: { value: 0 },
          glow: { value: 0.5 },
          size: shared.size,
          dpr: shared.dpr,
        },
      }),
    );
    this.frustumCulled = false;
  }
}
