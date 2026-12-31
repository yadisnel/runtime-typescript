// milestone: M1
// The rest of an object never has the properties that its pattern names, whatever reads it afterwards.

interface Options {
  readonly url: string;
  readonly note: string;
  readonly template: (url: string) => string;
  readonly page?: string;
}

interface Noted {
  readonly url: string;
  readonly note?: string;
}

interface Titled {
  readonly url: string;
  readonly template?: string;
}

function noteOf(value: Noted): string {
  return value.note ?? "no note";
}

function templateOf(value: Titled): string {
  return value.template ?? "no template";
}

function shown(options: Options): string {
  const { note, template, ...place } = options;
  return `${template(note)} ${noteOf(place)} ${templateOf(place)} ${JSON.stringify(place)}`;
}

function renamed({ note: text, ...others }: Noted): string {
  return `${text ?? "none"} ${noteOf(others)} ${Object.keys(others).join()}`;
}

const template = (text: string): string => `<${text}>`;
console.log(shown({ url: "/a", note: "one", template }));
console.log(shown({ url: "/b", note: "two", template, page: "/c" }));
console.log(renamed({ url: "/d", note: "three" }), renamed({ url: "/e" }));
const { url, ...left }: Noted = { url: "/f", note: "four" };
console.log(url, noteOf({ url, ...left }), JSON.stringify(left));
