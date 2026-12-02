# eSchess plan

Last updated: 2026-12-02. Plain words, step by step. Update the "Status" lines as work moves.

## The goal

Players stake money on chess games and the winner is paid automatically and fairly.

What the player sees:
- Sign up. A wallet address is created for them. They never download or connect a wallet.
- Add money in **USDC** (send it to their address) or, from their own currency through a provider.
- Enter an amount and press **Stake**. Nothing technical.
- Play. The winner is paid. Cheaters lose their stake to the honest player.
- Cash out in **USDC** (to any Stellar address they choose) or to their own currency through a provider.

## Decisions made

| Decision | Choice |
|---|---|
| Where staked money is held | The on-chain escrow contract (`eschess-contracts`), not our database. The database ledger path still exists and is the default until the owner switches `stake_path` |
| Wallets | We generate a Stellar address for each user and hold the key (custodial). Accepted on purpose, to save users the hassle. On the testnet the master key is a file; real money needs a key service |
| Who creates games | Players, through our app. The contract's "admin" is our server's key, not a person |
| Platform fee | Postponed. The contract is not being changed for now, so it pays the winner the whole pot |
| Adding and withdrawing money | Two ways each, the same both directions. **USDC:** send it to the user's address to add, or withdraw to any Stellar address. **Their own currency:** through a Stellar anchor (SEP-24, `docs/adr/0008-fiat-via-anchor.md`). Provider not chosen |
| Where games are played | **Lichess**: players link their Lichess account, we create the game there, they play on lichess.org, we read the result and moves and settle. Conditional on Lichess's terms (`docs/adr/0005-game-venue.md`) |
| What happens to a cheater's stake | It goes to the honest player, automatically, once a reviewer confirms the cheating |
| Withdrawal delay | None. Approved withdrawals go out at once (a player with an open fair-play case still waits, up to 7 days) |
| Unjoined staked games | Cancelled after 10 minutes, stake returned |
| The web app | Web first, in its own repo, by a separate developer (decided 2026-11-12) |
| Where the testnet runs for now | Render, free plans (API and database, no worker). Compose files for a machine of our own also exist. Testnet only |

## What already exists

Done, merged and tested (testnet money only):
- Accounts, login, email confirmation, password reset, chess rules, clocks, games, live play over WebSocket, ratings, matchmaking.
- Stellar USDC deposits and withdrawals, each player's own wallet, and the books-against-chain check, run end to end on the testnet.
- Fair play: scoring, reviewer queue, sanctions, closing accounts with a second reviewer, appeals. A private baseline scorer in its own private repo.
- Staked games on two paths: a **database ledger** and the **escrow contract** (proven on the testnet, including the full end-to-end script). The contract is not audited.
- Lichess as the game venue: linking accounts, making the game, reading the result, importing moves and clocks for fair play.
- Fiat in and out through a Stellar anchor: the client, the API and worker parts, login with the platform's own domain, pinned anchor accounts.
- Notices for players: a deposit arriving, a withdrawal sent, failed or rejected, and a stake held, returned, won or lost. They are listed over the API and pushed over the WebSocket.
- Everything a web developer needs from the API: an OpenAPI description and a guide (`docs/api/`), CORS for the web app's address, `GET /v1/config` (which stakes, limits and parts are on), where a game is played and its Lichess link, and a fixed list of how games end.
- Deployment files: a Dockerfile, a compose stack with HTTPS, a Render setup (`render.yaml`), and runbooks (`docs/deploy-testnet.md`, `docs/deploy-render.md`).

Not built yet:
- The player-facing web app itself (the board, lobby, wallet and stake screens). A developer is starting on it.
- Notices for fair-play decisions (a sanction, an appeal result), and email for notices.
- A real fiat provider (see step 6).
- Everything in step 7.

## The plan

### Step 1. Prove the contract on the testnet

Status: **done on 2026-11-09** (details and results in `docs/escrow-testnet.md`).

The contract was built (our build and the CI build are byte-identical), deployed to the testnet, and run through a win, a draw, a cancel, the error cases and an admin handover. The refund after expiry also worked. Not yet tried: a player removing their trustline, and a multisig admin.

Note: our account does not have write access to the `eschess-contracts` repo, so the log lives here.

### Step 2. Teach our backend to talk to the contract

