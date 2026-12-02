# React Query hooks

Add `--with-react-tanstack-query` to `--fetch` and each tag also gets a `<tag>-hooks.ts` with [TanStack Query](https://tanstack.com/query) hooks that wrap the generated functions.

```sh
dtolator --from-openapi petstore.json --fetch --zod --with-react-tanstack-query -o ./src/api
```

The flag requires `--fetch`. It targets `@tanstack/react-query` v5.

## What a hook adds

A hook is a thin wrapper. The caching, de-duplication, retries and refetching all come from TanStack Query, and the request itself is the plain [fetch function](fetch.md). What the generated code adds is the part that is tedious to write for every endpoint:

- **Query keys** that are built the same way everywhere, so invalidation does not depend on remembering a string.
- **Types**: data, error and variables are all inferred, and the error is always an `ApiError`.
- **Cancellation**: the abort signal TanStack Query provides is passed to `fetch`.

You can write any of this yourself in two lines per call site. Generated hooks pay off on an API with many operations.

`@tanstack/react-query` is imported only from the hooks files. If you do not use the flag, your project does not need it.

## Reads become queries

Every `GET` operation produces a query hook and a key function.

```ts
export const getListPetsQueryKey = (queryParams?: ListPetsQueryParams) => [`/pets`, queryParams] as const;

export function useListPets(queryParams?: ListPetsQueryParams, options?: {
  query?: Omit<UseQueryOptions<Pet[], ApiError, Pet[], ReturnType<typeof getListPetsQueryKey>>, "queryKey" | "queryFn">;
  request?: RequestOptions;
})
```

```tsx
import { useGetPet, useListPets } from "./api/pets-hooks";

function Pets() {
  const { data, isPending, error } = useListPets({ status: "available" });
  if (isPending) return <p>Loading…</p>;
  if (error) return <p>{error.status}</p>;       // error is an ApiError
  return <ul>{data.map((pet) => <li key={pet.id}>{pet.name}</li>)}</ul>;
}

function PetDetail({ id }: { id: number }) {
  const { data } = useGetPet(id, { query: { enabled: id > 0, staleTime: 60_000 } });
  return <h1>{data?.name}</h1>;
}
```

The hook takes the same arguments as the function, then one `options` object with two optional parts:

`query`
:   Any `useQuery` option except `queryKey` and `queryFn`: `enabled`, `staleTime`, `select`, `refetchInterval` and so on.

`request`
:   A `RequestOptions` passed to the underlying fetch call, such as extra `headers`.

## Writes become mutations

Every `POST`, `PUT`, `PATCH` and `DELETE` operation produces a mutation hook. It takes **one variables object** holding everything the function needs.

```ts
export function useCreatePet(options?: {
  mutation?: Omit<UseMutationOptions<Pet, ApiError, { dto: NewPet }>, "mutationFn">;
  request?: RequestOptions;
})
```

```tsx
import { useQueryClient } from "@tanstack/react-query";
import { useCreatePet, useDeletePet } from "./api/pets-hooks";

function AddPet() {
  const queryClient = useQueryClient();
  const createPet = useCreatePet({
    mutation: {
      onSuccess: () => queryClient.invalidateQueries({ queryKey: ["/pets"] }),
    },
  });

  return <button onClick={() => createPet.mutate({ dto: { name: "Rex" } })}>Add</button>;
}
```

The variables are named like the function's parameters: `{ petId }` for a delete, `{ petId, dto }` for an update, `{ queryParams }` when there are query parameters. An operation with no inputs takes no variables, and you call `mutate()`.

## Query keys

A key is the request path with its values filled in, followed by the query parameters: `["/pets", { status: "available" }]` or `["/pets/42"]`. The `getXQueryKey` functions build exactly what the hook uses, so you can prefetch or read the cache with them.

```ts
queryClient.prefetchQuery({ queryKey: getGetPetQueryKey(42), queryFn: () => getPet(42) });
queryClient.getQueryData(getListPetsQueryKey({ status: "available" }));
```

!!! tip "Invalidate by prefix"
    `invalidateQueries({ queryKey: ["/pets"] })` marks every list of pets stale, whatever its filters. Passing `getListPetsQueryKey()` instead only matches a query that was made with no parameters, because its key ends in `undefined`. Use the short prefix when you mean "everything under this path".

## Setting up TanStack Query

The hooks assume a `QueryClientProvider` above them, as always:

```tsx
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";

const queryClient = new QueryClient();

root.render(
  <QueryClientProvider client={queryClient}>
    <App />
  </QueryClientProvider>,
);
```

Base URL and auth belong to the client, not the hooks: call `configureApi` once, as described in [Fetch client](fetch.md#configuring-the-client).

## Not generated

Infinite and suspense queries, a `getXQueryOptions` helper for prefetching, and hooks for other frameworks. The fetch functions work in every framework, so Vue, Svelte or Solid users can wrap them in their own TanStack Query adapter.
