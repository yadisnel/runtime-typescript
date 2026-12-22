import { Store036, defaults036 } from "../../lib/m036";
import { Store049, defaults049 } from "../../lib/m049";
import { Store053, defaults053 } from "../../lib/m053";

const store036 = new Store036();
store036.add(defaults036);
const store049 = new Store049();
store049.add(defaults049);
const store053 = new Store053();
store053.add(defaults053);

export default function Page() {
  return (
    <main>
      <h1>orders/[id]</h1>
      <ul>
        <li>{store036.describe(36)}</li>
        <li>{store049.describe(49)}</li>
        <li>{store053.describe(53)}</li>
      </ul>
    </main>
  );
}
