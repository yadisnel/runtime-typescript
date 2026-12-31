import { type JSX, Suspense } from "rt:ui";

import { Stock, Visit } from "../parts.tsx";

export const prerender = "partial";

export default function CartPage(): JSX.Element {
  return (<main><Stock /><Suspense fallback={<i>One moment</i>}><Visit /></Suspense></main>);
}
