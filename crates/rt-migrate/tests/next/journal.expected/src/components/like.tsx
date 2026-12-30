import { computed, island, navigate, signal } from "rt:ui";

type Props = { id: string };

export default island(({ id }: Props) => {
  const [count, setCount] = signal(0);
  const label = computed(() => count() === 1 ? "like" : "likes");
  return (
    <p>
      <button onClick={() => setCount(count() + 1)}>
        {count()} {label()}
      </button>
      <button onClick={() => navigate(`/entries/${id}/edit`)}>Edit</button>
    </p>
  );
});
