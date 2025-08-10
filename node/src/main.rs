use color_eyre::eyre::Result;
use reth::builder::NodeBuilder;
use tracing::{info, warn};

// Import our custom components
use chain_config::MonmouthChainSpec;
use evm::MonmouthEvmFactory;
use txpool::AgentAwarePool;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize error reporting and tracing
    color_eyre::install()?;
    
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    info!("Starting Monmouth Node");

    // Load chain specification
    let spec = MonmouthChainSpec::load_or_default()?;
    info!("Loaded chain spec: chain_id={}", spec.chain_id());

    // Build the node using Reth's NodeBuilder pattern
    let node = NodeBuilder::default()
        .with_chain_spec(spec.into())
        .with_evm_factory(MonmouthEvmFactory::new())
        .with_tx_pool(AgentAwarePool::new())
        .launch()
        .await?;

    info!("Monmouth node launched successfully");

    // Wait for the node to exit gracefully
    node.wait_for_exit().await;
    
    info!("Monmouth node shut down");
    Ok(())
}
