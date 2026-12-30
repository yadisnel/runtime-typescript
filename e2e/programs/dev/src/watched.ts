/** A page that tells the program what it shows: how many times it was loaded and the text over it. */
export const watched = `<!doctype html><title>watched</title><body><script>
const loads = Number(sessionStorage.getItem("loads") ?? 0) + 1;
sessionStorage.setItem("loads", String(loads));
let last = "";
setInterval(() => {
  const cover = document.querySelector("rt-dev-overlay")?.shadowRoot.querySelector(".cover");
  const text = loads + " " + (cover?.innerText ?? "nothing");
  if (text === last) return;
  fetch("/seen", { method: "POST", body: text }).then(() => { last = text; }, () => {});
}, 20);
</script></body>`;

/** A page with the style sheet at `sheet`, which tells the program how many times it was loaded and its colour. */
export function styled(sheet: string): string {
  return `<!doctype html><title>styled</title><link rel="stylesheet" href="${sheet}"><body><script>
const loads = Number(sessionStorage.getItem("loads") ?? 0) + 1;
sessionStorage.setItem("loads", String(loads));
let last = "";
setInterval(() => {
  const text = loads + " " + getComputedStyle(document.body).color + " " + document.styleSheets.length;
  if (text === last) return;
  fetch("/seen", { method: "POST", body: text }).then(() => { last = text; }, () => {});
}, 20);
</script></body>`;
}
