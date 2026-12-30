"use client";

import { useRouter } from "next/navigation";
import { useEffect, useMemo, useState } from "react";

interface Props {
  start: number;
}

export function Counter({ start }: Props) {
  const [count, setCount] = useState(start);
  const [name, setName] = useState<string>("");
  const router = useRouter();
  const double = useMemo(() => count * 2, [count]);
  const label = count === 1 ? "note" : "notes";
  useEffect(() => {
    document.title = `${count} ${label}`;
  }, [count, label]);

  return (
    <section>
      <button type="button" onClick={() => setCount(count + 1)}>{count} {label}</button>
      <input value={name} onChange={(event) => setName(event.currentTarget.value)} />
      <button type="button" onClick={() => router.push(`/notes/${name}`)}>Go</button>
      <output>{double}</output>
    </section>
  );
}
