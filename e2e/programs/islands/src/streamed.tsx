import { Duration } from "rt:time";
import { sleep } from "rt:timer";
import { type JSX, Suspense, unsafeHTML } from "rt:ui";

import { Likes } from "./likes.tsx";

/** Tells the program when both islands are ready. */
const told = `<script type="module">
const ready = () => document.querySelectorAll("rt-island[data-r]").length;
while (ready() < 2) { await new Promise((next) => setTimeout(next, 10)); }
await fetch("/seen", { method: "POST", body: "streamed " + ready() });
</script>`;

/** The browser may ask for the module of the first island and run it before the second one comes. */
async function After({ time }: { time: string }): Promise<JSX.Element> {
  await sleep(Duration.parse(time));
  return <Likes start={1} since={new Date(5)} names={[time]} />;
}

export function Streamed(): JSX.Element {
  return (
    <html lang="en">
      <head><title>streamed</title></head>
      <body>
        <Suspense fallback="first"><After time="50ms" /></Suspense>
        <Suspense fallback="second"><After time="1500ms" /></Suspense>
        {unsafeHTML(told)}
      </body>
    </html>
  );
}
