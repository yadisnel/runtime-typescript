import { Store042, defaults042 } from "../../lib/m042";
import { Store054, defaults054 } from "../../lib/m054";
import { Store078, defaults078 } from "../../lib/m078";

const store042 = new Store042();
store042.add(defaults042);
const store054 = new Store054();
store054.add(defaults054);
const store078 = new Store078();
store078.add(defaults078);

export default function Page() {
  return (
    <main>
      <h1>(marketing)/landing</h1>
      <ul>
        <li>{store042.describe(42)}</li>
        <li>{store054.describe(54)}</li>
        <li>{store078.describe(78)}</li>
      </ul>
    </main>
  );
}
