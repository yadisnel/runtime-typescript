import { computed, effect, island, navigate, signal } from "rt:ui";

interface Props {
  start: number;
}

export const Counter = island(({ start }: Props) => {
  const [count, setCount] = signal(start);
  const [name, setName] = signal<string>("");
  const double = computed(() => count() * 2);
  const label = computed(() => count() === 1 ? "note" : "notes");
  effect(() => {
    document.title = `${count()} ${label()}`;
  });

  return (
    <section>
      <button type="button" onClick={() => setCount(count() + 1)}>{count()} {label()}</button>
      <input value={name()} onInput={(event) => setName(event.currentTarget.value)} />
      <button type="button" onClick={() => navigate(`/notes/${name()}`)}>Go</button>
      <output>{double()}</output>
    </section>
  );
});
