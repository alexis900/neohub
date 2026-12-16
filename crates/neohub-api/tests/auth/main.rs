//! End-to-end identity tests against a simulated NeoID provider.
//!
//! Database-backed tests are ignored by default. Run them with
//! `TEST_DATABASE_URL=... cargo test -p neohub-api --test auth -- --ignored`.

mod faults;
mod flow;
mod guards;
mod support;
