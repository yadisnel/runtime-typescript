import { Image } from "rt:ui";
function Picture(props: { src: string }) {
  return <img alt="" src={props.src} />;
}
export function page(rest: { alt: string }) {
  return (
    <main>
      <img src="/a.jpg" alt="The team" />
      <img src="/line.svg" alt="" />
      <img src="/a.jpg" {...rest} />
      <Image src="/b.jpg" alt={rest.alt} />
      <Picture src="/c.jpg" />
      <map name="plan">
        <area href="/hall" alt="The hall" />
      </map>
    </main>
  );
}
