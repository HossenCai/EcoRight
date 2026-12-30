mod handlers;
mod llm;
mod models;
mod rules;
mod services;

use axum::{extract::DefaultBodyLimit, response::Redirect, routing::get, Router};
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::{
    cors::{Any, CorsLayer},
    services::{ServeDir, ServeFile},
    set_header::SetResponseHeaderLayer,
    trace::TraceLayer,
};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use handlers::admin_images;
use handlers::admin_rules;
use handlers::auth::AdminAuth;
use handlers::batch;
use handlers::classification;
use handlers::dataset as dataset_handler;
use handlers::history;
use handlers::rules as rules_handler;
use handlers::upload;
use llm::client::LlmClientFactory;
use rules::{spawn_watcher, RuleEngine};
use services::{DatasetService, StorageService};

/// Largest request body the server accepts.
///
/// Axum's default is 2 MB, which a phone photo easily exceeds. When the limit
/// is hit mid-upload the server answers 400 while the client is still sending
/// the body, and URLSession reports that aborted upload as a network error —
/// so the limit must comfortably clear a full-resolution photo.
const MAX_REQUEST_BODY_BYTES: usize = 25 * 1024 * 1024;

fn admin_routes(directory: &str) -> Router {
    Router::new()
        .route("/admin", get(|| async { Redirect::permanent("/admin/") }))
        .nest_service("/admin/", ServeDir::new(directory))
}

