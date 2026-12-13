/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** Base URL of the genaryx-web backend, set only in the web build (e.g.
   * `/api`). Undefined in a bare `vite preview` or the mock build (neither
   * has a backend to reach). Read in `lib/transport.ts`. */
  readonly VITE_GENARYX_API?: string;
  /** Optional demo scenario for the mock build. `meridian-bank` selects the
   * bank story in `src/demo/meridianBank.ts` (`pnpm dev:mock:bank`); unset is
   * the default preview. */
  readonly VITE_GENARYX_SCENARIO?: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}
