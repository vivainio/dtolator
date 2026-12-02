# Fetch client

`--fetch` generates a typed API client made of plain `async` functions. It depends only on the platform `fetch`, so it works in browsers, Node 18+, Deno, Bun and edge runtimes, and with any framework or none. The [React Query hooks](react-query.md) are an optional layer on top of it.

```sh
dtolator --from-openapi petstore.json --fetch --zod -o ./src/api
```

`--fetch` needs `--from-openapi`. Add `--zod` to validate every response against its schema.

## What you get

```
src/api/
├── client.ts     # runtime: configureApi, ApiError, request
├── pets-api.ts   # one module per tag
├── schema.ts     # Zod schemas and inferred types (with --zod)
└── dto.ts        # query and header parameter types
```

Without `--zod`, `schema.ts` is absent and `dto.ts` holds all the types.

Operations are grouped by their first tag, and the file is named after it in kebab-case: the `Pets` tag becomes `pets-api.ts`. An operation with no tag goes to `default-api.ts`.

## The generated functions

```ts
export async function listPets(queryParams?: ListPetsQueryParams, options?: RequestOptions): Promise<Pet[]> {
  return z.array(PetSchema).parse(await request({ method: 'GET', path: `/pets`, query: queryParams, options }));
}

export async function createPet(dto: NewPet, options?: RequestOptions): Promise<Pet> {
  return PetSchema.parse(await request({ method: 'POST', path: `/pets`, body: dto, options }));
}

export async function getPet(petId: number, options?: RequestOptions): Promise<Pet> {
  return PetSchema.parse(await request({ method: 'GET', path: `/pets/${encodeURIComponent(petId)}`, options }));
}
```

Use them like any async function:

```ts
import { createPet, getPet, listPets } from "./api/pets-api";

const pets = await listPets({ status: "available", limit: 20 });
const rex = await createPet({ name: "Rex" });
const same = await getPet(rex.id);
```

### Parameters

Parameters come in a fixed order, and the last one is always `options`:

1. path parameters, in the order they appear, each as a required argument
2. `queryParams`, one object. It is optional unless a query parameter is required.
3. `dto` for a JSON body, or `data` for `multipart/form-data`
4. `headers`, only when the operation declares header parameters
5. `options`, per-request overrides

When an optional parameter is followed by a required one, it is declared `queryParams: T | undefined`, because TypeScript does not allow a required parameter after an optional one.

### Names

The function is named after the `operationId`, with its first letter lowercased. If there is none, the name is built from the `summary` in camelCase. Pass `--ignore-operation-id` to always use the summary.

### Return types

The function returns the type of the `200` or `201` JSON response. Any other operation, such as one answering `204`, returns `Promise<void>`. With `--zod` the result is parsed with the response schema; without it, the value is cast to the type and nothing is checked.

Only `GET`, `POST`, `PUT`, `DELETE` and `PATCH` operations are generated.

### Multipart uploads

For a `multipart/form-data` body the function builds a `FormData` from the properties of the schema: files and strings are appended directly, arrays one entry per item, objects as JSON, everything else as a string. The runtime leaves the content type to `fetch`, so the multipart boundary is set correctly.

## Configuring the client

Everything shared lives in `client.ts`. Call `configureApi` once at start-up.

```ts
import { configureApi } from "./api/client";

configureApi({
  baseUrl: "https://api.example.com",
  headers: async () => ({ authorization: `Bearer ${await getToken()}` }),
});
```

`baseUrl`
:   Prepended to every path. The default is `""`, which gives same-origin relative URLs in a browser. In Node there is no origin, so set it there.

`headers`
:   Headers added to every request. Give a `HeadersInit` object, or a function, which may be async and is called for each request. The function form is the place to attach an auth token.

`fetch`
:   Your own `fetch` implementation. Use it in tests, to add logging, or to pass a polyfill.

`--base-url-mode` and `--api-url-variable` belong to the [Angular generator](angular.md) and are ignored by `--fetch`.

### Per-request options

The last argument of every function is a `RequestOptions`. It accepts `baseUrl` and `fetch`, which override the configuration for this call, and everything `RequestInit` has except `method` and `body`: `headers`, `signal`, `credentials`, `cache` and so on.

```ts
const controller = new AbortController();
const pets = await listPets({}, { signal: controller.signal, headers: { "x-trace": "1" } });
```

Headers merge in this order, later ones winning: the configured defaults, the operation's header parameters, then `options.headers`.

## Requests and responses

**Query strings** are built from the `queryParams` object. An array becomes a repeated key (`?tag=a&tag=b`), a `Date` is sent as ISO 8601, and `undefined` and `null` values are left out.

**JSON bodies** are serialised with `JSON.stringify`, and `content-type: application/json` is set unless you set your own.

**Responses** are parsed as JSON when the content type says JSON, and returned as text otherwise. An empty body gives `undefined`.

## Handling errors

A response outside 2xx throws an `ApiError`. `fetch` itself does not do this, and the client checks before any schema is run, so a 404 is never reported as a confusing validation error.

```ts
import { ApiError } from "./api/client";

try {
  await getPet(42);
} catch (error) {
  if (error instanceof ApiError && error.status === 404) {
    // error.body holds the parsed error payload, error.response the raw Response
  } else {
    throw error;
  }
}
```

| Property | |
| --- | --- |
| `status`, `statusText` | the HTTP status |
| `body` | the parsed JSON payload, or the raw text, or `undefined` when empty |
| `response` | the original `Response` |

A network failure rejects with whatever `fetch` throws. A response that does not match the schema throws a `ZodError`.

## Testing code that uses the client

Pass a fake `fetch` through `configureApi`. No network or mocking library is needed.

```ts
configureApi({
  baseUrl: "http://test",
  fetch: async () =>
    new Response(JSON.stringify([{ id: 1, name: "Rex", status: "available" }]), {
      headers: { "content-type": "application/json" },
    }),
});

expect(await listPets()).toHaveLength(1);
```

## Good to know

- Generated imports have no file extensions (`from "./client"`), like the rest of dtolator's TypeScript output. Use a bundler or a TypeScript-aware resolver. Plain Node ESM needs a loader.
- `client.ts` uses no parameter properties or enums, so it also runs under Node's type stripping and TypeScript's `erasableSyntaxOnly`.
- The clients are plain functions, not classes, so unused ones are removed by tree-shaking.
