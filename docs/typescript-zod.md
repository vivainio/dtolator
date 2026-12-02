# Types and Zod schemas

## TypeScript interfaces

`--typescript` (or `-t`) is the default generator, so these two commands are the same.

```sh
dtolator --from-openapi petstore.json
dtolator --from-openapi petstore.json --typescript
```

Required properties are plain, optional ones get `?`, and a named enum becomes a union type.

```ts
export interface Pet {
  id: number;
  name: string;
  tag?: string;
  status: PetStatus;
}

export type PetStatus =
  | "available"
  | "adopted";
```

## Zod schemas

`--zod` (or `-z`) emits [Zod](https://zod.dev) schemas, with the TypeScript type inferred from each one. Validation rules from the spec (`minLength`, `minimum`, `format`, `pattern` and so on) are carried over.

```sh
dtolator --from-openapi petstore.json --zod
```

```ts
import { z } from "zod";
export const PetStatusSchema = z.enum(["available", "adopted"]);

export type PetStatus = z.infer<typeof PetStatusSchema>;

export const PetSchema = z.object({
  id: z.number().int(),
  name: z.string().min(1),
  tag: z.string().optional(),
  status: PetStatusSchema,
});

export type Pet = z.infer<typeof PetSchema>;
```

With `-o`, the output is two files:

`schema.ts`
:   The Zod schemas and the types inferred from them. Import types and validators from here.

`dto.ts`
:   Types that are not schemas, such as the query-parameter type of an operation (`ListPetsQueryParams`). It imports from `schema.ts`.

`--zod` also changes the API generators: with `--fetch` or `--angular`, responses are parsed with the schema, so a response that does not match the spec throws a `ZodError` instead of reaching your code.

## Enum styles

`--ts-enum-style` picks how a *named* enum schema is written. It applies to both TypeScript and Zod output.

=== "union (default)"

    ```ts
    export type PetStatus =
      | "available"
      | "adopted";
    ```

=== "const"

    ```ts
    export const PetStatus = {
      Available: "available",
      Adopted: "adopted",
    } as const;
    export type PetStatus = (typeof PetStatus)[keyof typeof PetStatus];
    ```

=== "enum"

    ```ts
    export enum PetStatus {
      Available = "available",
      Adopted = "adopted",
    }
    ```

With Zod, the `const` and `enum` styles make the schema `z.enum(Name)`. Nullable enums and enums declared inline on a property stay unions in every style.

Every run that writes `schema.ts` or `dto.ts` into one directory should use the same `--ts-enum-style`, or the files will disagree.
