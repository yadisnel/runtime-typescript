import { score006, defaults006 } from "./lib/m006";
import { score007, defaults007 } from "./lib/m007";
import { score053, defaults053 } from "./lib/m053";
import { score085, defaults085 } from "./lib/m085";
import { score120, defaults120 } from "./lib/m120";
import { score125, defaults125 } from "./lib/m125";
import { score149, defaults149 } from "./lib/m149";
import { score150, defaults150 } from "./lib/m150";
import { score163, defaults163 } from "./lib/m163";
import { Store174, score174, defaults174 } from "./lib/m174";

const store174 = new Store174();
store174.add(defaults174);
const total =
  score006(defaults006) +
  score007(defaults007) +
  score053(defaults053) +
  score085(defaults085) +
  score120(defaults120) +
  score125(defaults125) +
  score149(defaults149) +
  score150(defaults150) +
  score163(defaults163) +
  score174(defaults174);
console.log(`modules-200 ready: ${total}, ${store174.describe(defaults174.id)}`);
