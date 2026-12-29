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
