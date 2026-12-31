// The only code of the page that goes to the browser. Without it, the person writes the number.
import { island, type JSX, signal } from "rt:ui";

interface CounterProps {
  name: string;
  label: string;
  start: number;
}

function Stepper({ name, label, start }: CounterProps): JSX.Element {
  const [written, setWritten] = signal(`${start}`);
  const count = (): number => Number(written());
  const add = (units: number): void => {
    setWritten(`${count() + units}`);
  };
  return (
    <div class="counter">
      <label for={name}>{label}</label>
      <input
        id={name}
        name={name}
        type="number"
        min={0}
        value={written()}
        onInput={(event) => setWritten(event.currentTarget.value)}
        required
      />
      <button type="button" aria-label="One less" disabled={count() <= 0} onClick={() => add(-1)}>
        -
      </button>
      <button type="button" aria-label="One more" onClick={() => add(1)}>+</button>
    </div>
  );
}

export const Counter = island(Stepper);
