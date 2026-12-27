// The picture of the map: bodies, the record of a run, the path and the vehicle. It is drawn only when something
// has changed.
import * as THREE from "three";
import type { Flight, Map as Plan, Obstacle, Trace } from "../engine/types";
import { fileOf } from "./blob";
import { drone } from "./drone";
import { Beam, Dots, Hoop, Knots, Lines, Ray, shared, since } from "./marks";
import { Mass, type Edges } from "./mass";
import type { Means } from "./means";
import { Sketch, type Device } from "./sketch";
import { along, body, edges, floor, LAMP, moving, offset, pace, plan, side, span } from "./shape";

const themes = {
  dark: {
    floor: "#232427",
    rim: "#4a4a4e",
    still: "#8b8d92",
    moving: "#4f86b8",
    edge: "#c9ccd2",
    moved: "#a8d2f5",
    tree: "#c9cdd6",
    twin: "#8fa3b5",
    fresh: "#ffffff",
    gold: "#f6b93b",
    spark: "#fff4d2",
    shine: 0.9,
    // The middle of a light, and the rim and the inside of a bend.
    hot: "#fff4d2",
    knot: ["#fff4d2", "#0c0c0d"],
    glow: 0.42,
    case: "#0c0c0d",
    many: "#9a9ca2",
    first: "#c9ccd3",
    bad: "#ff7468",
    good: "#79c9a0",
    ice: "#a6dcff",
    sky: "#ffffff",
    ground: "#5a5c63",
    sun: 2.4,
    fill: 1.15,
    // The face of a body that is cut open.
    section: "#adb0b7",
    // The brightest and the darkest place of the light on the map, and the foot of a wall.
    lamp: [1.3, 0.55, 0.5],
    // How dark a shadow is.
    dusk: 0.86,
    lantern: 5,
  },
  light: {
    floor: "#f6f6f7",
    rim: "#a9abb0",
    still: "#b4b7be",
    moving: "#7fb2de",
    edge: "#75787f",
    moved: "#2f6ea6",
    tree: "#4c5058",
    twin: "#6e8396",
    fresh: "#000000",
    gold: "#dc9200",
    spark: "#ffe08a",
    shine: 0,
    hot: "#e9a312",
    knot: ["#ffffff", "#9a5f00"],
    glow: 0.26,
    case: "#ffffff",
    many: "#85888f",
    first: "#3f434b",
    bad: "#d33b30",
    good: "#1d8a57",
    ice: "#1773ad",
    sky: "#ffffff",
    ground: "#c9cbd1",
    sun: 1.9,
    fill: 1.9,
    section: "#5b5f68",
    lamp: [1.04, 0.86, 0.78],
    dusk: 0.5,
    lantern: 1.4,
  },
} as const;

export type Layers = { tree: boolean; samples: boolean; checks: boolean; tries: boolean; motion: boolean; sights: boolean; scales: boolean; touches: boolean };
// The radius of the hoops at the start and the goal, and that of the light in the goal, in pixels.
const HOOP = 11;
const LIGHT = 4.6;

// The radii that are drawn: the room of the vehicle, the length of a step, the search for neighbors, and the part of
// the map in which a better path can still lie; the middle two around every node, or only where the path has them.
export type Radii = { room: boolean; step: boolean; search: boolean; region: boolean; all: boolean };
export type Ring = { at: ArrayLike<number>; r: number; search?: boolean };
export type Way = ArrayLike<number>[];
type Hit = { x: number; y: number; ground: [number, number]; body: number | null; button: number; shift: boolean; ctrl: boolean; alt: boolean };
export type Hands = {
  down?: (h: Hit) => boolean;
  move?: (h: Hit) => void;
  up?: (h: Hit) => void;
  hover?: (h: Hit) => void;
  twice?: (h: Hit) => void;
  cursor?: string;
};

// A box of the window with a picture of its own: the same map, seen from the same place, with another tree and path.
type Box = { x: number; y: number; w: number; h: number };
type Tile = { now: number; own: (Lines | Beam)[]; tree: Lines; twin: Lines; path: Beam[] };

type View = { x: number; y: number; z: number; far: number; turn: number; tilt: number; free: boolean };
// From where the map is seen: enough for another stage to go on from there.
export type Pose = { map: Plan | null; view: View; all: boolean; chase: { turn: number } | null };

// Two trees in two tones, tested lines by their result.
function split(e: Float32Array, k: number, of: Float32Array, life: (i: number) => [number, number, number]) {
  const n = e.length / 8;
  let a = 0;
  for (let i = 0; i < n; i++) a += of[i * k + k - 1]! > 0.5 ? 0 : 1;
  const out = [new Float32Array(a * 8), new Float32Array(a * 3), new Float32Array((n - a) * 8), new Float32Array((n - a) * 3)] as const;
  const at = [0, 0];
  for (let i = 0; i < n; i++) {
    const s = of[i * k + k - 1]! > 0.5 ? 1 : 0;
    out[s * 2]!.set(e.subarray(i * 8, i * 8 + 8), at[s]! * 8);
    out[s * 2 + 1]!.set(life(i), at[s]!++ * 3);
  }
  return out;
}

// The light that falls on the map: a wide pool that lies toward the lamp and fades to the far corner, and how much of it
// is left there.
const lamp = { at: { value: new THREE.Vector2() }, far: { value: 1 }, least: { value: 0.6 }, most: { value: 1.2 } };
// How high the foot of a wall is dark, where little light comes between the bodies and the ground, and how dark it is.
const foot = { floor: { value: 0 }, high: { value: 1 }, dark: { value: 0.5 } };
// The raster that drawn corners snap to, on the ground while the map is edited: its width, how clear its lines are, and
// their color.
const raster = { cell: { value: 1 }, clear: { value: 0 }, color: { value: new THREE.Color() }, deck: { value: 0 } };
// A wall has a line at every floor, for the scale of a building seen from near. From far away, where the lines would run
// into each other, they fade.
const storey = { value: 4 };
// The face at which a body is cut. It is the far side of its walls, seen through the opening, in one even color.
const section = { value: new THREE.Color() };
function coat(kind: "ground" | "body" | "storeys") {
  // Without the dithering a soft light on a dark floor falls into bands.
  const k = new THREE.MeshLambertMaterial({ dithering: true });
  k.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, { lampAt: lamp.at, lampFar: lamp.far, lampLeast: lamp.least, lampMost: lamp.most });
    Object.assign(s.uniforms, { cell: raster.cell, clear: raster.clear, line: raster.color, deck: raster.deck });
    Object.assign(s.uniforms, { storey, footFloor: foot.floor, footHigh: foot.high, footDark: foot.dark, section });
    s.vertexShader = s.vertexShader
      .replace("#include <common>", "#include <common>\nvarying vec3 vPlace;\nvarying float vUp, vWall;")
      .replace(
        "#include <begin_vertex>",
        "#include <begin_vertex>\nvUp = position.z;\nvWall = 1. - abs(normal.z);\nvPlace = (modelMatrix * vec4(position, 1.)).xyz;",
      )
      // Where another body begins at the far wall of one that is cut open, both lie at the same depth, and the wall is seen.
      .replace(
        "#include <project_vertex>",
        `#include <project_vertex>
#ifdef DOUBLE_SIDED
      if (dot(normalMatrix * normal, isOrthographic ? vec3(0., 0., 1.) : -mvPosition.xyz) < 0.) gl_Position.z -= 2e-6 * gl_Position.w;
#endif`,
      );
    const walls = `
      // Little light comes to the foot of a wall.
      diffuseColor.rgb *= mix(1., mix(footDark, 1., smoothstep(0., footHigh, vPlace.z - footFloor)), vWall);`;
    const floors = `
      float up = vUp / storey, fine = fwidth(up);
      // A roof has no floors.
      if (fine > 1e-5) diffuseColor.rgb *= 1. - .34 * (1. - smoothstep(fine * .5, fine * 1.5, abs(fract(up - .5) - .5))) * clamp(1.25 - fine * 14., 0., 1.);`;
    // Every tenth line is always there, and those between them come as soon as there is room.
    const lines = `
      if (clear > 0.) {
        // The corners of a flat map are set on the tops of its bodies, a little over the ground: the lines are where the
        // eye sees that height through the ground.
        vec2 spot = vPlace.xy;
        if (!isOrthographic) spot = mix(cameraPosition.xy, spot, (vPlace.z + deck - cameraPosition.z) / (vPlace.z - cameraPosition.z));
        vec2 wide = max(fwidth(spot), vec2(1e-9));
        vec2 small = abs(fract(spot / cell - .5) - .5) * cell / wide, big = abs(fract(spot / cell / 10. - .5) - .5) * cell * 10. / wide;
        float room = smoothstep(7., 16., cell / max(wide.x, wide.y));
        float on = max(clamp(1. - min(big.x, big.y), 0., 1.), clamp(1. - min(small.x, small.y), 0., 1.) * room * .45);
        diffuseColor.rgb = mix(diffuseColor.rgb, line, on * clear);
      }`;
    s.fragmentShader = s.fragmentShader
      .replace(
        "#include <common>",
        "#include <common>\nvarying vec3 vPlace;\nvarying float vUp, vWall;\nuniform vec2 lampAt;\nuniform float storey, lampFar, lampLeast, lampMost, footFloor, footHigh, footDark, cell, clear, deck;\nuniform vec3 line, section;",
      )
      .replace("#include <opaque_fragment>", `#include <opaque_fragment>${kind === "ground" ? "" : "\nif (!gl_FrontFacing) gl_FragColor.rgb = section;"}`)
      .replace(
        "#include <color_fragment>",
        `#include <color_fragment>
      diffuseColor.rgb *= mix(lampMost, lampLeast, smoothstep(0., 1., distance(vPlace.xy, lampAt) / lampFar));${kind === "ground" ? lines : walls}${kind === "storeys" ? floors : ""}`,
      );
  };
  k.customProgramCacheKey = () => kind;
  return k;
}

// How much the camera sees from top to bottom, in degrees.
const LENS = 32;
// From where a map with height is seen at first, as turn and tilt, and the tilt of an eye that is nearly on the ground.
const CORNER = [-0.62, 0.72] as const;
const LEVEL = 1.5;

// The frame of a picture for a page: its size in pixels of the page, how many dots it is wide, and what is in it.
export type Frame = {
  wide: number;
  high: number;
  width: number;
  whole?: boolean;
  path?: boolean;
  near?: { at: ArrayLike<number>; wide: number };
  tile?: number;
};

