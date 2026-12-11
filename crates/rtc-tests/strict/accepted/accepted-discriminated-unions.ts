// milestone: M1
type UiEvent =
  | { kind: "click"; x: number; y: number }
  | { kind: "key"; code: string }
  | { kind: "close" };

function render(e: UiEvent): string {
  switch (e.kind) {
    case "click":
      return `click at ${e.x},${e.y}`;
    case "key":
      return `key ${e.code}`;
    case "close":
      return "close";
    default: {
      const unreachable: never = e;
      return unreachable;
    }
  }
}

function main(): void {
  const events: UiEvent[] = [{ kind: "click", x: 1, y: 2 }, { kind: "key", code: "Enter" }, { kind: "close" }];
  for (const e of events) {
    console.log(render(e));
  }
}

main();
