//! Framework-neutral `fetch` client generator.
//!
//! Emits one module of plain async functions per tag (`users-api.ts`) plus a small shared
//! runtime (`client.ts`). The functions only depend on the platform `fetch`, so they work in
//! browsers, Node 18+, Deno, Bun and edge runtimes, and can be wrapped by any framework.

use crate::generators::Generator;
use crate::generators::angular::{AngularGenerator, ServiceData};
use crate::generators::common::TsDocBuilder;
use crate::generators::import_generator::ImportGenerator;
use crate::generators::typescript::TypeScriptGenerator;
use crate::openapi::{OpenApiSchema, Operation, Parameter, PathItem};
use anyhow::Result;
use std::collections::BTreeMap;

pub const CLIENT_FILE: &str = "client.ts";

#[derive(Clone, Copy, PartialEq)]
enum ParamKind {
    Path,
    Query,
    JsonBody,
    FormBody,
    Header,
}

/// One positional argument of a generated API function (excluding the trailing `options`).
struct Param {
    name: String,
    ty: String,
    optional: bool,
    kind: ParamKind,
}

impl Param {
    /// `name?: T`, or `name: T | undefined` when a required parameter follows (TS forbids
    /// required parameters after optional ones).
    fn declaration(&self, required_follows: bool) -> String {
        match (self.optional, required_follows) {
            (false, _) => format!("{}: {}", self.name, self.ty),
            (true, false) => format!("{}?: {}", self.name, self.ty),
            (true, true) => format!("{}: {} | undefined", self.name, self.ty),
        }
    }

    /// Declaration used inside an object type (variables of a mutation hook).
    fn field(&self) -> String {
        let marker = if self.optional { "?" } else { "" };
        format!("{}{marker}: {}", self.name, self.ty)
    }
}

pub struct FetchGenerator {
    tanstack_query: bool,
    with_zod: bool,
    ignore_operation_id: bool,
    /// Reused for naming, type resolution and FormData emission shared with the Angular generator.
    helpers: AngularGenerator,
}

impl Default for FetchGenerator {
    fn default() -> Self {
        Self::new()
    }
}

impl FetchGenerator {
    pub fn new() -> Self {
        Self {
            tanstack_query: false,
            with_zod: false,
            ignore_operation_id: false,
            helpers: AngularGenerator::new(),
        }
    }

    /// Also emit `<tag>-hooks.ts` files with TanStack Query hooks wrapping the fetch functions.
    pub fn with_tanstack_query(mut self, enabled: bool) -> Self {
        self.tanstack_query = enabled;
        self
    }

    pub fn with_zod_validation(mut self, with_zod: bool) -> Self {
        self.with_zod = with_zod;
        self.helpers = self.helpers.with_zod_validation(with_zod);
        self
    }

    pub fn with_ignore_operation_id(mut self, ignore: bool) -> Self {
        self.ignore_operation_id = ignore;
        self.helpers = self.helpers.with_ignore_operation_id(ignore);
        self
    }

    /// All generated files as `(file name, content)`: the shared runtime first, then one
    /// module per tag.
    pub fn generate_files(
        &self,
        schema: &OpenApiSchema,
        command: &str,
    ) -> Result<Vec<(String, String)>> {
        let mut services: BTreeMap<String, ServiceData> = BTreeMap::new();
        let mut hooks: BTreeMap<String, Vec<String>> = BTreeMap::new();

        if let Some(paths) = &schema.paths {
            for (path, item) in paths {
                for (method, operation) in Self::operations(item) {
                    let tag = self.add_operation(&mut services, method, path, operation, schema)?;
                    if self.tanstack_query {
                        hooks
                            .entry(tag)
                            .or_default()
                            .push(self.generate_hook(method, path, operation)?);
                    }
                }
            }
        }

        let mut files = vec![(CLIENT_FILE.to_string(), client_runtime(command))];
        for (tag, data) in &services {
            let stem = self.helpers.to_kebab_case(&format!("{tag}-api"));
            files.push((format!("{stem}.ts"), self.render_module(data, command)));
            if let Some(tag_hooks) = hooks.get(tag) {
                let hooks_stem = self.helpers.to_kebab_case(&format!("{tag}-hooks"));
                files.push((
                    format!("{hooks_stem}.ts"),
                    self.render_hooks_module(data, tag_hooks, &stem, command),
                ));
            }
        }
        Ok(files)
    }

