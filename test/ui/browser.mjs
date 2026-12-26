// The browser that the tests of the page use: BROWSER=chromium (without it), firefox or webkit.
import { chromium, firefox, webkit } from "playwright";

export const name = process.env.BROWSER ?? "chromium";
// `without`: a browser that gives pages no WebGL, as one without hardware acceleration does.
export async function launch({ without = false } = {}) {
  const b = await (name === "firefox"
    ? // Firefox draws in 3D only with a screen, which is a virtual one in scripts/browsers.sh.
      firefox.launch({
        headless: false,
        firefoxUserPrefs: without
          ? { "webgl.disabled": true }
          : { "webgl.force-enabled": true },
      })
    : name === "webkit"
      ? webkit.launch()
      : chromium.launch({
          args: without
            ? ["--disable-3d-apis", "--disable-gpu"]
            : [
                "--use-angle=gl",
                "--enable-gpu",
                "--ignore-gpu-blocklist",
                "--enable-unsafe-swiftshader",
              ],
        }));
  // The machines that run these tests have no graphics card, and there the page draws in its simple way. PEN=1 tests that;
  // without it the shaders are tested, as they run on a machine with a card. What the page says about it once stays away.
  if (!without) {
    const make = b.newContext.bind(b);
    b.newContext = async (o) => {
      const c = await make(o);
      await c.addInitScript((pen) => {
        localStorage.setItem("rrtisan.told", '"soft"');
        if (!pen) localStorage.setItem("rrtisan.webgl", "true");
      }, !!process.env.PEN);
      return c;
    };
  }
  return b;
}
