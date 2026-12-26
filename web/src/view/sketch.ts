// The picture of the map without a graphics card. Where a browser has no WebGL, this draws the same scene with the pen of a
// plain canvas: bodies from the farthest to the nearest, their shadows on the ground, and the marks over them. Everything
// that the stage knows of cameras, hands and layers stays as it is, for only the last step is another one.
import * as THREE from "three";
import { Beam, Dots, Hoop, Knots, Lines, Ray, shared } from "./marks";

// What the stage asks of whoever draws.
export type Device = Pick<THREE.WebGLRenderer, "domElement" | "setPixelRatio" | "setSize" | "setScissorTest" | "setScissor" | "render" | "dispose"> & {
  clear(): void;
  shadowMap: { needsUpdate: boolean };
};

// What the shaders of the stage know beside the scene.
export type Air = {
  // The light that lies on the map: where it is brightest, how far it reaches, and how much of it is left there.
  lamp: { at: { value: THREE.Vector2 }; far: { value: number }; least: { value: number }; most: { value: number } };
  // The raster of a map that is edited: its width, how clear it is, its color and how far it lies over the ground.
  raster: { cell: { value: number }; clear: { value: number }; color: { value: THREE.Color }; deck: { value: number } };
  // The height of a floor of a building, and the face at which a body is cut open.
  storey: { value: number };
  section: { value: THREE.Color };
};

type Face = { n: THREE.Vector3; d: number; mid: number[]; loops: number[][]; tris: number[] };
type Solid = { faces: Face[]; edges: { a: number[]; b: number[]; light: number; of: number[] }[]; lo: number[]; hi: number[] };
type Uniforms = Record<string, { value: number & THREE.Color }>;

// A place in the window: x and y in pixels of the page, how deep it lies, and how far from the eye. Behind the eye there is none.
type Spot = [x: number, y: number, z: number, w: number];

// The grid that knows what lies in front is this much coarser than the window.
const COARSE = 3;
const TURN = Array.from({ length: 41 }, (_, i) => [Math.cos((i * Math.PI) / 20), Math.sin((i * Math.PI) / 20)] as const);

export class Sketch implements Device {
  readonly domElement = document.createElement("canvas");
  readonly shadowMap = { needsUpdate: false };
  // Kept in the memory of the processor. Chrome would else hand the canvas to a graphics card, and where only a program
  // plays the card that takes ten times as long.
  private pen = this.domElement.getContext("2d", { willReadFrequently: true })!;
  private k = 1;
  private w = 1;
  private h = 1;
  private part: [number, number, number, number] | null = null;
  private own = false;
  private known = new WeakMap<THREE.BufferGeometry, Solid>();
  private seen = new THREE.Matrix4();
  // How near the nearest body is, for every cell of the coarse grid.
  private deep = new Float32Array(0);
  private gw = 0;
  private gh = 0;
  private solid = false;

  constructor(private air: Air) {}

  setPixelRatio(k: number) {
    this.k = k;
  }

  setSize(w: number, h: number) {
    [this.w, this.h] = [w, h];
    this.domElement.width = Math.max(1, Math.round(w * this.k));
    this.domElement.height = Math.max(1, Math.round(h * this.k));
  }

  setScissorTest(on: boolean) {
    this.own = on;
  }

  // The box is counted from the lower edge, as the graphics card does.
  setScissor(x: number | THREE.Vector4, y = 0, w = 0, h = 0) {
    this.part = typeof x === "number" ? [x, this.h - y - h, w, h] : null;
  }

  clear() {
    this.pen.setTransform(1, 0, 0, 1, 0, 0);
    this.pen.clearRect(0, 0, this.domElement.width, this.domElement.height);
  }

  dispose() {
    this.domElement.width = this.domElement.height = 1;
  }

  render(scene: THREE.Object3D, camera: THREE.Camera) {
    const g = this.pen;
    scene.updateMatrixWorld();
    this.seen.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse);
    g.save();
    g.setTransform(this.k, 0, 0, this.k, 0, 0);
    const box: [number, number, number, number] = this.own && this.part ? this.part : [0, 0, this.w, this.h];
    g.beginPath();
    g.rect(...box);
    g.clip();
    g.clearRect(...box);
    const back = (scene as THREE.Scene).background;
    if (back instanceof THREE.Color) {
      g.fillStyle = back.getStyle();
      g.fillRect(...box);
    }
    g.lineJoin = "round";