    fn operations(item: &PathItem) -> Vec<(&'static str, &Operation)> {
        [
            ("GET", &item.get),
            ("POST", &item.post),
            ("PUT", &item.put),
            ("DELETE", &item.delete),
            ("PATCH", &item.patch),
        ]
        .into_iter()
        .filter_map(|(m, op)| op.as_ref().map(|op| (m, op)))
        .collect()
    }

    fn add_operation(
        &self,
        services: &mut BTreeMap<String, ServiceData>,
        method: &str,
        path: &str,
        operation: &Operation,
        schema: &OpenApiSchema,
    ) -> Result<String> {
        let tag = operation
            .tags
            .as_ref()
            .and_then(|tags| tags.first())
            .cloned()
            .unwrap_or_else(|| "Default".to_string());
        let data = services.entry(tag.clone()).or_default();

        let return_type = self.helpers.get_return_type(operation)?;
        if self.with_zod && return_type.ends_with("[]") {
            data.uses_z_methods = true;
        }
        self.helpers.collect_imports(operation, data)?;
        data.methods
            .push(self.generate_function(method, path, operation, schema)?);
        Ok(tag)
    }

    fn generate_function(
        &self,
        http_method: &str,
        path: &str,
        operation: &Operation,
        schema: &OpenApiSchema,
    ) -> Result<String> {
        let name = self.helpers.get_method_name(operation);
        let return_type = self.helpers.get_return_type(operation)?;
        let params = self.parameters(operation)?;
        let signature = self.signature(&params);

        let mut out = self.tsdoc(http_method, path, operation, &return_type)?;
        out.push_str(&format!(
            "export async function {name}({signature}): Promise<{return_type}> {{\n"
        ));

        let is_multipart = operation
            .request_body
            .as_ref()
            .is_some_and(|b| b.content.contains_key("multipart/form-data"));
        let mut args = vec![
            format!("method: '{http_method}'"),
            format!("path: `{}`", self.helpers.format_path_template(path)),
        ];

        if is_multipart {
            out.push_str("  const formData = new FormData();\n");
            if let Some(body) = &operation.request_body
                && let Some(media) = body.content.get("multipart/form-data")
                && let Some(body_schema) = &media.schema
            {
                let mut snippet = String::new();
                self.helpers
                    .generate_formdata_conversion(&mut snippet, body_schema, schema)?;
                // The shared emitter indents for a class method body; dedent for a function.
                for line in snippet.lines() {
                    out.push_str(line.strip_prefix("  ").unwrap_or(line));
                    out.push('\n');
                }
            }
            args.push("formData".to_string());
        }
        for p in &params {
            match p.kind {
                ParamKind::Query => args.push("query: queryParams".to_string()),
                ParamKind::JsonBody => args.push("body: dto".to_string()),
                ParamKind::Header => args.push("headers".to_string()),
                ParamKind::Path | ParamKind::FormBody => {}
            }
        }
        args.push("options".to_string());

        let call = format!("request({{ {} }})", args.join(", "));
        let schema_expr = self.response_schema_expr(&return_type);
        match (return_type.as_str(), schema_expr) {
            ("void", _) => out.push_str(&format!("  await {call};\n")),
            (_, Some(expr)) => out.push_str(&format!("  return {expr}.parse(await {call});\n")),
            (_, None) => out.push_str(&format!("  return (await {call}) as {return_type};\n")),
        }
        out.push_str("}\n");
        Ok(out)
    }

