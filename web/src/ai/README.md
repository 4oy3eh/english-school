# ai

The teacher's page Settings › AI (step 4.1b, `/teacher/settings/ai`): which
AI providers do the app's AI tasks, in which order, and whether each is
ready, and the language of the feedback by skill (step 4.2b). The page itself is `src/pages/AiSettingsPage.tsx`; the server's
side is `crates/server/src/ai/` (`settings.rs`). The rules of the screen
are in `docs/DESIGN.md`, "Settings".

| Item                             | File                         | What it does                                                                                                                                                                                                                                                                                                                   |
| -------------------------------- | ---------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `ProviderList`                   | `ProviderList.tsx`           | The providers in order, each with its state in words, its switch and "Move up" and "Move down"; the note when no provider is on and ready. A change shows at once and is sent as the whole order (`PUT /api/ai/providers`); the changes run one after the other (a mutation scope), and the list is read again after the last. |
| `PROVIDER_TITLES`, `API_SETUP`   | `providers.ts`               | Each provider's name on screen, and an API's environment variables (its key and its model).                                                                                                                                                                                                                                    |
| `moved`, `settingsOf`, `agoText` | `providers.ts`               | A provider moved to another place, the list as the server takes it, and "3 minutes ago" in the interface language.                                                                                                                                                                                                             |
| `FeedbackLanguagePicker`         | `FeedbackLanguagePicker.tsx` | The language the AI writes the feedback by skill in, for the school: a select of the three languages by their own names; it saves at once (`PUT /api/ai/feedback-language`) and says so in a polite live region.                                                                                                               |