Status: **done on the testnet, 2026-11-09.** The client is `crates/stellar/src/soroban.rs` (simulate, sign, send, wait; never signs a call the network says would fail) and `escrow.rs`. What is left is not code: a proper key service for the admin key before real money (step 7).

### Step 3. A wallet for every user

Status: **done on the testnet, 2026-11-10** (design in `docs/adr/0006-user-wallets.md`).
- Every new user gets their own address at signup. The first deposit request sets the account up on the network (the worker creates it, funds it with XLM and adds the USDC trustline).
- Deposits to the player's own address are credited exactly once. Withdrawals are paid from the player's own account when it holds the money.
- The books-against-chain check compares the ledger with every wallet on the network and halts new withdrawals and staked games after repeated real mismatches, until a person clears it.
- All of it was proven on the real testnet with real USDC.

Left for real money: the master key held in a key service, not a file (step 7).

### Step 4. One-click staking on the contract

Status: **built and proven on the testnet** (design in `docs/adr/0007-staking-on-the-contract.md`). Staying on the testnet until the contract is audited.
- A staked game starts in a `funding` state while a worker job locks both stakes in the contract, then the game starts. A game that cannot be funded in two minutes is cancelled and the stakes returned.
- The same fair-play rules decide who gets the pot (wait for the check, a confirmed cheat pays the opponent, draws and very short games return the stakes). The contract pays, and the ledger moves only once the network shows the match closed.
- The books check counts what the contract holds.
- The full end-to-end run (`scripts/try-contract-staking.sh`) played a win, a draw and a confirmed cheat on the real testnet: every game settled once and the ledger and the network agreed after every payout.
- Next: the owner decides when the contract path becomes the default (a SQL change: `stake_path`). Until then new staked games use the ledger path. Then the items in step 7.

### Step 5. The app players use

Status: **the backend is ready for the web developer; the app is not built.** Web first, in its own repo.

