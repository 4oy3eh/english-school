# network

The classroom network switch in a teacher's shell (step 3.1c): whether
students on the same Wi-Fi or network reach the app, the addresses to show
them and a QR code of each. The server's side is in
`crates/server/src/network/`.

| Component       | File                | What it does                                                                                                                                                                                                                                                                                       |
| --------------- | ------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `NetworkButton` | `NetworkButton.tsx` | At the foot of a teacher's sidebar (in the header on a phone, only its icon): "Network: open" or "Network: closed" with an icon; opens the dialog.                                                                                                                                                 |
| `NetworkPanel`  | `NetworkPanel.tsx`  | The dialog's content: the switch (off and explained when the server's settings keep the app open), a refusal inside the dialog, then each open address with its adapter, its login page address and its QR code, and what to do when phones do not open it (the same Wi-Fi, the Windows firewall). |
