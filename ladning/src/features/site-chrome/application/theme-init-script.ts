export const themeInitScript = `
(() => {
  try {
    const raw = localStorage.getItem("qaspa-theme");
    const preference = ["dark", "light", "system"].includes(raw) ? raw : "dark";
    const theme = preference === "system"
      ? (matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark")
      : preference;
    document.documentElement.dataset.theme = theme;
    document.documentElement.dataset.themePreference = preference;
  } catch {
    document.documentElement.dataset.theme = "dark";
    document.documentElement.dataset.themePreference = "dark";
  }
})();
`;
