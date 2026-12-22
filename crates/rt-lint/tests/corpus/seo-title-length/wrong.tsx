import { Title } from "rt:ui";
const WORDS = "chairs, tables and shelves for every room of your house";
export const metadata = {
  title: `Hand-made ${WORDS}`, // finds lint::seo-title-length
};
export function generateMetadata(name: string): unknown {
  if (name === "") {
    return { title: { default: "Home", template: "%s | Hand-made " + WORDS } }; // finds lint::seo-title-length
  }
  const title = {
    default: "Hand-made wooden tables, chairs and shelves for every room of your house", // finds lint::seo-title-length
    template: "%s | Shop",
  };
  return { title };
}
export const page = (name: string) => (
  <>
    <Title>Hand-made wooden tables, chairs and shelves for every room of your house</Title> {/* finds lint::seo-title-length */}
    <Title>{`${name}: hand-made ${WORDS}`}</Title> {/* finds lint::seo-title-length */}
  </>
);
