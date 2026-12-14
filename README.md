# Stellar PolarisPay

[![Contracts CI](https://github.com/Timmyjones1/Stellar-PolarisPay/actions/workflows/contracts.yml/badge.svg)](https://github.com/Timmyjones1/Stellar-PolarisPay/actions/workflows/contracts.yml)
[![Lint & Format](https://github.com/Timmyjones1/Stellar-PolarisPay/actions/workflows/lint.yml/badge.svg)](https://github.com/Timmyjones1/Stellar-PolarisPay/actions/workflows/lint.yml)
[![Web CI](https://github.com/Timmyjones1/Stellar-PolarisPay/actions/workflows/web.yml/badge.svg)](https://github.com/Timmyjones1/Stellar-PolarisPay/actions/workflows/web.yml)
[![PR Malware & Supply-Chain Protection](https://github.com/Timmyjones1/Stellar-PolarisPay/actions/workflows/pr-security.yml/badge.svg)](https://github.com/Timmyjones1/Stellar-PolarisPay/actions/workflows/pr-security.yml)
[![CodeQL SAST](https://github.com/Timmyjones1/Stellar-PolarisPay/actions/workflows/codeql.yml/badge.svg)](https://github.com/Timmyjones1/Stellar-PolarisPay/actions/workflows/codeql.yml)
[![Security Audit](https://github.com/Timmyjones1/Stellar-PolarisPay/actions/workflows/audit.yml/badge.svg)](https://github.com/Timmyjones1/Stellar-PolarisPay/actions/workflows/audit.yml)
[![Soroban SDK](https://img.shields.io/badge/Soroban%20SDK-v21.0.0-orange.svg)](https://soroban.stellar.org)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

Non-custodial, milestone-governed stablecoin escrow protocol built natively on **Stellar** and **Soroban** with a Rust/Axum read API, Soroban RPC event indexer, and Next.js client.

> **Experimental software:** `polaris-escrow` targets Stellar Testnet and has not undergone a third-party audit. See [SECURITY.md](SECURITY.md) and [docs/REAL_VS_MOCKED.md](docs/REAL_VS_MOCKED.md) before deploying or evaluating components.

---

## Architecture

| Component | Path | Stack | Responsibility |
| :--- | :--- | :--- | :--- |
| **Escrow Contract** | [`contracts/polaris-escrow`](contracts/polaris-escrow) | Rust `#![no_std]`, Soroban SDK 21 | Holds SEP-41 SAC tokens, enforces milestone transitions, disputes, and timeout refunds. |
| **Backend & Indexer** | [`backend`](backend) | Rust, Axum 0.7, Tokio, Reqwest | Polls Soroban `getEvents`, serves escrow/milestone/quote REST routes, and exposes `/health` & `/metrics`. |
| **Web Client** | [`web`](web) | Next.js 14, TypeScript, Tailwind CSS | Dashboard UI, Freighter wallet hook, escrow creation/dispute/milestone modals, and anchor quote preview. |
| **Automation** | [`scripts`](scripts) | Bash, PowerShell, `stellar-cli` | Testnet identity setup, WASM build/deploy, seeding, and smoke checks. |

Deep-dive design diagrams and threat models live in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) and [docs/SECURITY_THREAT_MODEL.md](docs/SECURITY_THREAT_MODEL.md).

---

## Smart Contract (`polaris-escrow`)

All token transfers use `soroban_sdk::token::Client` (SEP-41 Stellar Asset Contracts) and enforce `Address::require_auth()` with `unsafe_code = "forbid"` at the workspace root.

| Category | Entrypoints |
| :--- | :--- |
| **Lifecycle** | `create_escrow`, `submit_milestone`, `approve_milestone` |
| **Disputes & Refunds** | `raise_dispute`, `resolve_dispute`, `claim_timeout_refund` |
| **Admin & Safety** | `initialize`, `set_paused`, `transfer_admin`, `get_admin`, `is_paused`, `version` |
| **Queries** | `get_escrow`, `get_dispute`, `get_escrow_count` |

**Core Invariants**
- **Balance preservation:** `released_amount + refunded_amount + remaining_balance == total_amount` on every transition.
- **Bounded execution:** Up to `20` milestones per escrow (`MAX_MILESTONES`), bounded title/description/proof/reason lengths, and `checked_*` arithmetic.
- **Archival protection:** Instance and persistent storage entries automatically call `extend_ttl` on reads and writes.
- **Role isolation:** Only `client` approves or claims timeout refunds; only `contractor` submits proof; only the escrow's designated `arbiter` resolves disputes; `admin` cannot move escrowed funds.

---

## Backend REST API (`polaris-backend`)

| Method & Path | Description |
| :--- | :--- |
| `GET /health` | Service status, version, uptime, and indexer ledger/event counters. |
| `GET /metrics` | Prometheus metrics (`polaris_escrows_total`, `polaris_disputes_total`, `polaris_events_processed_total`, `polaris_latest_indexed_ledger`, `polaris_uptime_seconds`). |
| `GET /api/v1/escrows` | List cached escrows ordered by ID. Optional filters: `status=active\|disputed\|completed\|refunded`, `party=G...`, `role=client\|contractor\|arbiter` (requires `party`). Paginate with `limit` (default and max `100`) and `offset`. |
| `GET /api/v1/escrows/:id` | Fetch a single escrow by ID. |
| `GET /api/v1/escrows/:id/dispute` | Fetch the dispute recorded for an escrow. |
| `GET /api/v1/escrows/:id/milestones` | List milestones for an escrow. |
| `GET /api/v1/anchors/quote` | Indicative fiat off-ramp quote (`?source_asset=USDC&dest_currency=NGN\|BRL\|KES\|EUR&amount=500`). |

Configure via `backend/.env.example` (`POLARIS_CONTRACT_ID` is required when `INDEXER_ENABLED=true`).

---

## Quickstart

### Prerequisites
- [Rust](https://rustup.rs/) `1.78+` with `wasm32-unknown-unknown` target
- [Node.js](https://nodejs.org/) `20+`
- [Stellar CLI](https://developers.stellar.org/docs/tools/developer-tools/cli/stellar-cli) (for contract deployment scripts)
- [Freighter](https://www.freighter.app/) browser extension (optional for UI interaction)

### Run Locally

```bash
git clone https://github.com/Timmyjones1/Stellar-PolarisPay.git
cd Stellar-PolarisPay

# 1. Test contracts and backend
cargo test --workspace

# 2. Build optimized Soroban WASM
cargo build --package polaris-escrow --target wasm32-unknown-unknown --release

# 3. Configure and start backend (listening on http://localhost:8080)
cp backend/.env.example backend/.env
# Set POLARIS_CONTRACT_ID or INDEXER_ENABLED=false for local API-only runs
cargo run --package polaris-backend

# 4. Install and start web client (listening on http://localhost:3000)
cd web
cp .env.example .env.local
npm ci --ignore-scripts --legacy-peer-deps
npm run dev
```

<details>
<summary>Testnet deployment & Makefile shortcuts</summary>

```bash
# Deploy to Stellar Testnet (Bash / PowerShell)
./scripts/setup-identities.sh
./scripts/deploy.sh        # or .\scripts\deploy.ps1 on Windows

# Makefile targets
make check                 # fmt-check, clippy, cargo test, web typecheck/lint/build
make test-contract         # polaris-escrow tests only
make test-backend          # polaris-backend tests only
make build-wasm            # release WASM build
```

Configured Testnet contract references are tracked in [`scripts/deployed-contracts.json`](scripts/deployed-contracts.json).

</details>

---

## Verification & PR Security

Run all local quality and security checks before opening a PR:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
python .github/scripts/pr_malware_scan.py --all
cd web && npx tsc --noEmit
```

Every pull request is gated by **branch protection**, **`CODEOWNERS` review** on sensitive paths, **external fork workflow approval**, **CodeQL SAST**, **`cargo-deny`** source/ban checks, **GitHub Dependency Review**, **`npm audit`** regression checks, and a **pre-execution static malware & Trojan Source scanner**.

---

## Documentation & Contributing

- [System Architecture](docs/ARCHITECTURE.md) — Data flow, Soroban storage lifecycle, and component design.
- [Security Threat Model](docs/SECURITY_THREAT_MODEL.md) — Attack vectors (`THR-01`–`THR-08`) and mitigations.
- [Real vs. Mocked Matrix](docs/REAL_VS_MOCKED.md) — Honest status of on-chain vs. mocked/indicative subsystems.
- [Contributing Guide](CONTRIBUTING.md) & [Security Policy](SECURITY.md) — PR workflow, coding standards, and vulnerability disclosure.

## License

Licensed under the [MIT License](LICENSE).
