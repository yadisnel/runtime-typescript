// What the pages that walk through an application in a frame share. The front of the test keeps what they tell.
const frame = document.querySelector("iframe");
const lines = [];
const say = (line) => lines.push(line);
const next = (time) => new Promise((resolve) => setTimeout(resolve, time));

/** Waits until `right` gives something, for ten seconds. */
async function until(right, what) {
  for (let tries = 0; tries < 1000; tries += 1) {
    const found = right();
    if (found) {
      return found;
    }
    await next(10);
  }
  throw new Error(`never: ${what}`);
}

const inside = () => frame.contentDocument;

/** Does `act`, which opens another document in the frame, and waits until it has loaded. */
async function loaded(act, what) {
  const before = inside();
  act();
  await until(() => {
    const now = inside();
    return now !== null && now !== before && now.URL !== "about:blank" && now.readyState === "complete";
  }, what);
}

const open = (path) => loaded(() => { frame.src = path; }, path);

/** Runs `work` and tells its lines; the last one is `end`, or what failed. */
async function walk(work) {
  try {
    await work();
    say("end");
  } catch (error) {
    say(`failed: ${error.message} in ${inside()?.URL}`);
  }
  await fetch("/told/lines", { method: "POST", body: lines.join("\n") });
}
