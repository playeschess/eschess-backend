# Running the testnet server on Render

Render runs the API, the database and (paid) the worker for you, gives the API an `https://` address, and builds this repository's
`Dockerfile`. **Testnet only**: all money is Stellar testnet money, and the secret keys are files, which the programs refuse on
the public network. (`docs/deploy-testnet.md` is the same thing on a machine you run yourself.)

`render.yaml` in the repository root describes a Postgres database and the API (a web service), plus the worker (a background
worker) which is commented out until you pay for it. It is deployed in two steps, so you can see it work before adding any money
settings.

## Free to start, and what that leaves out

`render.yaml` uses Render's **free** plans for the database and the API, so applying it needs no payment card for them (if Render
still asks for one, tell me what it says). Render's limits on free:

- The **API sleeps** after 15 minutes without traffic. The first request after that takes about a minute, and live games drop.
- The **database is deleted 30 days after it is created.** Players, games and the ledger go with it.
- The **worker is left out**, because Render has no free plan for background workers.

What works on free: sign-up, log-in, email confirmation, games, matchmaking, live play over the WebSocket, ratings and the
leaderboard, `GET /v1/config`, and notices for those. What needs the worker, and so does nothing yet: players' own wallets,
deposits, withdrawals, staked games and their settlement, fiat, and fair-play scoring. That is enough for a developer to build the
whole sign-up, lobby and board, and to draw the wallet and stake screens against `docs/api/openapi.yaml`.

To turn the money parts on, pay for the worker (and, for anything lasting, the API and the database): remove the `#` marks on the
worker block in `render.yaml`, set the plans (check Render's pricing page), and follow step 2.

## Step 1: the server, with no money parts

1. Sign in to https://dashboard.render.com with an account, and connect GitHub when asked, so Render can read
   `playeschess/eschess-backend`.
2. **New > Blueprint**, pick the repository and the `main` branch. Render reads `render.yaml` and lists the database and the two services.
3. It asks for two values (and, if Render asks for a card, stop and tell me what it says):
   - `CORS_ALLOWED_ORIGINS`: where the web app is served from, such as `http://localhost:3000` for your developer's machine, or the
     hosted app's address. Exact addresses, comma separated, no wildcard.
   - `APP_BASE_URL`: where the links in emails point. The same address is fine.
4. **Apply.** The first build compiles all the Rust code, so it takes a while (many minutes); later ones are faster.
5. When `eschess-api` is live, open `https://<its address>/health` (the address is on its page, ending `.onrender.com`). It says
   `{"status":"ok",...}`. `https://<its address>/v1/config` says which parts are on (none yet).
6. With the worker on (paid), its **Logs** show `scoring finished games ...` and `STELLAR_HOT_ACCOUNT is not set`. That is right for now.

At this point sign-up, log-in, games and matchmaking work. Your developer can start with `docs/api/README.md` and
`docs/api/openapi.yaml`, using the API address. Email tokens appear in the API's logs.

## Step 2: the money parts (testnet keys; needs the worker)

Needs the keys from `docs/deploy-testnet.md` step 2: a platform wallet (`hot.secret`), a funding account (`funder.secret`) and a
master key (`master.key`, from `openssl rand -hex 32`). All are new and disposable, never keys from your own machine.

Render keeps secret files outside the repository and cannot define them in `render.yaml`, so this step is in the dashboard.

1. **Environment Groups > New**, named `eschess-testnet`.
2. In the group, **Secret Files**: add `hot.secret`, `funder.secret` and `master.key` (paste each file's contents). They appear in
   the services at `/etc/secrets/<name>`; `deploy/render-start.sh` copies them to a private place (`/tmp/eschess-secrets/<name>`)
   before the program starts, so the programs' rule that a key file must not be readable by others is still met.
3. In the group, **Environment variables**:

   | Variable | Value |
   |---|---|
   | `STELLAR_NETWORK` | `testnet` |
   | `STELLAR_HOT_ACCOUNT` | the **public** address of `hot.secret` |
   | `STELLAR_HOT_SECRET_FILE` | `/tmp/eschess-secrets/hot.secret` |
   | `WALLET_MASTER_KEY_FILE` | `/tmp/eschess-secrets/master.key` |
   | `WALLET_FUNDER_SECRET_FILE` | `/tmp/eschess-secrets/funder.secret` |
   | `WALLET_ASSETS` | `XLM` |
   | `STAKES_USDC` | for example `1,5,10` (empty turns staked games off) |
   | `SETTLE_SCORER` | `baseline-1` once the fair-play scorer runs, otherwise leave empty |

   Everything else has a default (`.env.example` lists it all).
4. Link the group to **both** `eschess-api` and `eschess-worker` (the group's page, **Linked services**). Both read these settings.
5. Both services restart. Check `https://<api>/v1/config`: `deposits` is now `true`, and `stakes` and `withdrawals` show what you set.

If a service stops at start-up, its log says which setting is wrong. A `cannot read the secret file ...` line followed by file
details means Render's file permissions did not let the app user read the file: send that log back, because the docs do not state
the permissions Render uses and this is the one thing that could only be learned by running it.

## Optional parts

- **Lichess linking:** add `LICHESS_REDIRECT_URI` (the web app's page Lichess sends the player to) and `LICHESS_CLIENT_ID` to the group.
- **Fiat:** `FIAT_ANCHOR_DOMAIN=testanchor.stellar.org` to try Stellar's test anchor (`docs/adr/0008-fiat-via-anchor.md`).
- **Escrow contract path:** `ESCROW_CONTRACT`, a secret file `escrow-admin.secret` and `ESCROW_ADMIN_SECRET_FILE=/tmp/eschess-secrets/escrow-admin.secret`,
  then the SQL setting `stake_path` (below).
- **The private fair-play scorer** is a separate program from the private `eschess-fairplay` repository. It can be a second background
  worker on Render built from that repository, with the same `DATABASE_URL` (the database's *Internal* connection string). Until it
  runs, nothing scores finished games and staked games wait before settling.

## Settings kept in the database

`stake_path` (`ledger` or `contract`) and `game_venue` (`own` or `lichess`) are SQL (`docs/deploy-testnet.md`, step 6). On Render, open
the database's page, copy its **External** connection string, and run `psql "<that string>" -c "UPDATE platform_settings SET value = 'contract' WHERE name = 'stake_path'"`
from your own machine. Switch `game_venue` to `lichess` only after the checks in `plan.md`.

## Running it

- **Update:** push to `main`; Render rebuilds and redeploys. The migrations run at start-up and only move forward.
- **Logs:** each service's **Logs** tab. They never contain key files. (The one-time email tokens are printed while `DEV_PRINT_EMAIL_TOKENS` is on.)
- **Backups:** paid Render databases keep backups; check the database's page. The database holds the ledger, so keep it. `master.key`
  matters too: without it the players' own wallets cannot be opened, so keep a copy outside Render.
- **Stop paying:** suspend the services and the database from the dashboard.

## What this is not

Not for real money: the keys are files, there is no key service and no alerting, and the database is a single instance. `plan.md`,
step 7, lists what must exist first.
