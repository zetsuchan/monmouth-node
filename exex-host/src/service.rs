use crate::proto::*;
use reth_exex::ExExNotification;
use tokio::sync::broadcast;
use tonic::{Request, Response, Status};
use tracing::{debug, warn};

/// gRPC service implementation for ExEx host
pub struct ExExHostServiceImpl {
    notification_sender: broadcast::Sender<ExExNotification>,
}

impl ExExHostServiceImpl {
    pub fn new(notification_sender: broadcast::Sender<ExExNotification>) -> Self {
        Self { notification_sender }
    }
}

#[tonic::async_trait]
impl ex_ex_host_service_server::ExExHostService for ExExHostServiceImpl {
    type StreamHeadersStream = tokio_stream::wrappers::ReceiverStream<Result<Header, Status>>;
    type StreamBlocksStream = tokio_stream::wrappers::ReceiverStream<Result<Block, Status>>;
    type StreamReceiptsStream = tokio_stream::wrappers::ReceiverStream<Result<Receipt, Status>>;
    type StreamLogsStream = tokio_stream::wrappers::ReceiverStream<Result<Log, Status>>;

    async fn stream_headers(
        &self,
        _request: Request<StreamHeadersRequest>,
    ) -> Result<Response<Self::StreamHeadersStream>, Status> {
        let (tx, rx) = tokio::sync::mpsc::channel(100);
        let _rx_notifications = self.notification_sender.subscribe();
        
        tokio::spawn(async move {
            // Process notifications and send headers
            // This is a simplified implementation
            debug!("Started header stream");
        });
        
        Ok(Response::new(tokio_stream::wrappers::ReceiverStream::new(rx)))
    }

    async fn stream_blocks(
        &self,
        _request: Request<StreamBlocksRequest>,
    ) -> Result<Response<Self::StreamBlocksStream>, Status> {
        let (tx, rx) = tokio::sync::mpsc::channel(100);
        let _rx_notifications = self.notification_sender.subscribe();
        
        tokio::spawn(async move {
            debug!("Started block stream");
        });
        
        Ok(Response::new(tokio_stream::wrappers::ReceiverStream::new(rx)))
    }

    async fn stream_receipts(
        &self,
        _request: Request<StreamReceiptsRequest>,
    ) -> Result<Response<Self::StreamReceiptsStream>, Status> {
        let (tx, rx) = tokio::sync::mpsc::channel(100);
        let _rx_notifications = self.notification_sender.subscribe();
        
        tokio::spawn(async move {
            debug!("Started receipt stream");
        });
        
        Ok(Response::new(tokio_stream::wrappers::ReceiverStream::new(rx)))
    }

    async fn stream_logs(
        &self,
        _request: Request<StreamLogsRequest>,
    ) -> Result<Response<Self::StreamLogsStream>, Status> {
        let (tx, rx) = tokio::sync::mpsc::channel(100);
        let _rx_notifications = self.notification_sender.subscribe();
        
        tokio::spawn(async move {
            debug!("Started log stream");
        });
        
        Ok(Response::new(tokio_stream::wrappers::ReceiverStream::new(rx)))
    }

    async fn health_check(
        &self,
        _request: Request<HealthCheckRequest>,
    ) -> Result<Response<HealthCheckResponse>, Status> {
        Ok(Response::new(HealthCheckResponse {
            status: health_check_response::ServingStatus::Serving as i32,
        }))
    }
}