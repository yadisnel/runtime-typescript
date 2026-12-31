// The signals of the browser: what runs, when, and until when.
// @filename: rt:client/mod.ts
export * from "../ui/client/signals.ts";
export { resource } from "../ui/client/resource.ts";
// @filename: main.ts
import {
  batch,
  computed,
  effect,
  onCleanup,
  onError,
  onMount,
  resource,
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

/** What a value of others throws goes to who reads it, which reads it again after a change. */
function without(): string {
  root(() => {
    const [count, setCount] = signal(0);
    const half = computed(() => {
      if (count() === 0) {
        throw new Error("nothing");
      }
      return count() / 2;
    });
    const isLarge = computed(() => half() > 1);
    effect(() => {
      try {
        seen.push(`${half()} ${isLarge()}`);
      } catch (error) {
        seen.push(error instanceof Error ? error.message : "");
      }
    });
    for (const next of [2, 4, 0, 0, 8]) {
      batch(() => setCount(next));
    }
  });
  return line("without");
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

/** Requests of the same data that are on their way at once, and that end in another order. */
async function requests(): Promise<string> {
  const ends: ((value: string) => void)[] = [];
  const failures: ((error: Error) => void)[] = [];
  const [source, setSource] = signal("a");
  const [get, { error, loading, refetch }] = resource(source, () =>
    new Promise<string>((resolve, reject) => {
      ends.push(resolve);
      failures.push(reject);
    }));
  const settle = async (): Promise<void> => {
    for (let turn = 0; turn < 20; turn += 1) {
      await Promise.resolve();
    }
  };
  const now = (): string => `${error()?.message ?? get()}${loading() ? "+" : ""}`;
  ends[0]!("first");
  await settle();
  seen.push(now());
  // While one is on its way, all that ask again wait for the same one, which starts after it.
  const all = ["second", "third", "fourth"].map((name) =>
    refetch().then(() => seen.push(`${name} ends`))
  );
  ends[1]!("one");
  await settle();
  seen.push(now());
  ends[2]!("two");
  await Promise.all(all);
  seen.push(now(), `${ends.length}`);
  const fifth = refetch();
  failures[3]!(new Error("no fifth"));
  await fifth;
  seen.push(now());
  // One for another source does not wait, and those before are of no use.
  const sixth = refetch();
  const seventh = refetch();
  batch(() => setSource("b"));
  ends[4]!("a");
  await settle();
  seen.push(now());
  ends[5]!("b");
  await Promise.all([sixth, seventh]);
  seen.push(now(), `${ends.length}`);
  return line("requests");
}

export async function run(): Promise<string> {
  return [counts(), branches(), owners(), errors(), without(), await later(), await requests()].join("\n");
}
