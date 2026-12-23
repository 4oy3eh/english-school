# shell

The frames every page sits in, and the guards that decide who may open a
route. The routes themselves are in `src/router.tsx`; the map of every
section, built and planned, is in `docs/DESIGN.md` ("Navigation").

| Item          | Where             | What it does                                                                                                                                                                                                                                                            |
| ------------- | ----------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Root`        | `frames.tsx`      | Under every route: sets the theme for the user's role (`useRoleTheme`).                                                                                                                                                                                                 |
| `BareLayout`  | `frames.tsx`      | Pages for anyone (`/login`): the app's name, the language picker, the page.                                                                                                                                                                                             |
| `NotFound`    | `frames.tsx`      | An address that leads nowhere: a heading and a link to the start page, in the bare frame.                                                                                                                                                                               |
| `FocusLayout` | `frames.tsx`      | A live lesson: no sections, so the room has the whole screen; "Leave the lesson" and the language picker on top.                                                                                                                                                        |
| `PrintLayout` | `frames.tsx`      | A page to print (the report): no header, a column the width of A4 on screen, the page alone on paper (`@page` in `index.css`).                                                                                                                                          |
| `AppShell`    | `AppShell.tsx`    | Pages of a logged-in user: the role's sections as a sidebar from the `md` width up (with the language and the account at its foot), as a bottom bar on a phone (with both in a header on top). Never collapses.                                                         |
| `AccountMenu` | `AccountMenu.tsx` | The user's name as a button (only its icon on a phone); a menu with the name, the role, on a phone the sections kept out of the bottom bar ("Settings"), and "Log out".                                                                                                 |
| `sectionsOf`  | `sections.tsx`    | The sections a role sees, in order, each a path, a translated name (the same words as the page's `h1`) and an icon; only sections that have a screen. `inAccountMenuOnPhone` keeps a section out of the bottom bar (five at most). `isInSection` marks the current one. |
| `requireMe`   | `auth.ts`         | For `beforeLoad`: the logged-in user (cached 30 s, refreshed after login), a redirect to `/login` without a session, an error on a server failure.                                                                                                                      |
| `homeOf`      | `auth.ts`         | A role's first section: where `/` leads, and where a page of the other role sends the user.                                                                                                                                                                             |

The sidebar is our own, not shadcn's `sidebar`: that one turns into a sheet
with English-only screen-reader labels on a phone, keeps its state in a
cookie and takes Ctrl+B, none of which the app needs.
