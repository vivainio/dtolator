# Other languages

The same schema can be turned into models for other languages. All of these accept any input: OpenAPI, a JSON sample or a JSON Schema. The examples below come from the `petstore.json` used throughout this book.

## Python: Pydantic

```sh
dtolator --from-openapi petstore.json --pydantic --pydantic-version 2 -o ./models
```

`--pydantic-version` takes `1` (the default) or `2`, and implies `--pydantic`. Validation rules become `Field` arguments.

```python
from enum import Enum

from pydantic import BaseModel, Field

class NewPet(BaseModel):
    name: str = Field(min_length=1)
    tag: str | None = None

class PetStatus(str, Enum):
    AVAILABLE = "available"
    ADOPTED = "adopted"


class Pet(BaseModel):
    id: int
    name: str = Field(min_length=1)
    tag: str | None = None
    status: PetStatus
```

With `-o` the files are `models.py` and an empty `__init__.py`.

## Python: TypedDict

`--python-dict` emits `TypedDict` classes, for code that works with plain dictionaries such as parsed JSON. Optional keys are split into a required base class and a `total=False` subclass.

```sh
dtolator --from-openapi petstore.json --python-dict -o ./models
```

```python
class PetRequired(TypedDict):
    id: int
    name: str
    status: PetStatus


class Pet(PetRequired, total=False):
    tag: str
```

The file is `typed_dicts.py`.

## Rust: Serde

`--rust-serde` emits structs and enums with `Serialize` and `Deserialize`. Optional properties become `Option<T>`.

```sh
dtolator --from-openapi petstore.json --rust-serde -o ./src
```

```rust
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Pet {
    pub id: i64,
    pub name: String,
    pub tag: Option<String>,
    pub status: PetStatus,
}
```

The file is `models.rs`.

## C#

`--dotnet` emits records for `System.Text.Json`, with `[JsonPropertyName]` attributes so the wire names stay exact. Required properties use the `required` keyword and optional ones are nullable.

```sh
dtolator --from-openapi petstore.json --dotnet -o ./Models
```

```csharp
public record Pet
{
    [JsonPropertyName("id")]
    public required int Id { get; set; }
    [JsonPropertyName("name")]
    public required string Name { get; set; }
    [JsonPropertyName("tag")]
    public string? Tag { get; set; }
    [JsonPropertyName("status")]
    public required PetStatus Status { get; set; }
}
```

The file is `Models.cs`.

## JSON Schema

`--json-schema` emits a JSON Schema document with every type under `$defs`. It is useful for turning a JSON sample into a schema that other tools can read.

```sh
dtolator --from-json pet.json --json-schema --root Pet > pet.schema.json
```

The file is `schema.json`.

## Markdown documentation

`--markdown` writes API documentation: one collapsible section per endpoint with a parameter table, the responses and the types involved. `--markdown-minimal` writes only endpoints and types, with no tables or prose. It is compact enough to paste into a prompt or a review.

```sh
dtolator --from-openapi petstore.json --markdown-minimal
```

```
# Pet API

## Pets

`GET` /pets (status?: PetStatus, limit?: integer) → `Pet[]`
...
`POST` /pets `NewPet` → `Pet`

`GET` /pets/{petId} → `Pet`

`DELETE` /pets/{petId}
```

Both write `api.md` with `-o`. `dtolator peek` prints the minimal form for a spec.
