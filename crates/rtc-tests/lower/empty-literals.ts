// A `{}` beside another value has the type that its place asks for.
interface Options {
  name?: string;
  size?: number;
}

function shown(options: Options): string {
  return `${options.name ?? "none"} ${options.size ?? 0}`;
}

function count(given: string[] | Options): number {
  return Array.isArray(given) ? given.length : Object.keys(given).length;
}

function named(name: string | null): Options {
  return name === null ? {} : { name };
}

export function run(): string {
  const given: Options | undefined = named("a").name === "b" ? { size: 1 } : undefined;
  const kept: { options: Options } = { options: given ?? {} };
  const place = "there" as string | null;
  return [
    shown(named(null)),
    shown(named("a")),
    shown(kept.options),
    count(place === null ? {} : { name: place }),
    count(place === null ? { name: "" } : {}),
  ].join();
}
