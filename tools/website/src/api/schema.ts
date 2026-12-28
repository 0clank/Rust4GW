// Reads the schemas of OpenAPI as far as our own API has them.

export interface Schema {
  type?: string | string[];
  description?: string;
  enum?: unknown[];
  properties?: Record<string, Schema>;
  additionalProperties?: Schema | boolean;
  items?: Schema;
  anyOf?: Schema[];
}

export interface Field {
  name: string;
  /** How deep it is inside of others. */
  depth: number;
  type: string;
  about: string | undefined;
}

const isNothing = (it: Schema) => it.type === "null";
/** Without "or nothing", and what is inside of a list. */
function inside(schema: Schema): Schema {
  const some = schema.anyOf?.filter((it) => !isNothing(it)) ?? [];
  const own = some.length === 1 ? some[0]! : schema;
  return own.type === "array" && own.items ? inside(own.items) : own;
}

/** Such as "text or nothing" and "list of numbers". */
export function typeOf(schema: Schema): string {
  if (schema.anyOf) return schema.anyOf.map((it) => (isNothing(it) ? "nothing" : typeOf(it))).join(" or ");
  if (schema.enum) return schema.enum.map(String).join(", ");
  if (Array.isArray(schema.type)) return schema.type.map((type) => (type === "null" ? "nothing" : typeOf({ ...schema, type }))).join(" or ");
  if (schema.type === "array") return `list of ${many(typeOf(schema.items ?? {}))}`;
  if (schema.type === "object") return typeof schema.additionalProperties === "object" ? `${typeOf(schema.additionalProperties)} by name` : "object";
  return { string: "text", integer: "whole number", number: "number", boolean: "true or false" }[String(schema.type)] ?? "anything";
}
const many = (type: string) => ({ text: "texts", "whole number": "whole numbers", number: "numbers", object: "objects" })[type] ?? type;

/** All fields with those inside of them, one after the other. */
export function fieldsOf(schema: Schema, depth = 0): Field[] {
  return Object.entries(inside(schema).properties ?? {}).flatMap(([name, it]) => [{ name, depth, type: typeOf(it), about: it.description }, ...fieldsOf(it, depth + 1)]);
}
