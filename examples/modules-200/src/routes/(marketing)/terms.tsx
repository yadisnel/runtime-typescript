import { Store031, defaults031 } from "../../lib/m031";
import { Store111, defaults111 } from "../../lib/m111";
import { Store137, defaults137 } from "../../lib/m137";

const store031 = new Store031();
store031.add(defaults031);
const store111 = new Store111();
store111.add(defaults111);
const store137 = new Store137();
store137.add(defaults137);

export default function Page() {
  return (
    <main>
      <h1>(marketing)/terms</h1>
      <ul>
        <li>{store031.describe(31)}</li>
        <li>{store111.describe(111)}</li>
        <li>{store137.describe(137)}</li>
      </ul>
    </main>
  );
}
