interface Props {
  name: string;
}

export async function getServerSideProps(): Promise<{ props: Props }> {
  return { props: { name: "Ada" } };
}

export default function Page(props: Props) {
  return props.name;
}
