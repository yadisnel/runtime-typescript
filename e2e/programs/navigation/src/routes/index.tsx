import type { Metadata } from "rt:http";
import type { JSX } from "rt:ui";

export const metadata: Metadata = { title: "Home", description: "The first page" };

export default function Home(): JSX.Element {
  return (<main><h1>home</h1><div style="height: 4000px"></div></main>);
}
