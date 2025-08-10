use crate::proto::{Header, Block, Receipt, Log};
use futures::Stream;
use std::pin::Pin;
use tonic::Status;

/// Header stream type
pub type HeaderStream = Pin<Box<dyn Stream<Item = Result<Header, Status>> + Send>>;

/// Block stream type
pub type BlockStream = Pin<Box<dyn Stream<Item = Result<Block, Status>> + Send>>;

/// Receipt stream type
pub type ReceiptStream = Pin<Box<dyn Stream<Item = Result<Receipt, Status>> + Send>>;

/// Log stream type
pub type LogStream = Pin<Box<dyn Stream<Item = Result<Log, Status>> + Send>>;