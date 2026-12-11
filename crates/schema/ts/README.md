# `@quent/schema`

Use `openSchema(value)` to inspect a parsed schema object or
`openSchemaFromYaml(source)` for YAML text. Both return a
`Promise<SchemaInspector>` backed by the [Rust bindings](../wasm/).

## Browser example

From the repository root, build the bindings and open the example with:

```sh
pixi run --frozen pnpm --dir ui --filter @quent/schema example:browser
```
