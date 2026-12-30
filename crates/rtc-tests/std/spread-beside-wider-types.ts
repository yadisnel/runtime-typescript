// A spread gives the fields that its type says, also when another type of the program has them with `undefined`.
import { i32 } from "rt:num";

interface Size {
  width: i32;
  height: i32;
}

interface Attributes {
  src?: string;
  width?: string | number | undefined;
  height?: string | number | undefined;
}

interface Named extends Size {
  name: string | undefined;
}

const USUAL: Size = { width: i32(1280), height: i32(720) };

function named(size: Size | undefined, name?: string): Named {
  return { ...(size ?? USUAL), name };
}

function rest({ src, ...others }: Attributes): string {
  return `${src ?? "nothing"} ${JSON.stringify(others)}`;
}

export function run(): string {
  const small = named({ width: i32(3), height: i32(4) }, "small");
  const usual = named(undefined);
  return [
    `${small.width} ${small.height} ${small.name ?? "none"}`,
    `${usual.width} ${usual.height} ${usual.name ?? "none"}`,
    rest({ src: "/a.png", width: 3, height: "4rem" }),
    rest({ width: 5 }),
  ].join("\n");
}
