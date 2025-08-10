use crate::{
    api::EngineApiImpl, consensus::MonmouthConsensusInterface, ConsensusEvent, EngineApiServer, EngineConfig, EngineEvent
};
use eyre::{Result, WrapErr};
use jsonrpsee::server::{ServerBuilder, ServerHandle};
use std::sync::Arc;
use tokio::sync::mpsc;
use tracing::{error, info, warn};

/// Engine service that runs the JSON-RPC server
pub struct EngineService {
    /// Configuration
    config: EngineConfig,
    
    /// JSON-RPC server handle
    server_handle: Option<ServerHandle>,
    
    /// Engine API implementation
    api: Arc<EngineApiImpl>,
    
    /// Consensus interface
    consensus: Arc<MonmouthConsensusInterface>,
}

impl EngineService {
    /// Create new engine service
    pub fn new(config: EngineConfig) -> Result<Self> {
        // Create consensus interface
        let (consensus, _consensus_rx, _engine_tx) = MonmouthConsensusInterface::new();
        let consensus = Arc::new(consensus);
        
        // Create API implementation
        let api = Arc::new(EngineApiImpl::new(consensus.clone()));
        
        Ok(Self {
            config,
            server_handle: None,
            api,
            consensus,
        })
    }
    
    /// Start the engine service
    pub async fn start(&mut self) -> Result<()> {
        info!(addr = %self.config.rpc_addr, "Starting Engine API service");
        
        let server = ServerBuilder::default()
            .build(self.config.rpc_addr)
            .await
            .wrap_err("Failed to create JSON-RPC server")?;
        
        let addr = server.local_addr()
            .wrap_err("Failed to get server address")?;
        
        let handle = server.start(self.api.clone().into_rpc());
        
        info!(addr = %addr, "Engine API service started");
        
        self.server_handle = Some(handle);
        Ok(())
    }
    
    /// Stop the engine service
    pub async fn stop(&mut self) -> Result<()> {
        if let Some(handle) = self.server_handle.take() {
            info!("Stopping Engine API service");
            handle.stop().await;
            info!("Engine API service stopped");
        }
        Ok(())
    }
    
    /// Get the consensus interface
    pub fn consensus(&self) -> Arc<MonmouthConsensusInterface> {
        self.consensus.clone()
    }
    
    /// Get the API implementation
    pub fn api(&self) -> Arc<EngineApiImpl> {
        self.api.clone()
    }
    
    /// Run the service event loop
    pub async fn run(mut self) -> Result<()> {
        // Start the service
        self.start().await?;
        
        // Wait for shutdown signal
        tokio::signal::ctrl_c().await.wrap_err("Failed to wait for shutdown signal")?;
        
        // Stop the service
        self.stop().await?;
        
        Ok(())
    }
}

impl Drop for EngineService {
    fn drop(&mut self) {
        if let Some(handle) = self.server_handle.take() {
            // Attempt graceful shutdown
            tokio::spawn(async move {
                handle.stop().await;
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn test_engine_service_creation() {
        let config = EngineConfig::default();
        let service = EngineService::new(config);
        assert!(service.is_ok());
        
        let service = service.unwrap();
        assert!(service.server_handle.is_none());
    }

    #[tokio::test]
    async fn test_engine_service_start_stop() {
        let mut config = EngineConfig::default();
        // Use a different port for testing to avoid conflicts
        config.rpc_addr = "127.0.0.1:0".parse().unwrap();
        
        let mut service = EngineService::new(config).unwrap();
        
        // Start the service
        let start_result = service.start().await;
        assert!(start_result.is_ok());
        assert!(service.server_handle.is_some());
        
        // Give it a moment to start
        tokio::time::sleep(Duration::from_millis(100)).await;
        
        // Stop the service
        let stop_result = service.stop().await;
        assert!(stop_result.is_ok());
        assert!(service.server_handle.is_none());
    }
}