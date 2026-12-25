// The words of the page. English stands in the code, Korean is looked up by it.
import { cell, stored } from "./cell";
import { faults, ko } from "./ko";

export type Lang = "en" | "ko";
export const lang = cell<Lang>(document.documentElement.lang === "ko" ? "ko" : "en");

// The page is drawn again with the other words, and everything in it stays.
export function setLang(l: Lang) {
  try {
    localStorage.setItem(stored("lang"), l);
  } catch {
    // Without storage the next visit begins with the language of the browser.
  }
  document.documentElement.lang = l;
  lang.set(l);
}

// {0}, {1} ... are filled in.
export function t(s: string, ...v: (string | number)[]): string {
  const korean = lang.get() === "ko";
  const w = korean ? (ko[s] ?? s) : s;
  const out = v.length ? w.replace(/\{(\d)\}/g, (_, i) => String(v[+i])) : w;
  return korean ? joined(out) : out;
}

// Korean particles depend on how the word before them ends when it is spoken: 은(는), 이(가), 을(를), (으)로.
function joined(s: string): string {
  return s.replace(/(.)(은\(는\)|이\(가\)|을\(를\)|\(으\)로)/g, (_, c: string, p: string) => {
    const k = c.charCodeAt(0) - 0xac00;
    // The final sound: 0 for none, 8 for ㄹ, which counts as none before 로.
    let end = k >= 0 && k < 11172 ? k % 28 : /[013678]/.test(c) ? (/[178]/.test(c) ? 8 : 1) : /l/i.test(c) ? 8 : /[mng]/i.test(c) ? 1 : 0;
    if (p === "(으)로") return c + (end && end !== 8 ? "으로" : "로");
    end = end ? 0 : 1;
    return c + (p === "은(는)" ? "은는" : p === "이(가)" ? "이가" : "을를")[end];
  });
}

// What the engine and the browser report. In English it becomes a sentence of this page: with a capital and a full stop.
export function told(s: string): string {
  if (lang.get() === "en") {
    // The names of settings stay as they are.
    const w = /^[a-z]+(?![\w.])/.test(s) ? s[0]!.toUpperCase() + s.slice(1) : s;
    return /[.?!:]$/.test(w) || !w ? w : `${w}.`;
  }
  const f = faults.find(([p]) => p.test(s));
  return f ? joined(s.replace(f[0], f[1])) : t(s);
}

// Writes numbers as they are read in English, in Korean too. A form is made once: making it takes longer than using it a
// hundred times, and a comparison has thousands of numbers.
const forms = new Map<number, Intl.NumberFormat>();
export function written(x: number, most: number, least = 0): string {
  const key = most * 100 + least;
  let f = forms.get(key);
  if (!f) forms.set(key, (f = new Intl.NumberFormat("en-US", { maximumFractionDigits: most, minimumFractionDigits: least, signDisplay: "negative" })));
  return f.format(x);
}

// Numbers as they are read: as many digits as matter. What is nothing after rounding has no sign.
export function num(x: number | null | undefined, digits = 4): string {
  if (x === null || x === undefined || !Number.isFinite(x)) return "–";
  const a = Math.abs(x);
  const d = a === 0 ? 0 : Math.max(0, digits - 1 - Math.max(0, Math.floor(Math.log10(a))));
  return written(x, a < 1 ? digits : d);
}
// The same with the zeros at its end, for numbers below each other.
export function full(x: number, digits: number): string {
  const a = Math.abs(x);
  return fixed(x, a === 0 ? 0 : Math.min(digits + 1, Math.max(0, digits - 1 - Math.floor(Math.log10(a) + 1e-9))));
}
// Maps with a height are in meters. Flat ones have units of their own, without a name.
type Sized = { dim: number };
export const meters = (m: Sized) => (m.dim === 3 ? "m" : undefined);
export const per = (m: Sized) => (m.dim === 3 ? "m/s" : "/s");
export const far = (m: Sized, s: string) => (m.dim === 3 ? `${s} m` : s);
export const fixed = (x: number, d: number) => written(x, d, d);
// The speed of a vehicle: the same digits wherever it is shown.
export const swift = (v: number, dim: number) => (dim === 3 ? `${fixed(v, 1)} m/s` : `${num(v, 3)} /s`);
export const ms = (x: number | null | undefined) =>
  x === null || x === undefined || !Number.isFinite(x)
    ? "–"
    : x > 0 && x < 0.1
      ? `${fixed(x, 3)} ms`
      : x < 10
        ? `${fixed(x, 2)} ms`
        : x < 1000
          ? `${fixed(x, 1)} ms`
          : `${fixed(x / 1000, 2)} s`;
export const int = (x: number) => written(Math.round(x), 0);
