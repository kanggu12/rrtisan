// The words of the page. English stands in the code, Korean is looked up by it.
import { faults, ko } from "./ko";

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
  const w = lang === "ko" ? (ko[s] ?? told(s)) : s;
  const out = v.length ? w.replace(/\{(\d)\}/g, (_, i) => String(v[+i])) : w;
  return lang === "ko" ? joined(out) : out;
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

// What the engine reports. In English a sentence begins with a capital here and ends with a full stop.
function told(s: string): string {
  const f = faults.find(([p]) => p.test(s));
  return f ? s.replace(f[0], f[1]) : s;
}

// Numbers as they are read: as many digits as matter.
export function num(x: number | null | undefined, digits = 4): string {
  if (x === null || x === undefined || !Number.isFinite(x)) return "–";
  const a = Math.abs(x);
  const d = a === 0 ? 0 : Math.max(0, digits - 1 - Math.max(0, Math.floor(Math.log10(a))));
  return x.toLocaleString("en-US", { maximumFractionDigits: a < 1 ? digits : d, minimumFractionDigits: 0 });
}
export const fixed = (x: number, d: number) => x.toLocaleString("en-US", { maximumFractionDigits: d, minimumFractionDigits: d });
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
export const int = (x: number) => Math.round(x).toLocaleString("en-US");
