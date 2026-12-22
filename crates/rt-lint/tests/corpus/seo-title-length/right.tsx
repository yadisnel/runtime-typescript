import { Title } from "rt:ui";
const book = { title: "Hand-made wooden tables, chairs and shelves for every room of your house" };
export const metadata = { title: "Sixty characters: ñandú, ñandú, ñandú, ñandú, ñandú, 1234567", other: book };
export function generateMetadata(name: string): unknown {
  return { title: { default: name, template: "%s | Shop" }, openGraph: book };
}
export const page = (name: string) => <Title>{name} in the shop</Title>;
export const icon = <title>Hand-made wooden tables, chairs and shelves for every room of your house</title>;
