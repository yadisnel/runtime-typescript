import { useRouter } from "next/router";
import { useState } from "react";

type Props = { id: string };

export default function Like({ id }: Props) {
  const router = useRouter();
  const [count, setCount] = useState(0);
  const label = count === 1 ? "like" : "likes";
  return (
    <p>
      <button onClick={() => setCount(count + 1)}>
        {count} {label}
      </button>
      <button onClick={() => router.push(`/entries/${id}/edit`)}>Edit</button>
    </p>
  );
}
