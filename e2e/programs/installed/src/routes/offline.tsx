import type { JSX } from "rt:ui";

export const prerender = true;

export default function Offline(): JSX.Element {
  return <h1>No network</h1>;
}
