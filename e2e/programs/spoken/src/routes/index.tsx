import type { Ctx } from "rt:http";
import { locale, setLocale } from "rt:i18n";
import { type JSX, Script } from "rt:ui";

import { LiveCart } from "../cart.tsx";
import { texts } from "../texts.ts";

/** Presses the button once its island is ready, and tells the program what it said before and after. */
const TOLD = `(async () => {
const until = async (right) => { while (!right()) { await new Promise((next) => setTimeout(next, 10)); } };
await until(() => document.querySelector("rt-island[data-r]") !== null);
const button = document.querySelector("rt-island button");
const said = [button.textContent];
button.click();
await until(() => button.textContent !== said[0]);
said.push(button.textContent);
await fetch("/seen", { method: "POST", body: said.join(", ") });
})()`;

export async function loader(ctx: Ctx): Promise<string> {
  setLocale(ctx, "es");
  return texts.t("title", {}, locale(ctx));
}

export default function Home({ data }: { data: string }): JSX.Element {
  return (<main><h1>{data}</h1><LiveCart /><Script>{TOLD}</Script></main>);
}
