# components

Components of ours shared by several pages. The shadcn/ui components copied
in by its CLI live in `ui/` (see `ui/README.md`); the loading, empty and
failure states of a page live in `states/` (see `states/README.md`).

| Item            | Where               | What it does                                                                                                                            |
| --------------- | ------------------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| `TextField`     | `TextField.tsx`     | A text input with its visible label above it; `className` styles the wrapper, every other prop goes to the input.                       |
| `ConfirmDialog` | `ConfirmDialog.tsx` | The question before a step that cannot be undone (docs/DESIGN.md, "Dialogs"): the outcomes as the buttons, the server's refusal inside. |
| `PickButton`    | `PickButton.tsx`    | A button that opens the browser's hidden file control (its words follow the browser's language).                                        |
| `SelectField`   | `SelectField.tsx`   | A select of value → words with its visible label above it.                                                                              |
