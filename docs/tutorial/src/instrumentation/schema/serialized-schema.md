# Serialized schema

Since Quent 0.2.0, each filesystem context includes the complete model definition
in serialized form in the `model.schema` field of its
[`model.qmi` file](model-provenance.md).

## Format

{{#include ../../../../../crates/schema/src/serialization/FORMAT.md:3:}}

## Example

The following document shows the serialized schema for the `Demo` model.

```json
{{#include ../../../../../crates/schema/src/serialization/schema.json}}
```
