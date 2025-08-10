use eyre::{Result, WrapErr};
use reth_exex::{ExExContext, ExExEvent, ExExNotification};
use reth_primitives::{Block, Header, Receipt, TransactionSigned, Log};
use std::{net::SocketAddr, sync::Arc};
use tokio::sync::{broadcast, mpsc};
use tokio_stream::{Stream, StreamExt};
use tonic::transport::Server;
use tracing::{debug, error, info, warn};

pub mod service;
pub mod stream;
pub mod conversion;

// Include the generated gRPC code
pub mod proto {
    tonic::include_proto!("monmouth.exex.host");
}

pub use service::ExExHostServiceImpl;
pub use stream::{BlockStream, HeaderStream, LogStream, ReceiptStream};
pub use conversion::{convert_header, convert_block, convert_receipt, convert_log};

/// Configuration for the ExEx host service
#[derive(Debug, Clone)]
pub struct ExExHostConfig {
    /// gRPC server address
    pub server_addr: SocketAddr,
    
    /// Maximum concurrent streams
    pub max_concurrent_streams: usize,
    
    /// Stream buffer size
    pub stream_buffer_size: usize,
    
    /// Enable metrics
    pub enable_metrics: bool,
}

impl Default for ExExHostConfig {
    fn default() -> Self {
        Self {
            server_addr: "127.0.0.1:50051".parse().unwrap(),
            max_concurrent_streams: 100,
            stream_buffer_size: 1000,
            enable_metrics: true,
        }
    }
}

/// ExEx host that runs a gRPC server to stream blockchain data to remote ExEx modules
pub struct ExExHost {
    /// Configuration
    config: ExExHostConfig,
    
    /// Notification sender for broadcasting blockchain events
    notification_sender: broadcast::Sender<ExExNotification>,
    
    /// Service implementation
    service: Arc<ExExHostServiceImpl>,
}

impl ExExHost {
    /// Create new ExEx host
    pub fn new(config: ExExHostConfig) -> Self {
        let (notification_sender, _) = broadcast::channel(config.stream_buffer_size);
        let service = Arc::new(ExExHostServiceImpl::new(notification_sender.clone()));
        
        Self {
            config,
            notification_sender,
            service,
        }
    }
    
    /// Start the ExEx host server
    pub async fn start(self) -> Result<()> {
        info!(addr = %self.config.server_addr, "Starting ExEx host service");
        
        let service = proto::ex_ex_host_service_server::ExExHostServiceServer::new(self.service);
        
        Server::builder()
            .add_service(service)
            .serve(self.config.server_addr)
            .await
            .wrap_err("Failed to start ExEx host server")?;
            
        Ok(())
    }
    
    /// Send notification to all connected ExEx modules
    pub fn notify(&self, notification: ExExNotification) -> Result<()> {
        debug!(
            block_height = notification.committed_chain.as_ref().map(|chain| chain.tip().number),
            "Broadcasting ExEx notification"
        );
        
        self.notification_sender
            .send(notification)
            .map_err(|_| eyre::eyre!("No ExEx subscribers"))?;
            
        Ok(())
    }
    
    /// Get a receiver for notifications (for testing)
    pub fn subscribe(&self) -> broadcast::Receiver<ExExNotification> {
        self.notification_sender.subscribe()
    }
    
    /// Get current subscriber count
    pub fn subscriber_count(&self) -> usize {
        self.notification_sender.receiver_count()
    }
}

/// Create an ExEx that forwards notifications to the host
pub async fn create_forwarder_exex(
    ctx: ExExContext<impl reth_provider::StateProviderFactory>,
    host_sender: broadcast::Sender<ExExNotification>,
) -> Result<()> {
    let mut notifications = ctx.notifications;
    
    info!("Starting ExEx notification forwarder");
    
    while let Some(notification) = notifications.recv().await {
        debug!(
            block_height = notification.committed_chain.as_ref().map(|chain| chain.tip().number),
            "Received ExEx notification"
        );
        
        // Forward the notification to the host
        if let Err(e) = host_sender.send(notification.clone()) {
            warn!(error = %e, "Failed to forward notification to host");
        }
        
        // Send acknowledgment back to Reth
        if let Some(committed_chain) = notification.committed_chain.as_ref() {
            if let Err(e) = ctx.events.send(ExExEvent::FinishedHeight(committed_chain.tip().number)) {
                error!(error = %e, "Failed to send ExEx event");
                break;
            }
        }
    }
    
    info!("ExEx notification forwarder stopped");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn test_exex_host_config_default() {
        let config = ExExHostConfig::default();
        assert_eq!(config.server_addr.port(), 50051);
        assert_eq!(config.max_concurrent_streams, 100);
        assert_eq!(config.stream_buffer_size, 1000);
        assert!(config.enable_metrics);
    }

    #[tokio::test]
    async fn test_exex_host_creation() {
        let config = ExExHostConfig::default();
        let host = ExExHost::new(config);
        
        assert_eq!(host.subscriber_count(), 0);
        
        // Test subscription
        let _rx = host.subscribe();
        assert_eq!(host.subscriber_count(), 1);
    }

    #[tokio::test]
    async fn test_notification_broadcast() {
        let config = ExExHostConfig::default();
        let host = ExExHost::new(config);
        
        let mut rx = host.subscribe();
        
        // Create a dummy notification
        let notification = ExExNotification {
            committed_chain: None,
            reverted_chain: None,
        };
        
        // Send notification
        let result = host.notify(notification.clone());
        assert!(result.is_ok());
        
        // Receive notification
        let received = tokio::time::timeout(Duration::from_millis(100), rx.recv()).await;
        assert!(received.is_ok());
        
        let received_notification = received.unwrap().unwrap();
        assert_eq!(received_notification.committed_chain, notification.committed_chain);
        assert_eq!(received_notification.reverted_chain, notification.reverted_chain);
    }
}
