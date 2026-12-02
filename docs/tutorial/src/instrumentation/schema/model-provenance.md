# Model provenance

When you record events with a filesystem exporter, look for `model.qmi` in
the recording's context directory. Other exporters may provide provenance
differently or omit it.

`model.qmi` is a JSON document that tells you what produced the recording.
It has two top-level keys.

- `quent` identifies the Quent build that produced the recording so tools can
  use the same framework revision to read it.
- `model` describes the model used for the recording. It has the following keys.
  - `name` identifies the model whose events were recorded.
  - `package` names the Cargo package where the model is defined so you can
    find it in the source repository.
  - `source` identifies the build of that package so you can trace the
    recording back to the model's source code.
  - `analyzer_package`, when present, names the Cargo package that
    [`quent-open`](https://github.com/rapidsai/quent/tree/main/crates/open)
    builds from the model's source revision to view the recording.
  - `schema` contains the complete model definition in the
    [serialized schema format](serialized-schema.md).

Both `quent` and `model.source` record the following build information.
Only `version` is required.

- `version` identifies the Cargo package version.
- `remote` and `commit` identify the Git repository and exact revision to check out.
- `branch` names the branch used for the build.
- `dirty` indicates whether the checkout contained uncommitted changes, which
  can affect whether the commit alone reproduces the build.
- `built_at` gives the commit timestamp so you can date the recorded revision.
