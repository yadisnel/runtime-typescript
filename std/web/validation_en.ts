import type { Messages } from "./validation_messages.ts";

export const en: Messages = {
  required: "This field is required.",
  type: "Expected {expected}, received {received}.",
  enum: "Expected one of these values: {expected}.",
  integer: "Expected a whole number ({expected}).",
  min: "Must be {expected} or more.",
  max: "Must be {expected} or less.",
  minLength: "The length must be {expected} or more.",
  maxLength: "The length must be {expected} or less.",
  pattern: "Must match the pattern {expected}.",
  format: "Must have the format {expected}.",
  unknownField: "This field is not expected.",
  depth: "Must have {expected} levels or fewer.",
  custom: "Does not pass the check {expected}.",
};