    const bodies: THREE.Mesh[] = [];
    const marks: THREE.Mesh[] = [];
    let ground: THREE.Mesh | null = null;
    let craft: THREE.Object3D | null = null;
    const look = (o: THREE.Object3D) => {
      if (!o.visible) return;
      if (o.name === "craft") return void (craft = o);
      if (o.userData.ground) ground = o as THREE.Mesh;
      else if (o.userData.edges) bodies.push(o as THREE.Mesh);
      else if (o instanceof THREE.Mesh && o.material instanceof THREE.ShaderMaterial) {
        // The edges of a body are drawn with it, except those that shine through what stands before them.
        if (!o.parent?.userData.edges || o.material.depthFunc === THREE.GreaterDepth) marks.push(o);
      }
      o.children.forEach(look);
    };
    look(scene);
    const light = this.light(scene);
    const lanterns = scene.children.filter((o) => o instanceof THREE.PointLight);
    const flat = !!(ground as THREE.Mesh | null)?.userData.flat;
    if (ground) this.floor(ground, bodies, light, flat, lanterns);
    this.bodies(bodies, camera, light, flat, lanterns);
    marks.sort((a, b) => a.renderOrder - b.renderOrder);
    for (const m of marks) {
      // The vehicle flies over the path and under what says where it is.
      if (craft && m.renderOrder > 38) (this.craft(craft), (craft = null));
      this.mark(m);
    }
    if (craft) this.craft(craft);
    g.restore();
  }

  // ---- places

  private at(x: number, y: number, z: number): Spot {
    const m = this.seen.elements;
    const w = m[3]! * x + m[7]! * y + m[11]! * z + m[15]!;
    const i = 1 / w;
    return [
      ((m[0]! * x + m[4]! * y + m[8]! * z + m[12]!) * i * 0.5 + 0.5) * this.w,
      (0.5 - (m[1]! * x + m[5]! * y + m[9]! * z + m[13]!) * i * 0.5) * this.h,
      (m[2]! * x + m[6]! * y + m[10]! * z + m[14]!) * i,
      w,
    ];
  }

  // Both ends of a line, cut off in front of the eye, and at which shares of its length that is; nothing for one that lies
  // behind it.
  private line(a: ArrayLike<number>, b: ArrayLike<number>, off: THREE.Vector3): [Spot, Spot, number, number] | null {
    const m = this.seen.elements;
    const far = (p: ArrayLike<number>) => m[3]! * (p[0]! + off.x) + m[7]! * (p[1]! + off.y) + m[11]! * (p[2]! + off.z) + m[15]!;
    const [u, v] = [far(a), far(b)];
    const near = 1e-3 * Math.max(Math.abs(u), Math.abs(v), 1e-9);
    if (u < near && v < near) return null;
    const cut = (p: ArrayLike<number>, q: ArrayLike<number>, s: number) =>
      this.at(...([0, 1, 2].map((d) => p[d]! + (q[d]! - p[d]!) * s + off.getComponent(d)) as [number, number, number]));
    const [s, e] = [u < near ? (near - u) / (v - u) : 0, v < near ? (near - v) / (u - v) : 0];
    return [cut(a, b, s), cut(b, a, e), s, 1 - e];
  }

  // How many pixels a unit of the map takes at a place.
  private scale(w: number): number {
    const m = this.seen.elements;
    // The length of the row that gives the height in the window.
    return (Math.hypot(m[1]!, m[5]!, m[9]!) / Math.abs(w)) * 0.5 * this.h;
  }

  // ---- light

  private light(scene: THREE.Object3D) {
    let [sun, sky] = [null as THREE.DirectionalLight | null, null as THREE.HemisphereLight | null];
    for (const o of scene.children) {
      if (o instanceof THREE.DirectionalLight) sun = o;
      if (o instanceof THREE.HemisphereLight) sky = o;
    }
    const to = sun ? sun.position.clone().sub(sun.target.position).normalize() : new THREE.Vector3(0, 0, 1);
    // Where the light of the sky comes from, as three.js has it.
    const above = sky ? sky.position.clone().normalize() : new THREE.Vector3(0, 0, 1);
    // How bright a face is that looks in a direction, and how bright it is in the shadow.
    const on = (n: THREE.Vector3, lit = true) => {
      const up = 0.5 + 0.5 * n.dot(above);
      const fill = (sky?.intensity ?? 0) * (up + (1 - up) * (sky ? sky.groundColor.g : 0));
      const left = lit ? 1 : 1 - (sun?.shadow.intensity ?? 1);
      return (fill + (sun?.intensity ?? 0) * Math.max(0, n.dot(to)) * left) / Math.PI;
    };
    return { to, on };
  }

  // A color under so much light, as the page writes it.
  private shade(c: THREE.Color, k: number, alpha = 1): string {
    const q = new THREE.Color(c.r * k, c.g * k, c.b * k).convertLinearToSRGB();
    const [r, g, b] = [q.r, q.g, q.b].map((x) => Math.round(255 * Math.min(1, Math.max(0, x))));
    return alpha < 1 ? `rgb(${r} ${g} ${b} / ${alpha})` : `rgb(${r} ${g} ${b})`;
  }

  private pool(x: number, y: number): number {
    const { at, far, least, most } = this.air.lamp;
    const s = Math.min(1, Math.hypot(x - at.value.x, y - at.value.y) / far.value);
    return most.value + (least.value - most.value) * s * s * (3 - 2 * s);
  }

  // ---- the ground and the shadows on it

  private floor(ground: THREE.Mesh, bodies: THREE.Mesh[], light: ReturnType<Sketch["light"]>, flat: boolean, lanterns: THREE.PointLight[]) {
    const g = this.pen;
    const { x, y, z } = ground.position;
    const [a, b] = [ground.scale.x / 2, ground.scale.y / 2];
    const ring = [
      [x - a, y - b],
      [x + a, y - b],
      [x + a, y + b],
      [x - a, y + b],
    ];
    const path = this.fence(ring.map((p) => [p[0]!, p[1]!, z]));
    if (!path) return;
    const color = (ground.material as THREE.MeshLambertMaterial).color;
    const up = new THREE.Vector3(0, 0, 1);
    const { at, far } = this.air.lamp;
    const [lit, dim] = [light.on(up), light.on(up, false)];
    g.fillStyle = this.shade(color, lit * this.air.lamp.least.value);
    g.fill(path);
    g.save();
    g.clip(path);
    // The pool of light, and the two lanterns, each a round shine that lies on the ground.
    this.shine(new THREE.Vector3(at.value.x, at.value.y, z), up, far.value, (s) => this.shade(color, lit * this.pool(at.value.x + far.value * s, at.value.y)));
    for (const l of lanterns) this.lantern(l, up, z, color, lit * this.pool(l.position.x, l.position.y));
    this.grid(ground);
    g.restore();
    if (!bodies.length) return;
    // Every face that looks into the light throws its shadow, all of them in one stroke.
    g.save();
    g.clip(path);
    g.beginPath();
    const { to } = light;
    const cut = flat ? Infinity : shared.cut.value;
    for (const o of bodies) {
      const s = this.solidOf(o);
      const by = o.position;
      const down = (p: number[], i: number) => {
        const h = Math.min(p[i + 2]! + by.z, cut) - z;
        return this.at(p[i]! + by.x - (to.x / to.z) * h, p[i + 1]! + by.y - (to.y / to.z) * h, z);
      };
      for (const f of s.faces) {
        if (f.n.dot(to) <= 1e-6) continue;
        for (const l of f.loops) {
          const p: Spot[] = [];
          for (let i = 0; i < l.length; i += 3) p.push(down(l, i));
          if (p.some((q) => q[3] <= 0)) continue;
          // Filling closes a ring by itself, and to say it for each of thousands takes longer than all the rest.
          p.forEach((q, j) => (j ? g.lineTo(q[0], q[1]) : g.moveTo(q[0], q[1])));
        }
      }
    }
    // As dark as the ground without the sun.
    const bright = (k: number) => new THREE.Color(color.g * k, 0, 0).convertLinearToSRGB().r;
    g.fillStyle = `rgb(0 0 0 / ${(1 - bright(dim) / Math.max(1e-6, bright(lit))).toFixed(3)})`;
    g.fill();
    g.restore();
  }

  // A round light on a surface with the normal `n`, of which `color` says how it looks at a share of its radius.
  private shine(p: THREE.Vector3, n: THREE.Vector3, far: number, color: (s: number) => string) {
    const g = this.pen;
    // A step to one side and one to the other on the surface say how the circle lies there.
    const a = (Math.abs(n.z) > 0.99 ? new THREE.Vector3(1, 0, 0) : new THREE.Vector3(-n.y, n.x, 0).normalize()).multiplyScalar(far * 0.05);
    const b = new THREE.Vector3().crossVectors(n, a);
    const [m, u, v] = [this.at(p.x, p.y, p.z), this.at(p.x + a.x, p.y + a.y, p.z + a.z), this.at(p.x + b.x, p.y + b.y, p.z + b.z)];
    if (m[3] <= 0 || u[3] <= 0 || v[3] <= 0) return;
    const s = g.createRadialGradient(0, 0, 0, 0, 0, 1);
    for (let i = 0; i <= 10; i++) s.addColorStop(i / 10, color(i / 10));
    g.save();
    g.transform((u[0] - m[0]) * 20, (u[1] - m[1]) * 20, (v[0] - m[0]) * 20, (v[1] - m[1]) * 20, m[0], m[1]);
    g.fillStyle = s;
    g.beginPath();
    g.arc(0, 0, 1, 0, 2 * Math.PI);
    g.fill();
    g.restore();
  }

  // What a lantern adds to a surface with the normal `n` that lies `d` along it and is as bright as `k` already.
  private lantern(l: THREE.PointLight, n: THREE.Vector3, d: number, color: THREE.Color, k: number) {
    const over = n.dot(l.position) - d;
    if (over <= 0 || over >= l.distance || !l.intensity) return;
    const g = this.pen;
    const add = color.clone().multiply(l.color);
    // The light of a point gets weaker with the distance and with the slant at which it falls.
    const at = (s: number) => {
      const q = over ** 2 + (s * l.distance) ** 2;
      return ((l.intensity / Math.PI) * (over / Math.sqrt(q)) * Math.max(0, 1 - (q / l.distance ** 2) ** 2) ** 2) / q;
    };
    const eye = (x: number) => new THREE.Color(Math.min(1, x), 0, 0).convertLinearToSRGB().r;
    g.save();
    // Adding takes place in the numbers of the screen, which are no measure of light: so what is added is the difference.
    g.globalCompositeOperation = "lighter";
    this.shine(l.position.clone().addScaledVector(n, -over), n, l.distance, (s) => {
      const c = (["r", "g", "b"] as const).map((q) => Math.round(255 * (eye(color[q] * k + add[q] * at(s)) - eye(color[q] * k))));
      return `rgb(${c.join(" ")})`;
    });
    g.restore();
  }

  // The raster that drawn corners snap to. Every tenth line is always there, and those between them where there is room.
  private grid(ground: THREE.Mesh) {
    const { cell, clear, color, deck } = this.air.raster;
    if (!clear.value) return;
    const g = this.pen;
    const { x, y, z } = ground.position;
    const [a, b] = [ground.scale.x / 2, ground.scale.y / 2];
    const m = this.at(x, y, z);
    const room = Math.min(1, Math.max(0, (cell.value * this.scale(m[3]) - 7) / 9));
    const none = new THREE.Vector3();
    g.lineWidth = 1;
    for (const [step, much] of [
      [cell.value, room * 0.45],
      [cell.value * 10, 1],
    ] as const) {
      if (much <= 0 || (2 * Math.max(a, b)) / step > 2000) continue;
      const p = new Path2D();
      const put = (q: number[], r: number[]) => {
        const l = this.line(q, r, none);
        if (l) (p.moveTo(l[0][0], l[0][1]), p.lineTo(l[1][0], l[1][1]));
      };
      for (let i = Math.ceil((x - a) / step); i * step <= x + a; i++) put([i * step, y - b, z + deck.value], [i * step, y + b, z + deck.value]);
      for (let i = Math.ceil((y - b) / step); i * step <= y + b; i++) put([x - a, i * step, z + deck.value], [x + a, i * step, z + deck.value]);
      g.strokeStyle = this.shade(color.value, 1, much * clear.value);
      g.stroke(p);
    }
  }

  // A flat outline on the map as a path in the window, cut off in front of the eye.
  private fence(p: number[][]): Path2D | null {
    const out: Spot[] = [];
    const none = new THREE.Vector3();
    p.forEach((q, i) => {
      const l = this.line(q, p[(i + 1) % p.length]!, none);
      if (l) out.push(l[0], l[1]);
    });
    if (out.length < 3) return null;
    const path = new Path2D();
    out.forEach((q, i) => (i ? path.lineTo(q[0], q[1]) : path.moveTo(q[0], q[1])));
    path.closePath();
    return path;
  }

  // ---- bodies

  // The faces of a body with their outlines, put together from its triangles once.
  private solidOf(o: THREE.Mesh): Solid {
    const had = this.known.get(o.geometry);
    if (had) return had;
    const p = o.geometry.getAttribute("position");
    // Places are the same when they are within a millionth of the size of the body.
    o.geometry.computeBoundingBox();
    const size = o.geometry.boundingBox!.getSize(new THREE.Vector3()).length() || 1;
    const round = (x: number) => Math.round((x / size) * 1e5);
    const faces = new Map<string, Face>();
    const lo = [Infinity, Infinity, Infinity];
    const hi = [-Infinity, -Infinity, -Infinity];
    const [a, b, c] = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()];
    for (let i = 0; i + 2 < p.count; i += 3) {
      a.fromBufferAttribute(p, i);
      b.fromBufferAttribute(p, i + 1);
      c.fromBufferAttribute(p, i + 2);
      const n = b.clone().sub(a).cross(c.clone().sub(a));
      if (n.length() < 1e-12 * size * size) continue;
      n.normalize();
      const d = n.dot(a);
      const key = `${Math.round(n.x * 500)} ${Math.round(n.y * 500)} ${Math.round(n.z * 500)} ${Math.round((d / size) * 1e4)}`;
      let f = faces.get(key);
      if (!f) faces.set(key, (f = { n, d, mid: [0, 0, 0], loops: [], tris: [] }));
      for (const v of [a, b, c]) {
        f.tris.push(v.x, v.y, v.z);
        for (let k = 0; k < 3; k++) {
          lo[k] = Math.min(lo[k]!, v.getComponent(k));
          hi[k] = Math.max(hi[k]!, v.getComponent(k));
        }
      }
    }
    const name = (t: ArrayLike<number>, i: number) => `${round(t[i]!)} ${round(t[i + 1]!)} ${round(t[i + 2]!)}`;
    const list = [...faces.values()];
    const at = new Map<string, Set<number>>();
    list.forEach((f, k) => {
      f.mid = [0, 1, 2].map((d) => f.tris.reduce((s, x, i) => s + (i % 3 === d ? x : 0), 0) / (f.tris.length / 3));
      // A side that only one triangle has belongs to the outline.
      const next = new Map<string, string[]>();
      const place = new Map<string, number[]>();
      for (let i = 0; i < f.tris.length; i += 9)
        for (const [u, v] of [
          [0, 3],
          [3, 6],
          [6, 0],
        ] as const) {
          const [q, r] = [name(f.tris, i + u), name(f.tris, i + v)];
          place.set(q, f.tris.slice(i + u, i + u + 3));
          const back = next.get(r);
          if (back?.includes(q)) back.splice(back.indexOf(q), 1);
          else next.set(q, [...(next.get(q) ?? []), r]);
        }
      for (const [q, to] of next)
        while (to.length) {
          const loop = [...place.get(q)!];
          let now = to.pop()!;
          for (let i = 0; now !== q && i < 1e5; i++) {
            loop.push(...place.get(now)!);
            const on = next.get(now)?.pop();
            if (on === undefined) break;
            now = on;
          }
          if (loop.length >= 9) f.loops.push(loop);
        }
      for (const q of place.keys()) at.set(q, (at.get(q) ?? new Set()).add(k));
    });
    const { ends, life } = o.userData.edges as { ends: Float32Array; life: Float32Array };
    const edges = Array.from({ length: life.length / 3 }, (_, i) => {
      const [u, v] = [Array.from(ends.subarray(i * 8, i * 8 + 3)), Array.from(ends.subarray(i * 8 + 4, i * 8 + 7))];
      const [s, r] = [at.get(name(u, 0)), at.get(name(v, 0))];
      return { a: u, b: v, light: life[i * 3 + 2]!, of: s && r ? [...s].filter((k) => r.has(k)) : [] };
    });
    const s = { faces: list, edges, lo, hi };
    this.known.set(o.geometry, s);
    return s;
  }

  private bodies(all: THREE.Mesh[], camera: THREE.Camera, light: ReturnType<Sketch["light"]>, flat: boolean, lanterns: THREE.PointLight[]) {
    const g = this.pen;
    const wide = (camera as THREE.PerspectiveCamera).isPerspectiveCamera;
    const eye = new THREE.Vector3().setFromMatrixPosition(camera.matrixWorld);
    const ahead = new THREE.Vector3(0, 0, -1).transformDirection(camera.matrixWorld);
    const cut = flat ? Infinity : shared.cut.value;
    // Only in a map with height can a body hide what is drawn over the map.
    this.solid = !flat && all.length > 0;
    if (this.solid) {
      [this.gw, this.gh] = [Math.ceil(this.w / COARSE) + 1, Math.ceil(this.h / COARSE) + 1];
      if (this.deep.length !== this.gw * this.gh) this.deep = new Float32Array(this.gw * this.gh);
      this.deep.fill(1);
    }
    g.save();
    if (flat) {
      // Nothing is drawn beyond the border of a flat map.
      const [lo, hi] = [shared.low.value, shared.high.value];
      const top = Math.max(0, ...all.map((o) => (o.geometry.boundingBox ?? (o.geometry.computeBoundingBox(), o.geometry.boundingBox))!.max.z));
      const corners = [lo.x, hi.x].flatMap((x) => [lo.y, hi.y].flatMap((y) => [0, top].map((z) => this.at(x, y, z)))).filter((q) => q[3] > 0);
      if (corners.length === 8) {
        g.beginPath();
        hull(corners).forEach((q, i) => (i ? g.lineTo(q[0], q[1]) : g.moveTo(q[0], q[1])));
        g.clip();
      }
    }
    for (const o of this.sorted(all, eye, wide)) {
      const s = this.solidOf(o);
      const by = o.position;
      if (s.lo[2]! + by.z >= cut) {
        // Of what is above the cut only a trace of the edges stays.
        this.rims(o, s, null, cut);
        continue;
      }
      const color = (o.material as THREE.MeshLambertMaterial).color;
      const front = s.faces.map((f) => (wide ? f.n.dot(eye) - f.n.dot(by) - f.d > 0 : f.n.dot(ahead) < 0));
      // The walls from the farthest to the nearest, and the roof over them: a body with a yard hides parts of itself.
      const own = s.faces.filter((_, i) => front[i]);
      const far = (f: Face) =>
        f.n.z > 0.5 ? -Infinity : wide ? Math.hypot(...[0, 1, 2].map((k) => f.mid[k]! + by.getComponent(k) - eye.getComponent(k))) : -f.mid[2]!;
      if (own.length > 1) own.sort((a, b) => far(b) - far(a));
      for (const f of own) {
        const path = this.face(f, by, cut);
        if (!path) continue;
        // Where it is cut open a body shows one even color.
        const open = f.n.z > 0.5 && f.mid[2]! + by.z > cut;
        // A wall is a little darker than its place alone would be, for little light comes to its foot.
        const k = light.on(f.n) * this.pool(f.mid[0]! + by.x, f.mid[1]! + by.y) * (1 - 0.14 * (1 - Math.abs(f.n.z)));
        g.fillStyle = g.strokeStyle = open ? this.shade(this.air.section.value, 1) : this.shade(color, k);
        g.fill(path, "evenodd");
        // Closes the hair between two faces.
        g.lineWidth = 0.7;
        g.stroke(path);
        for (const l of lanterns) {
          // Only what stands near one of them gets some of its light.
          if (
            open ||
            Math.hypot(
              ...[0, 1, 2].map((d) =>
                Math.max(s.lo[d]! + by.getComponent(d) - l.position.getComponent(d), 0, l.position.getComponent(d) - s.hi[d]! - by.getComponent(d)),
              ),
            ) >
              l.distance * 0.6
          )
            continue;
          g.save();
          g.clip(path, "evenodd");
          this.lantern(l, f.n, f.d + f.n.dot(by), color, k);
          g.restore();
        }
        if (o.userData.kind === "storeys" && Math.abs(f.n.z) < 0.01) this.floors(f, by, cut);
        if (this.solid) this.sink(f, by, cut);
      }
      this.rims(o, s, front, cut);
      if (s.hi[2]! + by.z > cut) this.rims(o, s, null, cut);
    }
    g.restore();
  }

  // The outline of a face in the window, or nothing for one that reaches behind the eye.
  private face(f: Face, by: THREE.Vector3, cut: number): Path2D | null {
    if (!f.loops.length) return null;
    const path = new Path2D();
    for (const l of f.loops) {
      for (let j = 0; j < l.length; j += 3) {
        const q = this.at(l[j]! + by.x, l[j + 1]! + by.y, Math.min(l[j + 2]! + by.z, cut));
        if (q[3] <= 0) return null;
        if (j) path.lineTo(q[0], q[1]);
        else path.moveTo(q[0], q[1]);
      }
      path.closePath();
    }
    return path;
  }

  // The lines between the floors of a building, once it is so near that they stand apart.
  private floors(f: Face, by: THREE.Vector3, cut: number) {
    const m = this.at(f.mid[0]! + by.x, f.mid[1]! + by.y, f.mid[2]! + by.z);
    const step = this.air.storey.value;
    const much = Math.min(1, 1.25 - 14 / (step * this.scale(m[3])));
    if (m[3] <= 0 || much <= 0.02) return;
    const l = f.loops[0]!;
    // The two ends of the wall, and its height.
    let [a, b] = [0, 0];
    const along = (i: number) => l[i]! * -f.n.y + l[i + 1]! * f.n.x;
    let [lo, hi] = [Infinity, -Infinity];
    for (let i = 0; i < l.length; i += 3) {
      if (along(i) < along(a)) a = i;
      if (along(i) > along(b)) b = i;
      [lo, hi] = [Math.min(lo, l[i + 2]!), Math.max(hi, l[i + 2]!)];
    }
    const path = new Path2D();
    for (let k = Math.floor(lo / step) + 1; k * step < Math.min(hi, cut - by.z); k++) {
      const [p, q] = [this.at(l[a]! + by.x, l[a + 1]! + by.y, k * step + by.z), this.at(l[b]! + by.x, l[b + 1]! + by.y, k * step + by.z)];
      path.moveTo(p[0], p[1]);
      path.lineTo(q[0], q[1]);
    }
    const g = this.pen;
    g.lineWidth = 2;
    g.lineCap = "butt";
    g.strokeStyle = `rgb(0 0 0 / ${(0.17 * much).toFixed(3)})`;
    g.stroke(path);
  }

  // The edges of a body that lie on a face which is seen, or, without `front`, what lies above the cut.
  private rims(o: THREE.Mesh, s: Solid, front: boolean[] | null, cut: number) {
    const g = this.pen;
    const u = (o.children[0] as Lines | undefined)?.material.uniforms as Uniforms | undefined;
    if (!u) return;
    const by = o.position;
    // By how much light they get, in a few steps.
    const rows = new Map<number, Path2D>();
    for (const e of s.edges) {
      if (front && e.of.length && !e.of.some((k) => front[k])) continue;
      // The rim of what is cut off lies where the cut is.
      if (front && Math.min(e.a[2]!, e.b[2]!) + by.z > cut && e.a[2] !== e.b[2]) continue;
      const top = cut - by.z;
      if (!front && Math.max(e.a[2]!, e.b[2]!) <= top) continue;
      // An edge that goes through the cut ends there, on either side of it.
      const lid = (p: number[], q: number[]) => {
        if (front ? p[2]! <= top : p[2]! >= top) return p;
        const k = p[2] === q[2] ? 0 : Math.min(1, (top - p[2]!) / (q[2]! - p[2]!));
        return [p[0]! + (q[0]! - p[0]!) * k, p[1]! + (q[1]! - p[1]!) * k, top];
      };
      const l = this.line(lid(e.a, e.b), lid(e.b, e.a), by);
      if (!l) continue;
      const k = Math.round(e.light * 5);
      let p = rows.get(k);
      if (!p) rows.set(k, (p = new Path2D()));
      p.moveTo(l[0][0], l[0][1]);
      p.lineTo(l[1][0], l[1][1]);
    }
    const much = front || u.whole!.value ? 1 : 0.16;
    g.lineWidth = u.width!.value;
    g.lineCap = "round";
    for (const [k, p] of rows) {
      const face = k / 5;
      g.strokeStyle = this.shade(u.color!.value.clone().lerp(u.bright!.value, face * 0.5), 1, Math.min(1, u.alpha!.value * much * (0.3 + 1.4 * face)));
      g.stroke(p);
    }
  }

  // From the farthest to the nearest. Two bodies whose boxes lie apart have a plane between them, and the one on the side of the
  // eye is drawn later. Where there are too many for a look at every pair, the distance has to do.
  private sorted(all: THREE.Mesh[], eye: THREE.Vector3, wide: boolean): THREE.Mesh[] {
    const boxes = all.map((o) => {
      const s = this.solidOf(o);
      const by = o.position.toArray();
      const [lo, hi] = [s.lo.map((x, k) => x + by[k]!), s.hi.map((x, k) => x + by[k]!)];
      const far = wide ? Math.hypot(...[0, 1, 2].map((k) => (lo[k]! + hi[k]!) / 2 - eye.getComponent(k))) : -hi[2]!;
      return { o, lo, hi, far };
    });
    boxes.sort((a, b) => b.far - a.far);
    if (!wide || boxes.length > 400) return boxes.map((b) => b.o);
    const n = boxes.length;
    const e = eye.toArray();
    // Whether the first one hides the second, as far as their boxes tell.
    const over = (a: (typeof boxes)[number], b: (typeof boxes)[number]) => {
      for (let k = 0; k < 3; k++) {
        if (a.lo[k]! >= b.hi[k]! - 1e-9 && e[k]! > b.hi[k]!) return true;
        if (a.hi[k]! <= b.lo[k]! + 1e-9 && e[k]! < b.lo[k]!) return true;
      }
      return false;
    };
    const out: THREE.Mesh[] = [];
    const state = new Uint8Array(n);
    const visit = (i: number) => {
      if (state[i]) return;
      state[i] = 1;
      // First everything that this one hides and that does not hide it.
      for (let j = 0; j < n; j++) if (!state[j] && over(boxes[i]!, boxes[j]!) && !over(boxes[j]!, boxes[i]!)) visit(j);
      out.push(boxes[i]!.o);
    };
    for (let i = 0; i < n; i++) visit(i);
    return out;
  }

  // Writes a face into the coarse grid.
  private sink(f: Face, by: THREE.Vector3, cut: number) {
    const { gw, gh, deep } = this;
    const t = f.tris;
    for (let i = 0; i < t.length; i += 9) {
      const p = [0, 3, 6].map((j) => this.at(t[i + j]! + by.x, t[i + j + 1]! + by.y, Math.min(t[i + j + 2]! + by.z, cut)));
      const [a, b, c] = p as [Spot, Spot, Spot];
      if (a[3] <= 0 || b[3] <= 0 || c[3] <= 0) continue;
      const [ax, ay, bx, by_, cx, cy] = [a[0] / COARSE, a[1] / COARSE, b[0] / COARSE, b[1] / COARSE, c[0] / COARSE, c[1] / COARSE];
      const area = (bx - ax) * (cy - ay) - (cx - ax) * (by_ - ay);
      if (Math.abs(area) < 1e-9) continue;
      const [x0, x1] = [Math.max(0, Math.ceil(Math.min(ax, bx, cx))), Math.min(gw - 1, Math.floor(Math.max(ax, bx, cx)))];
      const [y0, y1] = [Math.max(0, Math.ceil(Math.min(ay, by_, cy))), Math.min(gh - 1, Math.floor(Math.max(ay, by_, cy)))];
      // The depth is a plane over the window.
      const [dx, dy] = [((b[2] - a[2]) * (cy - ay) - (c[2] - a[2]) * (by_ - ay)) / area, ((c[2] - a[2]) * (bx - ax) - (b[2] - a[2]) * (cx - ax)) / area];
      const s = Math.sign(area);
      for (let y = y0; y <= y1; y++)
        for (let x = x0; x <= x1; x++) {
          if (s * ((bx - ax) * (y - ay) - (x - ax) * (by_ - ay)) < 0) continue;
          if (s * ((cx - bx) * (y - by_) - (x - bx) * (cy - by_)) < 0) continue;
          if (s * ((ax - cx) * (y - cy) - (x - cx) * (ay - cy)) < 0) continue;
          const z = a[2] + dx * (x - ax) + dy * (y - ay);
          if (z < deep[y * gw + x]!) deep[y * gw + x] = z;
        }
    }
  }

  // Whether nothing stands before a place.
  private open(x: number, y: number, z: number): boolean {
    if (!this.solid) return true;
    const [i, j] = [Math.floor(x / COARSE), Math.floor(y / COARSE)];
    if (i < 0 || j < 0 || i >= this.gw - 1 || j >= this.gh - 1) return true;
    const k = j * this.gw + i;
    const d = this.deep;
    // The farthest of the four around it: at the edge of a body a mark is rather seen than not.
    return z <= Math.max(d[k]!, d[k + 1]!, d[k + this.gw]!, d[k + this.gw + 1]!) + 2e-4;
  }

  // The pieces of a line that are seen, or those that are not.
  private *pieces(a: Spot, b: Spot, behind: boolean, always: boolean): Generator<[number, number, number, number, number, number]> {
    if (always || !this.solid) {
      if (!behind) yield [a[0], a[1], b[0], b[1], 0, 1];
      return;
    }
    const n = Math.min(240, Math.max(2, Math.ceil(Math.hypot(b[0] - a[0], b[1] - a[1]) / 5)));
    const at = (s: number, d: 0 | 1 | 2) => a[d] + (b[d] - a[d]) * s;
    let from = -1;
    for (let i = 0; i <= n; i++) {
      const s = Math.min(1, (i + 0.5) / n);
      const on = i < n && this.open(at(s, 0), at(s, 1), at(s, 2)) !== behind;
      if (on && from < 0) from = i / n;
      if (!on && from >= 0) {
        yield [at(from, 0), at(from, 1), at(i / n, 0), at(i / n, 1), from, i / n];
        from = -1;
      }
    }
  }

  // The same pieces, cut also where the time that is shown lies and in steps before and after it. Of each `when` is its time,
  // and `from` and `to` are shares of the whole line, of which only the part up to `end` is there.
  private *parts(l: [Spot, Spot, number, number], behind: boolean, always: boolean, t0: number, t1: number, passed: number, end = 1) {
    const [a, b, c0, c1] = l;
    // What lies in the middle of a line in the window is not its middle on the map: the farther half looks shorter.
    const real = (s: number) => c0 + (c1 - c0) * ((s * a[3]) / ((1 - s) * b[3] + s * a[3]));
    const drawn = (t: number) => {
      const q = (t - c0) / (c1 - c0);
      return (q * b[3]) / ((1 - q) * a[3] + q * b[3]);
    };
    const [fade, clock] = [shared.fade.value, shared.clock.value];
    const stops: number[] = [];
    if (t1 !== t0 && (fade > 0 || passed > 0))
      for (const k of fade > 0 ? [-6, -4, -3, -2, -1.4, -1, -0.6, -0.3, 0, 0.3, 0.6, 1, 1.4, 2, 3, 4, 6] : [0]) {
        const t = (clock + (k * fade) / 2 - t0) / (t1 - t0);
        if (t > c0 && t < c1) stops.push(drawn(t));
      }
    stops.sort((x, y) => x - y);
    const last = end < c1 ? drawn(Math.max(c0, end)) : 1;
    for (const p of this.pieces(a, b, behind, always)) {
      const cuts = [p[4], ...stops.filter((s) => s > p[4] && s < Math.min(last, p[5])), Math.min(last, p[5])];
      for (let i = 1; i < cuts.length; i++) {
        const [s, e] = [cuts[i - 1]!, cuts[i]!];
        if (e <= s) continue;
        const at = (k: number, d: 0 | 1) => a[d] + (b[d] - a[d]) * k;
        // 1/w runs evenly over the window.
        const deep = (k: number) => 1 / ((1 - k) / a[3] + k / b[3]);
        const [from, to] = [real(s), real(e)];
        yield { x0: at(s, 0), y0: at(s, 1), x1: at(e, 0), y1: at(e, 1), w0: deep(s), w1: deep(e), from, to, when: t0 + (t1 - t0) * real((s + e) / 2) };
      }
    }
  }

  // Only the border of a shape that is put together from many: it is painted on a sheet of its own, and its inside taken away.
  private outline(of: Path2D, color: string, alpha: number) {
    const [w, h] = [this.domElement.width, this.domElement.height];
    const c = (this.sheet ??= document.createElement("canvas"));
    if (c.width !== w || c.height !== h) [c.width, c.height] = [w, h];
    const g = c.getContext("2d", { willReadFrequently: true })!;
    g.setTransform(this.k, 0, 0, this.k, 0, 0);
    g.globalCompositeOperation = "source-over";
    g.clearRect(0, 0, this.w, this.h);
    g.strokeStyle = g.fillStyle = color;
    g.lineWidth = 2;
    g.stroke(of);
    g.globalCompositeOperation = "destination-out";
    g.fill(of);
    this.pen.globalAlpha = alpha;
    this.pen.drawImage(c, 0, 0, this.w, this.h);
    this.pen.globalAlpha = 1;
  }
  private sheet: HTMLCanvasElement | null = null;

  // ---- marks

  private mark(m: THREE.Mesh) {
    if (m instanceof Lines) this.lines(m);
    else if (m instanceof Beam) this.beam(m);
    else if (m instanceof Dots) this.dots(m);
    else if (m instanceof Knots) this.knots(m);
    else if (m instanceof Hoop) this.hoop(m);
    else if (m instanceof Ray) this.ray(m);
  }

  private static of(m: THREE.Mesh, name: string): Float32Array {
    const a = m.geometry.getAttribute(name) as THREE.InterleavedBufferAttribute | THREE.BufferAttribute;
    return ("data" in a ? a.data.array : a.array) as Float32Array;
  }

  private lines(m: Lines) {
    const n = m.geometry.instanceCount;
    if (!n) return;
    const g = this.pen;
    const u = m.material.uniforms as Uniforms;
    const v = (k: string) => u[k]!.value as number;
    const [e, life] = [Sketch.of(m, "a"), Sketch.of(m, "life")];
    const [now, since, fresh, fade, passed, clock] = [shared.now.value, v("since"), v("fresh"), shared.fade.value, v("passed"), shared.clock.value];
    const behind = m.material.depthFunc === THREE.GreaterDepth;
    const off = new THREE.Vector3().setFromMatrixPosition(m.matrixWorld);
    const rows = new Map<string, Path2D>();
    for (let i = 0; i < n; i++) {
      if (life[i * 3]! > now || life[i * 3 + 1]! <= now || life[i * 3]! <= since) continue;
      let [a, b] = [e.subarray(i * 8, i * 8 + 3) as ArrayLike<number>, e.subarray(i * 8 + 4, i * 8 + 7) as ArrayLike<number>];
      let [t0, t1] = [e[i * 8 + 3]!, e[i * 8 + 7]!];
      if (v("boxed")) {
        // It ends at the border of the map, and so does its time.
        const s = boxed(a, b);
        if (!s) continue;
        const at = (k: number) => [0, 1, 2].map((d) => a[d]! + (b[d]! - a[d]!) * k);
        [a, b, t0, t1] = [at(s[0]), at(s[1]), t0 + (t1 - t0) * s[0], t0 + (t1 - t0) * s[1]];
      }
      const l = this.line(a, b, off);
      if (!l) continue;
      const glow = fresh > 0 ? Math.min(1, Math.max(0, 1 - (now - life[i * 3]!) / fresh)) : 0;
      for (const q of this.parts(l, behind, !m.material.depthTest, t0, t1, passed)) {
        let o = v("alpha");
        if (fade > 0) o *= v("least") + (1 - v("least")) * Math.exp(-Math.abs(q.when - clock) / fade);
        if (passed > 0 && q.when < clock) o *= 1 - passed;
        o += (Math.min(1, o * 2.4) - o) * glow;
        // Lines in one stroke cover each other once. In some of them a bundle is brighter than a single one.
        const key = `${Math.round(o * 20)} ${Math.round(glow * 4)} ${n > 40 ? i % 8 : 0}`;
        let path = rows.get(key);
        if (!path) rows.set(key, (path = new Path2D()));
        path.moveTo(q.x0, q.y0);
        path.lineTo(q.x1, q.y1);
      }
    }
    g.lineWidth = v("width");
    g.lineCap = v("cap") ? "round" : "butt";
    if (v("dash") > 0) g.setLineDash([v("dash") * 0.55, v("dash") * 0.45]);
    for (const [key, p] of rows) {
      const [o, glow] = key.split(" ").map(Number) as [number, number];
      g.strokeStyle = this.shade(u.color!.value.clone().lerp(u.bright!.value, glow / 4), 1, o / 20);
      g.stroke(p);
    }
    g.setLineDash([]);
  }

  private beam(m: Beam) {
    const n = m.geometry.instanceCount;
    if (!n) return;
    const g = this.pen;
    const u = m.material.uniforms as Uniforms;
    const v = (k: string) => u[k]!.value as number;
    const [p, arc] = [Sketch.of(m, "o"), Sketch.of(m, "arc")];
    const behind = m.material.depthFunc === THREE.GreaterDepth;
    const off = new THREE.Vector3().setFromMatrixPosition(m.matrixWorld);
    const [fade, clock, passed, least, head] = [shared.fade.value, shared.clock.value, v("passed"), v("least"), v("head")];
    const [core, halo, glow, edge, spark, plain] = [v("core"), v("halo"), v("glowing"), v("edge"), v("spark"), v("plain")];
    const [gold, dark, bright] = [u.color!.value, u.dark!.value, u.bright!.value];
    // The path in pieces of the same strength; each goes on where the one before it has ended.
    const rows = new Map<number, Path2D>();
    // The room that the vehicle takes, without its margin and with it: a band for every piece and a disc at every bend.
    const [room, more] = [v("reach"), v("reach") + v("margin")];
    const bands = [new Path2D(), new Path2D()] as const;
    let [last, widest] = [null as null | [number, number, number], 0];
    for (let i = 0; i < n; i++) {
      const [a, b] = [p.subarray(i * 4 + 4, i * 4 + 8), p.subarray(i * 4 + 8, i * 4 + 12)];
      const l = this.line(a, b, off);
      if (!l) continue;
      // Where the light on its way to the goal has come to.
      const [from, to] = [arc[i * 2]!, arc[i * 2 + 1]!];
      if (from > head) break;
      const end = head < to ? (head - from) / (to - from) : 1;
      for (const q of this.parts(l, behind, !m.material.depthTest, a[3]!, b[3]!, passed, end)) {
        let o = v("alpha");
        if (fade > 0) o *= least + (1 - least) * Math.exp(-Math.abs(q.when - clock) / fade);
        if (passed > 0 && q.when < clock) o *= 1 - passed;
        const key = Math.round(o * 12);
        let path = rows.get(key);
        if (!path) rows.set(key, (path = new Path2D()));
        if (!last || last[2] !== key || Math.hypot(last[0] - q.x0, last[1] - q.y0) > 0.5) path.moveTo(q.x0, q.y0);
        path.lineTo(q.x1, q.y1);
        last = [q.x1, q.y1, key];
        if (plain || more <= 0) continue;
        const long = Math.hypot(q.x1 - q.x0, q.y1 - q.y0) || 1;
        const [nx, ny] = [-(q.y1 - q.y0) / long, (q.x1 - q.x0) / long];
        const [k0, k1] = [this.scale(q.w0), this.scale(q.w1)];
        widest = Math.max(widest, more * k0, more * k1);
        [room, more].forEach((r, k) => {
          const [r0, r1] = [r * k0, r * k1];
          const g = bands[k]!;
          g.moveTo(q.x0 + nx * r0, q.y0 + ny * r0);
          g.lineTo(q.x0 - nx * r0, q.y0 - ny * r0);
          g.lineTo(q.x1 - nx * r1, q.y1 - ny * r1);
          g.lineTo(q.x1 + nx * r1, q.y1 + ny * r1);
          g.closePath();
          // Round where the path itself bends or ends, and even where only something stands before it.
          for (const [is, x, y, r] of [
            [q.from <= 1e-6, q.x0, q.y0, r0],
            [q.to >= end - 1e-6, q.x1, q.y1, r1],
          ] as const) {
            if (!is) continue;
            g.moveTo(x + r, y);
            g.arc(x, y, r, 0, 2 * Math.PI);
          }
        });
      }
    }
    // Seen from far it is too narrow to be more than a glow.
    const clear = widest > core / 2 + 1.5 ? Math.min(1, Math.max(0, (widest - 5) / 7)) : 0;
    if (clear > 0.004) {
      g.fillStyle = this.shade(gold, 1, 0.12 * clear);
      g.fill(bands[1]);
      g.fillStyle = this.shade(gold, 1, 0.1 * clear);
      g.fill(bands[0]);
      this.outline(bands[1], this.shade(gold, 1), 0.5 * clear);
    }
    g.lineCap = "butt";
    const stroke = (path: Path2D, c: THREE.Color, wide: number, o: number) => {
      if (o <= 0.004) return;
      g.lineWidth = wide;
      g.strokeStyle = this.shade(c, 1, Math.min(1, o));
      g.stroke(path);
    };
    for (const [k, path] of rows) {
      const o = k / 12;
      if (!plain) {
        for (const [far, much] of [
          [1, 0.12],
          [0.62, 0.22],
          [0.32, 0.4],
        ] as const)
          stroke(path, gold, core + 2 * halo * far, glow * much * o);
        stroke(path, dark, core + 2.5, edge * o);
      }
      stroke(path, gold, core, o);
      stroke(path, bright, core * 0.42, spark * o);
    }
  }

  private dots(m: Dots) {
    const n = m.geometry.instanceCount;
    if (!n) return;
    const g = this.pen;
    const u = m.material.uniforms as Uniforms;
    const v = (k: string) => u[k]!.value as number;
    const [a, life] = [Sketch.of(m, "a"), Sketch.of(m, "life")];
    const [now, since, fresh, radius, line, level, wash] = [shared.now.value, v("since"), v("fresh"), v("radius"), v("line"), v("level"), v("wash")];
    const off = new THREE.Vector3().setFromMatrixPosition(m.matrixWorld);
    const rows = new Map<number, Path2D>();
    for (let i = 0; i < n; i++) {
      if (life[i * 3]! > now || life[i * 3]! <= since) continue;
      const [x, y, z] = [a[i * 4]! + off.x, a[i * 4 + 1]! + off.y, a[i * 4 + 2]! + off.z];
      const c = this.at(x, y, z);
      if (c[3] <= 0) continue;
      const wide = life[i * 3 + 1]!;
      if (!(line && wide) && m.material.depthTest && !this.open(c[0], c[1], c[2])) continue;
      const glow = Math.round(4 * Math.max(life[i * 3 + 2]!, fresh > 0 ? Math.min(1, Math.max(0, 1 - (now - life[i * 3]!) / fresh)) : 0));
      let path = rows.get(glow);
      if (!path) rows.set(glow, (path = new Path2D()));
      if (level > 0.5 && wide > 0) this.round(path, x, y, z, wide);
      else {
        const r = wide > 0 ? wide * this.scale(c[3]) : radius;
        path.moveTo(c[0] + r, c[1]);
        path.arc(c[0], c[1], r, 0, 2 * Math.PI);
      }
    }
    for (const [glow, path] of rows) {
      const o = v("alpha") + (Math.min(1, v("alpha") * 2.4) - v("alpha")) * (glow / 4);
      const c = u.color!.value.clone().lerp(u.bright!.value, glow / 4);
      if (line) {
        if (wash) {
          g.fillStyle = this.shade(c, 1, wash);
          g.fill(path);
        }
        g.lineWidth = line;
        g.strokeStyle = this.shade(c, 1, o);
        g.stroke(path);
      } else {
        g.fillStyle = this.shade(c, 1, o);
        g.fill(path);
      }
    }
  }

  // A circle that lies level.
  private round(path: Path2D, x: number, y: number, z: number, r: number): boolean {
    const p = TURN.map(([c, s]) => this.at(x + r * c, y + r * s, z));
    if (p.some((q) => q[3] <= 0)) return false;
    p.forEach((q, i) => (i ? path.lineTo(q[0], q[1]) : path.moveTo(q[0], q[1])));
    path.closePath();
    return true;
  }

  private knots(m: Knots) {
    const n = m.geometry.instanceCount;
    if (!n) return;
    const g = this.pen;
    const u = m.material.uniforms as Uniforms;
    const [a, kind] = [Sketch.of(m, "a"), Sketch.of(m, "kind")];
    const off = new THREE.Vector3().setFromMatrixPosition(m.matrixWorld);
    for (let i = 0; i < n; i++) {
      const r = kind[i * 2]!;
      const c = this.at(a[i * 4]! + off.x, a[i * 4 + 1]! + off.y, a[i * 4 + 2]! + off.z);
      if (r <= 0 || c[3] <= 0 || !this.open(c[0], c[1], c[2])) continue;
      const ball = (wide: number, fill: string | CanvasGradient) => {
        g.beginPath();
        g.arc(c[0], c[1], wide, 0, 2 * Math.PI);
        g.fillStyle = fill;
        g.fill();
      };
      if (kind[i * 2 + 1]! > 0.5) {
        const s = g.createRadialGradient(c[0], c[1], r, c[0], c[1], r * 3.2);
        s.addColorStop(0, this.shade(u.color!.value, 1, 0.99 * u.glow!.value));
        s.addColorStop(0.4, this.shade(u.color!.value, 1, 0.3 * u.glow!.value));
        s.addColorStop(1, this.shade(u.color!.value, 1, 0));
        ball(r * 3.2, s);
        const t = g.createRadialGradient(c[0], c[1], r * 0.25, c[0], c[1], r);
        t.addColorStop(0, this.shade(u.bright!.value, 1));
        t.addColorStop(1, this.shade(u.color!.value, 1));
        ball(r, t);
      } else {
        ball(r, this.shade(u.bright!.value, 1));
        ball(Math.max(0, r - 1.5), this.shade(u.dark!.value, 1));
      }
    }
  }

  private hoop(m: Hoop) {
    const g = this.pen;
    const u = m.material.uniforms as Uniforms;
    const v = (k: string) => u[k]!.value as number;
    const at = new THREE.Vector3().setFromMatrixPosition(m.matrixWorld);
    const r = m.getWorldScale(new THREE.Vector3()).x / 2;
    const c = this.at(at.x, at.y, at.z);
    if (c[3] <= 0) return;
    const path = new Path2D();
    if (!this.round(path, at.x, at.y, at.z, r)) return;
    const open = this.open(c[0], c[1], c[2]);
    if (v("hidden")) {
      if (open) return;
      g.lineWidth = 1.5;
      g.strokeStyle = this.shade(u.color!.value, 1, 0.5);
      return void g.stroke(path);
    }
    if (!open) return;
    // Inside the ground is calm, and around the hoop is its shine.
    g.fillStyle = this.shade(u.dark!.value, 1, v("goal") ? 0.62 : 0.86);
    g.fill(path);
    for (const [wide, much] of [
      [13, 0.12],
      [7, 0.2],
    ] as const) {
      g.lineWidth = wide;
      g.strokeStyle = this.shade(u.color!.value, 1, v("glow") * much * (v("goal") ? 1.4 : 1));
      g.stroke(path);
    }
    g.lineWidth = 1.7;
    g.strokeStyle = this.shade(u.color!.value.clone().lerp(u.bright!.value, 0.3), 1);
    g.stroke(path);
    const wave = v("wave");
    if (wave <= 1e-4 || wave >= 1) return;
    // A ring that goes out when the light of a new path arrives.
    const ring = new Path2D();
    this.round(ring, at.x, at.y, at.z, r * (1 + 0.92 * wave));
    g.strokeStyle = this.shade(u.color!.value, 1, 1 - wave);
    g.stroke(ring);
  }

  private ray(m: Ray) {
    const g = this.pen;
    const u = m.material.uniforms;
    const [foot, knot, top] = [u.foot!.value as THREE.Vector3, u.knot!.value as number, u.top!.value as number];
    const color = u.color!.value as THREE.Color;
    const lift = m.getWorldPosition(new THREE.Vector3()).z;
    const draw = (z0: number, z1: number, from: number, to: number) => {
      const [a, b] = [this.at(foot.x, foot.y, z0 + lift), this.at(foot.x, foot.y, z1 + lift)];
      if (a[3] <= 0 || b[3] <= 0 || Math.hypot(a[0] - b[0], a[1] - b[1]) < 2) return;
      for (const p of this.pieces(a, b, false, false)) {
        const s = g.createLinearGradient(a[0], a[1], b[0], b[1]);
        s.addColorStop(0, this.shade(color, 1, from));
        s.addColorStop(1, this.shade(color, 1, to));
        g.strokeStyle = s;
        g.lineWidth = 1.8;
        g.lineCap = "butt";
        g.beginPath();
        g.moveTo(p[0], p[1]);
        g.lineTo(p[2], p[3]);
        g.stroke();
      }
    };
    if (knot > foot.z) draw(foot.z, knot, 0.3, 0.8);
    if (top > knot) draw(knot, top, 0.8, 0);
  }

  // The vehicle: the four rings of its rotors, their arms and its hull, as it lies in the air.
  private craft(o: THREE.Object3D) {
    const g = this.pen;
    const p = new THREE.Vector3();
    const at = (x: number, y: number, z: number) => {
      p.set(x, y, z).applyMatrix4(o.matrixWorld);
      return this.at(p.x, p.y, p.z);
    };
    const mid = at(0, 0, 0);
    if (mid[3] <= 0 || !this.open(mid[0], mid[1], mid[2])) return;
    const size = this.scale(mid[3]) * o.scale.x;
    const ring = (x: number, y: number, z: number, a: number, b: number) => {
      const path = new Path2D();
      TURN.forEach(([c, s], i) => {
        const q = at(x + a * c, y + b * s, z);
        if (i) path.lineTo(q[0], q[1]);
        else path.moveTo(q[0], q[1]);
      });
      path.closePath();
      return path;
    };
    const [clay, dark] = [new THREE.Color("#d9dade"), new THREE.Color("#2a2a2c")];
    g.lineCap = "round";
    for (const x of [-0.52, 0.52])
      for (const y of [-0.52, 0.52]) {
        const [a, b] = [at(0, 0, 0.02), at(x, y, 0.02)];
        g.beginPath();
        g.moveTo(a[0], a[1]);
        g.lineTo(b[0], b[1]);
        for (const [c, wide] of [
          [dark, 0.13],
          [clay, 0.08],
        ] as const) {
          g.strokeStyle = this.shade(c, 1);
          g.lineWidth = Math.max(0.8, wide * size);
          g.stroke();
        }
        const path = ring(x, y, 0.06, 0.3, 0.3);
        g.fillStyle = this.shade(dark, 1, 0.35);
        g.fill(path);
        g.lineWidth = Math.max(0.9, 0.05 * size);
        g.strokeStyle = this.shade(clay, 1);
        g.stroke(path);
      }
    const hull = ring(0, 0, 0.04, 0.35, 0.19);
    g.fillStyle = this.shade(clay, 1);
    g.fill(hull);
    g.fillStyle = this.shade(dark, 1);
    g.fill(ring(0.26, 0, 0.06, 0.07, 0.09));
  }
}

