import { Store043, defaults043 } from "../../lib/m043";
import { Store046, defaults046 } from "../../lib/m046";
import { Store117, defaults117 } from "../../lib/m117";

const store043 = new Store043();
store043.add(defaults043);
const store046 = new Store046();
store046.add(defaults046);
const store117 = new Store117();
store117.add(defaults117);

export default function Page() {
  return (
    <main>
      <h1>blog/index</h1>
      <ul>
        <li>{store043.describe(43)}</li>
        <li>{store046.describe(46)}</li>
        <li>{store117.describe(117)}</li>
      </ul>
    </main>
  );
}