    /// Zod expression validating a response of `return_type`, or `None` when we cast instead.
    fn response_schema_expr(&self, return_type: &str) -> Option<String> {
        if !self.with_zod || return_type == "void" || return_type == "unknown[]" {
            return None;
        }
        Some(match return_type.strip_suffix("[]") {
            Some(item) => format!("z.array({item}Schema)"),
            None => format!("{return_type}Schema"),
        })
    }

    /// Positional parameters of the API function, in call order.
    fn parameters(&self, operation: &Operation) -> Result<Vec<Param>> {
        let mut params = Vec::new();
        let all: &[Parameter] = operation.parameters.as_deref().unwrap_or(&[]);

        for p in all.iter().filter(|p| p.location == "path") {
            params.push(Param {
                name: self.helpers.to_camel_case(&p.name),
                ty: self.helpers.get_parameter_type(p),
                optional: false,
                kind: ParamKind::Path,
            });
        }

        let query: Vec<&Parameter> = all.iter().filter(|p| p.location == "query").collect();
        if !query.is_empty() {
            params.push(Param {
                name: "queryParams".to_string(),
                ty: TypeScriptGenerator::query_param_type_name(operation, self.ignore_operation_id)
                    .unwrap_or_else(|| inline_type(&self.helpers, &query, false)),
                optional: !query.iter().any(|p| p.required.unwrap_or(false)),
                kind: ParamKind::Query,
            });
        }

        if let Some(body) = &operation.request_body {
            let (name, kind, media) = if let Some(m) = body.content.get("application/json") {
                ("dto", ParamKind::JsonBody, Some(m))
            } else {
                (
                    "data",
                    ParamKind::FormBody,
                    body.content.get("multipart/form-data"),
                )
            };
            if let Some(schema) = media.and_then(|m| m.schema.as_ref()) {
                params.push(Param {
                    name: name.to_string(),
                    ty: self.helpers.get_schema_type_name(schema),
                    optional: false,
                    kind,
                });
            }
        }

        let headers: Vec<&Parameter> = all.iter().filter(|p| p.location == "header").collect();
        if !headers.is_empty() {
            let ty =
                TypeScriptGenerator::header_param_type_name(operation, self.ignore_operation_id)
                    .unwrap_or_else(|| inline_type(&self.helpers, &headers, true));
            params.push(Param {
                name: "headers".to_string(),
                ty: format!("{ty} & Record<string, string>"),
                optional: true,
                kind: ParamKind::Header,
            });
        }
        Ok(params)
    }

    /// TS parameter list for `params` followed by `trailing` (already formatted) entries.
    fn declarations(params: &[Param], trailing: &[&str]) -> String {
        let mut out: Vec<String> = params
            .iter()
            .enumerate()
            .map(|(i, p)| p.declaration(params[i + 1..].iter().any(|q| !q.optional)))
            .collect();
        out.extend(trailing.iter().map(|t| t.to_string()));
        out.join(", ")
    }

    fn signature(&self, params: &[Param]) -> String {
        Self::declarations(params, &["options?: RequestOptions"])
    }

    fn tsdoc(
        &self,
        http_method: &str,
        path: &str,
        operation: &Operation,
        return_type: &str,
    ) -> Result<String> {
        let fallback = format!("{http_method} {path}");
        let mut doc = TsDocBuilder::new("");
        doc.description(operation.summary.as_deref().unwrap_or(&fallback));
        if let Some(description) = &operation.description
            && operation.summary.as_deref() != Some(description.as_str())
        {
            doc.blank().description(description);
        }
        doc.blank();
        doc.raw(&format!("`{http_method} {path}`"));
        doc.blank();
        let all: &[Parameter] = operation.parameters.as_deref().unwrap_or(&[]);
        for p in all.iter().filter(|p| p.location == "path") {
            let ty = self.helpers.get_parameter_type(p);
            doc.param(
                &self.helpers.to_camel_case(&p.name),
                &format!("Path parameter of type {ty}"),
            );
        }
        if all.iter().any(|p| p.location == "query") {
            doc.param("queryParams", "Query parameters object");
        }
        if let Some(body) = &operation.request_body {
            if let Some(schema) = body
                .content
                .get("application/json")
                .and_then(|m| m.schema.as_ref())
            {
                let ty = self.helpers.get_schema_type_name(schema);
                doc.param("dto", &format!("Request body of type {ty}"));
            } else if let Some(schema) = body
                .content
                .get("multipart/form-data")
                .and_then(|m| m.schema.as_ref())
            {
                let ty = self.helpers.get_schema_type_name(schema);
                doc.param("data", &format!("Multipart form data of type {ty}"));
            }
        }
        if all.iter().any(|p| p.location == "header") {
            doc.param("headers", "Header parameter values");
        }
        doc.param(
            "options",
            "Per-request overrides (headers, signal, baseUrl, fetch, ...)",
        );
        let desc = operation
            .responses
            .as_ref()
            .and_then(|r| r.get("200").or_else(|| r.get("201")))
            .map(|r| format!(" - {}", r.description))
            .unwrap_or_default();
        doc.returns(&format!("Promise<{return_type}>{desc}"));
        Ok(doc.build())
    }

