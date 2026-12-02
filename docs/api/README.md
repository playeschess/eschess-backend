# eSchess API: guide for the web app

`openapi.yaml` in this folder lists every player-facing endpoint with its request and response. This page covers what
that file cannot: how the pieces fit together, the live WebSocket, and what is not built yet.

Everything here is **testnet only**: all money is testnet money until the legal review and the contract audit are done.

## Run it locally

```
cp .env.example .env     # then set what you need, see below
make dev                 # Postgres in Docker
make migrate
make run                 # the API on http://localhost:8080 (check: curl localhost:8080/health)
make worker              # the money jobs; needed for wallets, deposits, withdrawals and staked games
```

Settings you will want in `.env` (all in `.env.example`, with comments):

- `CORS_ALLOWED_ORIGINS=http://localhost:3000`: without it a browser cannot call the API from another origin. Exact origins, no wildcard.
- `DEV_PRINT_EMAIL_TOKENS=true`: prints the confirmation and reset tokens in the server log, so you need no mail server.
- `LICHESS_REDIRECT_URI=http://localhost:3000/lichess`: turns on Lichess linking. The page at that address calls `link/finish`.
- Stellar and stakes settings (`STELLAR_*`, `STAKES_USDC`, `WALLET_MASTER_KEY_FILE`): without them the API runs, but there are no deposits, withdrawals or staked games.

`make try` starts everything and tries every endpoint end to end, which is a good way to see real responses.

## What the server offers

`GET /v1/config` (no sign-in needed) says which parts are switched on: `deposits`, `lichess`, `fiat.available`, the withdrawal limits, and `stakes` (the exact amounts a player may stake, and the `venue`). Read it when the app starts and draw the screens from it: hide the Stake button when `stakes` is null, offer only the `offered` amounts, and ask for a Lichess link first when `stakes.venue` is `lichess`.

## Signing in

1. `POST /v1/auth/signup` or `/v1/auth/login` returns `access_token`, `refresh_token` and `expires_in` (seconds, 900 by default).
2. Send `Authorization: Bearer <access_token>` on every other call.
3. Before the access token ends, `POST /v1/auth/refresh` with the refresh token. **A refresh token works once**: store the new one every time. Presenting a spent one ends the whole session, so never refresh from two tabs at once without coordinating them.
4. Any `401` on a call that had a token means sign in again.

Signup works at once, but anything involving money needs a confirmed email (`email_not_verified`, 403). The player confirms with the emailed token through `POST /v1/auth/email/verify`; the web app needs a page for that link.

A **closed account** (a fair-play penalty) can still reach `/v1/me`, `/v1/me/sanctions`, `/v1/wallet/*` and `/v1/auth/*`. Everything else answers `account_closed` (403). Show the player their balance and how to withdraw and appeal.

## Errors

Always `{"error": {"code": "...", "message": "..."}}`. `code` is stable; switch on it. The status codes you will meet are 400 (bad input), 401, 403, 404, 409 (a conflict such as `not_your_turn`), 422 (understood but refused, such as `illegal_move` or `insufficient_funds`), 429, 503 and 502 (a partner is down; try again).

A game, withdrawal or session that belongs to someone else looks exactly like one that does not exist (`not_found`).

## Money

- USDC has **seven decimals**. 1 USDC is `10000000` minor units.
- Balances (`/v1/me`) are `amount_minor`, a **string**. Never put it in a JavaScript number without care: use a big-integer type or format it from the string.
- A withdrawal carries both `amount` (decimal text) and `amount_minor`.
- A game's `stake.minor` is a JSON number (stakes are small).
- A request that names an amount sends **decimal text** (`"5"`, `"12.5"`).

## The flows

**Add USDC.** `GET /v1/wallet/deposit-info`. The first call sets up the player's own account on the network, which takes a few seconds. While `own_wallet.status` is `setting_up`, show a spinner and call again every few seconds. When it is `ready`, show `own_wallet.address` (and a QR code) and the line saying to send USDC from the named issuer. The deposit appears in `GET /v1/wallet/deposits` and in the `/v1/me` balance once credited.

**Send USDC out.** `POST /v1/wallet/withdrawals` with a fresh `client_request_id` (a UUID you keep, so a retry is safe). Status goes `awaiting_approval` (large amounts need a person) → `approved` (a player with an open fair-play case may wait here too) → `submitting` → `confirmed`. `failed`, `rejected` and `cancelled` return the money. `POST .../cancel` works only before anything is signed.

**Add or cash out in the player's own currency.** `GET /v1/wallet/fiat` says whether it is on. `POST /v1/wallet/fiat/deposit` or `/withdraw` returns a `url`: open it in a new tab for the player; the provider's own screens (ID check, bank, card) run there. The `url` carries a login token: do not log it or keep it. Then poll `GET /v1/wallet/fiat/{id}` for progress. If `wallet_not_ready` comes back, wait a few seconds and try again.

**Link a Lichess account.** `POST /v1/lichess/link/start` returns `authorize_url`: send the browser there. Lichess redirects back to your page with `code` and `state`; post both to `POST /v1/lichess/link/finish`. A player links once and cannot change it.

