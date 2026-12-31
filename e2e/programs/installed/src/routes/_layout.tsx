import { type Layout, Script } from "rt:ui";

export const serviceWorker = { precache: "pages", offline: "/offline" };

/**
 * Once the browser has the worker, waits until there is no server, goes to a page that only the server makes and to one of
 * the build, and tells the program the title of each one when it is back.
 */
const TOLD = `(async () => {
const wait = () => new Promise((next) => setTimeout(next, 20));
const isThere = () => fetch("/seen").then(() => true, () => false);
const tell = (body) => fetch("/seen", { method: "POST", body }).then(() => true, () => false);
const title = document.querySelector("h1").textContent;
const first = sessionStorage.getItem("first");
if (location.pathname === "/") {
  await navigator.serviceWorker.ready;
  await tell("ready");
  while (await isThere()) { await wait(); }
  location.href = "/now";
} else if (first === null) {
  sessionStorage.setItem("first", title);
  location.href = "/about";
} else {
  while (!await tell(first + ", " + title)) { await wait(); }
}
})()`;

const Root: Layout = ({ children }) => (
  <html lang="en"><body>{children}<Script>{TOLD}</Script></body></html>
);

export default Root;
