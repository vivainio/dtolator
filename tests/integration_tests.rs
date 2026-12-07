use anyhow::{Context, Result};
use colored::Colorize;
use dtolator::{GenerateOptions, GeneratorType, InputType, PydanticVersion, generate};
use similar::{ChangeTag, TextDiff};
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Configuration for a single test case
#[derive(Debug, Clone)]
struct TestCase {
    name: String,
    input_file: String,
    command_args: Vec<String>,
    expected_dir: String,
}

/// Test suite runner
struct TestSuite {
    project_root: PathBuf,
    test_cases: Vec<TestCase>,
    refresh_mode: bool,
    passed_tests: usize,
    failed_tests: usize,
}

impl TestSuite {
    fn new() -> Self {
        let project_root = std::env::current_dir().expect("Failed to get current directory");

        let test_cases = vec![
            // Angular tests with full-sample.json
            TestCase {
                name: "Angular Full Sample".to_string(),
                input_file: "input-files/openapi/full-sample.json".to_string(),
                command_args: vec!["--angular".to_string(), "--zod".to_string()],
                expected_dir: "output-samples/angular/full-sample".to_string(),
            },
            TestCase {
                name: "Angular Simple Sample".to_string(),
                input_file: "input-files/openapi/simple-sample.json".to_string(),
                command_args: vec!["--angular".to_string(), "--zod".to_string()],
                expected_dir: "output-samples/angular/simple-sample".to_string(),
            },
            TestCase {
                name: "Angular OperationId Param Types".to_string(),
                input_file: "input-files/openapi/test-operation-id-param-types.json".to_string(),
                command_args: vec!["--angular".to_string()],
                expected_dir: "output-samples/angular-operation-id-param-types".to_string(),
            },
            TestCase {
                name: "Angular OperationId Param Types Ignored".to_string(),
                input_file: "input-files/openapi/test-operation-id-param-types.json".to_string(),
                command_args: vec!["--angular".to_string(), "--ignore-operation-id".to_string()],
                expected_dir: "output-samples/angular-operation-id-param-types-ignored".to_string(),
            },
            // Angular nested tests
            TestCase {
                name: "Angular Nested Test".to_string(),
                input_file: "input-files/openapi/full-sample.json".to_string(),
                command_args: vec!["--angular".to_string()],
                expected_dir: "output-samples/angular-nested".to_string(),
            },
            // Comprehensive nested test
            TestCase {
                name: "Comprehensive Nested Test".to_string(),
                input_file: "input-files/openapi/full-sample.json".to_string(),
                command_args: vec!["--angular".to_string(), "--zod".to_string()],
                expected_dir: "output-samples/comprehensive-nested-test".to_string(),
            },
            // Nested test (TypeScript + Zod only)
            TestCase {
                name: "Nested Test".to_string(),
                input_file: "input-files/openapi/full-sample.json".to_string(),
                command_args: vec!["--typescript".to_string(), "--zod".to_string()],
                expected_dir: "output-samples/nested-test".to_string(),
            },
            // Rust Serde tests
            TestCase {
                name: "Rust Serde Simple".to_string(),
                input_file: "input-files/openapi/simple-sample.json".to_string(),
                command_args: vec!["--rust-serde".to_string()],
                expected_dir: "output-samples/rust-serde-simple".to_string(),
            },
            TestCase {
                name: "Rust Serde Full".to_string(),
                input_file: "input-files/openapi/full-sample.json".to_string(),
                command_args: vec!["--rust-serde".to_string()],
                expected_dir: "output-samples/rust-serde-full".to_string(),
            },
            // .NET test
            TestCase {
                name: "DotNet Test".to_string(),
                input_file: "input-files/openapi/simple-sample.json".to_string(),
                command_args: vec!["--dotnet".to_string()],
                expected_dir: "output-samples/dotnet".to_string(),
            },
            // Pydantic test
            TestCase {
                name: "Pydantic Test".to_string(),
                input_file: "input-files/openapi/simple-sample.json".to_string(),
                command_args: vec!["--pydantic".to_string()],
                expected_dir: "output-samples/pydantic".to_string(),
            },
            // Pydantic v2 tests
            TestCase {
                name: "Pydantic V2 Test".to_string(),
                input_file: "input-files/openapi/simple-sample.json".to_string(),
                command_args: vec![
                    "--pydantic".to_string(),
                    "--pydantic-version".to_string(),
                    "2".to_string(),
                ],
                expected_dir: "output-samples/pydantic-v2".to_string(),
            },
            TestCase {
                name: "Pydantic Full".to_string(),
                input_file: "input-files/openapi/full-sample.json".to_string(),
                command_args: vec!["--pydantic".to_string()],
                expected_dir: "output-samples/pydantic-full".to_string(),
            },
            TestCase {
                name: "Pydantic V2 Full".to_string(),
                input_file: "input-files/openapi/full-sample.json".to_string(),
                command_args: vec![
                    "--pydantic".to_string(),
                    "--pydantic-version".to_string(),
                    "2".to_string(),
                ],
                expected_dir: "output-samples/pydantic-v2-full".to_string(),
            },
            TestCase {
                name: "JSON Simple Pydantic V2".to_string(),
                input_file: "input-files/json/test-data-simple.json".to_string(),
                command_args: vec![
                    "--from-json".to_string(),
                    "--pydantic".to_string(),
                    "--pydantic-version".to_string(),
                    "2".to_string(),
                ],
                expected_dir: "output-samples/json-simple-pydantic-v2".to_string(),
            },
            TestCase {
                name: "JSON Complex Pydantic V2".to_string(),
                input_file: "input-files/json/test-data-complex.json".to_string(),
                command_args: vec![
                    "--from-json".to_string(),
                    "--pydantic".to_string(),
                    "--pydantic-version".to_string(),
                    "2".to_string(),
                ],
                expected_dir: "output-samples/json-complex-pydantic-v2".to_string(),
            },
            // Python TypedDict tests
            TestCase {
                name: "Python TypedDict Test".to_string(),
                input_file: "input-files/openapi/simple-sample.json".to_string(),
                command_args: vec!["--python-dict".to_string()],
                expected_dir: "output-samples/python-typed-dict".to_string(),
            },
            TestCase {
                name: "Python TypedDict Full Test".to_string(),
                input_file: "input-files/openapi/full-sample.json".to_string(),
                command_args: vec!["--python-dict".to_string()],
                expected_dir: "output-samples/python-typed-dict-full".to_string(),
            },
            // Promises tests
            TestCase {
                name: "Angular Promises with Zod".to_string(),
                input_file: "input-files/openapi/simple-sample.json".to_string(),
                command_args: vec![
                    "--angular".to_string(),
                    "--zod".to_string(),
                    "--promises".to_string(),
                ],
                expected_dir: "output-samples/angular-promises-with-zod".to_string(),
            },
            TestCase {
                name: "Angular Promises without Zod".to_string(),
                input_file: "input-files/openapi/simple-sample.json".to_string(),
                command_args: vec!["--angular".to_string(), "--promises".to_string()],
                expected_dir: "output-samples/angular-promises-no-zod".to_string(),
            },
            // JSON to TypeScript/Zod/Pydantic tests
            TestCase {
                name: "JSON Simple TypeScript".to_string(),
                input_file: "input-files/json/test-data-simple.json".to_string(),
                command_args: vec!["--from-json".to_string(), "--typescript".to_string()],
                expected_dir: "output-samples/json-simple-typescript".to_string(),
            },
            TestCase {
                name: "JSON Simple Zod".to_string(),
                input_file: "input-files/json/test-data-simple.json".to_string(),
                command_args: vec!["--from-json".to_string(), "--zod".to_string()],
                expected_dir: "output-samples/json-simple-zod".to_string(),
            },
            TestCase {
                name: "JSON Simple Pydantic".to_string(),
                input_file: "input-files/json/test-data-simple.json".to_string(),
                command_args: vec!["--from-json".to_string(), "--pydantic".to_string()],
                expected_dir: "output-samples/json-simple-pydantic".to_string(),
            },
            TestCase {
                name: "JSON Complex TypeScript".to_string(),
                input_file: "input-files/json/test-data-complex.json".to_string(),
                command_args: vec!["--from-json".to_string(), "--typescript".to_string()],
                expected_dir: "output-samples/json-complex-typescript".to_string(),
            },
            TestCase {
                name: "JSON Complex Pydantic".to_string(),
                input_file: "input-files/json/test-data-complex.json".to_string(),
                command_args: vec!["--from-json".to_string(), "--pydantic".to_string()],
                expected_dir: "output-samples/json-complex-pydantic".to_string(),
            },
            // JSON Schema tests
            TestCase {
                name: "JSON Simple JSON Schema".to_string(),
                input_file: "input-files/json/test-data-simple.json".to_string(),
                command_args: vec!["--from-json".to_string(), "--json-schema".to_string()],
                expected_dir: "output-samples/json-simple-json-schema".to_string(),
            },
            TestCase {
                name: "JSON Complex JSON Schema".to_string(),
                input_file: "input-files/json/test-data-complex.json".to_string(),
                command_args: vec!["--from-json".to_string(), "--json-schema".to_string()],
                expected_dir: "output-samples/json-complex-json-schema".to_string(),
            },
            TestCase {
                name: "OpenAPI JSON Schema".to_string(),
                input_file: "input-files/openapi/simple-sample.json".to_string(),
                command_args: vec!["--from-openapi".to_string(), "--json-schema".to_string()],
                expected_dir: "output-samples/openapi-json-schema".to_string(),
            },
            // From JSON Schema tests
            TestCase {
                name: "From JSON Schema TypeScript".to_string(),
                input_file: "output-samples/json-simple-json-schema/schema.json".to_string(),
                command_args: vec!["--from-json-schema".to_string(), "--typescript".to_string()],
                expected_dir: "output-samples/from-json-schema-typescript".to_string(),
            },
            TestCase {
                name: "From JSON Schema Zod".to_string(),
                input_file: "output-samples/json-complex-json-schema/schema.json".to_string(),
                command_args: vec!["--from-json-schema".to_string(), "--zod".to_string()],
                expected_dir: "output-samples/from-json-schema-zod".to_string(),
            },
            TestCase {
                name: "From JSON Schema Pydantic".to_string(),
                input_file: "output-samples/openapi-json-schema/schema.json".to_string(),
                command_args: vec!["--from-json-schema".to_string(), "--pydantic".to_string()],
                expected_dir: "output-samples/from-json-schema-pydantic".to_string(),
            },
            // Pydantic advanced features test
            TestCase {
                name: "Pydantic Advanced Features".to_string(),
                input_file: "input-files/generator/test-pydantic-advanced.json".to_string(),
                command_args: vec!["--from-json".to_string(), "--pydantic".to_string()],
                expected_dir: "output-samples/pydantic-advanced".to_string(),
            },
            // DotNet advanced types test
            TestCase {
                name: "DotNet Advanced Types".to_string(),
                input_file: "input-files/generator/test-dotnet-advanced.json".to_string(),
                command_args: vec!["--from-json".to_string(), "--dotnet".to_string()],
                expected_dir: "output-samples/dotnet-advanced".to_string(),
            },
            // Deep nesting test
            TestCase {
                name: "Deep Nesting Test".to_string(),
                input_file: "input-files/edge-cases/test-deep-nesting.json".to_string(),
                command_args: vec!["--from-json".to_string(), "--typescript".to_string()],
                expected_dir: "output-samples/deep-nesting".to_string(),
            },
            // Special characters test
            TestCase {
                name: "Special Characters Test".to_string(),
                input_file: "input-files/edge-cases/test-special-chars.json".to_string(),
                command_args: vec!["--from-json".to_string(), "--typescript".to_string()],
                expected_dir: "output-samples/special-chars".to_string(),
            },
            // Empty schema test
            TestCase {
                name: "Empty Schema Test".to_string(),
                input_file: "input-files/edge-cases/test-empty-schema.json".to_string(),
                command_args: vec!["--from-openapi".to_string(), "--typescript".to_string()],
                expected_dir: "output-samples/empty-schema".to_string(),
            },
            // Zod all features test
            TestCase {
                name: "Zod All Features Test".to_string(),
                input_file: "input-files/json-schema/test-zod-all-features.json".to_string(),
                command_args: vec!["--from-json-schema".to_string(), "--zod".to_string()],
                expected_dir: "output-samples/zod-all-features".to_string(),
            },
            // Named enums as TS enums / const objects (--ts-enum-style)
            TestCase {
                name: "TS Enum Style Enum".to_string(),
                input_file: "input-files/openapi/test-enum-styles.json".to_string(),
                command_args: vec![
                    "--from-openapi".to_string(),
                    "--typescript".to_string(),
                    "--ts-enum-style".to_string(),
                    "enum".to_string(),
                ],
                expected_dir: "output-samples/ts-enum-style-enum".to_string(),
            },
            TestCase {
                name: "TS Enum Style Const".to_string(),
                input_file: "input-files/openapi/test-enum-styles.json".to_string(),
                command_args: vec![
                    "--from-openapi".to_string(),
                    "--typescript".to_string(),
                    "--ts-enum-style".to_string(),
                    "const".to_string(),
                ],
                expected_dir: "output-samples/ts-enum-style-const".to_string(),
            },
            TestCase {
                name: "Zod Enum Style Enum".to_string(),
                input_file: "input-files/openapi/test-enum-styles.json".to_string(),
                command_args: vec![
                    "--from-openapi".to_string(),
                    "--zod".to_string(),
                    "--ts-enum-style".to_string(),
                    "enum".to_string(),
                ],
                expected_dir: "output-samples/zod-enum-style-enum".to_string(),
            },
            TestCase {
                name: "Zod Enum Style Const".to_string(),
                input_file: "input-files/openapi/test-enum-styles.json".to_string(),
                command_args: vec![
                    "--from-openapi".to_string(),
                    "--zod".to_string(),
                    "--ts-enum-style".to_string(),
                    "const".to_string(),
                ],
                expected_dir: "output-samples/zod-enum-style-const".to_string(),
            },
            TestCase {
                name: "Angular Zod Enum Style Enum".to_string(),
                input_file: "input-files/openapi/full-sample.json".to_string(),
                command_args: vec![
                    "--angular".to_string(),
                    "--zod".to_string(),
                    "--ts-enum-style".to_string(),
                    "enum".to_string(),
                ],
                expected_dir: "output-samples/angular-zod-enum-style-enum".to_string(),
            },
            TestCase {
                name: "Angular Enum Style Enum".to_string(),
                input_file: "input-files/openapi/full-sample.json".to_string(),
                command_args: vec![
                    "--angular".to_string(),
                    "--ts-enum-style".to_string(),
                    "enum".to_string(),
                ],
                expected_dir: "output-samples/angular-enum-style-enum".to_string(),
            },
            // Angular Base URL Argument Mode
            TestCase {
                name: "Angular Base URL Argument".to_string(),
                input_file: "input-files/openapi/simple-sample.json".to_string(),
                command_args: vec![
                    "--angular".to_string(),
                    "--zod".to_string(),
                    "--base-url-mode".to_string(),
                    "argument".to_string(),
                ],
                expected_dir: "output-samples/angular-base-url-argument".to_string(),
            },
            // Angular Base URL None Mode (relative URLs, route only)
            TestCase {
                name: "Angular Base URL None".to_string(),
                input_file: "input-files/openapi/simple-sample.json".to_string(),
                command_args: vec![
                    "--angular".to_string(),
                    "--zod".to_string(),
                    "--base-url-mode".to_string(),
                    "none".to_string(),
                ],
                expected_dir: "output-samples/angular-base-url-none".to_string(),
            },
            // Angular Ignore Operation Id (method names from summary)
            TestCase {
                name: "Angular Ignore Operation Id".to_string(),
                input_file: "input-files/openapi/simple-sample.json".to_string(),
                command_args: vec![
                    "--angular".to_string(),
                    "--zod".to_string(),
                    "--ignore-operation-id".to_string(),
                ],
                expected_dir: "output-samples/angular-ignore-operation-id".to_string(),
            },
            // Angular Multi-word Tag (camelCase/PascalCase tags -> kebab-case filenames)
            TestCase {
                name: "Angular Multi-word Tag".to_string(),
                input_file: "input-files/openapi/test-multiword-tag.json".to_string(),
                command_args: vec!["--angular".to_string()],
                expected_dir: "output-samples/angular-multiword-tag".to_string(),
            },
            // Fetch client tests
            TestCase {
                name: "Fetch Simple Sample with Zod".to_string(),
                input_file: "input-files/openapi/simple-sample.json".to_string(),
                command_args: vec!["--fetch".to_string(), "--zod".to_string()],
                expected_dir: "output-samples/fetch/simple-sample".to_string(),
            },
            TestCase {
                name: "Fetch React TanStack Query Simple Sample".to_string(),
                input_file: "input-files/openapi/simple-sample.json".to_string(),
                command_args: vec![
                    "--fetch".to_string(),
                    "--zod".to_string(),
                    "--with-react-tanstack-query".to_string(),
                ],
                expected_dir: "output-samples/fetch-react-tanstack-query/simple-sample".to_string(),
            },
            TestCase {
                name: "Fetch React TanStack Query Full Sample".to_string(),
                input_file: "input-files/openapi/full-sample.json".to_string(),
                command_args: vec![
                    "--fetch".to_string(),
                    "--with-react-tanstack-query".to_string(),
                ],
                expected_dir: "output-samples/fetch-react-tanstack-query/full-sample".to_string(),
            },
            TestCase {
                name: "Fetch Full Sample".to_string(),
                input_file: "input-files/openapi/full-sample.json".to_string(),
                command_args: vec!["--fetch".to_string()],
                expected_dir: "output-samples/fetch/full-sample".to_string(),
            },
            TestCase {
                name: "Fetch OperationId Param Types".to_string(),
                input_file: "input-files/openapi/test-operation-id-param-types.json".to_string(),
                command_args: vec!["--fetch".to_string()],
                expected_dir: "output-samples/fetch-operation-id-param-types".to_string(),
            },
            TestCase {
                name: "Fetch Multipart with Zod".to_string(),
                input_file: "input-files/openapi/test-multipart.json".to_string(),
                command_args: vec!["--fetch".to_string(), "--zod".to_string()],
                expected_dir: "output-samples/fetch-multipart-zod".to_string(),
            },
            // Multipart/form-data tests
            TestCase {
                name: "Multipart Angular with Zod".to_string(),
                input_file: "input-files/openapi/test-multipart.json".to_string(),
                command_args: vec!["--angular".to_string(), "--zod".to_string()],
                expected_dir: "output-samples/multipart-angular-zod".to_string(),
            },
            TestCase {
                name: "Multipart Angular without Zod".to_string(),
                input_file: "input-files/openapi/test-multipart.json".to_string(),
                command_args: vec!["--angular".to_string()],
                expected_dir: "output-samples/multipart-angular".to_string(),
            },
            TestCase {
                name: "Multipart TypeScript".to_string(),
                input_file: "input-files/openapi/test-multipart.json".to_string(),
                command_args: vec!["--typescript".to_string()],
                expected_dir: "output-samples/multipart-typescript".to_string(),
            },
            // Array return type import test
            TestCase {
                name: "Array Return Import".to_string(),
                input_file: "input-files/openapi/test-array-return-import.json".to_string(),
                command_args: vec!["--angular".to_string(), "--zod".to_string()],
                expected_dir: "output-samples/array-return-import".to_string(),
            },
            // Nullable oneOf/anyOf tests (OpenAPI 3.1 pattern)
            TestCase {
                name: "Nullable oneOf Zod".to_string(),
                input_file: "input-files/openapi/test-nullable-oneof.json".to_string(),
                command_args: vec!["--from-openapi".to_string(), "--zod".to_string()],
                expected_dir: "output-samples/nullable-oneof-zod".to_string(),
            },
            TestCase {
                name: "Nullable oneOf TypeScript".to_string(),
                input_file: "input-files/openapi/test-nullable-oneof.json".to_string(),
                command_args: vec!["--from-openapi".to_string(), "--typescript".to_string()],
                expected_dir: "output-samples/nullable-oneof-typescript".to_string(),
            },
            TestCase {
                name: "Nullable Array Items TypeScript".to_string(),
                input_file: "input-files/openapi/test-nullable-array-items.json".to_string(),
                command_args: vec!["--from-openapi".to_string(), "--typescript".to_string()],
                expected_dir: "output-samples/nullable-array-items-typescript".to_string(),
            },
            TestCase {
                name: "Nullable Array Items 3.0 TypeScript".to_string(),
                input_file: "input-files/openapi/test-nullable-array-items-30.json".to_string(),
                command_args: vec!["--from-openapi".to_string(), "--typescript".to_string()],
                expected_dir: "output-samples/nullable-array-items-30-typescript".to_string(),
            },
            TestCase {
                name: "Nullable oneOf Pydantic".to_string(),
                input_file: "input-files/openapi/test-nullable-oneof.json".to_string(),
                command_args: vec!["--from-openapi".to_string(), "--pydantic".to_string()],
                expected_dir: "output-samples/nullable-oneof-pydantic".to_string(),
            },
            // Ref description tests
            TestCase {
                name: "Ref Description TypeScript".to_string(),
                input_file: "input-files/openapi/test-ref-description.json".to_string(),
                command_args: vec!["--from-openapi".to_string(), "--typescript".to_string()],
                expected_dir: "output-samples/ref-description-typescript".to_string(),
            },
            TestCase {
                name: "Ref Description Zod".to_string(),
                input_file: "input-files/openapi/test-ref-description.json".to_string(),
                command_args: vec!["--from-openapi".to_string(), "--zod".to_string()],
                expected_dir: "output-samples/ref-description-zod".to_string(),
            },
            TestCase {
                name: "Ref Description Pydantic".to_string(),
                input_file: "input-files/openapi/test-ref-description.json".to_string(),
                command_args: vec!["--from-openapi".to_string(), "--pydantic".to_string()],
                expected_dir: "output-samples/ref-description-pydantic".to_string(),
            },
            // allOf composition tests ($ref inheritance + inline aliased fields)
            TestCase {
                name: "allOf Composition Pydantic".to_string(),
                input_file: "input-files/openapi/test-allof-composition.json".to_string(),
                command_args: vec!["--from-openapi".to_string(), "--pydantic".to_string()],
                expected_dir: "output-samples/allof-composition-pydantic".to_string(),
            },
            TestCase {
                name: "allOf Composition Pydantic V2".to_string(),
                input_file: "input-files/openapi/test-allof-composition.json".to_string(),
                command_args: vec![
                    "--from-openapi".to_string(),
                    "--pydantic".to_string(),
                    "--pydantic-version".to_string(),
                    "2".to_string(),
                ],
                expected_dir: "output-samples/allof-composition-pydantic-v2".to_string(),
            },
            TestCase {
                name: "allOf Composition TypedDict".to_string(),
                input_file: "input-files/openapi/test-allof-composition.json".to_string(),
                command_args: vec!["--from-openapi".to_string(), "--python-dict".to_string()],
                expected_dir: "output-samples/allof-composition-python-dict".to_string(),
            },
            // Markdown tests
            TestCase {
                name: "Markdown Simple".to_string(),
                input_file: "input-files/openapi/simple-sample.json".to_string(),
                command_args: vec!["--from-openapi".to_string(), "--markdown".to_string()],
                expected_dir: "output-samples/markdown-simple".to_string(),
            },
            TestCase {
                name: "Markdown Full".to_string(),
                input_file: "input-files/openapi/full-sample.json".to_string(),
                command_args: vec!["--from-openapi".to_string(), "--markdown".to_string()],
                expected_dir: "output-samples/markdown-full".to_string(),
            },
            // Markdown Minimal tests
            TestCase {
                name: "Markdown Minimal Simple".to_string(),
                input_file: "input-files/openapi/simple-sample.json".to_string(),
                command_args: vec![
                    "--from-openapi".to_string(),
                    "--markdown-minimal".to_string(),
                ],
                expected_dir: "output-samples/markdown-minimal-simple".to_string(),
            },
            TestCase {
                name: "Markdown Minimal Full".to_string(),
                input_file: "input-files/openapi/full-sample.json".to_string(),
                command_args: vec![
                    "--from-openapi".to_string(),
                    "--markdown-minimal".to_string(),
                ],
                expected_dir: "output-samples/markdown-minimal-full".to_string(),
            },
        ];

        Self {
            project_root,
            test_cases,
            refresh_mode: false,
            passed_tests: 0,
            failed_tests: 0,
        }
    }

