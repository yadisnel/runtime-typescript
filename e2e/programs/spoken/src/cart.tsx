import { useT } from "rt:i18n";
import { island, type JSX, signal } from "rt:ui";

import { texts } from "./texts.ts";

function Cart(): JSX.Element {
  const t = useT(texts);
  const [count, setCount] = signal(1);
  return (
    <button type="button" onClick={() => setCount((all) => all + 1)}>
      {t("items", { count: count() })}
    </button>
  );
}

export const LiveCart = island(Cart);
