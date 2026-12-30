import type { Metadata } from "next";
import Image from "next/image";
import { notFound } from "next/navigation";
import { oneNote } from "@/lib/notes";

type Props = { params: Promise<{ id: string }> };

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const { id } = await params;
  const note = await oneNote(id);
  return { title: note?.text ?? "Nothing" };
}

export default async function NotePage(props: Props) {
  const { id } = await props.params;
  const note = await oneNote(id);
  if (!note) {
    notFound();
  }
  return (
    <article>
      <Image src="/note.png" alt="" width={40} height={40} priority />
      <div dangerouslySetInnerHTML={{ __html: note.html }} />
    </article>
  );
}
