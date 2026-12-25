// Only where the page comes from a plain web server: gives every file the two headers that isolate the page from
// other sites. A browser tells such a page the time in steps of 5 or 20 microseconds; without them the steps are a
// tenth of a millisecond or a whole one, which is longer than many plans take.
self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (e) => e.waitUntil(self.clients.claim()));
self.addEventListener("fetch", (e) => {
  const q = e.request;
  if (q.method !== "GET" || new URL(q.url).origin !== self.location.origin) return;
  e.respondWith(
    fetch(q).then((r) => {
      if (!r.status) return r;
      const h = new Headers(r.headers);
      h.set("Cross-Origin-Opener-Policy", "same-origin");
      h.set("Cross-Origin-Embedder-Policy", "require-corp");
      return new Response(r.body, { status: r.status, statusText: r.statusText, headers: h });
    }),
  );
});
