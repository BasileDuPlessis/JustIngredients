# contracts/

What the server and the mobile apps agree on.

`openapi.yaml` is the contract of the `/v1` REST API (M3). The server writes it with `utoipa`
from its handlers and the engine's values (`server/src/doors/api.rs`), and serves it at
`/v1/openapi.json`. The test `the_committed_contract_is_the_one_the_server_makes`
(`server/tests/api_tests.rs`) fails in CI when this file is not the document the server makes.
After a change of the API, rewrite it and commit it:

```sh
cd server && UPDATE_CONTRACT=1 cargo test --test api_tests the_committed_contract
```

The mobile core's contract test reads it (`specs/tasks/mobile-app.md` §3.2, ADR 2).
