const LIMIT = 30;
const form = document.querySelector("[data-search]");
const input = form.querySelector("input");
const list = document.querySelector("[data-results]");
const none = document.querySelector("[data-none]");

// How well a name has the text: whole, at its start, at the start of its last part, or inside.
function rank(name, text) {
  const lower = name.toLowerCase();
  const last = lower.slice(lower.lastIndexOf(".") + 1);
  if (lower === text || last === text) return 0;
  if (lower.startsWith(text)) return 1;
  if (last.startsWith(text)) return 2;
  return lower.includes(text) ? 3 : -1;
}

function row([name, kind, place, said]) {
  const link = document.createElement("a");
  link.href = place;
  for (const [tag, text] of [["strong", name], ["small", kind], ["span", said]]) {
    link.appendChild(document.createElement(tag)).textContent = text;
  }
  const item = document.createElement("li");
  item.append(link);
  return item;
}

function show() {
  const text = input.value.trim().toLowerCase();
  const found = index.map((entry) => [text === "" ? -1 : rank(entry[0], text), entry]).filter(([at]) => at >= 0);
  found.sort((a, b) => a[0] - b[0] || a[1][0].length - b[1][0].length);
  list.replaceChildren(...found.slice(0, LIMIT).map(([, entry]) => row(entry)));
  list.hidden = found.length === 0;
  none.hidden = text === "" || found.length > 0;
}

form.hidden = false;
// Where the modules are above the text, and not beside it, they start closed.
document.querySelector("nav details").open = matchMedia("(min-width: 1024px)").matches;
input.addEventListener("input", show);
form.addEventListener("submit", (event) => {
  event.preventDefault();
  list.querySelector("a")?.click();
});
list.addEventListener("click", () => {
  input.value = "";
  show();
});
document.addEventListener("keydown", (event) => {
  if (event.key === "/" && document.activeElement !== input) {
    event.preventDefault();
    input.focus();
  } else if (event.key === "Escape") {
    input.value = "";
    show();
  }
});
