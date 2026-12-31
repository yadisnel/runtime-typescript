import { type JSX, Script } from "rt:ui";

import { Fails } from "../cart.tsx";

/** Says what the browser measures, moves the page once it is seen and makes who presses the button wait. */
const slow = `
const BUSY = 200;
const told = document.querySelector("[role=status]");
const painted = () => new Promise((next) => requestAnimationFrame(() => requestAnimationFrame(next)));
const isKnown = "interactionId" in (self.PerformanceEventTiming?.prototype ?? {});
for (const type of [...PerformanceObserver.supportedEntryTypes, ...(isKnown ? ["interactionId"] : [])]) {
  console.log("measures " + type);
}
document.querySelector("#count").addEventListener("click", async () => {
  const end = performance.now() + BUSY;
  while (performance.now() < end);
  await painted();
  told.textContent = "counted";
});
addEventListener("load", async () => {
  await painted();
  document.querySelector("#late").style.height = "200px";
  await painted();
  told.textContent = "moved";
});
`;

export default function Page(): JSX.Element {
  return (
    <main>
      <div id="late" />
      <h1>The largest text of the page</h1>
      <button id="count" type="button">Count</button>
      <p role="status">loading</p>
      <Fails />
      <Script>{slow}</Script>
    </main>
  );
}
