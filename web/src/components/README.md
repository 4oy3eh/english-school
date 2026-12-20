# components

Components of ours shared by several pages. The shadcn/ui components copied
in by its CLI live in `ui/` (see `ui/README.md`); the loading, empty and
failure states of a page live in `states/` (see `states/README.md`).

| Item        | Where           | What it does                                                                                                      |
| ----------- | --------------- | ----------------------------------------------------------------------------------------------------------------- |
| `TextField` | `TextField.tsx` | A text input with its visible label above it; `className` styles the wrapper, every other prop goes to the input. |