    /// Imports of the DTO/schema types this tag's operations mention.
    fn add_type_imports(&self, imports: &mut ImportGenerator, data: &ServiceData) {
        let mut names: Vec<&String> = data.imports.iter().collect();
        names.sort();
        for name in names {
            // With zod, request/response types live in schema.ts and query/header types in dto.ts.
            let source = if self.with_zod && !data.query_param_types.contains(name) {
                "./schema"
            } else {
                "./dto"
            };
            imports.add_import(source, name, true);
        }
    }

    fn render_module(&self, data: &ServiceData, command: &str) -> String {
        let mut out = format!("// Generated by {command}\n// Do not modify manually\n\n");
        let mut imports = ImportGenerator::new();
        imports.add_import("./client", "request", false);
        imports.add_import("./client", "RequestOptions", true);
        if self.with_zod && data.uses_z_methods {
            imports.add_import("zod", "z", false);
        }
        self.add_type_imports(&mut imports, data);
        if self.with_zod {
            let mut schemas: Vec<&String> = data.response_types.iter().collect();
            schemas.sort();
            for name in schemas {
                imports.add_import("./schema", &format!("{name}Schema"), false);
            }
        }
        out.push_str(&imports.generate());
        out.push('\n');
        out.push_str(&data.methods.join("\n"));
        out
    }

    fn render_hooks_module(
        &self,
        data: &ServiceData,
        hooks: &[String],
        api_stem: &str,
        command: &str,
    ) -> String {
        let mut out = format!("// Generated by {command}\n// Do not modify manually\n\n");
        let mut imports = ImportGenerator::new();
        let all = hooks.join("\n");
        for (symbol, is_type) in [
            ("useQuery", false),
            ("useMutation", false),
            ("UseQueryOptions", true),
            ("UseMutationOptions", true),
        ] {
            if all.contains(&format!("{symbol}<")) {
                imports.add_import("@tanstack/react-query", symbol, is_type);
            }
        }
        imports.add_import("./client", "ApiError", true);
        imports.add_import("./client", "RequestOptions", true);
        let fn_names = data
            .methods
            .iter()
            .filter_map(|m| m.split("export async function ").nth(1))
            .filter_map(|rest| rest.split('(').next());
        for name in fn_names {
            imports.add_import(&format!("./{api_stem}"), name, false);
        }
        self.add_type_imports(&mut imports, data);
        out.push_str(&imports.generate());
        out.push('\n');
        out.push_str(&all);
        out
    }

