// Says what is wrong where the page cannot be shown: in a browser that is too old for it, or when a part of it did not come.
// Written so that old browsers understand it.
(function () {
  var html = document.documentElement;
  var korean = html.lang === "ko";
  var dark = html.getAttribute("data-theme") !== "light";

  // The functions and rules that the page is built on. The youngest of each browser are the ones asked for.
  function able() {
    try {
      return (
        "noModule" in document.createElement("script") &&
        typeof [].toSorted === "function" &&
        typeof [].findLast === "function" &&
        typeof structuredClone === "function" &&
        typeof ResizeObserver === "function" &&
        CSS.supports("color", "color-mix(in oklab, red, blue)") &&
        CSS.supports("container-type", "inline-size")
      );
    } catch (e) {
      return false;
    }
  }

  function make(name, style, text, into) {
    var e = document.createElement(name);
    e.style.cssText = style;
    if (text) e.appendChild(document.createTextNode(text));
    if (into) into.appendChild(e);
    return e;
  }

  // A sheet in the look of the page, without its style sheet, which may be what is missing.
  function say(title, text, rows, again) {
    if (html.getAttribute("data-fault")) return;
    html.setAttribute("data-fault", "1");
    var ink = dark ? "#f2f2f3" : "#1b1c1e";
    var soft = dark ? "#a9abb1" : "#5a5d64";
    var line = dark ? "#38393d" : "#d3d5da";
    var font = "font-family:Pretendard,Inter,'Segoe UI','Apple SD Gothic Neo','Malgun Gothic',system-ui,sans-serif;";
    html.style.background = dark ? "#0d0d0e" : "#ececee";
    document.body.style.margin = "0";
    var box = make(
      "div",
      font +
        "position:absolute;left:0;right:0;top:18%;z-index:99;box-sizing:border-box;width:440px;max-width:92%;margin:0 auto;padding:24px;font-size:14px;line-height:1.6;" +
        "word-break:keep-all;border:1px solid " +
        line +
        ";border-radius:2px;color:" +
        ink +
        ";background:" +
        (dark ? "#161617" : "#ffffff"),
    );
    box.setAttribute("role", "alert");
    var logo = make("img", "display:block;width:36px;height:36px;margin-bottom:16px", "", box);
    logo.src = "./icon.svg";
    logo.alt = "rrtisan";
    make("div", "font-size:17px;font-weight:600", title, box);
    make("div", "margin-top:6px;color:" + soft, text, box);
    if (rows) {
      var list = make("div", "margin-top:16px;border-top:1px solid " + line, "", box);
      for (var i = 0; i < rows.length; i++) {
        var row = make("div", "overflow:hidden;padding:8px 0;border-bottom:1px solid " + line, "", list);
        make("span", "float:left", rows[i][0], row);
        make("span", "float:right;color:" + soft, rows[i][1], row);
      }
    }
    if (again) {
      var b = make(
        "button",
        font +
          "margin-top:20px;height:32px;padding:0 16px;border:0;border-radius:2px;font-size:14px;font-weight:600;cursor:pointer;color:" +
          (dark ? "#141414" : "#ffffff") +
          ";background:" +
          ink,
        again,
        box,
      );
      b.onclick = function () {
        location.reload();
      };
    }
    document.body.appendChild(box);
  }

  if (!able()) {
    say(
      korean ? "이 브라우저에서는 열 수 없습니다" : "This browser is too old",
      korean
        ? "화면에 필요한 기능이 없는 버전입니다. 아래 버전부터 열립니다. 명령줄과 API는 브라우저 없이도 그대로 쓸 수 있습니다."
        : "It lacks functions that the pages are built on. These versions and newer ones open them. The commands and the API work without a browser.",
      korean
        ? [
            ["Chrome, Edge", "111 이상"],
            ["Firefox", "115 이상"],
            ["Safari", "16.4 이상"],
          ]
        : [
            ["Chrome, Edge", "111 or newer"],
            ["Firefox", "115 or newer"],
            ["Safari", "16.4 or newer"],
          ],
    );
    return;
  }

  // A script or a style sheet that did not come, or a fault before anything was drawn.
  function failed(e) {
    var from = e.target;
    var part = from && (from.tagName === "SCRIPT" || (from.tagName === "LINK" && from.rel === "stylesheet"));
    if (!part && (!e.message || document.getElementById("root").childNodes.length)) return;
    say(
      korean ? "화면을 열지 못했습니다" : "The page could not be opened",
      part
        ? korean
          ? "화면의 일부를 프로그램에서 받지 못했습니다. 프로그램이 실행 중인지 확인해 주세요."
          : "A part of it did not come from the program. Is it still running?"
        : e.message,
      null,
      korean ? "다시 불러오기" : "Load it again",
    );
  }
  var early = window.rrtisanEarly || [];
  window.rrtisanEarly = null;
  for (var i = 0; i < early.length; i++) failed(early[i]);
  window.addEventListener("error", failed, true);
})();