    fn compare_files(&self, file1: &Path, file2: &Path) -> Result<(bool, String)> {
        let content1 = fs::read_to_string(file1).context("Failed to read file1")?;
        let content2 = fs::read_to_string(file2).context("Failed to read file2")?;

        // Normalize by removing trailing whitespace from each line and blank lines at end
        let normalize = |content: &str| {
            let lines: Vec<&str> = content.lines().map(|line| line.trim_end()).collect();
            // Remove trailing empty lines
            let mut lines = lines;
            while lines.last() == Some(&"") {
                lines.pop();
            }
            lines.join("\n")
        };

        let content1_normalized = normalize(&content1);
        let content2_normalized = normalize(&content2);

        if content1_normalized == content2_normalized {
            return Ok((true, String::new()));
        }

        // Generate unified diff format
        let diff = TextDiff::from_lines(&content1_normalized, &content2_normalized);
        let mut diff_output = String::new();

        // Add unified diff header
        diff_output.push_str(&format!(
            "--- expected ({})\n+++ actual ({})\n",
            file1.display(),
            file2.display()
        ));

        // Group changes by context for better readability
        let changes: Vec<_> = diff.iter_all_changes().collect();
        const CONTEXT_LINES: usize = 2;

        let mut in_hunk = false;
        let mut hunk_start = 0;
        let mut hunk_size = 0;
        let mut diff_lines = Vec::new();

        for (i, change) in changes.iter().enumerate() {
            match change.tag() {
                ChangeTag::Delete => {
                    if !in_hunk {
                        in_hunk = true;
                        hunk_start = i.saturating_sub(CONTEXT_LINES);
                    }
                    diff_lines.push((i, format!("-{}", change.value())));
                    hunk_size = i - hunk_start + 1;
                }
                ChangeTag::Insert => {
                    if !in_hunk {
                        in_hunk = true;
                        hunk_start = i.saturating_sub(CONTEXT_LINES);
                    }
                    diff_lines.push((i, format!("+{}", change.value())));
                    hunk_size = i - hunk_start + 1;
                }
                ChangeTag::Equal => {
                    if in_hunk && i - hunk_start <= hunk_size + CONTEXT_LINES {
                        // Still in context
                        diff_lines.push((i, format!(" {}", change.value())));
                    } else if in_hunk {
                        // End of hunk
                        in_hunk = false;
                    }
                }
            }
        }

        // Format output with color codes if terminal supports it
        for (_, line) in diff_lines {
            if line.starts_with('+') {
                diff_output.push_str(&format!("{}\n", line.green()));
            } else if line.starts_with('-') {
                diff_output.push_str(&format!("{}\n", line.red()));
            } else {
                diff_output.push_str(&format!("{line}\n"));
            }
        }

        Ok((false, diff_output))
    }

