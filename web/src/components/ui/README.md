# components/ui

shadcn/ui components on Base UI (style `base-nova`, `components.json`),
copied in by the shadcn CLI. Pages build their screens from these and the
tokens in `src/index.css` (`docs/DESIGN.md`).

Add one with `pnpm dlx shadcn@latest add <name>` in `web/`, then
`mise run fix`. The files stay as the CLI writes them (only formatted by
oxfmt), so a newer version can be added over them; a change in look goes
to the tokens in `src/index.css`, not here.

| Component | File         | Main exports                                                                                                             |
| --------- | ------------ | ------------------------------------------------------------------------------------------------------------------------ |
| Alert     | `alert.tsx`  | `Alert` (variant `default` or `destructive`), `AlertTitle`, `AlertDescription`, `AlertAction`                            |
| Badge     | `badge.tsx`  | `Badge`, `badgeVariants` (the badge's classes for another element)                                                       |
| Button    | `button.tsx` | `Button` (variants `default`, `outline`, `secondary`, `ghost`, `destructive`, `link`; sizes), `buttonVariants`           |
| Card      | `card.tsx`   | `Card`, `CardHeader`, `CardTitle`, `CardDescription`, `CardAction`, `CardContent`, `CardFooter`                          |
| Input     | `input.tsx`  | `Input`                                                                                                                  |
| Label     | `label.tsx`  | `Label`                                                                                                                  |
| Select    | `select.tsx` | `Select`, `SelectTrigger`, `SelectValue`, `SelectContent`, `SelectItem`, `SelectGroup`, `SelectLabel`, `SelectSeparator` |

knip counts every file here as an entry (`knip.jsonc`): a component no page
uses yet is not dead code. oxlint allows `buttonVariants` and
`badgeVariants` next to the components (`.oxlintrc.json`).
