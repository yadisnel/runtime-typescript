import { Store019, defaults019 } from "../../lib/m019";
import { Store045, defaults045 } from "../../lib/m045";
import { Store166, defaults166 } from "../../lib/m166";

const store019 = new Store019();
store019.add(defaults019);
const store045 = new Store045();
store045.add(defaults045);
const store166 = new Store166();
store166.add(defaults166);

export default function Page() {
  return (
    <main>
      <h1>settings/profile</h1>
      <ul>
        <li>{store019.describe(19)}</li>
        <li>{store045.describe(45)}</li>
        <li>{store166.describe(166)}</li>
      </ul>
    </main>
  );
}
