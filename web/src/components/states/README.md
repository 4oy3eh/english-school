# components/states

What a page shows instead of its content: while its data is on the way,
when a list has nothing yet, and when a request fails. Every page uses
these, so the same situation looks and reads the same everywhere
(`docs/DESIGN.md`, "Page states").

| Item            | Where            | What it does                                                                                                                                    |
| --------------- | ---------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| `Loading`       | `Loading.tsx`    | A turning icon (still with reduced motion) and "Loading…", in an `<output>` so screen readers announce it. Also the router's pending component. |
| `EmptyState`    | `EmptyState.tsx` | An icon, a short title and what to do next; on shadcn's `empty`.                                                                                |
| `Problem`       | `Problem.tsx`    | A failure notice: a red icon and border, the words in the text colour.                                                                          |
| `Unreachable`   | `Problem.tsx`    | The notice for a request that did not reach the server.                                                                                         |
| `ServerProblem` | `Problem.tsx`    | For a status that is not a success: the login page on `401`, a notice naming who the page is for on `403`, a failure otherwise.                 |
| `RouteFailure`  | `Problem.tsx`    | The router's error component: `Unreachable` when `fetch` rejected, a failure notice otherwise.                                                  |
