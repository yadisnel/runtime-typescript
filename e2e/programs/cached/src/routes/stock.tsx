import type { JSX } from "rt:ui";

import { Stock } from "../parts.tsx";

export const prerender = true;

export default function StockPage(): JSX.Element {
  return <Stock />;
}
