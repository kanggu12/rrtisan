// From a drawing in lines and words to what a paper, a slide or a message takes: a picture of so many dots per inch, or a
// page as large as the drawing that the browser writes as PDF.
import { FONTS } from "./paper";

// ---- letters

const bare = (s: string) => s.replace(/[\x22']/g, "");
// Which characters a font face of the page is for.
function covers(range: string, letters: Set<number>): boolean {
  if (!range) return true;
  return range.split(",").some((part) => {
    const [a, b] = part
      .trim()
      .replace(/^U\+/i, "")
      .split("-")
      .map((x) => [parseInt(x.replace(/\?/g, "0"), 16), parseInt(x.replace(/\?/g, "F"), 16)] as const) as [
      readonly [number, number],
      (readonly [number, number])?,
    ];
    for (const c of letters) if (c >= a[0] && c <= (b ?? a)[1]) return true;
    return false;
  });
}

const read = (b: Blob) =>
  new Promise<string>((done, no) => {
    const r = new FileReader();
    r.onload = () => done(r.result as string);
    r.onerror = () => no(r.error as Error);
    r.readAsDataURL(b);
  });
const had = new Map<string, Promise<string>>();
export const carried = (url: string) => {
  let p = had.get(url);
  if (!p) had.set(url, (p = fetch(url).then(async (r) => read(await r.blob()))));
  return p;
};

// The fonts of this page that a drawing needs, as rules that carry them. A picture is drawn apart from the page and knows
// none of its fonts.
async function fonts(svg: string): Promise<string> {
  const letters = new Set([...svg].map((c) => c.codePointAt(0)!));
  const wanted = new Map([
    [FONTS.sans.split(",")[0]!, "Pretendard Variable"],
    [FONTS.serif.split(",")[0]!, "STIX Two Text"],
  ]);
  const out: Promise<string>[] = [];
  for (const [name, own] of wanted) {
    if (!svg.includes(name)) continue;
    for (const sheet of document.styleSheets) {
      for (const r of sheet.cssRules) {
        if (!(r instanceof CSSFontFaceRule)) continue;
        const s = r.style;
        if (bare(s.getPropertyValue("font-family")) !== own || !covers(s.getPropertyValue("unicode-range"), letters)) continue;
        const url = bare(/url\(([^)]+)/.exec(s.getPropertyValue("src"))?.[1] ?? "");
        if (!url) continue;
        const from = new URL(url, sheet.href ?? location.href).href;
        const weight = s.getPropertyValue("font-weight") || "400";
        const range = s.getPropertyValue("unicode-range");
        out.push(
          carried(from).then(
            (data) => `@font-face{font-family:"${name}";font-weight:${weight};src:url(${data}) format("woff2")${range ? `;unicode-range:${range}` : ""}}`,
          ),
        );
      }
    }
  }
  return (await Promise.all(out)).join("");
}

// The drawing with its fonts in it.
async function whole(svg: string): Promise<string> {
  const css = await fonts(svg);
  return css ? svg.replace(/(<svg[^>]*>)/, (m) => `${m}<style>${css}</style>`) : svg;
}

// What lies behind a drawing.
const groundOf = (svg: string) => /data-ground="(#[0-9a-f]{6})"/.exec(svg)?.[1] ?? "#ffffff";

// ---- dots

// The width and the height that the first line of a drawing says.
const SIZE = /(<svg[^>]*?) width=\S+ height=\S+/;
const sizeOf = (svg: string): [number, number, number] => {
  const d = new DOMParser().parseFromString(svg.slice(0, svg.indexOf(">", svg.indexOf("<svg")) + 1) + "</svg>", "image/svg+xml").documentElement;
  const [w, h] = [d.getAttribute("width")!, d.getAttribute("height")!];
  // How many of its units go to the inch.
  return [parseFloat(w), parseFloat(h), w.endsWith("mm") ? 25.4 : 96];
};

const table = Uint32Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c;
});
const sum = (b: Uint8Array) => {
  let c = ~0;
  for (const x of b) c = table[(c ^ x) & 255]! ^ (c >>> 8);
  return ~c >>> 0;
};

