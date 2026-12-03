//! `fashionablyquick-server`: the sync relay.
//!
//! ```text
//! fashionablyquick-server              run the server (settings from environment variables)
//! fashionablyquick-server healthcheck  exit 0 if the local server answers /healthz (for Docker)
//! fashionablyquick-server self-update-helper <container>
//!                                      replace <container> with one on this image (see selfupdate.rs)
//! fashionablyquick-server --version
//! ```

use fq_server::config::Config;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

fn healthcheck() -> i32 {
    let port = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(3000);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let ok = (|| -> std::io::Result<bool> {
        let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(3))?;
        s.set_read_timeout(Some(Duration::from_secs(3)))?;
        s.write_all(b"GET /readyz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
        let mut buf = [0u8; 32];
        let n = s.read(&mut buf)?;
        Ok(buf[..n].starts_with(b"HTTP/1.1 200"))
    })();
    if matches!(ok, Ok(true)) { 0 } else { 1 }
}

#[tokio::main]
async fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("healthcheck") => std::process::exit(healthcheck()),
        Some("self-update-helper") => {
            let Some(id) = std::env::args().nth(2) else {
                eprintln!("usage: fashionablyquick-server self-update-helper <container>");
                std::process::exit(2);
            };
            let socket =
                std::env::var("DOCKER_SOCKET").unwrap_or_else(|_| "/var/run/docker.sock".into());
            let data = std::env::var("DATA_DIR").unwrap_or_else(|_| "/data".into());
            let d = fq_server::docker::Docker::new(socket);
            match fq_server::selfupdate::run_helper(
                &d,
                &id,
                std::path::Path::new(&data),
                Duration::from_secs(120),
            )
            .await
            {
                Ok(()) => println!("updated"),
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
            return;
        }
        Some("--version" | "-V") => {
            println!("fashionablyquick-server {}", fq_core::VERSION);
            return;
        }
        Some(other) if other != "serve" => {
            eprintln!("Unknown command: {other}. Run without arguments to start the server.");
            std::process::exit(2);
        }
        _ => {}
    }
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let cfg = match Config::from_env() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let addr = SocketAddr::new(cfg.host, cfg.port);
    let state = match fq_server::AppState::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    if state.legacy_available() {
        tracing::info!(
            "found a 0.1.0 closet volume; its accounts can download their closets at /migrate"
        );
    }
    // Housekeeping: expire tokens and challenges.
    let sweeper = state.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(600)).await;
            let _ = sweeper.with_db(|c| Ok(fq_server::db::sweep(c)?)).await;
        }
    });
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("can't listen on {addr}: {e}");
            std::process::exit(1);
        }
    };
    tracing::info!(
        "FashionablyQuick server {} listening on {addr}",
        fq_core::VERSION
    );
    let app = fq_server::app(state).into_make_service_with_connect_info::<SocketAddr>();
    if let Err(e) = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown())
        .await
    {
        eprintln!("server error: {e}");
        std::process::exit(1);
    }
}

async fn shutdown() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! { _ = ctrl_c => {}, _ = term => {} }
    tracing::info!("shutting down");
}
