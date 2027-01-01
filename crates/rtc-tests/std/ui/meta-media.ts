// The `meta` of the light and of the dark scheme have the same name and stay both, and a later one of either replaces it.
// @filename: main.ts
import { renderToString } from "rt:ui";
import { Page } from "./page.tsx";

export async function run(): Promise<string> {
  return await renderToString(Page());
}
// @filename: page.tsx
import { type JSX, Meta } from "rt:ui";

export function Page(): JSX.Element {
  return (
    <main>
      <Meta name="theme-color" content="white" media="(prefers-color-scheme: light)" />
      <Meta name="theme-color" content="black" media="(prefers-color-scheme: dark)" />
      <Meta name="theme-color" content="navy" media="(prefers-color-scheme: dark)" />
      <Meta name="robots" content="none" />
      <Meta name="robots" content="all" />
    </main>
  );
}
