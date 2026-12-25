// The theme and the language before anything is drawn.
(function () {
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