#[tokio::main]
async fn main() {
    // Initialize tracing
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "ecoright_api=debug,tower_http=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let port = std::env::var("ECORIGHT_PORT")
        .or_else(|_| std::env::var("PORT"))
        .unwrap_or_else(|_| "3006".to_string())
        .parse::<u16>()
        .expect("ECORIGHT_PORT must be a valid port");
    let bind = std::env::var("ECORIGHT_BIND").unwrap_or_else(|_| "127.0.0.1".to_string());
    let addr = SocketAddr::new(
        bind.parse()
            .expect("ECORIGHT_BIND must be a valid IP address"),
        port,
    );
    let admin_auth = AdminAuth::from_env(addr.ip()).expect("Invalid admin configuration");
    if !admin_auth.enabled() {
        tracing::warn!("Admin authentication explicitly disabled for local development");
    }

    // Runtime data lives under ECORIGHT_DATA_DIR (default: current directory).
    let data_dir = std::env::var("ECORIGHT_DATA_DIR").unwrap_or_else(|_| ".".to_string());

    // Initialize storage service
    let storage =
        Arc::new(StorageService::new(&data_dir).expect("Failed to initialize storage service"));

    // Initialize dataset service (training data pipeline)
    let dataset =
        Arc::new(DatasetService::new(&data_dir).expect("Failed to initialize dataset service"));
    tracing::info!(
        "Dataset store initialized at {} (store unconsented: {})",
        dataset.data_root().display(),
        dataset.store_unconsented()
    );

    // Initialize rule engine. Bundled markdown is the seed; once an operator
    // saves changes, the writable JSON store under settings/ is authoritative.
    let rules_dir = std::env::var("ECORIGHT_RULES_DIR").unwrap_or_else(|_| "./rules".to_string());
    let rules_store = format!("{}/settings/rules.json", data_dir.trim_end_matches('/'));
    let rule_engine = Arc::new(
        RuleEngine::new(&rules_dir, &rules_store).expect("Failed to initialize rule engine"),
    );

    // Spawn file watcher for hot reload of the bundled markdown files. The
    // admin API updates the in-memory set directly, so this is only needed
    // when the directory exists (e.g. mounted into a container).
    let _watcher_handle = if std::path::Path::new(&rules_dir).exists() {
        spawn_watcher(rule_engine.clone()).ok()
    } else {
        tracing::warn!(
            rules_dir,
            "Rules directory not found; using the prompt fallback"
        );
        None
    };

    tracing::info!(
        "Rule engine initialized with {} rules",
        rule_engine.get_all_rules().len()
    );

    // Initialize LLM client (a single endpoint, or a pool when LLM_POOL_ENABLED=1)
    let (llm_client, llm_pool) =
        LlmClientFactory::from_env_with_pool().expect("Failed to initialize LLM client");

    tracing::info!("LLM client initialized");

    // Build application routes
    let app = Router::new()
        // API routes
        .merge(upload::routes(storage.clone()))
        .merge(rules_handler::routes(rule_engine.clone()))
        .merge(admin_rules::routes(
            rule_engine.clone(),
            admin_auth.clone(),
        ))
        .merge(admin_images::routes(storage.clone(), admin_auth.clone()))
        .merge(classification::routes(
            storage.clone(),
            dataset.clone(),
            llm_client.clone(),
            rule_engine.clone(),
        ))
        .merge(batch::routes(
            storage.clone(),
            llm_client.clone(),
            rule_engine.clone(),
        ))
        .merge(history::routes(storage.clone(), dataset.clone()))
        .merge(dataset_handler::routes(dataset_handler::DatasetState::new(
            dataset.clone(),
            rule_engine.clone(),
            llm_pool.clone(),
            admin_auth,
        )))
        // Uploaded images are never served as a directory; consumers use the
        // session-scoped history image endpoint and admins use
        // /api/admin/images/:file_id. This also keeps metadata.json and the
        // per-image JSON sidecars (which contain prompts and records) private.
        // Health check
        .route("/health", get(|| async { "OK" }))
        // Both app stores require a publicly reachable privacy policy. Serving
        // it from the API host keeps the URL stable and lets the mobile app
        // link to it without a separate static host.
        .route_service("/privacy", ServeFile::new("web/privacy.html"))
        // Only the admin UI belongs on the API server; unknown paths stay 404.
        .merge(admin_routes("web/admin"))
        // Must be applied before the request reaches the multipart extractors.
        .layer(DefaultBodyLimit::max(MAX_REQUEST_BODY_BYTES))
        .layer(SetResponseHeaderLayer::overriding(
            axum::http::header::CACHE_CONTROL,
            axum::http::HeaderValue::from_static("no-cache, no-store, must-revalidate"),
        ))
        // CORS
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        )
        // Tracing
        .layer(TraceLayer::new_for_http().make_span_with(|request: &axum::http::Request<axum::body::Body>| {
            // Never record URI queries or headers: image URLs may contain a
            // session capability. Keep this true even when debug logs are enabled.
            tracing::info_span!("http_request", method = %request.method(), path = %request.uri().path())
        }));

    // Run server
    tracing::info!("Server running on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn admin_static_routes_do_not_serve_consumer_files() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        // Cargo runs package tests from the crate directory.
        let app = admin_routes("../../web/admin");
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        let response = client.get(format!("{base}/admin")).send().await.unwrap();
        assert_eq!(response.status(), 308);
        assert_eq!(response.headers()["location"], "/admin/");
        for path in [
            "/admin/",
            "/admin/index.html",
            "/admin/admin.js",
            "/admin/admin.css",
            "/admin/favicon.svg",
        ] {
            let response = client.get(format!("{base}{path}")).send().await.unwrap();
            assert_eq!(response.status(), 200, "{path}");
            assert!(!response.bytes().await.unwrap().is_empty(), "{path}");
        }
        for path in [
            "/",
            "/index.html",
            "/assets/app.js",
            "/admin/assets/app.js",
            "/admin/%2e%2e/index.html",
            "/admin/%2e%2e%2fassets/app.js",
            "/admin/missing.js",
        ] {
            for method in [reqwest::Method::GET, reqwest::Method::HEAD] {
                let response = client
                    .request(method, format!("{base}{path}"))
                    .send()
                    .await
                    .unwrap();
                assert_eq!(response.status(), 404, "{path}");
            }
        }
        server.abort();
    }
}
