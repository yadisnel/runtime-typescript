const COUNT = `const loads = Number(sessionStorage.getItem("loads") ?? 0) + 1;
sessionStorage.setItem("loads", String(loads));
let last = "";
`;

/** The script that tells the program each text of `shown` that is not the last one. */
function telling(shown: string): string {
  return `${COUNT}setInterval(() => {
  ${shown}
  if (text === last) return;
  fetch("/seen", { method: "POST", body: text }).then(() => { last = text; }, () => {});
}, 20);
`;
}

/** The scripts of the pages, by their path: the policy of the answers of `rt` lets no script be inside a page. */
export const scripts: ReadonlyMap<string, string> = new Map([
  ["/watched.js", telling(`const cover = document.querySelector("rt-dev-overlay")?.shadowRoot.querySelector(".cover");
  const text = loads + " " + (cover?.innerText ?? "nothing");`)],
  ["/styled.js", telling(`const color = getComputedStyle(document.body).color;
  const text = loads + " " + color + " " + document.styleSheets.length;`)],
]);

/** A page that tells the program what it shows: how many times it was loaded and the text over it. */
export const watched = `<!doctype html><title>watched</title><body><script src="/watched.js"></script></body>`;

/** A page with the style sheet at `sheet`, which tells the program how many times it was loaded and its colour. */
export function styled(sheet: string): string {
  const link = `<link rel="stylesheet" href="${sheet}">`;
  return `<!doctype html><title>styled</title>${link}<body><script src="/styled.js"></script></body>`;
}