What the developer has:
- `docs/api/openapi.yaml` (every player-facing endpoint) and `docs/api/README.md` (how the flows fit together, the WebSocket, notices, money formats).
- A shared testnet server on Render (free plans): `https://eschess-backend.onrender.com`. It works for sign-up, log-in, games, matchmaking, live play, ratings and the leaderboard. It has **no worker**, so there are no wallets, deposits, withdrawals, staked games or fiat yet, and it sleeps after 15 minutes without traffic. The free database is deleted 30 days after it was created, so move to a paid plan or recreate it before then (the database's page on Render shows its date).
- Email confirmation tokens appear in the API's logs on Render until a mail provider is set up.

What is left:
- The web app itself.
- To try the money parts on the shared server: pay for the worker and add the testnet keys (`docs/deploy-render.md`, step 2).
- Notices for fair-play decisions, and email for important notices.
- We can reuse open-source board pieces, but their licences must be checked first.

### Step 6. Fiat in and out

Status: **built and tested on the testnet; no real provider yet** (`docs/adr/0008-fiat-via-anchor.md`). The provider is a setting, not chosen. This is the second way to add and withdraw money; the USDC route does not wait for it.

Built: a standard Stellar anchor client (SEP-1, SEP-10, SEP-24, with signing only for a login challenge of exactly the allowed shape); the API and worker parts, where a cash-out is an ordinary withdrawal with every safeguard; login to an anchor with the platform's own domain (`client_domain`) and pinning the anchor's cash-out accounts (both needed by MoneyGram); a trial on the testnet with Stellar's test anchor.

What the provider search found (2026-11-18, details in the ADR; none of it is a commitment):
- **MoneyGram Ramps** is the only workable one found. It needs the platform's own domain allowlisted by email, its stellar.toml lists no accounts so we pin them once MoneyGram tells us in writing, its stated limits are small (10 to 20 USDC a transaction, 100 in total), it pays out in cash at agent locations rather than to a bank, and its documentation page is marked deprecated.
- **Paychant:** announced for Nigeria, Ghana, Kenya and Uganda, but its stellar.toml host answers with a certificate error. Needs a conversation.
- **Paycrest, Cowrie:** no SEP-24, so not a fit without a separate integration.
- Allbridge, which the owner expected: a cross-chain stablecoin bridge, not seen to cover bank or card to USDC.

To go further with MoneyGram (these are owner tasks): a domain for the platform, a dedicated signing key published in that domain's `stellar.toml` (I can generate the key and write the file), the allowlist request by email, and their account list in writing. Then a real try on their test environment. Also the web screens.

### Step 7. Before real money (cannot be skipped)

Status: not started. Testnet only until all of it is done.

- **Legal review:** whether this counts as gambling where players live, allowed countries, age checks, terms, holding users' keys and funds, and the platform's part in fiat. Who is handling counsel is not decided.
- **Contract audit:** an outside security review of the escrow contract. The contract's own rules say no mainnet before this. A platform fee needs a contract change, so it is easiest to do before the audit.
- **Key safety:** the admin key and the users' keys (and the master key) held in a proper key service, not a file. Which cloud depends on where the servers run.
- **Monitoring:** alerts for the contract's events and for the balance check.
- **Run it somewhere real:** the API, the worker and the private fair-play worker, on proper plans. For the testnet, Render free and the compose stack exist; neither is for real money.

## Lichess (chosen direction, conditional)

Decided 2026-11-12: games are played on lichess.org and we read the result. A teammate is reading Lichess's terms and may contact them; their answer decides whether this can launch. Details and open rules are in `docs/adr/0005-game-venue.md`. Staking and escrow stay ours either way.

### Step 5b. Lichess as the game venue

Status: built; not switched on by default.
1. Done: a game has a venue; a Lichess game has no clock or moves on our server; its result is recorded once and settlement pays it like any other.
2. Done: link a Lichess account to a user (login at Lichess, OAuth with PKCE, no permissions asked, the token ended at once, one account per player and one player per account).
3. Done: staked games can be played on Lichess. A setting (`game_venue`, `own` by default) says where new staked games are played; on `lichess` both players need a linked account and a clock Lichess accepts. A worker makes a casual challenge only those two players can join, reads the finished game, and records the result once; a game nobody starts is a draw after 10 minutes and the stakes come back; cheating, odd endings and mismatched players are left for a person. A game now shows its Lichess link to the web app.
4. Done: when a Lichess game is over, its moves and clock times are fetched and stored like any other game's, so the fair-play scorer can read them. A game Lichess ended for cheating opens a review case against the loser and is recorded as a draw; a reviewer confirms (the honest player gets the pot) or clears (stakes returned). A Lichess game is never paid until its moves are here to be scored. An importer bug on the one extra final clock reading was found with real games and fixed (#55).
5. A trial against the real lichess.org with two real accounts and testnet money exists (`scripts/try-lichess-staking.sh`, #56). It covers the real login, a played game and the no-show path. **Whether it has been run to the end is not recorded here: the owner should confirm.**

Before switching `game_venue` to `lichess` on a real deployment: (a) the trial above has been run to a played result, including that a challenge's id is the game's id and what the clock readings look like; (b) check the private timing scorer on Lichess games, because its thresholds were set on our own timing and Lichess's clocks are different (centiseconds, with Lichess's own lag handling) and nothing records that this was done; (c) the web app part; (d) Lichess's answer on its terms.

## Later (not now)

- Platform fee: needs a contract change, which means another look from the auditors. Easiest to do before the audit.
- Notices for fair-play decisions, email for notices.
- Other currencies, mobile wallet options.

## Decisions still needed from you

Decided:
- App: **web first**, in its own repo (2026-11-12).
- Fee: stays postponed; the contract is unchanged for now. The owner will say when it changes.
- Hold limit while a case is open: **7 days** (2026-11-12).
- Testnet hosting for now: **Render**, free plans (2026-12-02).

Still open:
1. When the contract path becomes the default for staked games.
2. Which fiat provider, and the MoneyGram steps (domain, signing key, allowlist email).
3. Who gets the escalation when a case passes 14 days.
4. Appeal deadline (none today).
5. Where the servers will run for real, and when to pay for the Render worker so the money parts can be tried together.
6. Legal counsel: who is handling it?
7. Lichess's answer on its terms, and whether the real-Lichess trial has been run to the end.

## Rules we follow

- Testnet money only until the legal review and the audit are done.
- Every change goes through a pull request with tests; the fair-play and money code is checked twice.
- We do not change the contract without a written reason, because it is what the audit covers.
