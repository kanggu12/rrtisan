// Figures as files for a paper or a slide: what the browser has laid out, written down as a picture of lines and words.
// Colors become plain ones that every program reads, and the letters stay letters.
import { createContext, useContext } from "react";
import { theme, use } from "../state/store";

// There for the copy of a figure that is written into a file: without what answers the pointer, and on a sheet perhaps in
// other colors than the page. On a sheet with several figures the title stands outside of the chart, its height is chosen,
// and the names may stand at the curves in place of a key.
export type Print = {
  tone?: "dark" | "light";
  bare?: boolean;
  tall?: number;
  // A chart whose height can be chosen says so.
  asks?: () => void;
  named?: boolean;
};
export const Paper = createContext<Print | null>(null);
// A chart tells the figure around it which of the keys, one on each line, have their name beside the curve, and which of
// them is pointed at.
export const Named = createContext<{ tell: (keys: string) => void; point: (key: string | null) => void } | null>(null);
// What the figures of a pane are about, for the names of their files.
export const About = createContext("");

// ---- colors

type Rgba = [number, number, number, number];
const known = new Map<string, Rgba>();
// Any color of CSS as red, green, blue and how much of it covers. The browser is asked for a mix of the color with itself,
// which it gives as plain numbers. To paint it and to read the pixel would be wrong where a browser that guards against
// being recognized changes what a page reads from a canvas.
function rgba(css: string): Rgba {
  let c = known.get(css);
  if (!c) {
    const probe = document.createElement("i");
    probe.style.color = `color-mix(in srgb, ${css}, ${css})`;
    document.body.append(probe);
    const said = getComputedStyle(probe).color;
    probe.remove();
    const v = (said.match(/-?[\d.]+(e-?\d+)?/g) ?? []).map(Number);
    // "color(srgb 0.1 0.2 0.3 / 0.4)", or the older way with 255.
    const k = said.startsWith("color") ? 255 : 1;
    const [r, g, b] = [0, 1, 2].map((i) => Math.round(Math.min(255, Math.max(0, (v[i] ?? 0) * k))));
    known.set(css, (c = [r!, g!, b!, v[3] ?? 1]));
  }
  return c;
}
const hex = ([r, g, b]: Rgba) => `#${[r, g, b].map((x) => x.toString(16).padStart(2, "0")).join("")}`;

// How bright a color is for the eye, as the rules for readable text measure it.
const bright = (c: number[]) =>
  [0.2126, 0.7152, 0.0722].reduce((s, k, i) => s + k * (c[i]! / 255 <= 0.04045 ? c[i]! / 255 / 12.92 : ((c[i]! / 255 + 0.055) / 1.055) ** 2.4), 0);

const inks = new Map<string, string>();
// Black or white, whichever is read more easily on a color. The color may be a variable of the page or a mix of two.
export function useInk(): (css: string) => string {
  const [own, seen] = [useContext(Paper)?.tone, use(theme)];
  const look = own ?? seen;
  return (css) => {
    const name = `${look} ${css}`;
    const had = inks.get(name);
    if (had) return had;
    const probe = document.createElement("i");
    probe.dataset.theme = look;
    probe.style.cssText = `position:absolute;background-color:${css};color:var(--panel)`;
    document.body.append(probe);
    const s = getComputedStyle(probe);
    const [on, under] = [rgba(s.backgroundColor), rgba(s.color)];
    probe.remove();
    const l = bright([0, 1, 2].map((i) => on[i]! * on[3] + under[i]! * (1 - on[3])));
    const ink = 1.05 / (l + 0.05) >= (l + 0.05) / (bright([20, 20, 20]) + 0.05) ? "#ffffff" : "#141414";
    inks.set(name, ink);
    return ink;
  };
}

// ---- a figure as a file

const NS = "http://www.w3.org/2000/svg";
// The letters of the page, and those of most journals. The first name of each is a font of this program.
export type Letters = "sans" | "serif";
export const FONTS: Record<Letters, string> = {
  sans: "Pretendard, Inter, Helvetica, Arial, sans-serif",
  serif: "STIX Two Text, Pretendard, Palatino, Times New Roman, serif",
};
const round = (x: number) => String(+x.toFixed(2));