    fn compare_directories(
        &self,
        expected_dir: &Path,
        actual_dir: &Path,
    ) -> Result<(bool, Vec<String>)> {
        let mut errors = Vec::new();

        let mut expected_files = std::collections::HashSet::new();
        let mut actual_files = std::collections::HashSet::new();

        // Collect expected files
        if expected_dir.exists() {
            for entry in WalkDir::new(expected_dir)
                .into_iter()
                .filter_map(|e| e.ok())
                .filter(|e| e.path().is_file())
            {
                if let Ok(rel_path) = entry.path().strip_prefix(expected_dir) {
                    expected_files.insert(rel_path.to_path_buf());
                }
            }
        }

        // Collect actual files
        if actual_dir.exists() {
            for entry in WalkDir::new(actual_dir)
                .into_iter()
                .filter_map(|e| e.ok())
                .filter(|e| e.path().is_file())
            {
                if let Ok(rel_path) = entry.path().strip_prefix(actual_dir) {
                    actual_files.insert(rel_path.to_path_buf());
                }
            }
        }

        // Check for missing files (ignore README.md)
        for missing in expected_files.difference(&actual_files) {
            if !missing.ends_with("README.md") {
                errors.push(format!("Missing file: {}", missing.display()));
            }
        }

        // Check for extra files (ignore README.md)
        for extra in actual_files.difference(&expected_files) {
            if !extra.ends_with("README.md") {
                errors.push(format!("Extra file: {}", extra.display()));
            }
        }

        // Compare common files (ignore README.md)
        let common_files = expected_files.intersection(&actual_files);
        for file_rel_path in common_files {
            if file_rel_path.ends_with("README.md") {
                continue;
            }

            let expected_file = expected_dir.join(file_rel_path);
            let actual_file = actual_dir.join(file_rel_path);

            match self.compare_files(&expected_file, &actual_file) {
                Ok((matches, diff)) => {
                    if !matches {
                        errors.push(format!(
                            "{}",
                            format!("File differs: {}", file_rel_path.display()).bold()
                        ));
                        if !diff.is_empty() {
                            errors.push(diff);
                        }
                    }
                }
                Err(e) => {
                    errors.push(format!(
                        "Error comparing {}: {}",
                        file_rel_path.display(),
                        e
                    ));
                }
            }
        }

        Ok((errors.is_empty(), errors))
    }

