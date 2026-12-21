# network

The classroom network (step 3.1c): students on the same Wi-Fi or network as
the teacher's PC reach the app at one of its addresses. The server listens
on its own address (`127.0.0.1:8080` unless `SERVER_ADDR` says otherwise);
a teacher opens the app to the network without a restart, and it starts
closed on every run.

| Item | Where | What it does |
|---|---|---|
| `Network` | `mod.rs` | The switch, in `AppState`: `open` binds every IPv4 address of the PC on the server's port and serves the router there, `close` stops those listeners (connections already open, such as a live lesson, end on their own), `status` tells which addresses are open. |
| `Interface`, `pc_interfaces` | `mod.rs` | An address with its adapter's name; the PC's IPv4 addresses without loopback and link-local (`169.254.x.x`) ones, from `if-addrs`. |
| `Status`, `OpenError` | `mod.rs` | Open or closed, fixed by `SERVER_ADDR` or not, the port and the addresses; why nothing could be opened. |
| `routes()` | `routes.rs` | The routes below with their OpenAPI operations. |

Routes, for teachers only (`401` without a session, `403` for a student):

| Route | Answer |
|---|---|
| `GET /api/network` | `{"open", "fixed", "addresses": [{"interface", "ip", "url"}]}`; `url` is the login page at the address; no addresses while closed |
| `PUT /api/network` | `{"open"}`; the new state, or `409` when no address of the PC could be listened on (no network, or every bind failed; logged) |
| `GET /api/network/qr?ip=…` | The QR code of the login page at an open address, SVG, black on white; `404` for any other address |

- Each address is bound on its own, not `0.0.0.0`: Linux refuses
  `0.0.0.0` on a port that `127.0.0.1` already holds, while Windows lets
  both bind (`docs/DECISIONS.md`, "Classroom network").
- A server whose `SERVER_ADDR` is not loopback is `fixed`: it is on the
  network by its configuration and the switch changes nothing.
- An address that appears later (the PC joins another Wi-Fi) is listened
  on after the switch is closed and opened again.
- The tests (`tests/network.rs`) list `127.0.0.2` as the PC's address, so a
  real listener opens without a firewall asking.
