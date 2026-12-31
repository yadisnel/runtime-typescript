const COUNT = `const loads = Number(sessionStorage.getItem("loads") ?? 0) + 1;
sessionStorage.setItem("loads", String(loads));
`;

/** The script that tells the program the text of `shown` again and again: the next process does not know the last one. */
function telling(shown: string): string {
  return `${COUNT}setInterval(() => {
  ${shown}
  fetch("/seen", { method: "POST", body: text }).catch(() => {});
}, 20);
`;
}

/** The scripts of the pages, by their path: the policy of the answers of `rt` lets no script be inside a page. */
export const scripts: ReadonlyMap<string, string> = new Map([
  [
    "/watched.js",
    telling(
      `const cover = document.querySelector("rt-dev-overlay")?.shadowRoot.querySelector(".cover");
  const text = loads + " " + (cover?.innerText ?? "nothing");`,
    ),
  ],
  ["/styled.js", telling(`const color = getComputedStyle(document.body).color;
  const text = loads + " " + color + " " + document.styleSheets.length;`)],
  ["/counted.js", telling(`const island = document.querySelector("rt-island");
  const [button, input] = [island.querySelector("button"), island.querySelector("input")];
  if (island.hasAttribute("data-r") && !globalThis.isUsed) {
    globalThis.isUsed = true;
    for (let at = 0; at < 5; at += 1) button.click();
    input.value = "typed";
  }
  const text = [loads, island.firstElementChild.localName, button.textContent, input.value].join(" ");`)],
]);

/** A page that tells the program what it shows: how many times it was loaded and the text over it. */
export const watched = `<!doctype html><title>watched</title><body><script src="/watched.js"></script></body>`;

/** A page with the style sheet at `sheet`, which tells the program how many times it was loaded and its colour. */
export function styled(sheet: string): string {
  const link = `<link rel="stylesheet" href="${sheet}">`;
  return `<!doctype html><title>styled</title>${link}<body><script src="/styled.js"></script></body>`;
}
