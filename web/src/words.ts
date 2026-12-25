// The words of the page. English stands in the code, Korean is looked up by it.
import { ko } from "./ko";

export type Lang = "en" | "ko";
export const lang: Lang = document.documentElement.lang === "ko" ? "ko" : "en";

export function setLang(l: Lang) {
  try {
    localStorage.setItem("lang", l);
  } catch {
    // Without storage the page keeps the language of the browser.
  }
  location.reload();
}

// {0}, {1} ... are filled in.
export function t(s: string, ...v: (string | number)[]): string {
  const w = lang === "ko" ? (ko[s] ?? s) : s;
  return v.length ? w.replace(/\{(\d)\}/g, (_, i) => String(v[+i])) : w;
}

// Numbers as they are read: as many digits as matter.
export function num(x: number | null | undefined, digits = 4): string {
  if (x === null || x === undefined || !Number.isFinite(x)) return "–";
  const a = Math.abs(x);
  const d = a === 0 ? 0 : Math.max(0, digits - 1 - Math.max(0, Math.floor(Math.log10(a))));
  return x.toLocaleString("en-US", { maximumFractionDigits: a < 1 ? digits : d, minimumFractionDigits: 0 });
}
export const fixed = (x: number, d: number) => x.toLocaleString("en-US", { maximumFractionDigits: d, minimumFractionDigits: d });
export const ms = (x: number | null | undefined) => (x === null || x === undefined || !Number.isFinite(x) ? "–" : x < 10 ? `${fixed(x, 2)} ms` : x < 1000 ? `${fixed(x, 1)} ms` : `${fixed(x / 1000, 2)} s`);
export const int = (x: number) => Math.round(x).toLocaleString("en-US");
