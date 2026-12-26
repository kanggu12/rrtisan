// A canvas as a file.

// Whether a page gets back what it has painted. Firefox gives noise instead when it guards against being recognized, until
// one allows it for a page. The slight changes of other guards are not to be seen, and pass.
let honest: boolean | null = null;
function reads(): boolean {
  const g = Object.assign(document.createElement("canvas"), { width: 8, height: 1 }).getContext("2d", { willReadFrequently: true });
  if (!g) return false;
  const tone = (i: number) => 20 + 30 * i;
  for (let i = 0; i < 8; i++) {
    g.fillStyle = `rgb(${tone(i)} ${tone(7 - i)} 90)`;
    g.fillRect(i, 0, 1, 1);
  }
  const px = g.getImageData(0, 0, 8, 1).data;
  return Array.from({ length: 8 }, (_, i) => Math.abs(px[i * 4]! - tone(i)) + Math.abs(px[i * 4 + 1]! - tone(7 - i))).every((x) => x < 12);
}

// The canvas is taken as it is at the call, and may be painted again right after it.
export async function fileOf(c: HTMLCanvasElement, type = "image/png", quality?: number): Promise<Blob> {
  // Asked again after a no: it may have been allowed since.
  honest = honest || reads();
  if (!honest) throw new Error("this browser keeps pages from reading pictures");
  const b = await new Promise<Blob | null>((f) => c.toBlob(f, type, quality));
  if (!b) throw new Error("the picture is too large for this browser");
  return b;
}
