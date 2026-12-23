# web/src/settings

What the teacher's "Settings" section shares, and its page "Content" (step
2.2a, `/teacher/settings/content`). The pages are
`src/pages/AiSettingsPage.tsx` (whose parts are in `src/ai/`) and
`src/pages/ContentSettingsPage.tsx`; the rules of the screen are in
`docs/DESIGN.md`, "Settings".

| Item                | File                    | What it does                                                                                                                                                                                                                                           |
| ------------------- | ----------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `SettingsTabs`      | `SettingsTabs.tsx`      | The section's pages as tabs under its `h1` ("AI", "Content"), the open one with `aria-current="page"`, as an exam's tabs.                                                                                                                              |
| `ContentFolderForm` | `ContentFolderForm.tsx` | The content folder the bank imports exams from (`/api/exams/content-folder`): a labelled field with the folder, "Save", "Use the default" when another folder is set, and a polite live sentence on what the saved folder holds ("It holds 3 exams."). |

Covered by `web/e2e/content-folder.spec.ts` and by the "content settings"
row of `web/e2e/pages.spec.ts`.