// Writes into a PNG how large its dots are, so that a text program sets it in its true size.
export async function sized(png: Blob, dpi: number): Promise<Blob> {
  const b = new Uint8Array(await png.arrayBuffer());
  const part = new Uint8Array(21);
  const v = new DataView(part.buffer);
  const per = Math.round(dpi / 0.0254);
  v.setUint32(0, 9);
  part.set([112, 72, 89, 115], 4); // pHYs
  v.setUint32(8, per);
  v.setUint32(12, per);
  part[16] = 1; // per meter
  v.setUint32(17, sum(part.subarray(4, 17)));
  // Right after the signature and the head, which are 33 bytes in every PNG.
  return new Blob([b.subarray(0, 33), part, b.subarray(33)], { type: "image/png" });
}

// A drawing as a picture with so many dots per inch. A drawing without a size on paper counts 96 pixels to the inch.
export async function dots(svg: string, dpi: number): Promise<Blob> {
  const [w, h, unit] = sizeOf(svg);
  const per = dpi / unit;
  const [wide, high] = [Math.round(w * per), Math.round(h * per)];
  // Its own size is the one that is asked for: a browser that draws it in another one first would blur it.
  const full = (await whole(svg)).replace(SIZE, `$1 width="${wide}" height="${high}"`);
  const url = URL.createObjectURL(new Blob([full], { type: "image/svg+xml" }));
  try {
    const img = new Image();
    img.src = url;
    await img.decode();
    const c = document.createElement("canvas");
    [c.width, c.height] = [wide, high];
    const g = c.getContext("2d", { alpha: false })!;
    // Safari reads the fonts of a drawing only while it draws it for the first time.
    for (let k = 0; k < (/^((?!chrome|android).)*safari/i.test(navigator.userAgent) ? 3 : 1); k++) {
      if (k) await new Promise((f) => setTimeout(f, 60));
      g.fillStyle = groundOf(svg);
      g.fillRect(0, 0, wide, high);
      g.drawImage(img, 0, 0, wide, high);
    }
    const b = await new Promise<Blob | null>((f) => c.toBlob(f, "image/png"));
    if (!b) throw new Error("the picture is too large for this browser");
    return await sized(b, dpi);
  } finally {
    URL.revokeObjectURL(url);
  }
}

// ---- a page

// The page that holds the drawing and nothing else.
export async function page(svg: string, name: string): Promise<string> {
  const [w, h] = sizeOf(svg);
  const body = (await whole(svg)).replace(/^<\?xml[^>]*>\s*/, "");
  // A hair more than the drawing: what is rounded up must not begin a second page.
  const css = `@page{size:${w}mm ${h + 0.1}mm;margin:0}html,body{margin:0;padding:0;background:${groundOf(svg)};print-color-adjust:exact;-webkit-print-color-adjust:exact}svg{display:block}`;
  const title = name.replace(/[&<>]/g, "");
  return `<!doctype html><html><head><meta charset="utf-8"><title>${title}</title><style>${css}</style></head><body>${body}</body></html>`;
}

// Hands the page to the browser, whose own window has the place for the file.
export async function print(svg: string, name: string) {
  const f = document.createElement("iframe");
  f.style.cssText = "position:fixed;left:-10000px;width:1000px;height:1000px;border:0";
  f.setAttribute("aria-hidden", "true");
  document.body.append(f);
  const d = f.contentDocument!;
  d.open();
  d.write(await page(svg, name));
  d.close();
  await d.fonts.ready;
  const w = f.contentWindow!;
  // The name of the file is that of the outer page in some browsers.
  const was = document.title;
  document.title = name;
  const end = () => ((document.title = was), f.remove());
  w.addEventListener("afterprint", () => setTimeout(end, 0), { once: true });
  w.focus();
  w.print();
}
