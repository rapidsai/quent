# `@quent/schema`

Use `openSchema(value)` to inspect a parsed schema object or
`openSchemaFromYaml(source)` for YAML text. Both return a
`Promise<SchemaInspector>` backed by the [Rust bindings](../wasm/).
