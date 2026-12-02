# The dtolator book

dtolator turns an OpenAPI schema, a plain JSON sample or a JSON Schema file into typed code. It is a single Rust binary: no runtime, no config file, and the same flags for every language.

Use it when you want the types, validators and API clients for a service to come from the spec instead of being written by hand and drifting.

- [Getting started](getting-started.md) installs the tool and generates your first files.
- [Input types](inputs.md) covers `--from-openapi`, `--from-json` and `--from-json-schema`.
- [Writing files](output-options.md) explains stdout, `--output`, `--output-file`, `--skip-file` and `--delete-old`.
- [Types and Zod schemas](typescript-zod.md) covers TypeScript interfaces, Zod schemas and enum styles.
- [Fetch client](fetch.md) generates plain `async` functions that work in any framework.
- [React Query hooks](react-query.md) adds TanStack Query hooks on top of the fetch client.
- [Angular services](angular.md) generates injectable services using `HttpClient`.
- [Endpoint types](endpoints.md) generates a typed map of every `METHOD /path`.
- [Other languages](other-languages.md) covers Pydantic, TypedDict, Rust Serde, C#, JSON Schema and Markdown.
- [Command-line reference](cli.md) lists every flag. It is generated from the CLI definition.
- [Supported OpenAPI features](openapi-support.md) says what the generators read from a spec.
- [Testing](development.md) explains the golden-file test suite.

## What it generates

| Flag | Output |
| --- | --- |
| *(none)* or `--typescript` / `-t` | TypeScript interfaces |
| `--zod` / `-z` | Zod schemas plus inferred TypeScript types |
| `--fetch` | Framework-neutral `fetch` client |
| `--fetch --with-react-tanstack-query` | The fetch client plus React Query hooks |
| `--angular` / `-a` | Angular API services |
| `--endpoints` / `-e` | Typed map of API endpoints |
| `--pydantic` | Python Pydantic models |
| `--python-dict` | Python `TypedDict` definitions |
| `--rust-serde` | Rust structs with Serde |
| `--dotnet` | C# records for `System.Text.Json` |
| `--json-schema` | JSON Schema |
| `--markdown` / `--markdown-minimal` | API documentation in Markdown |