// The part of a line that lies within the box of the map, as two shares of its length.
function boxed(a: ArrayLike<number>, b: ArrayLike<number>): [number, number] | null {
  let [s, e] = [0, 1];
  for (let d = 0; d < 3; d++) {
    const [lo, hi, by] = [shared.low.value.getComponent(d), shared.high.value.getComponent(d), b[d]! - a[d]!];
    if (!by) {
      if (a[d]! < lo || a[d]! > hi) return null;
      continue;
    }
    const [p, q] = [(lo - a[d]!) / by, (hi - a[d]!) / by];
    [s, e] = [Math.max(s, Math.min(p, q)), Math.min(e, Math.max(p, q))];
  }
  return s < e ? [s, e] : null;
}

// The outline around some places.
function hull(p: Spot[]): Spot[] {
  const s = p.toSorted((a, b) => a[0] - b[0] || a[1] - b[1]);
  const half = (q: Spot[]) => {
    const out: Spot[] = [];
    for (const c of q) {
      while (out.length > 1) {
        const [a, b] = [out[out.length - 2]!, out[out.length - 1]!];
        if ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) > 0) break;
        out.pop();
      }
      out.push(c);
    }
    return out.slice(0, -1);
  };
  return [...half(s), ...half(s.toReversed())];
}
