import { Store093, defaults093 } from "../../lib/m093";
import { Store101, defaults101 } from "../../lib/m101";
import { Store116, defaults116 } from "../../lib/m116";

const store093 = new Store093();
store093.add(defaults093);
const store101 = new Store101();
store101.add(defaults101);
const store116 = new Store116();
store116.add(defaults116);

export default function Page() {
  return (
    <main>
      <h1>admin/stats</h1>
      <ul>
        <li>{store093.describe(93)}</li>
        <li>{store101.describe(101)}</li>
        <li>{store116.describe(116)}</li>
      </ul>
    </main>
  );
}
