export function layout(lang: string, rest: { lang: string }) {
  return [
    <html lang="es">
      <body />
    </html>,
    <html lang={lang}>
      <body />
    </html>,
    <html {...rest}>
      <body />
    </html>,
  ];
}
