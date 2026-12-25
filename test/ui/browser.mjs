// The browser that the tests of the page use: BROWSER=chromium (without it), firefox or webkit.
import { chromium, firefox, webkit } from "playwright";

export const name = process.env.BROWSER ?? "chromium";
export const launch = () =>
  name === "firefox"
    ? // Firefox draws in 3D only with a screen, which is a virtual one in scripts/browsers.sh.
      firefox.launch({ headless: false, firefoxUserPrefs: { "webgl.force-enabled": true } })
    : name === "webkit"
      ? webkit.launch()
      : chromium.launch({ args: ["--use-angle=gl", "--enable-gpu", "--ignore-gpu-blocklist", "--enable-unsafe-swiftshader"] });
