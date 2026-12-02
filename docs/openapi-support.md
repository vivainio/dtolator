# Supported OpenAPI features

dtolator reads OpenAPI 3.0 and 3.1 documents in JSON. This page lists what the generators understand.

## Schemas

- Types: `string`, `number`, `integer`, `boolean`, `array` and `object`
- `enum`, and `$ref` to `#/components/schemas/...`
- Optional and `required` properties
- Nullable values, written either as `nullable: true` (3.0) or as a `"null"` entry in a `type` array (3.1), including `oneOf` and `anyOf` with a `null` branch
- Composition: `allOf`, `oneOf` and `anyOf`
- Validation: `minLength`, `maxLength`, `minimum`, `maximum`, `pattern` and `format`. These become Zod refinements, Pydantic `Field` arguments and so on.
- Maps and dictionaries through `additionalProperties`
- Descriptions, which become doc comments

## Paths

Used by `--fetch`, `--angular`, `--endpoints` and the Markdown generators:

- The methods `GET`, `POST`, `PUT`, `DELETE` and `PATCH`
- Path, query and header parameters
- Request bodies as `application/json` or `multipart/form-data`
- The JSON response of the `200` or `201` status. An operation without one is treated as returning nothing.
- `operationId`, `summary`, `description` and `tags`

Operations are grouped by their **first** tag. An operation with no tag goes into a group named `Default`.

An inline object schema in a request body, which is common for multipart uploads, is given a name and moved into the components, so it can be imported by name. A body that already uses `$ref` is left as it is.

## Not supported

- YAML. Convert to JSON first.
- `HEAD`, `OPTIONS` and `TRACE` operations.
- Response types other than the first `200` or `201` JSON one, and non-JSON responses. Error responses are not typed.
- Request bodies other than JSON and multipart, such as `application/x-www-form-urlencoded`.
- Security schemes. Authentication is left to you: see [`configureApi`](fetch.md#configuring-the-client) for the fetch client.
- Webhooks, callbacks and links.
