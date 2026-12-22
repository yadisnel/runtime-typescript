import { Store029, defaults029 } from "../../lib/m029";
import { Store109, defaults109 } from "../../lib/m109";
import { Store153, defaults153 } from "../../lib/m153";

const store029 = new Store029();
store029.add(defaults029);
const store109 = new Store109();
store109.add(defaults109);
const store153 = new Store153();
store153.add(defaults153);

export default function Page() {
  return (
    <main>
      <h1>help/[[...topic]]</h1>
      <ul>
        <li>{store029.describe(29)}</li>
        <li>{store109.describe(109)}</li>
        <li>{store153.describe(153)}</li>
      </ul>
    </main>
  );
}
