// What a page of a program with links runs: it is the module that the page loads.
import { document } from "./dom.ts";
import { scan } from "./hydrate.ts";
import { start } from "./router.ts";

scan(document);
start();
