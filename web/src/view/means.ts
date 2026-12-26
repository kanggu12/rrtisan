// Who draws the map: the graphics card, a program that does its work, or the pen of a plain canvas. A browser without
// hardware acceleration gives a page no WebGL, or a slow one, and nothing of the map is to be missing there.
import { cell, kept } from "../state/cell";

export type Means = "card" | "soft" | "pen";
// `name` is what the browser calls its drawing device; `why` says how it came to this one.
export type Found = { by: Means; name: string; why: "" | "none" | "soft" | "lost" };

// Whether WebGL is wanted where only a program does the work of a graphics card. The pen is three times as fast there.
export const insist = kept("webgl", false);
export const found = cell<Found>({ by: "card", name: "", why: "" });
// The device was taken away and is not back yet.
export const lost = cell(false);

// Programs that do the work of a graphics card: SwiftShader of Chrome, those of Mesa, and that of Windows.
const PROGRAMS = /swiftshader|llvmpipe|softpipe|lavapipe|software|basic render|mesa offscreen/i;

// What this browser gives a page to draw with, and the device itself: a second one only to look would take as long.
export function look(): Found & { gl: WebGL2RenderingContext | null } {
  const gl = (() => {
    try {
      return document.createElement("canvas").getContext("webgl2", { alpha: true, antialias: true, powerPreference: "high-performance" });
    } catch {
      // Some browsers throw where they should give nothing.
      return null;
    }
  })();
  if (!gl) return { by: "pen", name: "", why: "none", gl };
  // Firefox says the name without this, and has given it up.
  const more = /firefox/i.test(navigator.userAgent) ? null : gl.getExtension("WEBGL_debug_renderer_info");
  const name = String(gl.getParameter(more ? more.UNMASKED_RENDERER_WEBGL : gl.RENDERER) ?? "");
  if (!PROGRAMS.test(name)) return { by: "card", name, why: "", gl };
  if (insist.get()) return { by: "soft", name, why: "soft", gl };
  gl.getExtension("WEBGL_lose_context")?.loseContext();
  return { by: "pen", name, why: "soft", gl: null };
}

// Frosted glass over a map costs more than the map itself where no graphics card does it.
found.on(() => (document.documentElement.dataset.means = found.get().by));

// Where a browser keeps the switch for its hardware acceleration: the way through its settings, and the address of the page.
// The words are those that the browser shows.
export type Switch = { browser: string; way: string[]; address: string };
export function switchOf(agent = navigator.userAgent): Switch | null {
  if (/edg\//i.test(agent))
    return { browser: "Edge", way: ["Settings", "System and performance", "Use graphics acceleration when available"], address: "edge://settings/system" };
  if (/firefox\//i.test(agent))
    return {
      browser: "Firefox",
      way: ["Settings", "General", "Performance", "Use hardware acceleration when available"],
      address: "about:preferences#general",
    };
  if (/chrome\/|chromium\//i.test(agent) && !/mobile/i.test(agent))
    return { browser: "Chrome", way: ["Settings", "System", "Use graphics acceleration when available"], address: "chrome://settings/system" };
  // Safari has no such switch.
  return null;
}
