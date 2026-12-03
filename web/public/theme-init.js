// Applies the saved theme before the app loads, so it doesn't flash the wrong colors.
(function () {
  var theme = "black";
  try {
    var saved = JSON.parse(localStorage.getItem("fashionablyquick.appearance") || "null");
    if (saved && typeof saved.theme === "string") theme = saved.theme;
  } catch (e) {}
  if (theme === "system") theme = window.matchMedia("(prefers-color-scheme: dark)").matches ? "black" : "light";
  if (!/^(black|dark|midnight|forest|light)$/.test(theme)) theme = "black";
  document.documentElement.dataset.theme = theme;
})();
