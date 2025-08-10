use crate::{ConsensusEvent, ConsensusInterface, EngineEvent};
use eyre::Result;
use tokio::sync::mpsc;
use tracing::{debug, warn};

/// Monmouth consensus interface for EigenLayer/AVS integration
pub struct MonmouthConsensusInterface {
    /// Channel to send events to consensus layer
    consensus_sender: mpsc::UnboundedSender<ConsensusEvent>,
    
    /// Channel to receive events from consensus layer
    engine_receiver: mpsc::UnboundedReceiver<EngineEvent>,
}

impl MonmouthConsensusInterface {
    /// Create new consensus interface
    pub fn new() -> (Self, mpsc::UnboundedReceiver<ConsensusEvent>, mpsc::UnboundedSender<EngineEvent>) {
        let (consensus_sender, consensus_receiver) = mpsc::unbounded_channel();
        let (engine_sender, engine_receiver) = mpsc::unbounded_channel();
        
        let interface = Self {
            consensus_sender,
            engine_receiver,
        };
        
        (interface, consensus_receiver, engine_sender)
    }
}

impl ConsensusInterface for MonmouthConsensusInterface {
    fn send_consensus_event(&self, event: ConsensusEvent) -> Result<()> {
        debug!(event = ?event, "Sending consensus event");
        
        self.consensus_sender
            .send(event)
            .map_err(|_| eyre::eyre!("Consensus receiver dropped"))?;
            
        Ok(())
    }
    
    fn recv_engine_events(&self) -> mpsc::Receiver<EngineEvent> {
        // This is a bit awkward because we need to return a Receiver but we own an UnboundedReceiver
        // In a real implementation, you'd structure this differently
        let (tx, rx) = mpsc::channel(100);
        rx
    }
}

/// Mock consensus interface for testing
#[cfg(test)]
pub struct MockConsensusInterface {
    events: std::sync::Mutex<Vec<ConsensusEvent>>,
}

#[cfg(test)]
impl MockConsensusInterface {
    pub fn new() -> Self {
        Self {
            events: std::sync::Mutex::new(Vec::new()),
        }
    }
    
    pub fn get_events(&self) -> Vec<ConsensusEvent> {
        self.events.lock().unwrap().clone()
    }
}

#[cfg(test)]
impl ConsensusInterface for MockConsensusInterface {
    fn send_consensus_event(&self, event: ConsensusEvent) -> Result<()> {
        self.events.lock().unwrap().push(event);
        Ok(())
    }
    
    fn recv_engine_events(&self) -> mpsc::Receiver<EngineEvent> {
        let (_, rx) = mpsc::channel(1);
        rx
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_primitives::B256;

    #[test]
    fn test_mock_consensus_interface() {
        let interface = MockConsensusInterface::new();
        
        let event = ConsensusEvent::BlockFinalized {
            block_hash: B256::from([1; 32]),
            block_number: 1,
        };
        
        interface.send_consensus_event(event.clone()).unwrap();
        
        let events = interface.get_events();
        assert_eq!(events.len(), 1);
        match &events[0] {
            ConsensusEvent::BlockFinalized { block_hash, block_number } => {
                assert_eq!(*block_hash, B256::from([1; 32]));
                assert_eq!(*block_number, 1);
            }
            _ => panic!("Wrong event type"),
        }
    }

    #[tokio::test]
    async fn test_monmouth_consensus_interface() {
        let (interface, mut consensus_rx, _engine_tx) = MonmouthConsensusInterface::new();
        
        let event = ConsensusEvent::ForkChoiceUpdated {
            head_hash: B256::from([1; 32]),
            safe_hash: B256::from([2; 32]),
            finalized_hash: B256::from([3; 32]),
        };
        
        interface.send_consensus_event(event.clone()).unwrap();
        
        let received = consensus_rx.recv().await.unwrap();
        match received {
            ConsensusEvent::ForkChoiceUpdated { head_hash, safe_hash, finalized_hash } => {
                assert_eq!(head_hash, B256::from([1; 32]));
                assert_eq!(safe_hash, B256::from([2; 32]));
                assert_eq!(finalized_hash, B256::from([3; 32]));
            }
            _ => panic!("Wrong event type"),
        }
    }
}