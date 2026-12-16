mod apollo;
mod aqi;
mod config;
mod metrics;

use anyhow::Result;
use axum::{Router, routing::get};
use clap::Parser;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, RwLock};
use tokio::time::interval;
use tracing::{debug, error, info, warn};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use crate::apollo::ApolloClient;
use crate::config::Config;
use crate::metrics::Metrics;

type SharedMetrics = Arc<RwLock<String>>;
type DeviceClients = Arc<Mutex<HashMap<String, (ApolloClient, String)>>>;

#[tokio::main]
async fn main() -> Result<()> {
    // Parse configuration
    let config = Config::parse();

    // Initialize logging
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| config.log_level.clone().into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    info!("Starting Apollo Air-1 Prometheus Exporter");
    info!("Monitoring {} devices", config.hosts.len());
    info!("Metrics port: {}", config.port);
    info!("Poll interval: {}s", config.poll_interval);

    // Initialize metrics
    let metrics = Arc::new(Metrics::new()?);
    let shared_metrics: SharedMetrics = Arc::new(RwLock::new(String::new()));

    // Every configured device is polled, reachable at startup or not, so one
    // that is down reports apollo_air1_device_up 0 and recovers on its own.
    let device_clients: DeviceClients = Arc::new(Mutex::new(
        register_devices(
            config.get_device_names(),
            config.http_timeout_duration(),
            &metrics,
        )
        .await?,
    ));

    // Start polling task
    let poll_metrics = metrics.clone();
    let poll_shared_metrics = shared_metrics.clone();
    let poll_interval = config.poll_interval_duration();
    let poll_clients = device_clients.clone();

    tokio::spawn(async move {
        let mut interval = interval(poll_interval);
        interval.tick().await; // First tick completes immediately

        loop {
            interval.tick().await;

            let clients = poll_clients.lock().await;
            for (host, (client, device_name)) in clients.iter() {
                match client.get_status(device_name).await {
                    Ok(status) => {
                        debug!(
                            "Successfully fetched status from {} ({})",
                            device_name, host
                        );

                        if let Err(e) = poll_metrics.update_device(host, &status) {
                            error!("Failed to update metrics for {}: {}", device_name, e);
                            continue;
                        }
                    }
                    Err(e) => {
                        warn!(
                            "Failed to fetch status from {} ({}): {}",
                            device_name, host, e
                        );
                        poll_metrics.mark_device_down(device_name, host);
                    }
                }
            }

            drop(clients);

            // Gather all metrics
            match poll_metrics.gather() {
                Ok(metrics_text) => {
                    let mut metrics_guard = poll_shared_metrics.write().await;
                    *metrics_guard = metrics_text;
                }
                Err(e) => {
                    error!("Failed to gather metrics: {}", e);
                }
            }
        }
    });

    // Initialize HTTP server
    let app = Router::new()
        .route("/metrics", get(metrics_handler))
        .route("/health", get(health_handler))
        .route("/", get(root_handler))
        .with_state(shared_metrics);

    let addr = config.metrics_bind_address();
    info!("Starting metrics server on {}", &addr);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

/// Creates a client for every configured device and marks the ones that do
/// not answer the startup probe as down; the poll loop keeps retrying them.
async fn register_devices(
    devices: Vec<(String, String)>,
    timeout: Duration,
    metrics: &Metrics,
) -> Result<HashMap<String, (ApolloClient, String)>> {
    let mut clients = HashMap::new();
    for (host, name) in devices {
        let client = ApolloClient::new(host.clone(), timeout)?;
        match client.test_connection().await {
            Ok(true) => info!("Added device: {} at {}", name, host),
            Ok(false) => {
                warn!(
                    "Device {} at {} is not responding; polling it anyway",
                    name, host
                );
                metrics.mark_device_down(&name, &host);
            }
            Err(e) => {
                warn!(
                    "Failed to connect to device {} at {}: {}; polling it anyway",
                    name, host, e
                );
                metrics.mark_device_down(&name, &host);
            }
        }
        clients.insert(host, (client, name));
    }
    Ok(clients)
}

async fn metrics_handler(
    axum::extract::State(metrics): axum::extract::State<SharedMetrics>,
) -> String {
    let metrics_guard = metrics.read().await;
    metrics_guard.clone()
}

async fn health_handler() -> &'static str {
    "OK"
}

async fn root_handler() -> &'static str {
    "Apollo Air-1 Prometheus Exporter\n\nEndpoints:\n  /metrics - Prometheus metrics\n  /health  - Health check\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use std::sync::Arc;
    use tokio::sync::RwLock;
    use tower::ServiceExt;

    fn create_test_app() -> Router {
        let shared_metrics: SharedMetrics = Arc::new(RwLock::new(
            "# HELP apollo_air1_device_up Whether device is up\n# TYPE apollo_air1_device_up gauge\napollo_air1_device_up{device=\"test\"} 1\n"
                .to_string(),
        ));

        Router::new()
            .route("/metrics", get(metrics_handler))
            .route("/health", get(health_handler))
            .route("/", get(root_handler))
            .with_state(shared_metrics)
    }

    #[tokio::test]
    async fn unreachable_device_is_polled_and_reported_down() {
        let metrics = Metrics::new().unwrap();
        // Port 9 (discard) on loopback refuses the connection at once.
        let host = "http://127.0.0.1:9".to_string();
        let clients = register_devices(
            vec![(host.clone(), "Bedroom".to_string())],
            Duration::from_secs(1),
            &metrics,
        )
        .await
        .unwrap();

        assert!(
            clients.contains_key(&host),
            "an unreachable device must stay in the poll set"
        );
        let output = metrics.gather().unwrap();
        assert!(
            output
                .contains(r#"apollo_air1_device_up{device="Bedroom",host="http://127.0.0.1:9"} 0"#),
            "an unreachable device must report device_up 0:\n{output}"
        );
    }

    #[tokio::test]
    async fn test_health_handler() {
        let app = create_test_app();

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);

        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(body, "OK");
    }

    #[tokio::test]
    async fn test_root_handler() {
        let app = create_test_app();

        let response = app
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);

        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body_str = String::from_utf8(body.to_vec()).unwrap();
        assert!(body_str.contains("Apollo Air-1 Prometheus Exporter"));
        assert!(body_str.contains("/metrics"));
        assert!(body_str.contains("/health"));
    }

    #[tokio::test]
    async fn test_metrics_handler() {
        let app = create_test_app();

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/metrics")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);

        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body_str = String::from_utf8(body.to_vec()).unwrap();
        assert!(body_str.contains("apollo_air1_device_up"));
        assert!(body_str.contains("test"));
    }
}
