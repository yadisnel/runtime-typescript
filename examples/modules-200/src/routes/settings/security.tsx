import { Store037, defaults037 } from "../../lib/m037";
import { Store102, defaults102 } from "../../lib/m102";
import { Store136, defaults136 } from "../../lib/m136";

const store037 = new Store037();
store037.add(defaults037);
const store102 = new Store102();
store102.add(defaults102);
const store136 = new Store136();
store136.add(defaults136);

export default function Page() {
  return (
    <main>
      <h1>settings/security</h1>
      <ul>
        <li>{store037.describe(37)}</li>
        <li>{store102.describe(102)}</li>
        <li>{store136.describe(136)}</li>
      </ul>
    </main>
  );
}
