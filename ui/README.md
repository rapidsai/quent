# Quent UI

A front end for query profiling instrumentation

![Quent overview demo](./docs/screenshots/demo.gif)

## Tech Stack

- **React** - UI library
- **TypeScript** - Type safety
- **Vite** - Build tool and dev server
- **TanStack Router** - Type-safe routing
- **TanStack Query** - Data fetching and state management
- **ECharts** - Data visualization
- **echarts-for-react** - React wrapper for ECharts
- **Tailwind CSS** - Utility-first CSS framework
- **shadcn/ui** - Beautiful, accessible component library
- **Radix UI** - Unstyled, accessible component primitives
- **Lucide React** - Beautiful icon library

## Getting Started

### Prerequisites

Install [Pixi](https://pixi.sh), then enter the repository environment:

```bash
pixi shell
```

Pixi provides the required Rust, Node.js, and pnpm versions. Run UI
development and build commands from this environment.

### Installation

1. Clone the repository (or navigate to the project directory)

2. Install the UI dependencies:

```bash
cd ui
pnpm install
```

3. (Optional) Configure environment variables:

Create a `.env` file in the root directory and add your API endpoint:

```bash
VITE_API_BASE_URL=http://localhost:3000/api
```

### Development

Start the development server:

```bash
pnpm dev
```

This generates the TypeScript bindings before starting Vite. Run
`pnpm bindings` after changing Rust types while the dev server remains open.

The app will be available at `http://localhost:5173`

The `pnpm start` script is also available as an alias for the Vite development
server, which is what the end-to-end test runner uses.

If saves stop appearing in the browser, restart the dev server and reload its
printed URL. If file watching still misses saves, restart with polling from the
repository root:

```bash
CHOKIDAR_USEPOLLING=1 pixi run pnpm --dir ui dev
```

`pnpm dev` and `pnpm start` launch only the frontend. To run the analyzer API,
simulator, and MCP endpoint alongside Vite, follow the
[query-engine development stack](../DEVELOPMENT.md#run-the-query-engine-development-stack)
instructions.

### Build

Build the production version:

```bash
pnpm build
```

### Preview

Preview the production build:

```bash
pnpm preview
```

### Static WASM analyzer

The simulator demonstrates the serverless browser transport used by
model-specific analyzers:

```bash
pnpm demo:build
pnpm test:e2e:simulator
```

The static entry point uses hash routing and accepts alternate `module` and
`data` query parameters. The module must be hosted on the UI origin and export
the standardized `BrowserServer` class; the bundle may be fetched cross-origin
when its host permits CORS. `@quent/client` owns the generic worker, protocol,
and `ApiClient` adapter, so model integrations do not need custom TypeScript
workers.

### End-to-End Tests

Install Playwright browser binaries if they are not already present:

```bash
pnpm playwright:install
```

Run the Playwright smoke tests:

```bash
pnpm test:e2e
```

Playwright starts the Vite dev server on `http://127.0.0.1:5173` automatically
unless `PLAYWRIGHT_BASE_URL` is set. The E2E global setup also starts
`quent-simulator-server` on `http://127.0.0.1:18080`, runs the deterministic
`quent-simulator-fixed` emitter into its collector on `127.0.0.1:17836`, and
stores generated event data in `ui/.e2e-data/`.

In CI only, Playwright writes an HTML report and screenshots failures; the
GitHub UI workflow uploads those files when the E2E job fails.

### Deep Links

The query timeline, operators, and entities tabs support versioned shareable
view snapshots through the **Copy Link** action. See
[Deep links](./docs/deep-links.md) for the stored state, compatibility policy,
and command-line creation and decoding examples.

## API Integration

The application includes stub API functions in `src/services/api.ts`. These
currently return mock data with simulated delays.

To integrate with a real backend:

1. Update the `VITE_API_BASE_URL` environment variable
2. Replace the mock implementations in `src/services/api.ts` with actual API
   calls
3. Adjust the data types and interfaces as needed

## Customization

### Styling

The application uses Tailwind CSS and shadcn/ui for styling. You can customize
the theme by editing the CSS variables in `src/index.css`:

```css
:root {
  --background: 0 0% 100%;
  --foreground: 222.2 84% 4.9%;
  --primary: 222.2 47.4% 11.2%;
  --secondary: 210 40% 96.1%;
  /* ... more variables */
}
```

You can also customize Tailwind's configuration in `tailwind.config.js` to
extend the default theme with custom colors, fonts, spacing, etc.

### Adding shadcn/ui Components

To add more shadcn/ui components to your project:

```bash
pnpm dlx shadcn@latest add [component-name]
```

For example:

```bash
pnpm dlx shadcn@latest add button
pnpm dlx shadcn@latest add dialog
pnpm dlx shadcn@latest add dropdown-menu
```

### Adding New Routes

1. Create a new file in `src/routes/` (e.g., `analytics.tsx`)
2. Define the route using `createFileRoute`
3. TanStack Router will automatically pick up the new route

## Available Scripts

- `pnpm dev` - Start development server
- `pnpm start` - Start development server
- `pnpm bindings` - Generate TypeScript bindings from Rust types
- `pnpm build` - Build the `@quent` packages and application for production
- `pnpm preview` - Preview production build
- `pnpm lint` - Run Oxlint
- `pnpm lint:fix` - Fix Oxlint errors
- `pnpm format` - Format code with Oxfmt
- `pnpm deep-link` - Create or decode versioned shareable links
- `pnpm test:e2e` - Run Playwright end-to-end tests

## Development Tools

The application can render TanStack devtools for debugging:

- **TanStack Router Devtools** - Visual router debugging
- **TanStack Query Devtools** - Query state inspection

Both are off by default and gated behind the `VITE_DEBUG` env var, so they
won't appear in normal `pnpm dev` sessions or in production builds.

To enable them, start the dev server with `VITE_DEBUG=1`:

```bash
VITE_DEBUG=1 pnpm dev
```

To leave them on for every dev session on your machine, create a
`ui/.env.development.local` file (already gitignored via `*.local`):

```bash
VITE_DEBUG=1
```

Then a plain `pnpm dev` will pick it up. Restart the dev server after changing
env vars; Vite does not hot-reload `import.meta.env` changes.
