// The bodies of a large map that stand still, drawn as one. Thousands of bodies on their own keep the processor busy
// with telling the graphics card about each of them, and the picture falls behind the pointer.
import * as THREE from "three";
import { Lines } from "./marks";

// From this many on it is worth it.
export const MANY = 200;

// Where the corners and the edges of a body lie in the whole.
type Part = { in: THREE.Mesh; at: number; n: number; line: number; lines: number };
export type Edges = { ends: Float32Array; life: Float32Array };

export class Mass {
  readonly group = new THREE.Group();
  readonly line = new Lines({ color: "#888", width: 1, alpha: 0.6, cap: true, lift: 1e-5, relief: true });
  private parts = new Map<THREE.Mesh, Part>();
  // One for each kind of wall, since each kind has a shader of its own.
  constructor(private walls: Record<string, THREE.Mesh<THREE.BufferGeometry, THREE.MeshLambertMaterial>>) {
    this.line.renderOrder = 5;
    for (const w of Object.values(walls)) {
      w.castShadow = w.receiveShadow = true;
      this.group.add(w);
    }
    this.group.add(this.line);
    this.group.visible = false;
  }

  has(b: THREE.Mesh) {
    return this.parts.has(b);
  }

  // Takes over the bodies that stand still. What a drag changes is drawn on its own until that is a good many: putting
  // everything together again at every move would cost more than it brings.
  set(still: THREE.Mesh[]) {
    if (still.length < MANY) {
      if (this.parts.size) this.fill([]);
    } else {
      const now = new Set(still);
      const gone = [...this.parts.keys()].filter((b) => !now.has(b));
      const loose = still.length - (this.parts.size - gone.length);
      if (gone.length + loose > MANY / 2) this.fill(still);
      else gone.forEach((b) => this.drop(b));
    }
    this.group.visible = this.parts.size > 0;
  }

  paint(wall: string, edge: string) {
    for (const w of this.meshes) w.material.color.set(wall);
    this.line.set("color", edge);
  }

  // The border at which bodies of a flat map end.
  clip(planes: THREE.Plane[] | null) {
    for (const { material: k } of this.meshes) if (!!k.clippingPlanes?.length !== !!planes) ((k.clippingPlanes = planes), (k.needsUpdate = true));
    this.line.set("boxed", planes ? 1 : 0);
  }

  private get meshes() {
    return Object.values(this.walls);
  }

  private fill(all: THREE.Mesh[]) {
    this.parts.clear();
    for (const [kind, w] of Object.entries(this.walls)) {
      const own = all.filter((b) => b.userData.kind === kind);
      const size = own.reduce((n, b) => n + b.geometry.getAttribute("position").count, 0);
      const [p, n] = [new Float32Array(size * 3), new Float32Array(size * 3)];
      let at = 0;
      for (const b of own) {
        const g = b.geometry;
        p.set(g.getAttribute("position").array, at * 3);
        n.set(g.getAttribute("normal").array, at * 3);
        const k = g.getAttribute("position").count;
        this.parts.set(b, { in: w, at, n: k, line: 0, lines: 0 });
        at += k;
      }
      w.geometry.dispose();
      w.geometry = new THREE.BufferGeometry();
      w.geometry.setAttribute("position", new THREE.BufferAttribute(p, 3));
      w.geometry.setAttribute("normal", new THREE.BufferAttribute(n, 3));
      w.visible = size > 0;
    }
    const count = all.reduce((n, b) => n + (b.userData.edges as Edges).life.length / 3, 0);
    const [ends, life] = [new Float32Array(count * 8), new Float32Array(count * 3)];
    let at = 0;
    for (const b of all) {
      const e = b.userData.edges as Edges;
      ends.set(e.ends, at * 8);
      life.set(e.life, at * 3);
      const k = e.life.length / 3;
      Object.assign(this.parts.get(b)!, { line: at, lines: k });
      at += k;
    }
    this.line.fill(ends, life);
  }

  // Leaves a gap where a body was: walls without an area, and edges that never come.
  private drop(b: THREE.Mesh) {
    const q = this.parts.get(b)!;
    this.parts.delete(b);
    const p = q.in.geometry.getAttribute("position") as THREE.BufferAttribute;
    p.array.fill(0, q.at * 3, (q.at + q.n) * 3);
    p.addUpdateRange(q.at * 3, q.n * 3);
    p.needsUpdate = true;
    const l = this.line.geometry.getAttribute("life") as THREE.BufferAttribute;
    for (let i = q.line; i < q.line + q.lines; i++) l.array[i * 3] = 3e9;
    l.addUpdateRange(q.line * 3, q.lines * 3);
    l.needsUpdate = true;
  }
}
