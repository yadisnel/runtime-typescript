// What a page of a program with links runs (067): it is the module that the page loads.
import { document } from "./dom.ts";
import { scan } from "./hydrate.ts";
import { start } from "./router.ts";

scan(document);
start();
