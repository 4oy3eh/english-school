# components/ui

shadcn/ui components on Base UI (style `base-nova`, `components.json`),
copied in by the shadcn CLI. Pages build their screens from these and the
tokens in `src/index.css` (`docs/DESIGN.md`).

Add one with `pnpm dlx shadcn@4.24.1 add <name>` in `web/`, then
`mise run fix`. The files stay as the CLI writes them (only formatted by
oxfmt), so a newer version can be added over them; a change in look goes
to the tokens in `src/index.css`, not here.

Two changes of ours, kept when a newer version is added:

- `AlertDialogCancel` in `alert-dialog.tsx` and both close buttons in
  `dialog.tsx` take the button's classes (`buttonVariants`) instead of
  `render={<Button />}`, so oxlint's `jsx-a11y` sees their words rather
  than an empty button.
- The `default` button in `button.tsx` darkens on hover (15 % of the
  foreground mixed in, as `secondary` does) instead of the CLI's
  `bg-primary/80`, which lightens the teal to 3.7:1 under white text
  (4.5:1 needed; Impeccable's detector found it on a hovered button).

| Component    | File                | Main exports                                                                                                                                                                                                                                         |
| ------------ | ------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| AlertDialog  | `alert-dialog.tsx`  | `AlertDialog`, `AlertDialogTrigger`, `AlertDialogContent`, `AlertDialogHeader`, `AlertDialogTitle`, `AlertDialogDescription`, `AlertDialogFooter`, `AlertDialogCancel`, `AlertDialogAction`: the in-app question before a step that cannot be undone |
| Alert        | `alert.tsx`         | `Alert` (variant `default` or `destructive`), `AlertTitle`, `AlertDescription`, `AlertAction`                                                                                                                                                        |
| Badge        | `badge.tsx`         | `Badge`, `badgeVariants` (the badge's classes for another element)                                                                                                                                                                                   |
| Button       | `button.tsx`        | `Button` (variants `default`, `outline`, `secondary`, `ghost`, `destructive`, `link`; sizes), `buttonVariants`                                                                                                                                       |
| DropdownMenu | `dropdown-menu.tsx` | `DropdownMenu`, `DropdownMenuTrigger`, `DropdownMenuContent`, `DropdownMenuGroup`, `DropdownMenuLabel` (inside a group), `DropdownMenuItem`, `DropdownMenuSeparator`, and checkbox, radio and sub-menu parts                                         |
| Dialog       | `dialog.tsx`        | `Dialog`, `DialogContent` (`showCloseButton`), `DialogTitle`, `DialogDescription`, `DialogHeader`, `DialogFooter`, `DialogClose`: a window over the page (the drawing window)                                                                        |
| Empty        | `empty.tsx`         | `Empty`, `EmptyHeader`, `EmptyMedia`, `EmptyTitle`, `EmptyDescription`, `EmptyContent` (used through `EmptyState`)                                                                                                                                   |
| Checkbox     | `checkbox.tsx`      | `Checkbox` (Base UI: a `span` with `role="checkbox"`; wrap it in a `Label`)                                                                                                                                                                          |
| Card         | `card.tsx`          | `Card`, `CardHeader`, `CardTitle`, `CardDescription`, `CardAction`, `CardContent`, `CardFooter`                                                                                                                                                      |
| Input        | `input.tsx`         | `Input`                                                                                                                                                                                                                                              |
| Label        | `label.tsx`         | `Label`                                                                                                                                                                                                                                              |
| Popover      | `popover.tsx`       | `Popover`, `PopoverTrigger`, `PopoverContent`, `PopoverTitle`, `PopoverHeader`, `PopoverDescription`: a small window beside its button (a gap's chooser in a test's text)                                                                            |
| Progress     | `progress.tsx`      | `Progress` (Base UI: a bar under its children; `value` of `max`), `ProgressLabel`, `ProgressValue`, `ProgressTrack`, `ProgressIndicator`                                                                                                             |
| Slider       | `slider.tsx`        | `Slider` (Base UI; `value` is an array, one thumb per value; label it with `aria-labelledby`)                                                                                                                                                        |
| Switch       | `switch.tsx`        | `Switch` (Base UI: a `button` with `role="switch"`; wrap it in a `Label`)                                                                                                                                                                            |
| RadioGroup   | `radio-group.tsx`   | `RadioGroup`, `RadioGroupItem` (`disabled` on the group: a native `fieldset` does not disable them)                                                                                                                                                  |
| Select       | `select.tsx`        | `Select`, `SelectTrigger`, `SelectValue`, `SelectContent`, `SelectItem`, `SelectGroup`, `SelectLabel`, `SelectSeparator`                                                                                                                             |
| Table        | `table.tsx`         | `Table` (scrolls sideways inside its own box), `TableHeader`, `TableBody`, `TableRow`, `TableHead`, `TableCell`, `TableCaption`                                                                                                                      |
| Textarea     | `textarea.tsx`      | `Textarea` (grows with its text: `field-sizing: content`, a progressive enhancement, `docs/DESIGN.md` "Browsers")                                                                                                                                    |

knip counts every file here as an entry (`knip.jsonc`): a component no page
uses yet is not dead code. oxlint allows `buttonVariants` and
`badgeVariants` next to the components (`.oxlintrc.json`).