    /// TanStack Query hook (plus query-key helper for reads) wrapping one API function.
    fn generate_hook(
        &self,
        http_method: &str,
        path: &str,
        operation: &Operation,
    ) -> Result<String> {
        let fn_name = self.helpers.get_method_name(operation);
        let pascal = {
            let mut chars = fn_name.chars();
            chars
                .next()
                .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
                .unwrap_or_default()
        };
        let return_type = self.helpers.get_return_type(operation)?;
        let params = self.parameters(operation)?;
        let call_args = |extra: &str| -> String {
            let mut names: Vec<String> = params.iter().map(|p| p.name.clone()).collect();
            names.push(extra.to_string());
            names.join(", ")
        };

        let mut out = String::new();
        let summary = operation.summary.as_deref().unwrap_or(&fn_name);
        out.push_str(&format!("/** {summary} (`{http_method} {path}`) */\n"));

        if http_method == "GET" {
            let key_params: Vec<&Param> = params
                .iter()
                .filter(|p| matches!(p.kind, ParamKind::Path | ParamKind::Query))
                .collect();
            let key_decls = key_params
                .iter()
                .enumerate()
                .map(|(i, p)| p.declaration(key_params[i + 1..].iter().any(|q| !q.optional)))
                .collect::<Vec<_>>()
                .join(", ");
            let key_parts =
                std::iter::once(format!("`{}`", self.helpers.format_path_template(path)))
                    .chain(
                        key_params
                            .iter()
                            .filter(|p| p.kind == ParamKind::Query)
                            .map(|p| p.name.clone()),
                    )
                    .collect::<Vec<_>>()
                    .join(", ");
            let key_args = key_params
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");

            out.push_str(&format!(
                "export const get{pascal}QueryKey = ({key_decls}) => [{key_parts}] as const;\n\n"
            ));
            let query_opts = format!(
                "query?: Omit<UseQueryOptions<{return_type}, ApiError, {return_type}, ReturnType<typeof get{pascal}QueryKey>>, \"queryKey\" | \"queryFn\">; request?: RequestOptions"
            );
            let decls = Self::declarations(&params, &[&format!("options?: {{ {query_opts} }}")]);
            out.push_str(&format!(
                "export function use{pascal}({decls}) {{\n  return useQuery<{return_type}, ApiError, {return_type}, ReturnType<typeof get{pascal}QueryKey>>({{\n    queryKey: get{pascal}QueryKey({key_args}),\n    queryFn: ({{ signal }}) => {fn_name}({}),\n    ...options?.query,\n  }});\n}}\n",
                call_args("{ ...options?.request, signal }")
            ));
        } else {
            let vars_ty = if params.is_empty() {
                "void".to_string()
            } else {
                format!(
                    "{{ {} }}",
                    params
                        .iter()
                        .map(Param::field)
                        .collect::<Vec<_>>()
                        .join("; ")
                )
            };
            let mutation_opts = format!(
                "mutation?: Omit<UseMutationOptions<{return_type}, ApiError, {vars_ty}>, \"mutationFn\">; request?: RequestOptions"
            );
            let (fn_params, fn_args) = if params.is_empty() {
                (String::new(), "options?.request".to_string())
            } else {
                let args = params
                    .iter()
                    .map(|p| format!("vars.{}", p.name))
                    .chain(std::iter::once("options?.request".to_string()))
                    .collect::<Vec<_>>()
                    .join(", ");
                (format!("vars: {vars_ty}"), args)
            };
            out.push_str(&format!(
                "export function use{pascal}(options?: {{ {mutation_opts} }}) {{\n  return useMutation<{return_type}, ApiError, {vars_ty}>({{\n    mutationFn: ({fn_params}) => {fn_name}({fn_args}),\n    ...options?.mutation,\n  }});\n}}\n"
            ));
        }
        Ok(out)
    }
}

fn inline_type(helpers: &AngularGenerator, params: &[&Parameter], quote_names: bool) -> String {
    let fields: Vec<String> = params
        .iter()
        .map(|p| {
            let optional = if p.required.unwrap_or(false) { "" } else { "?" };
            let name = if quote_names {
                format!("\"{}\"", p.name)
            } else {
                p.name.clone()
            };
            format!("{name}{optional}: {}", helpers.get_parameter_type(p))
        })
        .collect();
    format!("{{ {} }}", fields.join(", "))
}

