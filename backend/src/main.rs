use rust_rooms_backend::{AppState, app_router_with_cors, init_database, seed_database};
use std::sync::Arc;
use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .with(fmt::layer())
        .init();

    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://app.db".to_string());
    let jwt_secret = std::env::var("JWT_SECRET")
        .unwrap_or_else(|_| "development-secret-change-in-production".to_string());
    if std::env::var("RENDER").is_ok()
        && (jwt_secret.len() < 32
            || jwt_secret == "development-secret-change-in-production")
    {
        panic!("JWT_SECRET must be set to at least 32 random characters in production");
    }
    let host = std::env::var("HOST").unwrap_or_else(|_| {
        if std::env::var("RENDER").is_ok() {
            "0.0.0.0".to_string()
        } else {
            "127.0.0.1".to_string()
        }
    });
    let port = std::env::var("PORT")
        .unwrap_or_else(|_| "3000".to_string())
        .parse::<u16>()
        .unwrap_or(3000);
    let cors_origins = std::env::var("CORS_ALLOWED_ORIGINS").ok();
    let auto_seed = std::env::var("AUTO_SEED")
        .map(|value| matches!(value.trim().to_ascii_lowercase().as_str(), "true" | "1"))
        .unwrap_or(false);

    if jwt_secret == "development-secret-change-in-production" {
        tracing::warn!("Using default JWT_SECRET; set JWT_SECRET in production.");
    }

    let db = init_database(&database_url)
        .await
        .expect("Database initialization failed");
    if auto_seed {
        match seed_database(&db).await {
            Ok(()) => tracing::info!("AUTO_SEED enabled: database seed ensured"),
            Err(error) => tracing::error!(
                "AUTO_SEED enabled but database seeding was skipped: {error}. \
                 Set SEED_ADMIN_PASSWORD, SEED_USER1_PASSWORD, and SEED_USER2_PASSWORD \
                 before enabling AUTO_SEED."
            ),
        }
    }

    match cors_origins.as_deref().map(str::trim) {
        Some(origins) if !origins.is_empty() && origins != "*" => {
            tracing::info!("CORS configured for origins: {}", origins);
        }
        _ => {
            tracing::warn!(
                "CORS_ALLOWED_ORIGINS is unset or '*'; allowing any origin without credentials."
            );
        }
    }

    let state = AppState {
        db,
        jwt_secret: Arc::new(jwt_secret),
    };
    let app = app_router_with_cors(state, cors_origins.as_deref());
    let address = format!("{host}:{port}");
    let listener = tokio::net::TcpListener::bind(&address)
        .await
        .expect("Could not bind server");
    tracing::info!("Rust Rooms backend listening on http://{}", address);
    axum::serve(listener, app).await.expect("Server failed");
}