    fn determine_input_type(command_args: &[String]) -> InputType {
        if command_args.iter().any(|arg| arg == "--from-json") {
            InputType::Json
        } else if command_args.iter().any(|arg| arg == "--from-json-schema") {
            InputType::JsonSchema
        } else {
            // Default to OpenAPI (covers --from-openapi and the implicit default)
            InputType::OpenApi
        }
    }

    fn determine_pydantic_version(command_args: &[String]) -> PydanticVersion {
        if let Some(idx) = command_args
            .iter()
            .position(|arg| arg == "--pydantic-version")
        {
            match command_args.get(idx + 1).map(|s| s.as_str()) {
                Some("2") => PydanticVersion::V2,
                _ => PydanticVersion::V1,
            }
        } else {
            PydanticVersion::V1
        }
    }

    fn determine_generator_type(command_args: &[String]) -> GeneratorType {
        if command_args.iter().any(|arg| arg == "--angular") {
            GeneratorType::Angular
        } else if command_args.iter().any(|arg| arg == "--fetch") {
            GeneratorType::Fetch
        } else if command_args.iter().any(|arg| arg == "--pydantic") {
            GeneratorType::Pydantic
        } else if command_args.iter().any(|arg| arg == "--python-dict") {
            GeneratorType::PythonDict
        } else if command_args.iter().any(|arg| arg == "--dotnet") {
            GeneratorType::DotNet
        } else if command_args.iter().any(|arg| arg == "--rust-serde") {
            GeneratorType::RustSerde
        } else if command_args.iter().any(|arg| arg == "--json-schema") {
            GeneratorType::JsonSchema
        } else if command_args.iter().any(|arg| arg == "--markdown-minimal") {
            GeneratorType::MarkdownMinimal
        } else if command_args.iter().any(|arg| arg == "--markdown") {
            GeneratorType::Markdown
        } else if command_args.iter().any(|arg| arg == "--typescript") {
            GeneratorType::TypeScript
        } else if command_args.iter().any(|arg| arg == "--zod") {
            GeneratorType::Zod
        } else {
            GeneratorType::TypeScript
        }
    }

