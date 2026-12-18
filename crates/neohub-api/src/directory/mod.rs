//! Directory HTTP handlers and permission-guarded routes.

mod applications;
mod environments;
mod installations;
mod releases;
pub(crate) mod support;

use axum::Router;
use axum::middleware;
use axum::routing::{MethodRouter, get, post, put};
use neohub_identity::{APP_MANAGE, APP_READ};

use crate::AppState;
use crate::auth::permission_guard;

fn guarded(
    state: &AppState,
    permission: &'static str,
    methods: MethodRouter<AppState>,
) -> MethodRouter<AppState> {
    methods.route_layer(middleware::from_fn_with_state(
        (state.clone(), permission),
        permission_guard,
    ))
}

fn read(state: &AppState, methods: MethodRouter<AppState>) -> MethodRouter<AppState> {
    guarded(state, APP_READ, methods)
}

fn manage(state: &AppState, methods: MethodRouter<AppState>) -> MethodRouter<AppState> {
    guarded(state, APP_MANAGE, methods)
}

pub(crate) fn routes(state: &AppState) -> Router<AppState> {
    let applications =
        read(state, get(applications::list)).merge(manage(state, post(applications::create)));
    let application = read(state, get(applications::get)).merge(manage(
        state,
        put(applications::update).delete(applications::delete),
    ));
    let releases = read(state, get(releases::list)).merge(manage(state, post(releases::create)));
    let environments =
        read(state, get(environments::list)).merge(manage(state, post(environments::create)));
    let environment = read(state, get(environments::get)).merge(manage(
        state,
        put(environments::update).delete(environments::delete),
    ));
    let installations =
        read(state, get(installations::list)).merge(manage(state, post(installations::create)));
    let installation = read(state, get(installations::get)).merge(manage(
        state,
        put(installations::update).delete(installations::delete),
    ));
    Router::new()
        .route("/v1/applications", applications)
        .route("/v1/applications/{id}", application)
        .route("/v1/applications/{id}/releases", releases)
        .route("/v1/environments", environments)
        .route("/v1/environments/{id}", environment)
        .route("/v1/installations", installations)
        .route("/v1/installations/{id}", installation)
}
