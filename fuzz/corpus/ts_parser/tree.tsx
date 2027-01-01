const view = (
  <Card.Item {...props} on:click={() => <>&nbsp;{/* none */}</>} title="a &amp; b">
    text {`a${1}${`b`}`} <br />
    {list.map((one) => <li key={one}>{one}</li>)}
  </Card.Item>
);
