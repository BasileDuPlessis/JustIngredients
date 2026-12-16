# contracts/

What the server and the mobile apps agree on. `openapi.yaml`, the contract of the `/v1` REST
API, comes with M3: written by the server (`utoipa`), checked in CI against the committed file,
and read by the mobile core's contract test (`specs/tasks/mobile-app.md` §3.2, ADR 2).
