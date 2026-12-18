//! Services and instances HTTP handlers and permission-guarded routes.

mod handlers;
mod instances;
mod support;

use axum::Router;
use axum::middleware;
use axum::routing::{MethodRouter, get, post, put};
use neohub_identity::{SERVICE_MANAGE, SERVICE_READ};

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
    guarded(state, SERVICE_READ, methods)
}

fn manage(state: &AppState, methods: MethodRouter<AppState>) -> MethodRouter<AppState> {
    guarded(state, SERVICE_MANAGE, methods)
}

pub(crate) fn routes(state: &AppState) -> Router<AppState> {
    let services = read(state, get(handlers::list_services))
        .merge(manage(state, post(handlers::create_service)));
    let service = read(state, get(handlers::get_service)).merge(manage(
        state,
        put(handlers::update_service).delete(handlers::delete_service),
    ));
    let instances = read(state, get(instances::list)).merge(manage(state, post(instances::create)));
    let instance = read(state, get(instances::get)).merge(manage(
        state,
        put(instances::update).delete(instances::delete),
    ));
    Router::new()
        .route("/v1/services", services)
        .route("/v1/services/{id}", service)
        .route("/v1/instances", instances)
        .route("/v1/instances/{id}", instance)
}
