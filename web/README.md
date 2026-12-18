# web

The web app (React, TypeScript, Vite).

| Item  | Where          | What it does                               |
| ----- | -------------- | ------------------------------------------ |
| `App` | `src/App.tsx`  | Root component.                            |
| entry | `src/main.tsx` | Mounts `App` into `#root` of `index.html`. |

Scripts (`pnpm run <name>`; the gate calls them through `mise run web-*`):

| Script              | What it does                                          |
| ------------------- | ----------------------------------------------------- |
| `dev`               | Dev server on <http://localhost:5173>                 |
| `build`             | Type check and production build into `dist/`          |
| `lint` / `lint:fix` | oxlint, warnings fail / safe fixes                    |
| `fmt` / `fmt:check` | oxfmt format / check                                  |
| `typecheck`         | `tsc -b` with `strict` and `noUncheckedIndexedAccess` |
| `knip`              | Unused files, exports and dependencies                |
