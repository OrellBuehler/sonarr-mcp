use rmcp::ServiceExt;
use sonarr_mcp::config::Config;
use sonarr_mcp::registry::{Ctx, CtxInner};
use sonarr_mcp::server::{build_registry, SonarrServer};
use sonarr_mcp::sonarr::client::SonarrClient;

#[tokio::main]
async fn main() {
    let config = match Config::from_env() {
        Ok(c) => c,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(1);
        }
    };

    let ctx = Ctx::new(CtxInner {
        client: SonarrClient::new(&config.base_url, &config.api_key),
    });
    let server = SonarrServer::new(build_registry(ctx));
    let result = async {
        let running = server.serve(rmcp::transport::stdio()).await?;
        running.waiting().await?;
        Ok::<_, Box<dyn std::error::Error>>(())
    }
    .await;
    if let Err(e) = result {
        eprintln!("Failed to start sonarr-mcp: {e}");
        std::process::exit(1);
    }
}
