// The theme and the language before anything is drawn.
(function () {
  // What fails before able.js is there to say so waits for it here.
  window.rrtisanEarly = [];
  window.addEventListener(
    "error",
    function (e) {
      if (window.rrtisanEarly) window.rrtisanEarly.push(e);
    },
    true,
  );
  var get = function (k) {
    try {
      return localStorage.getItem("rrtisan." + k);
    } catch (e) {
      return null;
    }
  };
  var theme = get("theme");
  if (theme !== "light" && theme !== "dark") theme = matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  document.documentElement.dataset.theme = theme;
  document.documentElement.lang = get("lang") || (navigator.language.slice(0, 2) === "ko" ? "ko" : "en");
})();