**Play a game on our server** (unstaked, or `venue: own`). Create (`POST /v1/games`) or join one from the lobby (`GET /v1/games`), or use matchmaking (`POST /v1/matchmaking`, then `GET` until `matched`, or wait for `MATCH_FOUND` on the WebSocket). Play over the WebSocket (below); the REST move endpoint works too.

**Play a staked game.** Same calls with `stake: "5"` (rated games only, and only amounts the server offers). The stake is held at once. When two players meet, a staked game goes `funding` while the stakes are locked, then `active`. If the game's `venue` is `lichess`:
1. Staked games need a linked Lichess account (`lichess_not_linked`, 409, otherwise).
2. The game JSON gets `lichess: {game_id, url, challenge_expires_at_ms}` once the worker has made the challenge on Lichess (after both stakes are in). Send both players to `url`. Until then `lichess` is null: show "preparing your game".
3. The moves are made on lichess.org, never through our API (`played_on_lichess`, 409). A game not started by `challenge_expires_at_ms` is a draw and both stakes are returned.
4. When Lichess reports the result, `status` becomes `finished` with `result`, and `stake.settlement` is `settling` while the fair-play check runs and `settled` once the pot is paid or returned. The winner is paid only after the check; a confirmed cheat pays the opponent.

Poll or subscribe: the WebSocket sends a `GAME_UPDATE` on every change to a game, including the Lichess link and the result.

## Live play: the WebSocket

`GET /v1/ws` (protocol version 1). Every message is a JSON object with a `type`.

```
client -> HELLO         {protocol_version: 1, access_token}   must be first, within 5 s; the token never goes in the URL
server -> WELCOME       {protocol_version, user_id, server_time_ms}
client -> SUBSCRIBE     {game_id, last_event_seq?}            watch a game you may see
server -> GAME_SNAPSHOT {game_id, event_seq, unchanged, game}
server -> GAME_UPDATE   {event_seq, game}                     whenever the game changes, whoever changed it
client -> MOVE_REQUEST  {game_id, uci, client_move_id}
server -> MOVE_ACCEPTED {client_move_id, game_id, ply, uci, replayed, measured_lag_ms, credited_ms, charged_ms, event_seq}
      or MOVE_REJECTED  {client_move_id, game_id, code, message}
server -> CLOCK_SYNC    {game_id, event_seq, turn, clock}     every few seconds, to correct a drifting clock
server -> PING {id, server_time_ms}     client -> PONG {id}   answer within 30 s or the connection is closed
server -> MATCH_FOUND   {game_id}                             matchmaking paired you (on every connected device)
server -> NOTIFICATION  {notification}                        a new notice for you (see below); on every connected device
server -> ERROR         {code, message, game_id?}
client -> UNSUBSCRIBE   {game_id}
```

- `game` is the same object the REST API returns (`Game` in `openapi.yaml`).
- `event_seq` goes up by one on every change to a game. If you see a jump, send SUBSCRIBE again for a fresh snapshot; sending your last `event_seq` makes the reply cheap (`unchanged: true`).
- **Clocks.** `clock` has `white_ms`, `black_ms` and `as_of_ms` (the server's time). The side to move is running down from `as_of_ms`; render with your own timer and correct it on every `CLOCK_SYNC`. Use `server_time_ms` from `WELCOME` and `PING` to keep a local offset.
- A move over the WebSocket measures the player's lag and refunds part of it to their clock; over REST no lag is refunded. Prefer the WebSocket.
- Reconnect after a drop, sign in again if needed, then SUBSCRIBE. Retrying a move with the same `client_move_id` is always safe.
- Signing out closes the socket within a few seconds.

## Not built yet (you will hit these)

- **Notices cover money in and out only so far.** A deposit arriving and a withdrawal being sent, failed or rejected have a notice. "Your stake was held", "you won" and fair-play decisions do not yet: use the game's own updates for those.
- **The Lichess link's address is always `https://lichess.org/<id>`.**
- **A shared test server is set up with `docs/deploy-testnet.md`.** Until one is running, run the API locally (above).

## Notices

`GET /v1/notifications` lists them (newest first, `unread_count`, `unread=true`, and `before=<id>` for the next page); `POST /v1/notifications/read` marks some or all read. A notice has a stable `kind` and a `data` object (the table is in `openapi.yaml`). While the app is open, a new one arrives as a `NOTIFICATION` message on the WebSocket: add it to the list and bump the badge. Load the list when the app starts, since a notice sent while no device was connected is only in the list. Show a `kind` you do not know generically: more will be added.

## How a game ended

`result` is `white`, `black` or `draw`. `end_reason` says why; the full list is in `openapi.yaml` (the `end_reason` field of `Game`). Two Lichess values are not ordinary results: `lichess:no_show` is a draw because nobody started the game, and `lichess:cheat` stays recorded as a draw, but a reviewer decides who gets the pot (the honest player, if the cheating is confirmed; both stakes back if cleared), so do not present it as a plain draw. Always cope with a value you do not know.

## Admin and reviewer routes (not in `openapi.yaml`)

These need a role and are for a later back-office screen: `GET /v1/admin/withdrawals` and `.../approve|reject`; `GET /v1/admin/fairplay/cases` and the case, clear, confirm, closure and appeal routes; `GET /v1/admin/money` and `POST /v1/admin/money/halt/clear`. The README at the top of the repo lists them.
