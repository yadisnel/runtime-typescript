import { Store085, defaults085 } from "../../lib/m085";
import { Store155, defaults155 } from "../../lib/m155";
import { Store167, defaults167 } from "../../lib/m167";

const store085 = new Store085();
store085.add(defaults085);
const store155 = new Store155();
store155.add(defaults155);
const store167 = new Store167();
store167.add(defaults167);

export default function Page() {
  return (
    <main>
      <h1>docs/[...path]</h1>
      <ul>
        <li>{store085.describe(85)}</li>
        <li>{store155.describe(155)}</li>
        <li>{store167.describe(167)}</li>
      </ul>
    </main>
  );
}