function node(name: string, at: Record<string, string>, text = "") {
  const e = document.createElementNS(NS, name);
  for (const [k, v] of Object.entries(at)) e.setAttribute(k, v);
  e.textContent = text;
  return e;
}

function paint(e: Element, name: "fill" | "stroke", css: string) {
  // Clips, gradients and "none" are no colors.
  if (css === "none" || css.startsWith("url")) return e.setAttribute(name, css);
  const c = rgba(css);
  e.setAttribute(name, c[3] ? hex(c) : "none");
  if (c[3] && c[3] < 0.999) e.setAttribute(`${name}-opacity`, round(c[3]));
}

// A drawing of the page with all that it takes from its style sheet written into it.
function drawing(svg: SVGSVGElement, font: string): SVGSVGElement {
  const c = svg.cloneNode(true) as SVGSVGElement;
  const from = [svg, ...svg.querySelectorAll<SVGElement>("*")];
  const to = [c, ...c.querySelectorAll<SVGElement>("*")];
  from.forEach((e, i) => {
    const [s, o] = [getComputedStyle(e), to[i]!];
    for (const k of ["class", "style", "role", "aria-label", "aria-hidden", "data-tip", "data-chart", "tabindex", "aria-selected"]) o.removeAttribute(k);
    // A color that fades has its own colors at its ends.
    if (e instanceof SVGStopElement) return o.setAttribute("stop-color", hex(rgba(s.stopColor)));
    // A part of a word says itself in what it differs from the rest, and a photograph has no lines.
    if (e.tagName === "tspan" || e.tagName === "image") return;
    if (e instanceof SVGGraphicsElement && e !== svg) {
      if (+s.opacity < 1) o.setAttribute("opacity", round(+s.opacity));
      // Groups pass nothing on: everything in them says its own.
      for (const k of ["fill", "stroke", "stroke-width"]) o.removeAttribute(k);
      if (e.tagName !== "g") {
        paint(o, "fill", s.fill);
        paint(o, "stroke", s.stroke);
        if (s.stroke !== "none") {
          o.setAttribute("stroke-width", String(parseFloat(s.strokeWidth)));
          if (s.strokeDasharray !== "none") o.setAttribute("stroke-dasharray", s.strokeDasharray.replace(/px/g, ""));
          if (s.strokeLinejoin !== "miter") o.setAttribute("stroke-linejoin", s.strokeLinejoin);
        }
      }
      if (e.tagName === "text") {
        o.setAttribute("font-family", font);
        o.setAttribute("font-size", String(parseFloat(s.fontSize)));
        if (+s.fontWeight > 450) o.setAttribute("font-weight", s.fontWeight);
        o.setAttribute("text-anchor", s.textAnchor);
        // Some programs always draw the edge of a letter over it, and a word with an edge in the color of the ground would be
        // gone there. So the edge is a word of its own, under the other one.
        if (s.stroke !== "none") {
          o.removeAttribute("paint-order");
          const edge = o.cloneNode(true) as SVGElement;
          edge.setAttribute("fill", edge.getAttribute("stroke")!);
          edge.setAttribute("aria-hidden", "true");
          o.before(edge);
          for (const k of ["stroke", "stroke-width", "stroke-linejoin"]) o.removeAttribute(k);
        }
      }
    }
  });
  // What stands under the pointer, and what only catches it.
  c.querySelectorAll('[data-live], [fill="none"]:not([stroke]), [fill="none"][stroke="none"]').forEach((e) => e.remove());
  return c;
}

// Measures letters.
const pot = document.createElement("canvas").getContext("2d")!;

