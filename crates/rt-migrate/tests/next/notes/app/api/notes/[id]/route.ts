import { type NextRequest, NextResponse } from "next/server";
import { oneNote, saveNote } from "@/lib/notes";

type Context = { params: Promise<{ id: string }> };

export async function GET(request: NextRequest, { params }: Context) {
  const { id } = await params;
  const note = await oneNote(id);
  if (!note) {
    return NextResponse.json({ error: "There is no such note" }, { status: 404 });
  }
  const full = request.nextUrl.searchParams.get("full") === "1";
  return NextResponse.json(full ? note : { id, text: note.text });
}

export async function PUT(request: NextRequest) {
  const { text } = (await request.json()) as { text: string };
  await saveNote(text);
  return new NextResponse(null, { status: 204 });
}

export async function POST(request: NextRequest) {
  const body = await request.json();
  return NextResponse.json(body);
}