    fn run_single_test(&mut self, test_case: &TestCase) -> Result<bool> {
        if self.refresh_mode {
            eprintln!("{}", format!("\nRefreshing: {}", test_case.name).magenta());
        } else {
            eprintln!("{}", format!("\nRunning: {}", test_case.name).blue());
        }

        // Temporary output directory for this test case
        let temp_dir = tempfile::TempDir::new().context("Failed to create temp directory")?;
        let output_dir = temp_dir.path().join("output");
        fs::create_dir_all(&output_dir).context("Failed to create output directory")?;

        let input_type = Self::determine_input_type(&test_case.command_args);
        let generator_type = Self::determine_generator_type(&test_case.command_args);
        let pydantic_version = Self::determine_pydantic_version(&test_case.command_args);
        let with_zod = test_case.command_args.iter().any(|arg| arg == "--zod");
        let with_promises = test_case.command_args.iter().any(|arg| arg == "--promises");
        let with_react_tanstack_query = test_case
            .command_args
            .iter()
            .any(|arg| arg == "--with-react-tanstack-query");

        // Parse skip_files from command_args
        let mut skip_files = Vec::new();
        let mut skip_next = false;
        for arg in &test_case.command_args {
            if skip_next {
                skip_files.push(arg.clone());
                skip_next = false;
            } else if arg == "--skip-file" {
                skip_next = true;
            }
        }

        let input_path = self.project_root.join(&test_case.input_file);

        let options = GenerateOptions {
            input_type,
            input_path,
            output_dir: output_dir.clone(),
            generator_type,
            pydantic_version,
            with_zod,
            with_promises,
            with_react_tanstack_query,
            hide_version: true,
            root_name: "Root".to_string(),
            debug: false,
            skip_files,
            base_url_mode: if let Some(idx) = test_case
                .command_args
                .iter()
                .position(|arg| arg == "--base-url-mode")
            {
                match test_case.command_args.get(idx + 1).map(|s| s.as_str()) {
                    Some("argument") => dtolator::BaseUrlMode::Argument,
                    Some("none") => dtolator::BaseUrlMode::None,
                    _ => dtolator::BaseUrlMode::Global,
                }
            } else {
                dtolator::BaseUrlMode::Global
            },
            api_url_variable: if let Some(idx) = test_case
                .command_args
                .iter()
                .position(|arg| arg == "--api-url-variable")
            {
                test_case
                    .command_args
                    .get(idx + 1)
                    .cloned()
                    .unwrap_or_else(|| "API_URL".to_string())
            } else {
                "API_URL".to_string()
            },
            ignore_operation_id: test_case
                .command_args
                .iter()
                .any(|arg| arg == "--ignore-operation-id"),
            delete_old: false,
            ts_enum_style: match test_case
                .command_args
                .iter()
                .position(|arg| arg == "--ts-enum-style")
                .and_then(|idx| test_case.command_args.get(idx + 1))
                .map(|s| s.as_str())
            {
                Some("const") => dtolator::TsEnumStyle::Const,
                Some("enum") => dtolator::TsEnumStyle::Enum,
                _ => dtolator::TsEnumStyle::Union,
            },
        };

        if let Err(e) = generate(options) {
            eprintln!("{}", format!("ERROR: Generation failed: {}", e).red());
            return Ok(false);
        }

        if self.refresh_mode {
            // Refresh mode: update expected directory
            let expected_path = self.project_root.join(&test_case.expected_dir);

            if expected_path.exists() {
                fs::remove_dir_all(&expected_path)
                    .context("Failed to remove existing expected directory")?;
            }
            fs::create_dir_all(&expected_path).context("Failed to create expected directory")?;

            // Copy generated files to expected directory
            if output_dir.exists() {
                for entry in WalkDir::new(&output_dir)
                    .into_iter()
                    .filter_map(|e| e.ok())
                    .filter(|e| e.path().is_file())
                {
                    let rel_path = entry
                        .path()
                        .strip_prefix(&output_dir)
                        .context("Failed to get relative path")?;
                    let dest_path = expected_path.join(rel_path);
                    fs::create_dir_all(
                        dest_path
                            .parent()
                            .context("Failed to get parent directory")?,
                    )
                    .context("Failed to create destination directory")?;
                    fs::copy(entry.path(), &dest_path).context("Failed to copy file")?;
                }
            }

            eprintln!(
                "{}",
                format!(
                    "SUCCESS: Updated expected output in {}",
                    test_case.expected_dir
                )
                .green()
            );
            Ok(true)
        } else {
            // Compare with expected directory
            let expected_path = self.project_root.join(&test_case.expected_dir);
            match self.compare_directories(&expected_path, &output_dir) {
                Ok((matches, errors)) => {
                    if matches {
                        eprintln!("{}", "SUCCESS: Output matches expected".green());
                        Ok(true)
                    } else {
                        eprintln!("{}", "ERROR: Output differs from expected".red());
                        eprintln!();
                        for (idx, error) in errors.iter().enumerate() {
                            // Don't limit output, show all diffs for better visibility
                            if error.contains("---") {
                                // This is a unified diff - display it more prominently
                                eprintln!("{}", error);
                            } else if error.contains("File differs") {
                                eprintln!("{}", format!("   {}", error).yellow().bold());
                            } else {
                                eprintln!("{}", format!("   {}", error).yellow());
                            }

                            // Add spacing between different files
                            if idx < errors.len() - 1 && errors[idx + 1].contains("File differs") {
                                eprintln!();
                            }
                        }
                        Ok(false)
                    }
                }
                Err(e) => {
                    eprintln!("{}", format!("ERROR: Comparison failed: {}", e).red());
                    Ok(false)
                }
            }
        }
    }

