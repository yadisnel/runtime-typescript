import { island, signal } from "rt:ui";

export const Like = island(({ start }: { start: number }) => {
  const [likes, setLikes] = signal(start);
  return (
    <button type="button" onClick={() => setLikes(likes() + 1)}>
      {likes()}
    </button>
  );
});