// The words of an element, line by line as the browser has broken them.
function words(n: Text, out: SVGElement, x0: number, y0: number, font: string) {
  const all = n.data;
  if (!all.trim()) return;
  const s = getComputedStyle(n.parentElement!);
  pot.font = `${s.fontWeight} ${s.fontSize} ${s.fontFamily}`;
  const m = pot.measureText("x");
  const middle = s.textAlign === "center" || (/flex|grid/.test(s.display) && `${s.justifyContent} ${s.justifyItems}`.includes("center"));
  const side = middle ? "middle" : /right|end/.test(s.textAlign) ? "end" : "start";
  const range = document.createRange();
  let [from, line] = [0, -1];
  const put = (to: number) => {
    range.setStart(n, from);
    range.setEnd(n, to);
    const text = range.toString().trim();
    const r = range.getClientRects()[0];
    if (!text || !r) return;
    // The box of a line of text is as high as its letters may be, whatever the line around it is.
    const rise = (r.height * m.fontBoundingBoxAscent) / (m.fontBoundingBoxAscent + m.fontBoundingBoxDescent);
    // Another program may have another font: numbers in a column then still end below each other.
    const x = { start: r.left, middle: (r.left + r.right) / 2, end: r.right }[side];
    const e = node("text", { x: round(x - x0), y: round(r.top - y0 + rise), "font-family": font, "font-size": String(parseFloat(s.fontSize)) }, text);
    if (side !== "start") e.setAttribute("text-anchor", side);
    if (+s.fontWeight > 450) e.setAttribute("font-weight", s.fontWeight);
    paint(e, "fill", s.color);
    out.append(e);
  };
  for (let i = 0; i < all.length; i++) {
    range.setStart(n, i);
    range.setEnd(n, i + 1);
    const top = range.getClientRects()[0]?.top;
    if (top === undefined) continue;
    if (line >= 0 && top > line + 4) (put(i), (from = i));
    line = top;
  }
  put(all.length);
}

// How wide a figure is to be on paper, in millimeters, and what stays free around it, in pixels of the page.
export type Size = { mm?: number; pad?: number; letters?: Letters };

export function figure(root: HTMLElement, { mm, pad = 12, letters = "sans" }: Size = {}): string {
  const font = FONTS[letters];
  const { left, top, width, height } = root.getBoundingClientRect();
  const [w, h] = [Math.ceil(width) + 2 * pad, Math.ceil(height) + 2 * pad];
  const [wide, high] = mm ? [`${mm}mm`, `${+((mm * h) / w).toFixed(3)}mm`] : [String(w), String(h)];
  const out = node("svg", { xmlns: NS, width: wide, height: high, viewBox: `${-pad} ${-pad} ${w} ${h}` });
  const walk = (e: Element, into: SVGElement) => {
    const s = getComputedStyle(e);
    if (s.display === "none" || s.visibility === "hidden") return;
    const r = e.getBoundingClientRect();
    if (e instanceof SVGSVGElement) {
      const d = drawing(e, font);
      // An inner drawing has a place of its own. Its lines may reach over its edge by their width.
      d.setAttribute("x", round(r.left - left));
      d.setAttribute("y", round(r.top - top));
      d.setAttribute("width", round(r.width));
      d.setAttribute("height", round(r.height));
      d.setAttribute("overflow", "visible");
      return into.append(d);
    }
    let g = into;
    if (+s.opacity < 1) into.append((g = node("g", { opacity: round(+s.opacity) })));
    if (rgba(s.backgroundColor)[3] > 0 && r.width && r.height) {
      const b = node("rect", { x: round(r.left - left), y: round(r.top - top), width: round(r.width), height: round(r.height) });
      if (parseFloat(s.borderTopLeftRadius)) b.setAttribute("rx", String(parseFloat(s.borderTopLeftRadius)));
      paint(b, "fill", s.backgroundColor);
      g.append(b);
    }
    for (const c of e.childNodes)
      if (c instanceof Text) words(c, g, left, top, font);
      else if (c instanceof Element) walk(c, g);
  };
  // The ground of the figure stays open where it is white, as paper is. A dark one is painted, and its color is written at
  // the head as well, for the rounded edge of a picture and of a page.
  const ground = rgba(getComputedStyle(root).getPropertyValue("--panel"));
  if (ground[0] < 250) {
    out.setAttribute("data-ground", hex(ground));
    out.append(node("rect", { x: String(-pad), y: String(-pad), width: String(w), height: String(h), fill: hex(ground) }));
  }
  for (const c of root.children) walk(c, out);
  return `<?xml version="1.0" encoding="UTF-8"?>\n${new XMLSerializer().serializeToString(out)}\n`;
}