    fn run_all_tests(&mut self) -> Result<()> {
        if self.refresh_mode {
            eprintln!("{}", "=".repeat(60).cyan().bold());
            eprintln!(
                "{}",
                "Refreshing dtolator Test Expected Outputs".cyan().bold()
            );
            eprintln!("{}", "=".repeat(60).cyan().bold());
        } else {
            eprintln!("{}", "=".repeat(60).cyan().bold());
            eprintln!("{}", "Running dtolator Test Suite".cyan().bold());
            eprintln!("{}", "=".repeat(60).cyan().bold());
        }

        // Run each test case
        for test_case in self.test_cases.clone() {
            match self.run_single_test(&test_case) {
                Ok(true) => {
                    self.passed_tests += 1;
                }
                Ok(false) => {
                    self.failed_tests += 1;
                }
                Err(e) => {
                    eprintln!("{}", format!("ERROR: {}", e).red());
                    self.failed_tests += 1;
                }
            }
        }

        self.print_summary();
        Ok(())
    }

    fn print_summary(&self) {
        eprintln!("{}", "=".repeat(60).cyan().bold());
        if self.refresh_mode {
            eprintln!("{}", "Refresh Results Summary".cyan().bold());
        } else {
            eprintln!("{}", "Test Results Summary".cyan().bold());
        }
        eprintln!("{}", "=".repeat(60).cyan().bold());

        let total_tests = self.passed_tests + self.failed_tests;
        eprintln!("Total tests: {}", total_tests);
        eprintln!("{}", format!("Passed: {}", self.passed_tests).green());
        if self.failed_tests > 0 {
            eprintln!("{}", format!("Failed: {}", self.failed_tests).red());
        } else {
            eprintln!("Failed: {}", self.failed_tests);
        }

        eprintln!();
        if self.failed_tests == 0 {
            eprintln!("{}", "ALL TESTS PASSED!".green().bold());
        } else {
            eprintln!(
                "{}",
                format!("{} TEST(S) FAILED!", self.failed_tests)
                    .red()
                    .bold()
            );
        }
    }
}

