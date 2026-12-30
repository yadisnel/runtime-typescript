import { useState } from "react";

export function Like({ start }: { start: number }) {
  const [likes, setLikes] = useState(start);
  return (
    <button type="button" onClick={() => setLikes(likes + 1)}>
      {likes}
    </button>
  );
}
