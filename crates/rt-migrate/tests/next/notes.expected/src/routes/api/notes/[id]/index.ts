import type { Ctx } from "rt:http";
import { type NextRequest, NextResponse } from "next/server";
import { oneNote, saveNote } from "../../../../lib/notes.ts";

export async function GET(ctx: Ctx<{ id: string }>): Promise<Response> {
  const { id } = ctx.params;
  const note = await oneNote(id);
  if (!note) {
    return ctx.json({ error: "There is no such note" }, { status: 404 });
  }
  const full = ctx.url.searchParams.get("full") === "1";
  return ctx.json(full ? note : { id, text: note.text });
}

export async function PUT(ctx: Ctx<{ id: string }>): Promise<Response> {
  const { text } = await ctx.body<{ text: string }>();
  await saveNote(text);
  return new Response(null, { status: 204 });
}

export async function POST(request: NextRequest) {
  const body = await request.json();
  return NextResponse.json(body);
}