impl Generator for FetchGenerator {
    /// Concatenates every file behind `// FILE: <name>` markers (stdout mode).
    fn generate_with_command(&self, schema: &OpenApiSchema, command: &str) -> Result<String> {
        let mut out = String::new();
        for (name, content) in self.generate_files(schema, command)? {
            out.push_str(&format!("// FILE: {name}\n{content}\n\n"));
        }
        Ok(out)
    }
}

/// Shared runtime: configuration, error type and the single `request` primitive.
fn client_runtime(command: &str) -> String {
    format!("// Generated by {command}\n// Do not modify manually\n\n{CLIENT_RUNTIME}")
}

const CLIENT_RUNTIME: &str = r#"export interface ApiConfig {
  /** Prepended to every request path. Defaults to "" (same-origin relative URLs). */
  baseUrl: string;
  /** Custom fetch implementation (e.g. for tests, polyfills or instrumentation). */
  fetch?: typeof fetch;
  /** Headers added to every request. A function is called per request (e.g. to attach auth tokens). */
  headers?: HeadersInit | (() => HeadersInit | Promise<HeadersInit>);
}

export interface RequestOptions extends Omit<RequestInit, "method" | "body"> {
  /** Overrides `ApiConfig.baseUrl` for this request. */
  baseUrl?: string;
  /** Overrides `ApiConfig.fetch` for this request. */
  fetch?: typeof fetch;
}

const config: ApiConfig = { baseUrl: "" };

/** Set global defaults for all generated API functions. */
export function configureApi(update: Partial<ApiConfig>): void {
  Object.assign(config, update);
}

/** Thrown for any non-2xx response. `body` is the parsed JSON (or raw text) payload. */
export class ApiError extends Error {
  readonly status: number;
  readonly statusText: string;
  readonly body: unknown;
  readonly response: Response;

  constructor(status: number, statusText: string, body: unknown, response: Response) {
    super(`${status} ${statusText}`);
    this.name = "ApiError";
    this.status = status;
    this.statusText = statusText;
    this.body = body;
    this.response = response;
  }
}

function applyHeaders(target: Headers, source?: HeadersInit): void {
  if (source) new Headers(source).forEach((value, key) => target.set(key, value));
}

function buildQuery(query?: object): string {
  const search = new URLSearchParams();
  for (const [key, value] of Object.entries(query ?? {})) {
    for (const item of Array.isArray(value) ? value : [value]) {
      if (item === undefined || item === null) continue;
      search.append(key, item instanceof Date ? item.toISOString() : String(item));
    }
  }
  return search.toString();
}

async function readBody(response: Response): Promise<unknown> {
  const text = await response.text();
  if (text === "") return undefined;
  const contentType = response.headers.get("content-type") ?? "";
  if (!contentType.includes("json")) return text;
  try {
    return JSON.parse(text);
  } catch {
    return text;
  }
}

export async function request(args: {
  method: string;
  path: string;
  query?: object;
  body?: unknown;
  formData?: FormData;
  headers?: HeadersInit;
  options?: RequestOptions;
}): Promise<unknown> {
  const { baseUrl, fetch: fetchOverride, headers: optionHeaders, ...init } = args.options ?? {};

  let url = (baseUrl ?? config.baseUrl) + args.path;
  const queryString = buildQuery(args.query);
  if (queryString) url += (url.includes("?") ? "&" : "?") + queryString;

  const headers = new Headers();
  applyHeaders(
    headers,
    typeof config.headers === "function" ? await config.headers() : config.headers,
  );
  applyHeaders(headers, args.headers);
  applyHeaders(headers, optionHeaders);

  let body: BodyInit | undefined;
  if (args.formData) {
    body = args.formData; // the runtime sets the multipart boundary
  } else if (args.body !== undefined) {
    body = JSON.stringify(args.body);
    if (!headers.has("content-type")) headers.set("content-type", "application/json");
  }

  const doFetch = fetchOverride ?? config.fetch ?? globalThis.fetch;
  const response = await doFetch(url, { ...init, method: args.method, headers, body });
  const payload = await readBody(response);
  if (!response.ok) throw new ApiError(response.status, response.statusText, payload, response);
  return payload;
}
"#;
