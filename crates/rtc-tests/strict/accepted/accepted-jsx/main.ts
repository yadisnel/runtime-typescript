// milestone: M3
import { renderToString } from "rt:ui";
import { page } from "./page";

console.log(await renderToString(page(["one", "<two>"])));
console.log(await renderToString(page([])));
