/** What a person does on the pages, and what the program is told of it: a line for each thing. */
export const told = `
const at = (id) => document.getElementById(id);
const text = (query) => (document.querySelector(query)?.textContent ?? "none").trim();
const next = (time) => new Promise((resolve) => setTimeout(resolve, time));
const said = JSON.parse(sessionStorage.getItem("said") ?? "[]");
const say = (what) => { said.push(what); sessionStorage.setItem("said", JSON.stringify(said)); };
const tell = () => fetch("/seen", { method: "POST", body: said.join("\\n") });
const until = async (right, what) => {
  for (let tries = 0; !right(); tries += 1) {
    if (tries > 500) { throw new Error("never: " + what); }
    await next(10);
  }
};
const isShown = (title) => until(() => text("h1") === title, title);
const go = async (id, title) => { at(id).click(); await isShown(title); await next(30); };
const back = async (title) => { history.back(); await isShown(title); await next(60); };
const forward = async (title) => { history.forward(); await isShown(title); await next(60); };
const where = (of) => text("#where-" + of);
const asked = () => performance.getEntriesByType("resource").filter((one) => one.name.includes("_rt_segments"));
const failed = [];
addEventListener("error", (event) => failed.push(event.message));
let moves = 0;
const start = document.startViewTransition?.bind(document);
if (start !== undefined) {
  document.startViewTransition = (change) => { moves += 1; return start(change); };
}

async function links() {
  await until(() => document.querySelectorAll("rt-island:not([data-r])").length === 0, "islands");
  await until(() => asked().length === 1, "a page before its click");
  say("before the click " + new URL(asked()[0].name).pathname);
  const [menu, state] = [at("menu"), at("where-root")];
  state.querySelector("button").click();
  await go("to-red", "team red");
  say("asked " + asked().length + ", " + location.pathname + ", " + document.title + ", " + text("[aria-live]"));
  say("titles " + document.querySelectorAll("title").length + ", description " + (document.querySelector("meta[name=description]") !== null));
  say("the same menu " + (menu === at("menu")) + ", the same island " + (state === at("where-root")));
  say(where("root") + " | " + where("team"));
  const team = at("team");
  at("where-team").querySelector("button").click();
  await go("to-task", "task 7 of red");
  say("waits " + (at("waits") !== null) + ", the same team " + (team === at("team")));
  await until(() => at("late") !== null, "late");
  say(text("#late") + ", waits " + (at("waits") !== null) + ", " + document.title);
  say(where("root") + " | " + where("team") + " | " + where("tasks"));
  await go("to-query", "team red");
  say(where("root") + " | " + where("team") + " | tasks " + (at("tasks") !== null));
  await go("to-blue", "team blue");
  say("another team " + (team !== at("team")) + ", " + where("root") + " | " + where("team"));
  await go("to-lost", "missing 404");
  say(document.title + " " + location.pathname + " " + at("summary").localName);
}

async function places() {
  await go("to-home", "home");
  scrollTo(0, 900);
  await next(50);
  await go("to-red", "team red");
  say("top " + scrollY);
  scrollTo(0, 500);
  await next(50);
  await back("home");
  say("back " + scrollY);
  await forward("team red");
  say("forward " + scrollY);
  await go("to-home", "home");
  await go("to-hash", "team red");
  say("hash " + location.hash + " " + (Math.abs(at("end").getBoundingClientRect().bottom - innerHeight) < 60 || at("end").getBoundingClientRect().top < 60));
  await go("to-home", "home");
  scrollTo(0, 700);
  await next(50);
  await go("keep", "team red");
  say("kept " + scrollY);
  const { length } = history;
  await go("to-home", "home");
  await go("replace", "team red");
  say("replaced " + (history.length === length + 1 || history.length === length));
  const red = at("to-red");
  await go("to-home", "home");
  red.setAttribute("href", "/teams/red#100%");
  await go("to-red", "team red");
  say("a hash that is no text " + location.hash + ", " + text("[aria-live]"));
  red.setAttribute("href", "/teams/red");
  const { setItem } = Storage.prototype;
  Storage.prototype.setItem = () => { throw new Error("full"); };
  scrollTo(0, 300);
  await next(50);
  at("to-home").click();
  await isShown("home");
  await next(60);
  await back("team red");
  Storage.prototype.setItem = setItem;
  say("without a storage " + location.pathname + " " + scrollY);
  const urls = [];
  const real = fetch;
  fetch = (url, how) => { urls.push(String(url)); return real(url, how); };
  at("outside").click();
  await next(100);
  fetch = real;
  say("asked for another site " + urls.length);
}

async function over() {
  await go("to-feed", "feed");
  const field = at("field");
  field.value = "typed";
  at("where-feed").querySelector("button").click();
  scrollTo(0, 3500);
  await next(50);
  const place = scrollY;
  const state = () => [location.pathname, document.title, text("#shown b"), at("field") === field && field.value,
    scrollY === place, text("#where-feed button"), "count " + text("#count")].join(", ");
  at("to-one").click();
  await until(() => at("shown") !== null, "over");
  await next(50);
  say(state());
  at("to-two").click();
  await until(() => text("#shown b") === "photo 2", "another one");
  await next(50);
  say(state());
  say(where("shown") + " | " + where("root"));
  at("where-shown").querySelector("button").click();
  const known = text("#count");
  at("more").open = true;
  at("refresh").click();
  await until(() => text("#count") !== known, "refresh");
  await next(100);
  say(state() + ", " + text("#where-shown button") + ", " + at("more").open);
  history.back();
  await until(() => text("#shown b") === "photo 1", "the first again");
  history.back();
  await until(() => at("shown") === null, "the feed");
  await next(60);
  say(state());
  history.forward();
  await until(() => at("shown") !== null, "over again");
  await next(60);
  say(state());
  at("close").click();
  await until(() => at("shown") === null, "closed");
  await next(60);
  say(state());
  at("to-one").click();
  await until(() => at("shown") !== null, "over before another page");
  await go("to-home", "home");
  await back("photo 1");
  say("whole " + location.pathname + ", " + (at("feed") === null));
  await back("feed");
  at("to-two").click();
  await until(() => at("shown") !== null, "over before the load");
  sessionStorage.setItem("step", "loaded");
  await tell();
  location.reload();
}

async function loaded() {
  say("loaded " + text("h1") + ", " + (at("feed") === null) + ", " + document.title);
  await go("to-feed", "feed");
  await back("photo 2");
  say("the entry of a whole page is whole " + (at("feed") === null));
  await go("to-feed", "feed");
  at("to-photo").click();
  await until(() => text("#shown b") === "photo 9", "from the menu");
  say("a link of another layout too");
}

async function transitions() {
  await go("to-home", "home");
  const none = moves;
  await go("to-moving", "moving");
  const one = moves;
  await go("to-home-moving", "home");
  const two = moves;
  await back("moving");
  const three = moves;
  matchMedia = () => ({ matches: true });
  await go("to-home-moving", "home");
  say("transitions " + (start === undefined ? "are not there" : [one - none, two - one, three - two, moves - three].join(" ")));
}

async function ahead() {
  const times = [];
  for (let count = 0; count < 9; count += 1) {
    performance.clearResourceTimings();
    at("to-photo").dispatchEvent(new Event("pointerover", { bubbles: true }));
    await until(() => asked().length === 1, "a page under the pointer");
    await next(30);
    const since = performance.now();
    at("to-photo").click();
    while (text("h1") !== "photo 9") { await new Promise(requestAnimationFrame); }
    times.push(performance.now() - since);
    await go("to-home", "home");
  }
  const middle = times.sort((one, other) => one - other)[4];
  say("a page asked for before its click is seen in " + (middle < 50 ? "less than 50 ms" : middle + " ms"));
}

async function many() {
  const button = at("where-root").querySelector("button");
  button.click();
  await next(30);
  const now = button.textContent;
  for (let count = 0; count < 50; count += 1) {
    await next(5);
    for (const [id, title] of [["to-red", "team red"], ["to-home", "home"]]) {
      at(id).click();
      await until(() => text("h1") === title, title);
    }
  }
  say("after 100 the same " + (button === at("where-root").querySelector("button")) + ", " + now + " " + button.textContent);
}

try {
  if (sessionStorage.getItem("step") === "loaded") {
    sessionStorage.setItem("step", "end");
    await until(() => document.querySelectorAll("rt-island:not([data-r])").length === 0, "islands");
    await loaded();
    await transitions();
    await ahead();
    await many();
    say("errors " + failed.join("; "));
    say("end");
    await tell();
  } else if (sessionStorage.getItem("step") === null) {
    await links();
    await places();
    await over();
  }
} catch (error) {
  say(String(error) + " at " + location.href + " errors " + failed.join("; "));
  say("end");
  await tell();
}
`;
