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

pub struct FetchGenerator {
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
            with_zod: false,
            ignore_operation_id: false,
            helpers: AngularGenerator::new(),
        }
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

        if let Some(paths) = &schema.paths {
            for (path, item) in paths {
                for (method, operation) in Self::operations(item) {
                    self.add_operation(&mut services, method, path, operation, schema)?;
                }
            }
        }

        let mut files = vec![(CLIENT_FILE.to_string(), client_runtime(command))];
        for (tag, data) in &services {
            let file_name = self.helpers.to_kebab_case(&format!("{tag}-api"));
            files.push((format!("{file_name}.ts"), self.render_module(data, command)));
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
    ) -> Result<()> {
        let tag = operation
            .tags
            .as_ref()
            .and_then(|tags| tags.first())
            .cloned()
            .unwrap_or_else(|| "Default".to_string());
        let data = services.entry(tag).or_default();

        let return_type = self.helpers.get_return_type(operation)?;
        if self.with_zod && return_type.ends_with("[]") {
            data.uses_z_methods = true;
        }
        self.helpers.collect_imports(operation, data)?;
        data.methods
            .push(self.generate_function(method, path, operation, schema)?);
        Ok(())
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
        let (params, call_args) = self.parameters(operation)?;

        let mut out = self.tsdoc(http_method, path, operation, &return_type)?;
        out.push_str(&format!(
            "export async function {name}({params}): Promise<{return_type}> {{\n"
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
        args.extend(call_args);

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

    /// Function parameter list and the extra `request({...})` entries it contributes.
    fn parameters(&self, operation: &Operation) -> Result<(String, Vec<String>)> {
        let mut params = Vec::new();
        let mut args = Vec::new();
        let all: &[Parameter] = operation.parameters.as_deref().unwrap_or(&[]);

        for p in all.iter().filter(|p| p.location == "path") {
            let ty = self.helpers.get_parameter_type(p);
            params.push(format!("{}: {ty}", self.helpers.to_camel_case(&p.name)));
        }

        let query: Vec<&Parameter> = all.iter().filter(|p| p.location == "query").collect();
        if !query.is_empty() {
            let optional = if query.iter().any(|p| p.required.unwrap_or(false)) {
                ""
            } else {
                "?"
            };
            let ty =
                TypeScriptGenerator::query_param_type_name(operation, self.ignore_operation_id)
                    .unwrap_or_else(|| inline_type(&self.helpers, &query, false));
            params.push(format!("queryParams{optional}: {ty}"));
            args.push("query: queryParams".to_string());
        }

        if let Some(body) = &operation.request_body {
            let (var, media) = if let Some(m) = body.content.get("application/json") {
                ("dto", Some(m))
            } else {
                ("data", body.content.get("multipart/form-data"))
            };
            if let Some(schema) = media.and_then(|m| m.schema.as_ref()) {
                params.push(format!(
                    "{var}: {}",
                    self.helpers.get_schema_type_name(schema)
                ));
                if var == "dto" {
                    args.push("body: dto".to_string());
                }
            }
        }

        let headers: Vec<&Parameter> = all.iter().filter(|p| p.location == "header").collect();
        if !headers.is_empty() {
            let ty =
                TypeScriptGenerator::header_param_type_name(operation, self.ignore_operation_id)
                    .unwrap_or_else(|| inline_type(&self.helpers, &headers, true));
            params.push(format!("headers?: {ty} & Record<string, string>"));
            args.push("headers".to_string());
        }

        params.push("options?: RequestOptions".to_string());
        args.push("options".to_string());
        Ok((params.join(", "), args))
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

    fn render_module(&self, data: &ServiceData, command: &str) -> String {
        let mut out = format!("// Generated by {command}\n// Do not modify manually\n\n");
        let mut imports = ImportGenerator::new();
        imports.add_import("./client", "request", false);
        imports.add_import("./client", "RequestOptions", true);
        if self.with_zod && data.uses_z_methods {
            imports.add_import("zod", "z", false);
        }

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