#[test]
fn test_suite() {
    let mut suite = TestSuite::new();

    // Check environment variable to refresh expected outputs
    let refresh_mode = std::env::var("DTOLATOR_TEST_REFRESH").is_ok();
    suite.refresh_mode = refresh_mode;

    // Run all tests
    if let Err(e) = suite.run_all_tests() {
        panic!("Test suite error: {}", e);
    }

    assert_eq!(
        suite.failed_tests, 0,
        "{} test(s) failed! See output above for details.",
        suite.failed_tests
    );
}

#[test]
fn test_angular_zod_primitive_array_responses() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let spec = dir.path().join("spec.json");
    let cases = [
        ("strings", serde_json::json!({"type": "string"}), "string"),
        (
            "integers",
            serde_json::json!({"type": "integer", "format": "int32"}),
            "number",
        ),
        ("numbers", serde_json::json!({"type": "number"}), "number"),
        (
            "booleans",
            serde_json::json!({"type": "boolean"}),
            "boolean",
        ),
        (
            "uuids",
            serde_json::json!({"type": "string", "format": "uuid"}),
            "string",
        ),
    ];
    let mut document = serde_json::json!({
        "openapi": "3.0.1",
        "info": {"title": "Primitive arrays", "version": "1.0"},
        "paths": {}
    });
    for (name, items, _) in &cases {
        document["paths"][format!("/{name}")] = serde_json::json!({
            "get": {
                "tags": [name],
                "operationId": format!("get_{name}"),
                "responses": {
                    "200": {
                        "description": "OK",
                        "content": {
                            "application/json": {
                                "schema": {"type": "array", "items": items}
                            }
                        }
                    }
                }
            }
        });
    }
    fs::write(&spec, document.to_string()).expect("write OpenAPI spec");

    for promises in [false, true] {
        let out = dir
            .path()
            .join(if promises { "promises" } else { "observables" });
        let mut args = vec![
            "dtolator",
            "--from-openapi",
            spec.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
            "--angular",
            "--zod",
            "--api-url-variable",
            "API_URL",
        ];
        if promises {
            args.push("--promises");
        }
        dtolator::run_cli_with_args(args).expect("generate Angular client");

        for (name, _, primitive) in &cases {
            let client = fs::read_to_string(out.join(format!("{name}-api.ts")))
                .expect("read generated Angular client");
            let expected = format!("map(response => z.array(z.{primitive}()).parse(response))");
            assert!(client.contains(&expected), "{name}: expected {expected}");
        }
    }
}

