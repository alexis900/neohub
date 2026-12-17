//! NeoHub server binary.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context, Result};
use neohub_api::{AppState, openapi_document, router};
use neohub_audit::AuditLog;
use neohub_core::Config;
use neohub_identity::{IdentityConfig, IdentityService};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("neohub-server: {error:#}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<()> {
    let command = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "serve".to_owned());
    match command.as_str() {
        "serve" => serve().await,
        "migrate" => migrate().await,
        "audit" => audit().await,
        "openapi" => {
            println!(
                "{}",
                serde_json::to_string_pretty(&openapi_document())
                    .context("cannot render OpenAPI")?
            );
            Ok(())
        }
        "healthcheck" => healthcheck().await,
        other => anyhow::bail!(
            "unknown command {other:?}; expected serve, migrate, audit, openapi or healthcheck"
        ),
    }
}

fn load_config() -> Result<Config> {
    let path = std::env::var("NEOHUB_CONFIG").unwrap_or_else(|_| "neohub.toml".to_owned());
    Config::load(&path).map_err(anyhow::Error::new)
}

async fn pool(config: &Config) -> Result<sqlx::PgPool> {
    PgPoolOptions::new()
        .max_connections(config.database.max_connections)
        .acquire_timeout(Duration::from_secs(5))
        .connect(config.database.url.expose())
        .await
        .context("cannot connect to PostgreSQL")
}

async fn migrate() -> Result<()> {
    let config = load_config()?;
    let pool = pool(&config).await?;
    MIGRATOR
        .run(&pool)
        .await
        .context("cannot apply migrations")?;
    println!("migrations applied");
    Ok(())
}

async fn serve() -> Result<()> {
    let config = load_config()?;
    init_tracing();
    let pool = pool(&config).await?;
    let identity = IdentityService::new(pool.clone(), IdentityConfig::from_config(&config))
        .map_err(anyhow::Error::new)?;
    let _cleanup = identity.spawn_cleanup();
    let state = AppState::with_identity(pool, identity);
    let app = router(state);
    let listener = TcpListener::bind(config.listen)
        .await
        .with_context(|| format!("cannot bind {}", config.listen))?;
    tracing::info!(
        listen = %config.listen,
        issuer = %config.issuer,
        environment = ?config.environment,
        "neohub-server listening"
    );
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server failed")?;
    Ok(())
}

async fn audit() -> Result<()> {
    let subcommand = std::env::args().nth(2).unwrap_or_default();
    if subcommand != "verify" {
        anyhow::bail!("expected: audit verify");
    }
    let config = load_config()?;
    let pool = pool(&config).await?;
    let report = AuditLog::new(pool).verify().await?;
    if report.valid {
        println!("audit chain valid: {} events", report.events);
        Ok(())
    } else {
        anyhow::bail!(
            "audit chain invalid at event {} after {} events",
            report
                .first_invalid
                .map(|id| id.to_string())
                .unwrap_or_else(|| "unknown".to_owned()),
            report.events
        )
    }
}

async fn healthcheck() -> Result<()> {
    let config = load_config()?;
    let port = config.listen.port();
    let address = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
    tokio::time::timeout(
        Duration::from_secs(3),
        tokio::net::TcpStream::connect(address),
    )
    .await
    .context("healthcheck timed out")?
    .context("cannot connect to the server")?;
    Ok(())
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,tower_http=warn"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .json()
        .init();
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
}