export class Stage {
  readonly renderer: Device;
  readonly drawn = new Set<() => void>();
  hands: Hands = {};
  /** Gives an event on to the map. */
  pass: (e: WheelEvent | PointerEvent) => void = () => {};
  private scene = new THREE.Scene();
  private eye = new THREE.PerspectiveCamera(LENS, 1, 0.1, 1000);
  private flat = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1000);
  private sun = new THREE.DirectionalLight("#ffffff", 2);
  private sky = new THREE.HemisphereLight("#ffffff", "#888888", 1);
  private ground = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), coat("ground"));
  // The start and the goal shine on what is near them.
  private lanterns = [new THREE.PointLight("#fff"), new THREE.PointLight("#fff")] as const;
  private frame = new Lines({ color: "#888", width: 1, cap: false });
  private bodies = new THREE.Group();
  private marks = new THREE.Group();
  private tree = new Lines({ color: "#888", width: 1.15, alpha: 0.42, cap: false, fresh: 40, lift: 1e-5 });
  private twin = new Lines({ color: "#888", width: 1.15, alpha: 0.42, cap: false, fresh: 40, lift: 1e-5 });
  // The whole visibility graph, under the lines that its search has used.
  private sights = new Lines({ color: "#888", width: 1, alpha: 0.2, cap: false, lift: 0.5e-5 });
  private samples = new Dots({ color: "#888", radius: 1.7, alpha: 0.6, fresh: 12, lift: 1e-5 });
  private steps = new Dots({ color: "#888", line: 1, alpha: 0.32, passing: true, level: true, lift: 1e-5 });
  private tested = new Lines({ color: "#0a0", width: 1, alpha: 0.4, cap: false, passing: true, lift: 2e-5 });
  private refused = new Lines({ color: "#a00", width: 1.2, alpha: 0.55, cap: false, passing: true, lift: 2e-5 });
  private radii = new Dots({ color: "#888", line: 1.2, alpha: 0.5, passing: true, level: true, lift: 1e-5 });
  // The same around the places that matter, whatever moment is shown.
  private rings = new Dots({ color: "#888", bright: "#888", line: 1.2, alpha: 0.62, wash: 0.05, level: true, lift: 1e-5 });
  private region = new Lines({ color: "#888", width: 1.4, alpha: 0.7, cap: false, boxed: true });
  private tracks = new Lines({ color: "#888", width: 1.1, alpha: 0.5, boxed: true });
  private many = new Lines({ color: "#888", width: 1.4, alpha: 0.3 });
  private tries = new Lines({ color: "#888", width: 1.4, alpha: 0.35 });
  // The path before it was pulled tight, and fainter where a body hides it.
  private raw = new Lines({ color: "#888", width: 1.9, alpha: 0.9, dash: 8, lift: 2e-5, least: 1 });
  private shade = new Lines({ color: "#888", width: 1.6, alpha: 0.42, dash: 8, behind: true, least: 1 });
  // The path behind a body, faint, so that it is never lost.
  private ghost = new Beam({ width: 1.5, alpha: 0.6, behind: true });
  private path = new Beam({ width: 3, halo: 11, glow: 0.4, spark: 0.9, edge: 0.55, lift: 4e-5, least: 0.82 });
  private bends = new Knots({ lift: 5e-5 });
  // The edges that a tight path touches, each where it lies at the moment of its contact: bright, and fainter through bodies.
  private grips = new Lines({ color: "#fff", width: 3, lift: 6e-5, least: 0.4 });
  private gripped = new Lines({ color: "#fff", width: 1.4, alpha: 0.4, behind: true, least: 0.3 });
  // The contact that is looked at.
  private focus = new Dots({ color: "#fff", radius: 13, line: 1.6, alpha: 0.95, lift: 9e-5, depth: false });
  // The start and the goal: their hoops, the same behind bodies, their rays, and the light of the goal.
  private hoops = [new Hoop(false, false), new Hoop(true, false)] as const;
  private dim = [new Hoop(false, true), new Hoop(true, true)] as const;
  private rays = [new Ray(), new Ray()] as const;
  private light = new Knots({ lift: 9e-5 });
  // The light of a path that has just been found runs once from the start to the goal.
  private ran = 0;
  private craft = drone();
  private blades = this.craft.children.filter((c) => c.name === "blade");
  // The air as it drifts through the map, and where the vehicle broke.
  private air = new Lines({ color: "#888", width: 1.4, alpha: 0.55, cap: false });
  // Where the vehicle is, seen through whatever stands before it.
  private here = new Dots({ color: "#fff", radius: 12, line: 1.1, alpha: 0.8, lift: 8e-5, depth: false });
  private reach = Infinity;
  // How much of the ground the branches of the tree cover.
  private faint = 0.42;
  // Whether there is a vehicle to show at this time, and how fast it is.
  private flies = false;
  private pace = 0;
  // Whether the corridor of the vehicle is wanted.
  private wide = false;
  private wrecks = new Dots({ color: "#a00", radius: 3.6, alpha: 0.8, lift: 8e-5, depth: false });
  private crash = new Dots({ color: "#a00", radius: 9, line: 2, lift: 8e-5, depth: false });

  private tiles: Tile[] = [];
  private boxes: Box[] = [];
  // The box that the camera looks into, or none for the whole window.
  private into: Box | null = null;

  private map: Plan | null = null;
  // The sides of a flat map, from the west to the north, and the height at which a map in space is cut.
  private border = [new THREE.Vector3(1, 0, 0), new THREE.Vector3(-1, 0, 0), new THREE.Vector3(0, 1, 0), new THREE.Vector3(0, -1, 0)].map(
    (n) => new THREE.Plane(n),
  );
  private lid = [new THREE.Plane(new THREE.Vector3(0, 0, -1))];
  private solids: (THREE.Mesh | null)[] = [];
  // Those of a large map that stand still, in one.
  // The obstacles whose ways are drawn.
  private goes: Obstacle[] = [];
  private mass = new Mass({
    body: new THREE.Mesh(new THREE.BufferGeometry(), coat("body")),
    storeys: new THREE.Mesh(new THREE.BufferGeometry(), coat("storeys")),
  });
  private look: (typeof themes)["dark"] | (typeof themes)["light"] = themes.dark;
  private inset = { l: 0, r: 0, t: 0, b: 0 };
  private view: View = { x: 0, y: 0, z: 0, far: 100, turn: -0.6, tilt: 0.9, free: false };
  private goal: View | null = null;
  private asked = 0;
  private last = 0;
  private w = 1;
  private h = 1;
  private way: Way = [];
  private flight: Flight | null = null;
  // The camera goes with the vehicle, turned by so much from the view over its tail.
  private chase: { turn: number } | null = null;
  private lit = new Set<number>();
  private over: number | null = null;
  private watch: ResizeObserver;
  private touches = new Map<number, [number, number]>();
  private busy: "pan" | "turn" | "tool" | null = null;

  // Who draws: the graphics card, a program that does its work without one, or the pen of this page.
  constructor(
    private host: HTMLElement,
    readonly means: Means,
    gl: WebGL2RenderingContext | null = null,
  ) {
    if (means === "pen" || !gl) {
      this.renderer = new Sketch({ lamp, raster, storey, section });
      // Every body on its own: the pen has to know which one lies before which.
      this.mass.many = Infinity;
    } else {
      const r = new THREE.WebGLRenderer({ canvas: gl.canvas, context: gl, antialias: true, alpha: true });
      r.localClippingEnabled = true;
      r.shadowMap.enabled = true;
      r.shadowMap.type = THREE.PCFShadowMap;
      r.shadowMap.autoUpdate = false;
      this.renderer = r;
    }
    const c = this.renderer.domElement;
    c.style.cssText = "position:absolute;inset:0;width:100%;height:100%;touch-action:none;outline:none";
    host.prepend(c);
    this.eye.up.set(0, 0, 1);
    this.flat.up.set(0, 1, 0);
    this.sun.castShadow = true;
    this.sun.shadow.mapSize.setScalar(means === "card" ? 2048 : 1024);
    this.sun.shadow.bias = -0.0004;
    this.sun.shadow.radius = 2.4;
    this.ground.material.side = THREE.DoubleSide;
    // The lower side of a body that is cut open lies on the ground, and is seen.
    Object.assign(this.ground.material, { polygonOffset: true, polygonOffsetFactor: 1, polygonOffsetUnits: 1 });
    this.ground.receiveShadow = true;
    // Gold lies over everything else, and what comes later over what came before.
    const order = [
      this.radii,
      this.steps,
      this.sights,
      this.samples,
      this.twin,
      this.tree,
      this.tested,
      this.refused,
      this.tracks,
      this.many,
      this.tries,
      this.shade,
      this.raw,
      this.region,
      this.rings,
      ...this.rays,
      this.ghost,
      this.path,
      this.gripped,
      this.grips,
      this.bends,
      this.focus,
      ...this.dim,
      ...this.hoops,
      this.light,
      this.air,
      this.wrecks,
      this.here,
      this.crash,
    ];
    order.forEach((o, i) => ((o.renderOrder = 10 + i), (o.visible = false)));
    this.marks.add(...order, this.craft);
    this.craft.name = "craft";
    this.craft.visible = false;
    this.scene.add(this.sky, this.sun, this.sun.target, ...this.lanterns, this.ground, this.frame, this.bodies, this.mass.group, this.marks);
    this.watch = new ResizeObserver(() => this.resize());
    this.watch.observe(host);
    this.resize();
    this.listen(c);
    // A browser may take the drawing device away, such as after the computer slept. Whoever has made this stage makes
    // another one. A plain canvas comes back by itself, and empty.
    c.addEventListener("webglcontextlost", this.fallen);
    c.addEventListener("contextrestored", () => this.draw());
  }

  /** The drawing device is gone. */
  onlost: () => void = () => {};
  private fallen = () => this.onlost();

  end() {
    this.watch.disconnect();
    cancelAnimationFrame(this.asked);
    const r = this.renderer;
    r.domElement.removeEventListener("webglcontextlost", this.fallen);
    r.dispose();
    // A browser keeps only a few devices, and would hold this one until its canvas is forgotten.
    if (r instanceof THREE.WebGLRenderer) r.forceContextLoss();
    r.domElement.remove();
  }

  // From where the map is seen. On another map it means nothing.
  get pose(): Pose {
    return { map: this.map, view: { ...(this.goal ?? this.view) }, all: this.all, chase: this.chase };
  }
  set pose(p: Pose) {
    if (p.map !== this.map) return;
    this.goal = null;
    Object.assign(this, { view: { ...p.view }, all: p.all, chase: p.chase });
    this.corridor();
    this.draw();
  }

  // ---- what is shown

  theme(name: "dark" | "light") {
    const c = (this.look = themes[name]);
    this.sky.color.set(c.sky);
    this.sky.groundColor.set(c.ground);
    this.sky.intensity = c.fill;
    this.sun.intensity = c.sun;
    this.ground.material.color.set(c.floor);
    [lamp.most.value, lamp.least.value, foot.dark.value] = c.lamp;
    this.sun.shadow.intensity = c.dusk;
    raster.color.value.set(c.rim);
    section.value.set(c.section);
    this.lanterns.forEach((l) => l.color.set(c.gold));
    this.hang();
    this.frame.set("color", c.rim);
    for (const [m, k, b] of [
      [this.tree, c.tree, c.fresh],
      [this.twin, c.twin, c.fresh],
      [this.sights, c.tree, c.tree],
      [this.samples, c.tree, c.fresh],
      [this.steps, c.tree, c.tree],
      [this.tested, c.good, c.good],
      [this.refused, c.bad, c.bad],
      [this.radii, c.ice, c.ice],
      [this.tracks, c.moved, c.moved],
      [this.many, c.many, c.many],
      [this.tries, c.gold, c.gold],
      [this.raw, c.first, c.first],
      [this.shade, c.first, c.first],
      [this.rings, c.tree, c.ice],
      [this.region, c.fresh, c.fresh],
      [this.air, c.moved, c.moved],
      [this.here, c.fresh, c.fresh],
      [this.grips, c.ice, c.ice],
      [this.gripped, c.ice, c.ice],
      [this.focus, c.fresh, c.fresh],
      [this.wrecks, c.bad, c.bad],
      [this.crash, c.bad, c.bad],
      ...this.tiles.flatMap((t) => [
        [t.tree, c.tree, c.fresh],
        [t.twin, c.twin, c.fresh],
      ]),
    ] as [Lines | Dots, string, string][]) {
      m.set("color", k);
      m.set("bright", b);
    }
    for (const g of [this.path, this.ghost, this.bends, this.light, ...this.tiles.flatMap((t) => t.path)]) {
      g.set("color", c.gold);
      g.set("bright", c.spark);
      g.set("dark", c.case);
    }
    for (const b of [this.path, ...this.tiles.map((t) => t.path[1]!)]) (b.set("glowing", c.glow), b.set("spark", c.shine));
    for (const { material } of [...this.hoops, ...this.dim, ...this.rays, this.light]) {
      const u = material.uniforms;
      u.color!.value.set(c.gold);
      u.bright?.value.set(c.hot);
      u.dark?.value.set(c.floor);
      u.glow!.value = c.glow;
    }
    this.bends.set("bright", c.knot[0]);
    this.bends.set("dark", c.knot[1]);
    this.paint();
    this.draw();
  }

  // Hangs the lanterns a little over the start and the goal, so that the ground around them is lit as well.
  private hang() {
    const m = this.map;
    if (!m) return;
    const over = side(m) * 0.035;
    this.lanterns.forEach((l, i) => {
      const p = i ? m.goal : m.start;
      l.position.set(p[0]!, p[1]!, (m.dim === 3 ? p[2]! : 0) + over);
      l.distance = side(m) * 0.24;
      l.intensity = this.look.lantern * over ** 2;
    });
  }

  setMap(m: Plan) {
    const old = this.map;
    this.map = m;
    storey.value = side(m) / 65;
    // Bodies whose obstacle is the same object stay as they are: a map of thousands is edited one by one.
    const kept = new Map<object, THREE.Mesh | null>();
    if (old && old.dim === m.dim && old.area === m.area) old.obstacles.forEach((o, i) => kept.set(o, this.solids[i] ?? null));
    const used = new Set<THREE.Mesh | null>();
    this.solids = m.obstacles.map((o) => {
      let b = kept.get(o);
      if (b === undefined || used.has(b)) {
        const g = body(m, o);
        const kind = m.dim === 3 && o.kind === "building" ? "storeys" : "body";
        b = g && new THREE.Mesh(g, coat(kind));
        if (b) {
          b.castShadow = b.receiveShadow = true;
          Object.assign(b.userData, { kind, edges: edges(m, o, g!) });
        }
      }
      if (b) used.add(b);
      return b;
    });
    for (const b of this.bodies.children.slice() as THREE.Mesh[])
      if (!used.has(b)) {
        b.geometry.dispose();
        for (const l of b.children as Lines[]) l.geometry.dispose();
        this.bodies.remove(b);
      }
    this.solids.forEach((b, i) => {
      if (!b) return;
      b.userData.at = i;
      if (b.parent !== this.bodies) this.bodies.add(b);
    });
    this.mass.set(this.solids.filter((b, i): b is THREE.Mesh => !!b && !(m.obstacles[i]!.motion && moving(m))));

    const [lo, hi] = m.area;
    const z = floor(m);
    this.ground.scale.set(hi[0]! - lo[0]!, hi[1]! - lo[1]!, 1);
    this.ground.position.set((lo[0]! + hi[0]!) / 2, (lo[1]! + hi[1]!) / 2, z);
    this.ground.userData = { ground: true, flat: m.dim === 2 };
    const p = [lo[0]!, lo[1]!, hi[0]!, hi[1]!];
    const ring = (h: number) => [
      [p[0]!, p[1]!, h],
      [p[2]!, p[1]!, h],
      [p[2]!, p[3]!, h],
      [p[0]!, p[3]!, h],
      [p[0]!, p[1]!, h],
    ];
    const posts = m.dim === 3 ? [0, 1, 2, 3].map((i) => [ring(z)[i]!, ring(hi[2]!)[i]!]) : [];
    this.frame.chains(m.dim === 3 ? [ring(z), ring(hi[2]!), ...posts] : [ring(0)]);
    this.frame.set("alpha", m.dim === 3 ? 0.55 : 1);
    // Marks of a flat map lie on the bodies' tops, where nothing hides them.
    this.marks.position.z = m.dim === 2 ? side(m) * 0.0225 : 0;
    raster.deck.value = this.marks.position.z;

    // Nothing is drawn beyond the border of a flat map. In space a body that comes in from outside stays whole.
    const e = side(m) * 1e-6;
    shared.low.value.set(p[0]! - e, p[1]! - e, z - side(m));
    shared.high.value.set(p[2]! + e, p[3]! + e, (m.dim === 3 ? hi[2]! : 0) + side(m));
    [-p[0]!, p[2]!, -p[1]!, p[3]!].forEach((c, i) => (this.border[i]!.constant = c));
    this.trim();

    const mid = this.ground.position;
    const r = Math.hypot(hi[0]! - lo[0]!, hi[1]! - lo[1]!, m.dim === 3 ? hi[2]! - z : 0) / 2;
    // Lower over a flat map, whose bodies are low: their shadows are what shows that they stand on it.
    const slant = m.dim === 3 ? 1.05 : 1.25;
    this.sun.position.set(mid.x + r * slant * LAMP[0], mid.y + r * slant * LAMP[1], mid.z + r * 2);
    const wide = side(m);
    lamp.at.value.set(mid.x + r * 0.42 * LAMP[0], mid.y + r * 0.42 * LAMP[1]);
    lamp.far.value = r * 1.45;
    foot.floor.value = z;
    foot.high.value = m.dim === 3 ? Math.max(wide * 0.02, (hi[2]! - z) * 0.3) : wide * 0.02;
    this.hang();
    this.sun.target.position.copy(mid);
    const s = this.sun.shadow.camera;
    [s.left, s.right, s.top, s.bottom, s.near, s.far] = [-r * 1.05, r * 1.05, r * 1.05, -r * 1.05, r * 0.2, r * 5];
    s.updateProjectionMatrix();
    this.sun.shadow.normalBias = r * 0.002;

    const from = [...m.start, 0].slice(0, 3);
    const to = [...m.goal, 0].slice(0, 3);
    this.light.fill(new Float32Array([...to, 0]), new Float32Array([LIGHT, 1]));
    [from, to].forEach((q, i) => {
      for (const h of [this.hoops[i]!, this.dim[i]!]) (h.position.set(q[0]!, q[1]!, q[2]!), (h.visible = true));
      const u = this.rays[i]!.material.uniforms;
      u.foot!.value.set(q[0], q[1], z);
      u.knot!.value = q[2];
      this.rays[i]!.visible = true;
    });
    // Vehicles behind each other share a line: the longest one of those that lie on each other is enough. Their ways
    // stay as they are while something else is drawn.
    const goes = moving(m) ? m.obstacles.filter((o) => o.motion) : [];
    const same = old && old.dim === m.dim && old.area === m.area && old.duration === m.duration;
    if (!same || goes.length !== this.goes.length || goes.some((o, i) => o !== this.goes[i]))
      this.tracks.chains(
        lanes(
          goes.map((o) => {
            const way = o.motion!;
            const q = plan(o);
            const c = [0, 1].map((d) => (Math.min(...q.map((x) => x[d]!)) + Math.max(...q.map((x) => x[d]!))) / 2);
            const h = m.dim === 3 ? (span(m, o)[0] + span(m, o)[1]) / 2 : 0;
            const ts = "velocity" in way ? [0, m.duration!] : [0, ...way.path.map((k) => k.t).filter((t) => t > 0 && t < m.duration!), m.duration!];
            return ts.map((t) => offset(way, t)).map((d) => [c[0]! + d[0], c[1]! + d[1], h + d[2]]);
          }),
          side(m) * 0.002,
        ),
      );
    this.goes = goes;
    // Things near the time that is shown stand out within a tenth of the whole time.
    shared.fade.value = moving(m) ? m.duration! / 10 : 0;
    this.path.set("passed", moving(m) ? 0.55 : 0);
    this.paint();
    this.move();
    if (!old || old.dim !== m.dim) this.view.free = m.dim === 3;
    if (!old) this.fit(false);
    this.draw();
  }

  // Cuts the bodies of a map in space off above a height, or nowhere.
  setCut(z = Infinity) {
    shared.cut.value = z;
    // A roof that ends at this height is still whole.
    this.lid[0]!.constant = z + (this.map ? side(this.map) * 1e-6 : 0);
    this.trim();
    this.renderer.shadowMap.needsUpdate = true;
    this.draw();
  }

  // Where bodies end: at the border of a flat map, or at the height of the cut.
  private trim() {
    if (!this.map) return;
    const open = this.map.dim === 3 && shared.cut.value < Infinity;
    const planes = this.map.dim === 2 ? this.border : open ? this.lid : null;
    this.mass.line.set("boxed", this.map.dim === 2 ? 1 : 0);
    for (const b of [...this.solids, ...this.mass.meshes]) {
      const k = b?.material as THREE.MeshLambertMaterial | undefined;
      if (!k || k.clippingPlanes === planes) continue;
      // Through the opening one sees the far walls from within. The shadow is that of what is left.
      Object.assign(k, { clippingPlanes: planes, clipShadows: open, side: open ? THREE.DoubleSide : THREE.FrontSide, shadowSide: THREE.BackSide });
      // Without it the border of the cut is a staircase.
      k.alphaToCoverage = open;
      k.needsUpdate = true;
    }
  }

  // The raster of a map that is edited, or none.
  setRaster(cell: number) {
    if (cell) raster.cell.value = cell;
    raster.clear.value = cell ? 0.42 : 0;
    this.draw();
  }

  setLayers(l: Layers) {
    const has = (o: Lines | Dots) => o.geometry.instanceCount > 0;
    for (const t of this.tiles) [t.tree, t.twin].forEach((o) => (o.visible = l.tree && has(o)));
    this.tree.visible = l.tree && has(this.tree);
    this.twin.visible = l.tree && has(this.twin);
    this.sights.visible = l.sights && has(this.sights);
    this.samples.visible = l.samples && has(this.samples);
    this.tested.visible = l.checks && has(this.tested);
    this.refused.visible = l.checks && has(this.refused);
    this.tries.visible = l.tries && has(this.tries);
    this.tracks.visible = l.motion && has(this.tracks);
    this.draw();
  }

  private grow(t: Trace, tree: Lines, twin: Lines) {
    const [a, al, b, bl] = split(t.ends, 3, t.life, (i) => [t.life[i * 3]!, t.life[i * 3 + 1]!, 0]);
    tree.fill(a, al);
    twin.fill(b, bl);
    // The more lines there are, the fainter each: a tree stays a texture behind the path.
    const n = t.life.length / 3;
    this.faint = Math.max(0.2, Math.min(0.42, 0.42 * (700 / Math.max(1, n)) ** 0.4));
    for (const l of [tree, twin]) l.set("alpha", this.faint);
  }

  // `playing` while a moment of the search is shown: then the radii belong to the nodes that are being made.
  setRadii(r: Radii, playing: boolean, rings: Ring[], region: number[][][]) {
    const has = (o: Dots) => o.geometry.instanceCount > 0;
    const m = this.map!;
    this.steps.visible = r.step && (playing || r.all) && has(this.steps);
    this.radii.visible = r.search && (playing || r.all) && has(this.radii);
    this.rings.fill(
      new Float32Array(rings.flatMap((q) => [q.at[0]!, q.at[1]!, q.at[2] ?? 0, 0])),
      new Float32Array(rings.flatMap((q) => [0, q.r, q.search ? 1 : 0])),
    );
    // Lines fade with their time; these belong to the one that is shown.
    // In space it would be cut to pieces by the bodies, so there it is drawn through them, and fainter.
    this.region.material.depthTest = m.dim === 2;
    this.region.set("alpha", m.dim === 2 ? 0.7 : region.length > 5 ? 0.3 : 0.45);
    this.region.chains(region.map((c) => c.map((q) => [q[0]!, q[1]!, q[2]!, shared.clock.value])));
    this.wide = r.room;
    this.corridor();
    this.draw();
  }

  // The width that the vehicle needs, on both sides of the path. From right behind the vehicle it would cover the
  // street.
  private corridor() {
    const v = this.wide && !this.chase ? this.map!.vehicle : { radius: 0, margin: 0 };
    for (const b of [this.path, ...this.tiles.map((t) => t.path[1]!)]) {
      b.set("reach", v.radius);
      b.set("margin", v.margin);
    }
  }

  // The record of a run; step is the greatest length of a branch.
  setTrace(t: Trace | null, step = 0) {
    const none = new Float32Array(0);
    if (!t) {
      for (const l of [this.tree, this.twin, this.sights, this.tested, this.refused]) l.fill(none);
      for (const d of [this.samples, this.steps, this.radii]) d.fill(none);
      return this.draw();
    }
    this.grow(t, this.tree, this.twin);
    this.sights.fill(t.sights);
    // Of a graph with many lines each is fainter, or they would run into one surface.
    this.sights.set("alpha", Math.max(0.07, Math.min(0.24, 60 / Math.sqrt(Math.max(1, t.sights.length / 8)) / 40)));
    const [c, cl, d, dl] = split(t.checks, 2, t.checked, (i) => [t.checked[i * 2]!, 2e9, 0]);
    this.refused.fill(c, cl);
    this.tested.fill(d, dl);
    const n = t.sampled.length;
    const life = new Float32Array(n * 3);
    const wide = new Float32Array(n * 3);
    for (let i = 0; i < n; i++) {
      life[i * 3] = wide[i * 3] = t.sampled[i]!;
      wide[i * 3 + 1] = step;
    }
    this.samples.fill(t.samples, life);
    // The circle of a step lies around the node that the new branch grows from.
    const m = t.life.length / 3;
    const from = new Float32Array(m * 4);
    const born = new Float32Array(m * 3);
    for (let i = 0; i < m; i++) {
      from.set(t.ends.subarray(i * 8, i * 8 + 4), i * 4);
      born[i * 3] = t.life[i * 3]!;
      born[i * 3 + 1] = step;
    }
    if (step > 0) this.steps.fill(from, born);
    else this.steps.fill(none);
    const r = new Float32Array((t.ringed.length / 2) * 3);
    for (let i = 0; i < t.ringed.length / 2; i++) ((r[i * 3] = t.ringed[i * 2]!), (r[i * 3 + 1] = t.ringed[i * 2 + 1]!));
    this.radii.fill(t.rings, r);
    this.draw();
  }

  // The moment that is shown; passing marks are kept for a number of moments, or all at the end.
  setMoment(at: number, keep: number) {
    shared.now.value = at;
    since.value = at - keep;
    this.draw();
  }

  // `bends` are where the marks of the corners stand; where a path has arcs they lie on these.
  setPath(p: Way, raw: Way = [], tries: Way[] = [], bends: Way = p.slice(1, -1)) {
    this.way = p;
    for (const l of [this.ghost, this.path]) l.chain(p);
    for (const l of [this.raw, this.shade]) l.chain(raw);
    this.tries.chains(tries);
    // Inner corners only, and none where there are so many that they would hide the line.
    const n = bends.length > 78 ? 0 : bends.length;
    const at = new Float32Array(n * 4);
    // A path along the nodes of a tree has many of them: smaller ones do not hide the line.
    const small = n > 10;
    const kind = new Float32Array(n * 2);
    for (let i = 0; i < n; i++) (at.set([bends[i]![0]!, bends[i]![1]!, bends[i]![2] ?? 0, 0], i * 4), (kind[i * 2] = small ? 2.6 : 3.8));
    this.bends.fill(at, kind);
    this.move();
    this.draw();
  }

  // The contacts of a path: the place and the time of each, and the edge that it lies on at that time. One of them may be
  // the one that is looked at.
  setContacts(of: { at: ArrayLike<number>; line: readonly [ArrayLike<number>, ArrayLike<number>] }[], at: number | null = null) {
    const ends = of.map((c) => c.line.map((p) => [p[0]!, p[1]!, p[2] ?? 0, c.at[3] ?? 0]));
    for (const l of [this.grips, this.gripped]) l.chains(ends);
    const c = at === null ? undefined : of[at];
    this.focus.fill(new Float32Array(c ? [c.at[0]!, c.at[1]!, c.at[2] ?? 0, 0] : []));
    this.draw();
  }

  // Goes close to a point, so that about `wide` units of the map around it are seen. The direction of the eye stays.
  visit(p: ArrayLike<number>, wide: number, smooth = true) {
    const m = this.map;
    if (!m) return;
    this.setChase(false);
    this.all = false;
    this.framed = null;
    const { w, h } = this.room;
    // Units over the height of the window, or for the eye the distance at which it sees as many.
    const tall = (wide * this.h) / Math.max(1, Math.min(w, h));
    const v = { ...this.view, x: p[0]!, y: p[1]!, z: m.dim === 3 ? p[2]! : floor(m) };
    this.go({ ...v, far: v.free ? tall / (2 * Math.tan((LENS * Math.PI) / 360)) : tall }, smooth);
  }

  // Lets the light run along the path that is shown.
  run() {
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    this.ran = performance.now();
    this.path.set("head", 0);
    this.draw();
  }

  // Over a tree the paths of other runs are clearly lighter than its branches, which step back for them.
  setMany(p: Way[]) {
    this.many.chains(p);
    this.many.set("alpha", Math.max(0.16, Math.min(0.7, 12 / Math.max(1, p.length))));
    for (const l of [this.tree, this.twin]) l.set("alpha", this.faint * (p.length ? 0.45 : 1));
    this.draw();
  }

  setFlight(f: Flight | null) {
    this.flight = f && f.track.length > 1 ? f : null;
    const c = this.flight?.contacts.find((x) => x.t === f!.broken);
    this.crash.fill(c ? new Float32Array([...c.at, 0]) : new Float32Array(0));
    this.move();
    this.draw();
  }

  // Places at which other flights ended.
  setWrecks(at: ArrayLike<number>[]) {
    this.wrecks.fill(new Float32Array(at.flatMap((p) => [p[0]!, p[1]!, p[2]!, 0])));
    this.draw();
  }

  // Goes with the vehicle, or back to the whole map.
  setChase(on: boolean) {
    if (on === !!this.chase) return;
    this.chase = on ? { turn: 0 } : null;
    this.corridor();
    this.goal = null;
    if (on) {
      const m = this.map!;
      if (this.view.free) this.view.tilt = 1.3;
      this.view.far = Math.max(side(m) * (this.view.free ? 0.045 : 0.3), m.vehicle.radius * (this.view.free ? 15 : 26));
      this.move();
      this.draw();
    } else this.fit();
  }

  get chasing() {
    return !!this.chase;
  }

  setClock(t: number) {
    shared.clock.value = t;
    this.move();
    this.draw();
  }

  pick(list: Iterable<number>) {
    this.lit = new Set(list);
    this.paint();
    this.draw();
  }

  // ---- the view

  // The part of the window that a picture of the map has for itself.
  private get room(): Box {
    const i = this.inset;
    return this.into ?? { x: i.l, y: i.t, w: this.w - i.l - i.r, h: this.h - i.t - i.b };
  }

  // The same place in the box that the camera looks into, for a place in any of the boxes.
  private inside(x: number, y: number): [number, number] {
    const b = this.boxes.find((b) => x >= b.x && x <= b.x + b.w && y >= b.y && y <= b.y + b.h);
    return b && this.into ? [x - b.x + this.into.x, y - b.y + this.into.y] : [x, y];
  }

  // Pictures side by side, one for each record, or none for one picture in the whole window.
  setTiles(of: Trace[]) {
    for (const t of this.tiles)
      for (const l of t.own) {
        l.geometry.dispose();
        l.material.dispose();
        this.marks.remove(l);
      }
    this.tiles = of.map((t) => {
      const like = { cap: false, fresh: 40, lift: 1e-5 };
      const tree = new Lines({ color: "#888", width: 1.05, alpha: 0.42, ...like });
      const twin = new Lines({ color: "#888", width: 1.05, alpha: 0.42, ...like });
      const path = [
        new Beam({ width: 1.3, alpha: 0.6, behind: true }),
        new Beam({ width: 2.6, halo: 8, glow: 0.4, spark: 0.9, edge: 0.55, lift: 4e-5, least: 0.82 }),
      ];
      this.grow(t, tree, twin);
      const own = [twin, tree, ...path];
      // Between the marks of the map itself, in the same order as those of a single picture.
      own.forEach((l, i) => ((l.renderOrder = [this.twin, this.tree, this.ghost, this.path][i]!.renderOrder), this.marks.add(l)));
      return { now: 2e9, own, tree, twin, path };
    });
    if (!of.length) this.setBoxes([]);
    this.theme(this.look === themes.dark ? "dark" : "light");
  }

  setBoxes(b: Box[]) {
    if (JSON.stringify(b) === JSON.stringify(this.boxes)) return;
    this.boxes = b;
    this.into = b[0] ?? null;
    this.fit(false);
  }

  setTile(i: number, now: number, path: Way) {
    const t = this.tiles[i];
    if (!t) return;
    t.now = now;
    t.path.forEach((l) => l.chain(path));
    this.draw();
  }

  // The whole map: in space from the usual corner, or from where `from` says, as turn and tilt.
  fit(smooth = true, from: readonly [number, number] = CORNER) {
    if (!this.map) return;
    this.all = true;
    this.framed = null;
    this.see(this.map.area, smooth, from);
  }

  // The part of the map that a path goes through, with some room around it, from where the eye is.
  // With `close` the corners of the path itself are what has to be seen, and not the box around it.
  around(p: Way, smooth = true, close = false) {
    const m = this.map;
    if (!m || p.length < 2) return this.fit(smooth);
    // Where the path goes through most of the map, the whole of it is hardly smaller, and its scales are in sight.
    const reach = (k: 0 | 1, v = p.map((q) => q[k])) => Math.max(...v) - Math.min(...v);
    if (!close && Math.max(reach(0), reach(1)) > 0.7 * Math.max(m.area[1][0]! - m.area[0][0]!, m.area[1][1]! - m.area[0][1]!)) return this.fit(smooth);
    this.setChase(false);
    this.all = false;
    this.framed = p;
    const [lo, hi] = [0, 1, 2]
      .map((k) => {
        const v = p.map((q) => q[k] ?? 0);
        return [Math.min(...v), Math.max(...v)];
      })
      .reduce((a, [x, y]) => (a[0]!.push(x!), a[1]!.push(y!), a), [[], []] as number[][]) as [number[], number[]];
    const wide = Math.max(hi[0]! - lo[0]!, hi[1]! - lo[1]!);
    for (const k of [0, 1]) {
      // A path along a wall is a line: what lies beside it is seen as well.
      const room = Math.max(0.08 * wide, (0.45 * wide - (hi[k]! - lo[k]!)) / 2);
      [lo[k], hi[k]] = [Math.max(m.area[0][k]!, lo[k]! - room), Math.min(m.area[1][k]!, hi[k]! + room)];
    }
    if (m.dim === 3) [lo[2], hi[2]] = [m.area[0][2]!, Math.min(m.area[1][2]!, hi[2]! + 0.08 * wide)];
    const at = close ? p.map((q) => [q[0]! - (lo[0]! + hi[0]!) / 2, q[1]! - (lo[1]! + hi[1]!) / 2, m.dim === 3 ? q[2]! - m.area[0][2]! : 0]) : undefined;
    this.see([lo, hi], smooth, this.view.free ? [this.view.turn, this.view.tilt] : CORNER, at);
  }
  // The path that the picture is about, as long as no hand has moved it.
  private framed: Way | null = null;

  // `at` are the places that have to be seen, from the middle of the box; without them they are its corners.
  private see([lo, hi]: readonly [number[], number[]], smooth: boolean, from: readonly [number, number], at?: number[][]) {
    const m = this.map!;
    const { w, h } = this.room;
    const [x, y] = [hi[0]! - lo[0]!, hi[1]! - lo[1]!];
    const v = { ...this.view, x: (lo[0]! + hi[0]!) / 2, y: (lo[1]! + hi[1]!) / 2, z: floor(m) };
    // What stays free around the map, on both sides together: room for the scales.
    const edge = at ? 0.22 * w : this.into ? 20 : 80;
    if (v.free) {
      if (m.dim === 3) [v.turn, v.tilt] = from;
      // The camera as near as all corners of the map allow: each of them, seen from the middle in the directions of the
      // camera, says how far to the side and how far back it has to be.
      const [ct, st, cs, ss] = [Math.cos(v.turn), Math.sin(v.turn), Math.cos(v.tilt), Math.sin(v.tilt)];
      const right = [ct, st, 0];
      const up = [-cs * st, cs * ct, ss];
      const back = [ss * st, -ss * ct, cs];
      const by = (a: number[], b: number[]) => a[0]! * b[0]! + a[1]! * b[1]! + a[2]! * b[2]!;
      const tall = m.dim === 3 ? hi[2]! - lo[2]! : 0;
      const all = at ?? [-x / 2, x / 2].flatMap((a) => [-y / 2, y / 2].flatMap((b) => [0, tall].map((c) => [a, b, c])));
      const lens = Math.tan((LENS * Math.PI) / 360) / this.h;
      const [i, j] = [right, up].map((d, k) => {
        const wide = lens * Math.max(40, (k ? h : w) - edge);
        const a = Math.max(...all.map((p) => by(p, d) + wide * by(p, back)));
        const b = Math.min(...all.map((p) => by(p, d) - wide * by(p, back)));
        return { far: (a - b) / (2 * wide), at: (a + b) / 2 };
      }) as [{ far: number; at: number }, { far: number; at: number }];
      const off = right.map((r, k) => r * i.at + up[k]! * j.at);
      // The camera turns about a point on the floor: the one it looks at, along its own line. From the side that would be
      // far behind the map, and it turns about the middle of what it sees.
      const s = back[2]! > 0.1 ? -off[2]! / back[2]! : 0;
      v.x += off[0]! + back[0]! * s;
      v.y += off[1]! + back[1]! * s;
      v.z += off[2]! + back[2]! * s;
      v.far = Math.max(i.far, j.far) - s;
    } else {
      // far is the number of units over the height of the window.
      v.far = Math.max(y / (h - edge), x / (w - edge)) * this.h;
      v.turn = 0;
    }
    this.go(v, smooth);
  }

  setFree(free: boolean) {
    if (this.view.free === free) return;
    this.view.free = free;
    this.view.tilt = 0.8;
    this.fit(false);
  }

  // The whole map in perspective, from the ground at one of its sides or from the usual corner.
  face(turn?: number) {
    // Going with the vehicle ends, and with it the lens and the place of its camera.
    this.setChase(false);
    // Between a plan and a view in perspective there is no way that the camera could go.
    const smooth = this.view.free;
    this.view.free = true;
    this.fit(smooth, turn === undefined ? CORNER : [turn, LEVEL]);
  }

  get free() {
    return this.view.free;
  }

  // What the scales beside the picture need to know: the free part of the window, whether the map fills it as one picture,
  // where the camera is and how it is turned.
  get clearing(): Box {
    return this.room;
  }
  // How far the marks of a flat map lie over its ground.
  get deck() {
    return this.marks.position.z;
  }
  get whole() {
    return !!this.map && !this.into;
  }
  get visible() {
    return this.renderer.domElement.style.visibility !== "hidden";
  }
  get from(): number[] {
    return this.camera.position.toArray();
  }
  get turned(): [number, number] {
    return [this.view.turn, this.view.tilt];
  }

  // The path that is shown, in the window.
  get course(): [number, number][] {
    return this.path.visible ? this.way.map((p) => this.project(p)) : [];
  }

  // Where the vehicle is, how fast, and how large it is drawn; nothing while there is none.
  get vehicle(): { at: number[]; speed: number; px: number } | null {
    if (!this.craft.visible || !this.flight) return null;
    const at = this.craft.position.toArray();
    return { at, speed: this.pace, px: this.craft.scale.x * this.scale(at) };
  }

  // The place of a point in the window, or nothing if it lies behind the camera.
  seen(p: ArrayLike<number>): [number, number] | null {
    if (this.view.free && new THREE.Vector3(p[0], p[1], p[2] ?? 0).applyMatrix4(this.eye.matrixWorldInverse).z > -this.eye.near) return null;
    return this.project(p);
  }

  // Off while something else takes the whole window: slivers of a map between panes only disturb.
  show(on: boolean) {
    this.renderer.domElement.style.visibility = on ? "" : "hidden";
    this.draw();
  }

  insets(i: Partial<{ l: number; r: number; t: number; b: number }>) {
    const old = JSON.stringify(this.inset);
    Object.assign(this.inset, i);
    if (JSON.stringify(this.inset) === old) return;
    // Who looks at a corner of the map goes on looking at it, in the middle of the room that is left.
    if (this.framed && !this.chase) this.around(this.framed, this.last > 0);
    else if (this.chase || !this.all) this.draw();
    else this.fit(this.last > 0);
  }

  zoom(by: number, x = this.room.x + this.room.w / 2, y = this.room.y + this.room.h / 2) {
    const v = this.goal ?? this.view;
    const m = this.map!;
    if (this.chase) return this.go({ ...v, far: Math.max(m.vehicle.radius * 6, side(m) * 0.01, v.far * by) }, false);
    this.all = false;
    this.framed = null;
    // What is under the pointer stays there: a place on a roof, or one on the ground.
    const a = this.struck(x, y)?.point ?? new THREE.Vector3(...this.onGround(x, y, floor(m)), floor(m));
    let far = Math.min(1e7, Math.max(side(m) * 1e-3, v.far * by));
    const k = 1 - far / v.far;
    const at = new THREE.Vector3(v.x, v.y, v.z).lerp(a, k);
    // The view turns about this point. Where it would lie over or under the map it moves along the line of the view.
    const back = this.back(v);
    const off = at.z - Math.min(m.dim === 3 ? m.area[1][2]! : 0, Math.max(floor(m), at.z));
    if (v.free && back.z > 0.1) {
      at.addScaledVector(back, -off / back.z);
      far += off / back.z;
    }
    this.go({ ...v, far, x: at.x, y: at.y, z: at.z }, false);
  }

  // From what is looked at toward the eye.
  private back({ turn, tilt }: View) {
    const s = Math.sin(tilt);
    return new THREE.Vector3(s * Math.sin(turn), -s * Math.cos(turn), Math.cos(tilt));
  }

  // Moves what is seen by so many pixels.
  private pan(dx: number, dy: number) {
    // What is followed stays in the middle.
    if (this.chase) return this.turn(dx, dy);
    this.all = false;
    this.framed = null;
    const v = this.goal ?? this.view;
    const [x, y] = [this.room.x + this.room.w / 2, this.room.y + this.room.h / 2];
    // At the height of what is looked at. In a flat map that is the ground.
    const [a, b] = [this.onGround(x, y, v.z), this.onGround(x + dx, y + dy, v.z)];
    this.go({ ...v, x: v.x + a[0] - b[0], y: v.y + a[1] - b[1] }, false);
  }

  private turn(dx: number, dy: number) {
    const v = this.goal ?? this.view;
    this.all = false;
    this.framed = null;
    if (this.chase) this.chase.turn -= dx * 0.006;
    this.go({ ...v, turn: v.turn - dx * 0.006, tilt: Math.min(LEVEL, Math.max(0.02, v.tilt - dy * 0.006)) }, false);
  }

  // One step of the arrow keys: the eye goes to that side, around the map or, seen from above, over it.
  step(x: number, y: number) {
    if (this.view.free) this.turn(x * -24, y * 24);
    else this.pan(x * -60, y * 60);
  }

  // Whether the view is the one that `fit` has made, and no hand has changed it since.
  private all = true;

  private go(v: View, smooth: boolean) {
    if (smooth && !matchMedia("(prefers-reduced-motion: reduce)").matches) this.goal = v;
    else {
      this.goal = null;
      this.view = v;
    }
    this.draw();
  }

  // Where a point of the map is in the window.
  project(p: ArrayLike<number>): [number, number] {
    const q = new THREE.Vector3(p[0], p[1], p[2] ?? 0);
    if (this.map?.dim === 2) q.z += this.marks.position.z;
    q.project(this.camera);
    return [((q.x + 1) / 2) * this.w, ((1 - q.y) / 2) * this.h];
  }

  // The place on the floor, or at a height, that is seen at a point of the window.
  onGround(x: number, y: number, z = this.map ? (this.map.dim === 2 ? this.marks.position.z : floor(this.map)) : 0): [number, number] {
    const r = this.ray(x, y).ray;
    const t = (z - r.origin.z) / r.direction.z;
    // Over the horizon there is no floor; far away is good enough.
    const k = Number.isFinite(t) && t > 0 ? t : this.view.far * 10;
    return [r.origin.x + r.direction.x * k, r.origin.y + r.direction.y * k];
  }

  // Pixels per unit of the map at a point.
  scale(p: ArrayLike<number>): number {
    if (!this.view.free) return this.h / this.view.far;
    // Across the direction of the eye: along it a length looks as short as one likes.
    const deep = -new THREE.Vector3(p[0], p[1], p[2] ?? 0).applyMatrix4(this.eye.matrixWorldInverse).z;
    return (this.h / 2) * (this.eye.projectionMatrix.elements[5]! / Math.max(deep, this.eye.near));
  }

  private get camera() {
    return this.view.free ? this.eye : this.flat;
  }

  private caster = new THREE.Raycaster();
  private ray(x: number, y: number) {
    this.caster.setFromCamera(new THREE.Vector2((x / this.w) * 2 - 1, 1 - (y / this.h) * 2), this.camera);
    return this.caster;
  }

  bodyAt(x: number, y: number): number | null {
    return (this.struck(x, y)?.object.userData.at as number | undefined) ?? null;
  }

  // The place on a body that is seen at a point of the window.
  private struck(x: number, y: number): THREE.Intersection | null {
    const all = this.ray(x, y)
      .intersectObjects(this.bodies.children, false)
      .filter((h) => h.point.z <= shared.cut.value);
    // Where one lies within another at the same height, the smaller one is meant: the larger can be taken beside it.
    const size = (o: THREE.Object3D) => {
      const g = (o as THREE.Mesh).geometry;
      if (!g.boundingBox) g.computeBoundingBox();
      const { min, max } = g.boundingBox!;
      return (max.x - min.x) * (max.y - min.y);
    };
    const level = all.filter((h) => h.distance - all[0]!.distance < 1e-5 * all[0]!.distance);
    return level.reduce<THREE.Intersection | null>((a, b) => (a && size(a.object) <= size(b.object) ? a : b), null);
  }

  // For every moment of a flight (t, x, y, z): the top of what stands under the vehicle, and the underside of what
  // hangs over it.
  heights(track: number[][], n: number): { under: [number, number][]; over: [number, number][] } {
    const m = this.map!;
    const [top, low] = [m.area[1][2]! + side(m), floor(m)];
    const out = { under: [] as [number, number][], over: [] as [number, number][] };
    const ray = new THREE.Raycaster();
    const boxes = this.solids.map((b) => (b ? (b.geometry.computeBoundingBox(), b.geometry.boundingBox!) : null));
    const was = this.solids.map((b) => b?.position.clone());
    for (let k = 0; k <= n; k++) {
      const [t, x, y, z] = track[Math.round((k / n) * (track.length - 1))] as [number, number, number, number];
      const near = this.solids.filter((b, i) => {
        if (!b) return false;
        const d = moving(m) ? offset(m.obstacles[i]!.motion, t) : [0, 0, 0];
        const q = boxes[i]!;
        if (x < q.min.x + d[0]! || x > q.max.x + d[0]! || y < q.min.y + d[1]! || y > q.max.y + d[1]!) return false;
        b.position.set(d[0]!, d[1]!, d[2]!);
        b.updateMatrixWorld();
        return true;
      }) as THREE.Mesh[];
      let [u, o] = [low, Infinity];
      // From the vehicle down, and up; the faces are seen from both sides.
      near.forEach((b) => ((b.material as THREE.Material).side = THREE.DoubleSide));
      ray.set(new THREE.Vector3(x, y, z), new THREE.Vector3(0, 0, -1));
      const a = ray.intersectObjects(near, false)[0];
      if (a) u = Math.max(low, a.point.z);
      ray.set(new THREE.Vector3(x, y, z), new THREE.Vector3(0, 0, 1));
      const c = ray.intersectObjects(near, false)[0];
      if (c) o = c.point.z;
      near.forEach((b) => ((b.material as THREE.Material).side = THREE.FrontSide));
      out.under.push([t, u]);
      out.over.push([t, o < top ? o : NaN]);
    }
    this.solids.forEach((b, i) => b && was[i] && (b.position.copy(was[i]!), b.updateMatrixWorld()));
    return out;
  }

  // ---- drawing

  draw() {
    this.asked ||= requestAnimationFrame((t) => this.render(t));
  }

  private resize() {
    const r = this.host.getBoundingClientRect();
    [this.w, this.h] = [Math.max(1, r.width), Math.max(1, r.height)];
    // Above two device pixels nothing gets sharper, only slower. Without a graphics card fewer have to do.
    const dpr = Math.min({ card: 2, pen: 1.5, soft: 1 }[this.means], devicePixelRatio);
    this.renderer.setPixelRatio(dpr);
    this.renderer.setSize(this.w, this.h, false);
    shared.dpr.value = dpr;
    shared.size.value.set(this.w * dpr, this.h * dpr);
    if (this.map && !this.chase && this.all) this.fit(false);
    // Without this a resized window shows an empty canvas for one picture.
    this.render(performance.now());
  }

  private aim() {
    const { x, y, z, far, turn, free } = this.view;
    const b = this.room;
    const [dx, dy] = [this.w / 2 - b.x - b.w / 2, this.h / 2 - b.y - b.h / 2];
    if (free) {
      const c = this.eye;
      // From behind the vehicle a wide lens shows more of the street, and how fast it goes by.
      c.fov = this.chase ? 64 : LENS;
      c.aspect = this.w / this.h;
      c.near = far * 0.02;
      c.far = Math.max(far * 6, this.map ? side(this.map) * 2 : 0) + 1;
      const back = this.back(this.view);
      let d = far;
      if (this.chase) {
        // A wall between the camera and the vehicle: the camera comes closer at once, and goes back slowly.
        this.caster.set(new THREE.Vector3(x, y, z), back);
        const wall = this.caster.intersectObjects(this.bodies.children, false)[0]?.distance ?? Infinity;
        d = this.reach = Math.max(Math.min(far, wall * 0.9, this.reach * 1.03), this.map!.vehicle.radius * 5, far * 0.03);
        c.near = d * 0.02;
        if (d < Math.min(far, wall * 0.9) * 0.99) this.draw();
      } else this.reach = Infinity;
      // Behind the vehicle the camera looks ahead of it, over its back.
      const fore = this.chase ? new THREE.Vector3(-Math.sin(turn), Math.cos(turn), 0).multiplyScalar(d * 1.6) : new THREE.Vector3();
      c.position.copy(back.multiplyScalar(d)).add(new THREE.Vector3(x, y, z));
      c.lookAt(x + fore.x, y + fore.y, z);
      c.setViewOffset(this.w, this.h, dx, dy, this.w, this.h);
    } else {
      const c = this.flat;
      const [hh, hw] = [far / 2, ((far / 2) * this.w) / this.h];
      [c.left, c.right, c.top, c.bottom] = [-hw, hw, hh, -hh];
      const top = this.map ? side(this.map) * 4 : 100;
      c.position.set(x, y, top);
      c.near = 0;
      c.far = top * 2;
      c.lookAt(x, y, 0);
      c.setViewOffset(this.w, this.h, dx, dy, this.w, this.h);
    }
    this.camera.updateMatrixWorld();
  }

  private render(t: number) {
    this.asked = 0;
    const dt = Math.min(50, t - this.last);
    this.last = t;
    if (this.goal) {
      // Halfway every 55 ms.
      const k = 1 - 0.5 ** (dt / 55);
      const [v, g] = [this.view, this.goal];
      for (const n of ["x", "y", "z", "far", "turn", "tilt"] as const) v[n] += (g[n] - v[n]) * k;
      if (
        Math.abs(v.far / g.far - 1) + (Math.hypot(v.x - g.x, v.y - g.y, v.z - g.z) / g.far) * 4 + Math.abs(v.turn - g.turn) + Math.abs(v.tilt - g.tilt) <
        1e-3
      ) {
        this.view = g;
        this.goal = null;
      } else this.draw();
    }
    if (this.ran) {
      const k = Math.min(1, (t - this.ran) / 750);
      // Fast at first, and slower as it comes to the goal.
      this.path.set("head", k < 1 ? 1 - (1 - k) ** 2.2 : 1);
      // Where it arrives a ring goes out from the goal.
      const wave = Math.min(1, Math.max(0, (t - this.ran - 700) / 520));
      this.hoops[1].material.uniforms.wave!.value = wave;
      if (wave < 1) this.draw();
      else this.ran = 0;
    }
    this.shoot();
    this.drawn.forEach((f) => f());
  }

  // Draws the window: one picture, or one for each box.
  private shoot() {
    const r = this.renderer;
    if (!this.boxes.length || !this.tiles.length) {
      this.aim();
      this.sizePads();
      if (this.flies) this.sizeCraft();
      this.clear();
      return r.render(this.scene, this.camera);
    }
    const now = shared.now.value;
    const seen = this.tiles.map((t) => t.own.map((l) => l.visible));
    this.tiles.forEach((t) => t.own.forEach((l) => (l.visible = false)));
    r.setScissorTest(false);
    r.clear();
    r.setScissorTest(true);
    this.tiles.forEach((t, i) => {
      const b = this.boxes[i];
      if (!b) return;
      t.own.forEach((l, k) => (l.visible = seen[i]![k]!));
      shared.now.value = t.now;
      this.into = b;
      this.aim();
      if (!i) (this.sizePads(), this.clear());
      r.setScissor(b.x, this.h - b.y - b.h, b.w, b.h);
      r.render(this.scene, this.camera);
      t.own.forEach((l) => (l.visible = false));
    });
    // Everything as it was: the lines of all, and the camera in the first box.
    this.tiles.forEach((t, i) => t.own.forEach((l, k) => (l.visible = seen[i]![k]!)));
    r.setScissorTest(false);
    shared.now.value = now;
    this.into = this.boxes[0]!;
    this.aim();
  }

  // A picture of what is seen, as large as asked for.
  async picture(width: number, back: string | null): Promise<Blob> {
    const [w, h, r] = [this.w, this.h, this.renderer];
    const k = width / w;
    this.scene.background = back ? new THREE.Color(back) : null;
    r.setPixelRatio(k);
    r.setSize(w, h, false);
    shared.dpr.value = k;
    shared.size.value.set(w * k, h * k);
    this.shoot();
    const b = fileOf(r.domElement);
    this.scene.background = null;
    this.resize();
    return b;
  }

  // A picture for a page of paper: what is seen now, the whole map or path, or the surroundings of a place, in a frame of its own.
  // It has the light colors on white, and lines as thick as those of a chart beside it. With several pictures side by
  // side `tile` says which one. `at` tells where a point of the map is in it, as shares of its width and height.
  async shot({
    wide,
    high,
    width,
    whole,
    path,
    near,
    tile,
  }: Frame): Promise<{ pictures: Record<"dark" | "light", Blob>; way: [number, number][]; at: (p: ArrayLike<number>) => [number, number] | null }> {
    const { w, h, inset, view, goal, all, framed, over, into, boxes, tiles } = this;
    const dark = this.look === themes.dark;
    // What the window shows of the map has some height of its own; the frame shows the same part.
    const part = this.room.h / h;
    const r = this.renderer;
    const k = width / wide;
    const box = { x: 0, y: 0, w: wide, h: high };
    [this.w, this.h, this.into, this.goal, this.over, this.ran] = [wide, high, box, null, null, 0];
    this.view = { ...view, far: view.far * part };
    const others = tile === undefined ? [] : tiles.filter((_, i) => i !== tile).flatMap((t) => t.own.filter((l) => l.visible));
    if (tile !== undefined) [this.tiles, this.boxes] = [[tiles[tile]!], [box]];
    others.forEach((l) => (l.visible = false));
    r.setPixelRatio(k);
    r.setSize(wide, high, false);
    shared.dpr.value = k;
    shared.size.value.set(wide * k, high * k);
    if (whole) this.fit(false, view.free ? [view.turn, view.tilt] : CORNER);
    if (path) this.around(this.way, false, true);
    if (near) this.visit(near.at, near.wide, false);
    // The picture is taken from the canvas at once, and written while the window is drawn again as it was.
    // Soft light and shadows take a tenth of the room in this form, and what is sharp in the figure are its letters.
    const taken = (["dark", "light"] as const).map((name) => {
      this.theme(name);
      others.forEach((l) => (l.visible = false));
      this.scene.background = new THREE.Color(name === "dark" ? "#161617" : "#ffffff");
      this.move();
      this.shoot();
      return fileOf(r.domElement, "image/jpeg", 0.94);
    });
    const eye = this.camera.clone();
    const deck = this.map?.dim === 2 ? this.marks.position.z : 0;
    this.scene.background = null;
    others.forEach((l) => (l.visible = true));
    Object.assign(this, { inset, view, goal, framed, over, into, boxes, tiles });
    this.theme(dark ? "dark" : "light");
    // The window finds its size, and nothing else about it changes.
    [this.w, this.h, this.all] = [w, h, false];
    this.resize();
    this.all = all;
    const [night, day] = await Promise.all(taken);
    const at = (p: ArrayLike<number>): [number, number] | null => {
      const q = new THREE.Vector3(p[0], p[1], (p[2] ?? 0) + deck).project(eye);
      return Math.abs(q.z) > 1 || Math.abs(q.x) > 1 || Math.abs(q.y) > 1 ? null : [(q.x + 1) / 2, (1 - q.y) / 2];
    };
    // Places along the path that are close enough for a word to keep clear of it.
    const way = this.way.slice(1).flatMap((b, i) => {
      const a = this.way[i]!;
      const n = Math.min(200, Math.max(4, Math.ceil(2000 / this.way.length)));
      return Array.from({ length: n }, (_, k) => at([0, 1, 2].map((d) => (a[d] ?? 0) + ((b[d] ?? 0) - (a[d] ?? 0)) * (k / n)))).filter((q) => q !== null);
    });
    return { pictures: { dark: night!, light: day! }, way, at };
  }

  private paint() {
    const c = this.look;
    this.mass.paint(c.still, c.edge);
    this.solids.forEach((b, i) => {
      if (!b) return;
      const on = this.lit.has(i);
      // One of many is drawn on its own only if it looks different from them.
      b.visible = on || this.over === i || !this.mass.has(b);
      if (!b.visible) return;
      const moves = !!this.map?.obstacles[i]?.motion && moving(this.map);
      (b.material as THREE.MeshLambertMaterial).color.set(moves ? c.moving : c.still);
      const l = this.rim(b);
      l.set("color", on ? c.ice : moves ? c.moved : c.edge);
      l.set("width", on ? 2.4 : 1);
      l.set("alpha", on || this.over === i ? 1 : 0.6);
      l.set("whole", on ? 1 : 0);
      // What is chosen is seen through what stands before it.
      if (on) this.rim(b, true).set("color", c.ice);
      if (b.children[1]) b.children[1].visible = on;
    });
  }

  // The edges of a body, and those of them that lie behind others. They are made when they are drawn for the first time.
  private rim(b: THREE.Mesh, behind = false): Lines {
    let l = b.children[behind ? 1 : 0] as Lines | undefined;
    if (!l) {
      const like = behind ? { width: 1.4, alpha: 0.4, behind } : { width: 1, lift: 1e-5 };
      l = new Lines({ color: "#888", cap: true, relief: true, boxed: this.map!.dim === 2, ...like });
      l.renderOrder = 5;
      const e = b.userData.edges as Edges;
      l.fill(e.ends, e.life);
      if (behind) l.set("whole", 1);
      b.add(l);
    }
    return l;
  }

  // Bodies and the vehicle at the time that is shown.
  private move() {
    const m = this.map;
    if (!m) return;
    const t = shared.clock.value;
    if (moving(m)) this.solids.forEach((b, i) => b?.position.set(...offset(m.obstacles[i]!.motion, t)));
    else this.solids.forEach((b) => b?.position.set(0, 0, 0));
    this.renderer.shadowMap.needsUpdate = true;
    this.blowing(t);
    const f = this.flight;
    const p = f?.track ?? (this.way as number[][]);
    // Without times a vehicle has no place on a path. It has none either in a map in which something may move and nothing
    // does yet.
    this.craft.visible = this.flies = p.length > 1 && (!!f || (moving(m) && (p[p.length - 1]![3] ?? 0) > 0));
    this.here.visible = false;
    if (!this.flies) return;
    const at = f ? 1 : 0;
    const when = (q: number[]) => (f ? q[0]! : (q[3] ?? 0));
    const [a, b, s] = along(p, t, when);
    const q = [0, 1, 2].map((d) => (a[at + d] ?? 0) + s * ((b[at + d] ?? 0) - (a[at + d] ?? 0)));
    this.craft.position.set(q[0]!, q[1]!, q[2]!);
    if (f) this.pace = pace(p, t);
    if (f && m.dim === 3) {
      // The attitude that the physics gave it.
      this.craft.quaternion.set(a[7]!, a[8]!, a[9]!, a[10]!).slerp(new THREE.Quaternion(b[7], b[8], b[9], b[10]), s);
    } else {
      const [dx, dy] = [b[at]! - a[at]!, b[at + 1]! - a[at + 1]!];
      this.craft.rotation.set(0, 0, dx || dy ? Math.atan2(dy, dx) : this.craft.rotation.z);
    }
    // Rotors of neighbors turn against each other, and stand still after a crash.
    const run = Math.min(t, f?.broken ?? Infinity) * 47;
    this.blades.forEach((c, i) => (c.rotation.z = (i === 0 || i === 3 ? run : -run) + i));
    this.crash.visible = f?.broken != null && t >= f.broken;
    if (!this.chase && !this.crash.visible && m.dim === 3) this.here.fill(new Float32Array([q[0]!, q[1]!, q[2]!, t]));
    if (!this.chase) return;
    Object.assign(this.view, { x: q[0]!, y: q[1]!, z: m.dim === 3 ? q[2]! : this.view.z });
    if (!this.view.free) return;
    // Over the tail, by the direction of the flight over a second and a half: the camera does not twitch.
    const [e, g] = [along(p, t - 0.75, when), along(p, t + 0.75, when)].map(([a, b, s]) => [0, 1].map((d) => a[at + d]! + s * (b[at + d]! - a[at + d]!)));
    const [dx, dy] = [g![0]! - e![0]!, g![1]! - e![1]!];
    if (Math.hypot(dx, dy) > 1e-6) this.view.turn = Math.atan2(-dx, dy) + this.chase.turn;
  }

  // Short lines that drift with the wind, for as long as a flight is shown.
  private blowing(t: number) {
    const [m, w] = [this.map!, this.flight?.wind];
    if (!w || w.speed <= 0) return void (this.air.visible = false);
    const [lo, hi] = m.area;
    const [c, s] = [Math.cos((w.to * Math.PI) / 180), Math.sin((w.to * Math.PI) / 180)];
    const n = 90;
    const e = new Float32Array(n * 8);
    const part = (x: number) => x - Math.floor(x);
    // Stronger wind has longer lines.
    const long = side(m) * Math.min(0.09, 0.025 + (0.05 * w.speed) / m.vehicle.speed);
    for (let i = 0; i < n; i++) {
      // Places that fill the box evenly, by the powers of the plastic number.
      const [a, b, h] = [part(0.5 + i * 0.8191725134), part(0.5 + i * 0.6710436067), part(0.5 + i * 0.5497004779)];
      const z = m.dim === 3 ? lo[2]! + h * (hi[2]! - lo[2]!) : 0;
      const v = w.speed * (m.dim === 3 ? Math.max(0.1, (z - lo[2]!) / 10) ** (1 / 7) : 1);
      const [dx, dy] = [hi[0]! - lo[0]!, hi[1]! - lo[1]!];
      const [x, y] = [lo[0]! + part(a + (c * v * t) / dx) * dx, lo[1]! + part(b + (s * v * t) / dy) * dy];
      e.set([x - (c * long) / 2, y - (s * long) / 2, z, t, x + (c * long) / 2, y + (s * long) / 2, z, t], i * 8);
    }
    this.air.fill(e);
  }

  // Marks are smaller in the boxes of a race.
  private get small() {
    return this.boxes.length && this.tiles.length ? 0.68 : 1;
  }

  // The rings on the floor keep their size on the screen, but are never larger than a part of the map.
  private sizePads() {
    const m = this.map;
    if (!m) return;
    [m.start, m.goal].forEach((q, i) => {
      const px = this.scale([q[0]!, q[1]!, q[2] ?? 0]);
      // The square is twice as wide as its hoop.
      const wide = Math.min(side(m) * 0.03, (HOOP * this.small) / px);
      for (const h of [this.hoops[i]!, this.dim[i]!]) h.scale.setScalar(wide * 2);
      // Only the goal sends its ray up into the air.
      this.rays[i]!.material.uniforms.top!.value = (q[2] ?? 0) + (i ? Math.min(side(m) * 0.2, 90 / px) : 0);
    });
  }

  // Where the vehicle stands on the start or the goal only one of the two is drawn: seen from near the vehicle, and from
  // far away, where it is no larger than the hoop, the hoop.
  private clear() {
    const m = this.map;
    if (!m) return;
    const near = !!this.chase || this.craft.scale.x * this.scale(this.craft.position.toArray()) > 15;
    let home = false;
    [m.start, m.goal].forEach((p, i) => {
      const off = this.craft.position.distanceTo(new THREE.Vector3(p[0], p[1], p[2] ?? 0));
      const on = this.flies && off < this.craft.scale.x * 1.3;
      home ||= on;
      for (const h of [this.hoops[i]!, this.dim[i]!, this.rays[i]!]) h.visible = !(on && near);
      if (i) this.light.size(0, on && near ? 0 : LIGHT * this.small);
    });
    this.craft.visible = this.flies && (near || !home);
    if (home && !near) this.here.visible = false;
  }

  private sizeCraft() {
    const q = this.craft.position.toArray();
    const px = this.scale(q);
    this.craft.scale.setScalar(Math.max(this.map!.vehicle.radius, 13 / px));
  }

  // ---- hands

  private hit(e: PointerEvent | MouseEvent): Hit {
    const r = this.host.getBoundingClientRect();
    const [x, y] = this.inside(e.clientX - r.left, e.clientY - r.top);
    return { x, y, ground: this.onGround(x, y), body: this.bodyAt(x, y), button: e.button, shift: e.shiftKey, ctrl: e.ctrlKey || e.metaKey, alt: e.altKey };
  }

  private listen(c: HTMLCanvasElement) {
    let [px, py] = [0, 0];
    let spread = 0;
    c.addEventListener("pointerdown", (e) => {
      (document.activeElement as HTMLElement | null)?.blur?.();
      c.setPointerCapture(e.pointerId);
      this.touches.set(e.pointerId, [e.clientX, e.clientY]);
      [px, py] = [e.clientX, e.clientY];
      if (this.touches.size === 2) {
        this.busy = "pan";
        spread = 0;
        return;
      }
      const h = this.hit(e);
      if (e.button === 0 && this.hands.down?.(h)) this.busy = "tool";
      // One button turns a view in perspective, and with Shift moves it; for the other one of the two it is the other way
      // round. The main button turns, unless it is a tool here: then the right one does. The middle one always moves.
      else this.busy = this.view.free && e.button !== 1 && (e.button === (this.hands.down ? 2 : 0)) !== e.shiftKey ? "turn" : "pan";
      c.style.cursor = this.busy === "tool" ? (this.hands.cursor ?? "") : "grabbing";
    });
    c.addEventListener("pointermove", (e) => {
      if (!this.busy) {
        const h = this.hit(e);
        if (this.over !== h.body) {
          this.over = h.body;
          this.paint();
          this.draw();
        }
        this.hands.hover?.(h);
        c.style.cursor = this.hands.cursor ?? "";
        return;
      }
      if (this.touches.has(e.pointerId)) this.touches.set(e.pointerId, [e.clientX, e.clientY]);
      if (this.touches.size === 2) {
        const [a, b] = [...this.touches.values()] as [[number, number], [number, number]];
        const d = Math.hypot(a[0] - b[0], a[1] - b[1]);
        const [mx, my] = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
        if (spread) {
          this.pan(mx - px, my - py);
          this.zoom(spread / d, mx, my);
        }
        [spread, px, py] = [d, mx, my];
        return;
      }
      if (this.busy === "tool") this.hands.move?.(this.hit(e));
      else this[this.busy](e.clientX - px, e.clientY - py);
      [px, py] = [e.clientX, e.clientY];
    });
    // What happens over a handle and is meant for the map.
    this.pass = (e) => {
      if (e instanceof WheelEvent) e.preventDefault();
      c.dispatchEvent(e instanceof WheelEvent ? new WheelEvent("wheel", e) : new PointerEvent(e.type, e));
    };
    const up = (e: PointerEvent) => {
      this.touches.delete(e.pointerId);
      if (this.busy === "tool") this.hands.up?.(this.hit(e));
      this.busy = null;
      c.style.cursor = this.hands.cursor ?? "";
    };
    c.addEventListener("pointerup", up);
    c.addEventListener("pointercancel", up);
    c.addEventListener("pointerleave", () => {
      if (this.over === null) return;
      this.over = null;
      this.paint();
      this.draw();
    });
    c.addEventListener("dblclick", (e) => this.hands.twice?.(this.hit(e)));
    c.addEventListener("contextmenu", (e) => e.preventDefault());
    c.addEventListener(
      "wheel",
      (e) => {
        e.preventDefault();
        const r = this.host.getBoundingClientRect();
        // Lines of a wheel, pixels of a touch pad.
        const d = e.deltaMode === 1 ? e.deltaY * 32 : e.deltaY;
        this.zoom(Math.exp(Math.max(-240, Math.min(240, d)) * (e.ctrlKey ? 0.008 : 0.0016)), ...this.inside(e.clientX - r.left, e.clientY - r.top));
      },
      { passive: false },
    );
  }
}