#[test]
fn test_output_file_writes_single_file() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let out = dir.path().join("models.rs");

    dtolator::run_cli_with_args([
        "dtolator",
        "--from-openapi",
        "input-files/openapi/simple-sample.json",
        "--rust-serde",
        "--output-file",
        out.to_str().unwrap(),
    ])
    .expect("run_cli_with_args should succeed");

    assert!(out.is_file(), "expected single file at {}", out.display());
    let contents = fs::read_to_string(&out).expect("read output file");
    assert!(
        contents.contains("struct"),
        "rust_serde output should contain a struct definition"
    );
    // Should not have created the directory-mode sibling files.
    assert!(!dir.path().join("dto.ts").exists());
}

#[test]
fn test_output_file_creates_parent_dirs() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let out = dir.path().join("nested/sub/models.py");

    dtolator::run_cli_with_args([
        "dtolator",
        "--from-openapi",
        "input-files/openapi/simple-sample.json",
        "--pydantic",
        "--output-file",
        out.to_str().unwrap(),
    ])
    .expect("run_cli_with_args should create parent dirs and succeed");

    assert!(out.is_file(), "expected nested file at {}", out.display());
}

#[test]
fn test_output_file_rejects_angular() {
    use clap::Parser;

    // clap enforces the conflict at parse time, before any file is written.
    let result = dtolator::Cli::try_parse_from([
        "dtolator",
        "--from-openapi",
        "input-files/openapi/simple-sample.json",
        "--angular",
        "--output-file",
        "services.ts",
    ]);

    assert!(
        result.is_err(),
        "--angular and --output-file should conflict at parse time"
    );
}

#[test]
fn test_output_and_output_file_are_mutually_exclusive() {
    use clap::Parser;

    let result = dtolator::Cli::try_parse_from([
        "dtolator",
        "--from-openapi",
        "input-files/openapi/simple-sample.json",
        "--rust-serde",
        "--output",
        "out_dir",
        "--output-file",
        "out.rs",
    ]);

    assert!(
        result.is_err(),
        "--output and --output-file should conflict at parse time"
    );
}

#[test]
fn test_cli_docs_match_golden() {
    use clap::CommandFactory;

    // Render full CLI reference markdown straight from the clap command tree, so
    // docs/cli.md always reflects the real flags. Committed for docs to link to;
    // regenerate with DTOLATOR_TEST_REFRESH=1 cargo test.
    let doc = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/cli.md");
    let actual = clap_markdown::help_markdown_command(&dtolator::Cli::command());

    if std::env::var("DTOLATOR_TEST_REFRESH").is_ok() {
        fs::create_dir_all(doc.parent().unwrap()).expect("create docs dir");
        fs::write(&doc, &actual).expect("write cli.md");
        return;
    }

    let expected = fs::read_to_string(&doc).unwrap_or_else(|_| {
        panic!(
            "{} missing; regenerate with DTOLATOR_TEST_REFRESH=1 cargo test",
            doc.display()
        )
    });

    assert_eq!(
        actual, expected,
        "docs/cli.md drifted from the CLI definition; regenerate with \
         DTOLATOR_TEST_REFRESH=1 cargo test --test integration_tests test_cli_docs_match_golden"
    );
}

#[test]
fn test_delete_old_removes_files_not_kept_by_current_run() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let output_dir = dir.path().join("output");
    fs::create_dir_all(&output_dir).expect("create output dir");
    let stale_file = output_dir.join("notes.txt");
    fs::write(&stale_file, "stale").expect("write stale file");
    let skipped_file = output_dir.join("preserved.txt");
    fs::write(&skipped_file, "keep me").expect("write skipped file");
    let nested_dir = output_dir.join("nested");
    fs::create_dir_all(&nested_dir).expect("create nested dir");
    let nested_file = nested_dir.join("notes.txt");
    fs::write(&nested_file, "leave subdirectories untouched").expect("write nested file");

    let base_options = GenerateOptions {
        input_type: InputType::OpenApi,
        input_path: PathBuf::from("input-files/openapi/simple-sample.json"),
        output_dir: output_dir.clone(),
        generator_type: GeneratorType::RustSerde,
        pydantic_version: PydanticVersion::V1,
        with_zod: false,
        with_promises: false,
        with_react_tanstack_query: false,
        hide_version: true,
        root_name: "Root".to_string(),
        debug: false,
        skip_files: vec!["preserved.txt".to_string()],
        base_url_mode: dtolator::BaseUrlMode::Global,
        api_url_variable: "API_URL".to_string(),
        ignore_operation_id: false,
        delete_old: true,
        ts_enum_style: dtolator::TsEnumStyle::Union,
    };

    generate(base_options.clone()).expect("first generation");
    assert!(output_dir.join("models.rs").is_file());
    assert!(!stale_file.exists(), "unkept files must be deleted");
    assert!(skipped_file.is_file(), "skipped files must be preserved");
    assert!(nested_dir.is_dir(), "subdirectories must not be removed");
    assert!(
        nested_file.is_file(),
        "files inside subdirectories must not be removed"
    );

    generate(GenerateOptions {
        generator_type: GeneratorType::TypeScript,
        ..base_options
    })
    .expect("second generation");

    assert!(!output_dir.join("models.rs").exists());
    assert!(output_dir.join("dto.ts").is_file());
    assert!(skipped_file.is_file(), "skipped files must be preserved");
    assert!(nested_file.is_file(), "nested files must be untouched");
}
