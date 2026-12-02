# Input types

Give dtolator exactly one input.

| Flag | Input | Use it for |
| --- | --- | --- |
| `--from-openapi <FILE>` | OpenAPI 3.x JSON | Everything. It is the only input with endpoints, parameters and responses. |
| `--from-json <FILE>` | A plain JSON sample | Quick types for a payload you have but no schema for. |
| `--from-json-schema <FILE>` | A JSON Schema file | Types from an existing schema. |

The generators that talk about HTTP (`--fetch`, `--angular`, `--endpoints`) need `--from-openapi`. They stop with an error on the other two inputs, because a JSON sample or a schema has no paths.

## From OpenAPI

```sh
dtolator --from-openapi petstore.json --zod -o ./src/api
```

Only JSON is read. Convert YAML specs first. See [Supported OpenAPI features](openapi-support.md) for what is understood.

## From a JSON sample

The schema is inferred from the values. Name the top-level type with `--root`; the default is `Root`.

```json
{ "id": 1, "name": "Rex", "tags": ["good", "boy"], "owner": { "name": "Ann", "age": 31 }, "vaccinated": true }
```

```sh
dtolator --from-json pet.json --typescript --root Pet
```

```ts
export interface Pet {
  id: number;
  name: string;
  tags: string[];
  owner: Owner;
  vaccinated: boolean;
}

export interface Owner {
  name: string;
  age: number;
}
```

Inference sees one sample, so every property is required and each number becomes `number` (or `integer` when it has no fractional part). If a field can be missing or null, use a schema instead.

Every generator that does not need endpoints works on a JSON sample: `--zod`, `--pydantic`, `--rust-serde` and the rest.

## From JSON Schema

```sh
dtolator --from-json-schema pet.schema.json --typescript --root Pet
```

Comments are stripped before parsing, so a schema file with `//` comments works. The root type takes its name from `--root`, not from the schema's `title`.
