// The signals of the browser: what runs, when, and until when (043 FR-005).
// @filename: rt:client/mod.ts
export * from "../ui/client/signals.ts";
// @filename: main.ts
import {
  batch,
  computed,
  effect,
  onCleanup,
  onError,
  onMount,
  root,
  signal,
  untrack,
} from "rt:client";

const seen: string[] = [];

/** What was seen since the last time, in a line. */
function line(name: string): string {
  return `${name}: ${seen.splice(0).join(" ")}`;
}

function counts(): string {
  const [count, setCount] = signal(1);
  const [name, setName] = signal("a");
  const double = computed(() => {
    seen.push("double");
    return count() * 2;
  });
  const isLarge = computed(() => double() > 4);
  effect(() => {
    seen.push(`large=${isLarge()}`);
  });
  effect(() => {
    seen.push(`${name()}${untrack(count)}`);
  });
  batch(() => setCount(2));
  seen.push("|");
  batch(() => {
    setCount(3);
    setName("b");
    setCount((previous) => previous + 1);
  });
  seen.push("|");
  batch(() => setName("b"));
  return line("counts");
}

function branches(): string {
  const [isOn, setOn] = signal(true);
  const [value, setValue] = signal(1);
  effect(() => {
    seen.push(isOn() ? `on${value()}` : "off");
    return () => seen.push("end");
  });
  batch(() => setOn(false));
  batch(() => setValue(2));
  batch(() => setOn(true));
  return line("branches");
}

function owners(): string {
  const [value, setValue] = signal(1);
  const end = root((dispose) => {
    effect(() => {
      const outer = value();
      onCleanup(() => seen.push(`out${outer}`));
      effect(() => {
        seen.push(`in${value()}`);
        onCleanup(() => seen.push("inner"));
      });
    });
    return dispose;
  });
  batch(() => setValue(2));
  end();
  batch(() => setValue(3));
  return line("owners");
}

function errors(): string {
  const [value, setValue] = signal(1);
  root(() => {
    onError((error) => seen.push(error.message));
    effect(() => {
      if (value() > 1) {
        throw new Error(`no ${value()}`);
      }
    });
    effect(() => {
      seen.push(`after${value()}`);
    });
  });
  batch(() => setValue(2));
  const [turn, setTurn] = signal(0);
  effect(() => setTurn(turn() + 1));
  try {
    batch(() => setTurn(0));
  } catch (error) {
    seen.push(error instanceof Error ? error.message : "?");
  }
  return line("errors");
}

async function later(): Promise<string> {
  const [value, setValue] = signal(1);
  const [same] = signal({ id: 1 }, { equals: (a, b) => a.id === b.id });
  root(() => {
    onMount(() => {
      seen.push("mounted");
    });
    effect(() => {
      seen.push(`${value()}${same().id}`);
    });
  });
  setValue(2);
  setValue(3);
  seen.push("now");
  await Promise.resolve();
  await Promise.resolve();
  return line("later");
}

export async function run(): Promise<string> {
  return [counts(), branches(), owners(), errors(), await later()].join("\n");
}
