# Simulator browser demo

This crate runs the simulator analyzer inside a browser Web Worker. The UI uses
the same typed `@quent/client` operations as a normal deployment. The normal
client implements them with HTTP; the demo dispatches them directly to this
WASM API facade without constructing URLs, HTTP requests, or `Response` objects.

`pnpm demo:data` runs the full simulator and writes a `.quent-browser` bundle
under the ignored `ui/public/traces/` directory. Both `demo:dev` and
`demo:build` run this step automatically. The README GIF workflow instead uses
`pnpm demo:gif:data` to generate a deterministic showcase bundle.

## Run locally

Enter the Pixi environment and start the demo:

```sh
pixi shell
cd ui
pnpm install --frozen-lockfile
pnpm demo:dev
```

Open <http://localhost:5173/>. No simulator or analyzer server process is
needed. To produce the static artifact instead, run `pnpm demo:build` and serve
`ui/dist/`.
