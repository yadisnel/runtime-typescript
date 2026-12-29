// What the DOM standard says of `EventTarget` where Node does something else. The expected output is that of the standard.
const lines: string[] = [];
const out = (...values: readonly unknown[]): void => {
  lines.push(values.map(String).join(" "));
};

export function run(): string {
  const target = new EventTarget();
  target.addEventListener("a", () => out("bubble"));
  target.addEventListener("a", () => out("capture"), true);
  target.dispatchEvent(new Event("a"));

  // A listener of capture that stops the event keeps it from the others.
  target.addEventListener("b", () => out("never"));
  target.addEventListener("b", (event) => event.stopPropagation(), { capture: true });
  target.addEventListener("b", () => out("same round"), { capture: true });
  target.dispatchEvent(new Event("b"));

  // An event that was stopped before it is given reaches nobody, and can be given again.
  const stopped = new Event("c");
  target.addEventListener("c", () => out("again"));
  stopped.stopPropagation();
  target.dispatchEvent(stopped);
  target.dispatchEvent(stopped);

  // A listener added on the way is for the next event.
  target.addEventListener(
    "d",
    () => {
      out("first");
      target.addEventListener("d", () => out("late"), { once: true });
    },
    { once: true },
  );
  target.dispatchEvent(new Event("d"));
  out("-");
  target.dispatchEvent(new Event("d"));

  // An event that is on its way cannot be given.
  const event = new Event("e");
  target.addEventListener("e", () => {
    try {
      target.dispatchEvent(event);
    } catch (error) {
      out(error);
      out(error instanceof DOMException, error instanceof DOMException && error.name);
    }
  });
  out(target.dispatchEvent(event));

  // The code is a text (JD-120).
  const failure = new DOMException("gone", "AbortError");
  out(failure.name, failure.message, failure.code);
  return lines.join("\n");
}
