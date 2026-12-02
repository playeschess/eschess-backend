# Running the testnet server

A shared server for the web developer (and anyone testing) to call, instead of everyone running Rust and Postgres locally.
**Testnet only**: all money is Stellar testnet money, and the secret keys are plain files on the machine, which the programs
refuse to use on the public network. Real money needs a key service, the contract audit and the legal review first
(`plan.md`, step 7).

What runs (one machine, `deploy/docker-compose.testnet.yml`):

| Service | What it is |
|---|---|
| `postgres` | the database, reachable only by the other services |
| `migrate` | applies the database migrations, then stops |
| `api` | the REST and WebSocket API |
| `worker` | the money jobs: deposits, withdrawals, wallets, staked games, settlement, the books check |
| `fairplay` | the private fair-play scorer. Optional, see below |
| `proxy` | Caddy: HTTPS in front of the API, with a certificate fetched and renewed by itself |

## What you need

- A Linux machine with Docker and the Compose plugin, about 2 GB of memory and 20 GB of disk to build on (a small VM is
  enough; the image build is the heavy part).
- A name for the API, such as `api.testnet.example`, whose DNS record points at the machine. Ports 80 and 443 open.
- The testnet keys below. All are disposable.

## 1. Get the code

```
git clone https://github.com/playeschess/eschess-backend.git
cd eschess-backend/deploy
```

## 2. Make the keys

All files go in `deploy/secrets/`, readable only by you. The programs refuse a key file that is readable by anyone else.

```
mkdir -p secrets && chmod 700 secrets
openssl rand -hex 32 > secrets/master.key          # seals each player's own wallet key
```

Three Stellar testnet accounts, each a secret seed (`S...`) in a file with mode 600, funded with test XLM from friendbot
(https://friendbot.stellar.org). `scripts/testnet_wallets.py` makes and funds one for you (it writes `hot.secret` under
`~/.eschess-testnet`; copy it) and is the pattern for the others:

| File | What it is | Needs |
|---|---|---|
| `secrets/hot.secret` | the platform wallet that receives deposits and sends withdrawals | test XLM, a USDC trustline, and test USDC from https://faucet.circle.com |
| `secrets/funder.secret` | pays the starting XLM for each player's own account | test XLM (a few hundred) |
| `secrets/escrow-admin.secret` | the escrow contract's admin; only for the contract path | test XLM |

```
chmod 600 secrets/*
```

Use new keys for this server. Do not reuse keys from your own machine.

## 3. Settings

```
cp testnet.env.example testnet.env
```

Fill in `testnet.env` (it is ignored by git, and holds a password):

- `API_DOMAIN` and a long random `POSTGRES_PASSWORD` (`openssl rand -hex 24`).
- `DEPLOY_UID` and `DEPLOY_GID`: the output of `id -u` and `id -g` for the user that owns `secrets/`.
- `STELLAR_HOT_ACCOUNT`: the **public** address of `hot.secret`.
- `CORS_ALLOWED_ORIGINS`: where the web app is served from (exact addresses, no wildcard). The web developer's local app,
  `http://localhost:3000`, is the default.
- Email: either set `SMTP_URL` and `MAIL_FROM`, or leave `DEV_PRINT_EMAIL_TOKENS=true` so a tester reads the confirmation
  token in the API log (`docker compose logs api`). Fine on a testnet with no real players; never with real ones.
- Anything optional (`LICHESS_*`, `FIAT_*`, `ESCROW_*`): the comments in the file say what each needs.

## 4. Start it

```
docker compose -f docker-compose.testnet.yml --env-file testnet.env up -d --build
```

The first build takes several minutes. Then check:

```
curl https://api.testnet.example/health          # {"status":"ok",...}
curl https://api.testnet.example/v1/config       # what this server offers: stakes, limits, which parts are on
docker compose -f docker-compose.testnet.yml --env-file testnet.env ps
docker compose -f docker-compose.testnet.yml --env-file testnet.env logs -f api worker
```

If a program stops at start-up it says which setting is wrong (an unreadable or too-open key file, a bad number, a part
that needs another).

## 5. The fair-play scorer (optional, private)

Without it nothing scores finished games, so staked games wait before settling. The scorer lives in the private
`eschess-fairplay` repository. Build an image from it there, make it available to this machine, set `FAIRPLAY_IMAGE` in
`testnet.env`, and start with the profile:

```
docker compose -f docker-compose.testnet.yml --env-file testnet.env --profile fairplay up -d
```

Set `SETTLE_SCORER` to the name of the scorer it runs (`baseline-1`).

## 6. Settings kept in the database

Two choices are SQL, not environment variables (`.env.example` explains them):

```
docker compose -f docker-compose.testnet.yml --env-file testnet.env exec postgres \
  psql -U eschess -d eschess -c "UPDATE platform_settings SET value = 'contract' WHERE name = 'stake_path'"
```

- `stake_path`: `ledger` (default) or `contract` (stakes locked in the escrow contract; needs the `ESCROW_*` settings).
- `game_venue`: `own` (default) or `lichess`. Switch to `lichess` only after the checks listed in `plan.md`.

## Running it

- **Update:** `git pull`, then the same `up -d --build`. The migrations run first and only move forward.
- **Back up:** `docker compose ... exec -T postgres pg_dump -U eschess eschess > backup-$(date +%F).sql`. Keep `secrets/`
  too: without `master.key` the players' own wallets cannot be opened.
- **Stop:** `docker compose ... down` keeps the data; adding `-v` deletes the database.
- **Logs:** `docker compose ... logs -f <service>`. They never contain key files or the one-time tokens (unless
  `DEV_PRINT_EMAIL_TOKENS=true`).
- **The books check:** the worker compares the ledger with the network every few minutes and halts new withdrawals and
  staked games if they differ. `GET /v1/admin/money` (with a reviewer account) shows it.

## What this is not

- Not for real money. The keys are files, there is no key service, no monitoring or alerting, and a single machine with a
  single database. `plan.md` step 7 lists what must exist first.
- Not highly available: one machine, one Postgres, no replication. Back it up if the data matters.
- The proxy only terminates HTTPS. It adds no rate limiting beyond what the API does itself.
