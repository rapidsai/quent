# Persisted schema format

A serialized Quent schema is a UTF-8 JSON document conforming to [RFC
8259](https://www.rfc-editor.org/rfc/rfc8259).

The top-level object requires one `version` member and one `schema` member.

- `version` identifies the Quent release that wrote the document.
- `schema` contains the model's name, entities, records, and annotations.

The `schema` member currently uses the JSON representation that `serde_json`
produces for the Rust type `quent_schema::Schema`. An incompatible change to
this representation is a breaking change for Quent and requires a project
version bump under the
[versioning policy](https://github.com/rapidsai/quent/blob/main/CONTRIBUTING.md#versioning).
