import type { JSX } from "rt:ui";

export const revalidate = "1s";

let version = 0;

/** Each time that it is made has another number: the build makes the first one, and each core counts its own. */
export default function News(): JSX.Element {
  version += 1;
  return <h1>News {version}</h1>;
}
