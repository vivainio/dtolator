# Testing

dtolator is tested against its own output. Each test case runs the generator on an input file and compares every generated file with a committed golden copy under `output-samples/`.

```sh
cargo test                          # all tests
python run-tests.py                 # the integration suite
python run-tests.py --refresh       # rewrite the golden files after an intentional change
python run-tests.py --typecheck     # tsc over the generated TypeScript
```

The same refresh works without Python:

```sh
DTOLATOR_TEST_REFRESH=1 cargo test
```

A refresh rewrites the goldens in place, so read `git diff output-samples` before committing: it is the review of what the generators changed.

## Adding a case

Add a `TestCase` to `tests/integration_tests.rs`:

```rust
TestCase {
    name: "Fetch Simple Sample with Zod".to_string(),
    input_file: "input-files/openapi/simple-sample.json".to_string(),
    command_args: vec!["--fetch".to_string(), "--zod".to_string()],
    expected_dir: "output-samples/fetch/simple-sample".to_string(),
},
```

Then run a refresh to create the golden directory, and read what it produced.

## Type checks

The TypeScript goldens are compiled, not just compared. Install once, then check:

```sh
npm install
npm run typecheck
```

`tsc` covers every `.ts` file under `output-samples/`, including the Angular services, the fetch clients and the React Query hooks, so a generator change that emits code which does not compile fails here.

## The CLI reference is a golden file too

`docs/cli.md` is generated from the CLI definition, and a test fails when it drifts. After changing a flag, run a refresh and commit the new `cli.md`.

## Lints

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
```
