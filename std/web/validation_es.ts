import type { Messages } from "./validation_messages.ts";

export const es: Messages = {
  required: "Este campo es obligatorio.",
  type: "Se esperaba {expected} y se ha recibido {received}.",
  enum: "Se esperaba uno de estos valores: {expected}.",
  integer: "Se esperaba un número entero ({expected}).",
  min: "Debe ser {expected} o más.",
  max: "Debe ser {expected} o menos.",
  minLength: "La longitud debe ser {expected} o más.",
  maxLength: "La longitud debe ser {expected} o menos.",
  pattern: "Debe cumplir el patrón {expected}.",
  format: "Debe tener el formato {expected}.",
  unknownField: "Este campo no se esperaba.",
  depth: "Debe tener {expected} niveles o menos.",
  custom: "No pasa la comprobación {expected}.",
};
