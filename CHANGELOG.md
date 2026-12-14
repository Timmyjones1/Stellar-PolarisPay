# Changelog

All notable changes to this project are documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- MIT license, contributor guide, code of conduct, and security policy.
- Issue forms, pull request checklist, Dependabot configuration, and `Makefile`.
- Expanded Soroban contract test coverage for authorization and invalid state
  transitions.
- Backend application state with real uptime and indexer health metrics.
- Input validation and shared JSON error responses in the backend.
- Web client input validation and shared formatting utilities.
- `GET /api/v1/escrows/:id/dispute` endpoint, plus status, party, and role
  filters with `limit`/`offset` pagination on `GET /api/v1/escrows`.

### Changed

- Backend binary is now a thin wrapper over the reusable `polaris_backend`
  library instead of compiling every module twice.
- Documentation now distinguishes implemented behaviour from demo fixtures.

### Fixed

- Anchor quote requests from the web client used a route that the backend does
  not expose.
- Escrow creation and dispute resolution accepted invalid inputs.

## [0.1.0] - 2026-11-09

### Added

- `polaris-escrow` Soroban contract with milestone escrow, dispute
  arbitration, timeout refunds, pause switch, and TTL extension.
- Rust Axum backend with Soroban RPC event polling and read endpoints.
- Next.js dashboard with Freighter wallet connection and escrow workflow UI.
- Testnet deployment and verification scripts for Bash and PowerShell.