// Straight ways on one line become one way, so that their dashes do not run together.
function lanes(ways: number[][][], tol: number): number[][][] {
  // Among hundreds nobody sees a dash, and each would be compared with all the others.
  if (ways.length > 300) return ways;
  const out: number[][][] = [];
  for (const w of ways) {
    const [a, b] = [w[0]!, w[w.length - 1]!];
    const l = Math.hypot(b[0]! - a[0]!, b[1]! - a[1]!, b[2]! - a[2]!);
    const u = [0, 1, 2].map((k) => (b[k]! - a[k]!) / (l || 1));
    const far = (p: number[], q: number[], v: number[]) => {
      const d = [0, 1, 2].map((k) => p[k]! - q[k]!);
      const s = d[0]! * v[0]! + d[1]! * v[1]! + d[2]! * v[2]!;
      return [Math.hypot(...d.map((x, k) => x - s * v[k]!)), s] as const;
    };
    const twin = w.length === 2 && l > 0 ? out.find((o) => o.length === 2 && far(o[0]!, a, u)[0] < tol && far(o[1]!, a, u)[0] < tol) : undefined;
    if (!twin) {
      out.push(w);
      continue;
    }
    // From the first to the last end of both.
    const ends = [a, b, twin[0]!, twin[1]!].sort((p, q) => far(p, a, u)[1] - far(q, a, u)[1]);
    [twin[0], twin[1]] = [ends[0]!, ends[3]!];
  }
  return out;
}
