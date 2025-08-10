# Changelog

All notable changes to the Monmouth Node project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2025-08-10

### Added
- Initial release of Monmouth Node - Reth-based Ethereum L1 with agent-aware processing
- **Core Architecture**: 8-crate workspace following "extend, don't fork" principle
- **NodeBuilder Integration**: Main binary using Reth's NodeBuilder pattern (no source modifications)
- **Agent-Aware Transaction Pool**: Pre-execution classification pipeline with intent recognition
- **Remote ExEx Host Service**: gRPC streaming service for blockchain data to remote ExEx modules
- **Engine API Integration**: Standard Engine API ready for EigenLayer/AVS consensus layers
- **TrieDB Storage Adapter**: Feature-gated stateless storage with witness generation support
- **Chain Configuration**: MonmouthChainSpec with Prague fork at genesis and 1 gwei min base fee
- **Custom EVM Factory**: Alloy-EVM integration with precompile support and fee enforcement
- **Primitives Library**: Chain-specific types for agent metadata and execution contexts

### Features
- ✨ **Agent Intent Classification**: ML-based transaction routing (EVM/SVM/Hybrid)
- 🔄 **Remote ExEx Support**: Seamless integration with existing SVM and RAG ExEx services  
- 🌳 **Optional Stateless Execution**: TrieDB backend with Merkle proof generation
- 🚀 **Prague Fork Ready**: All modern Ethereum features active from genesis
- 💰 **Custom Fee Market**: 1 gwei minimum base fee enforcement
- 📡 **Real-time Streaming**: Headers, blocks, receipts, and logs via gRPC
- 🔐 **Witness Generation**: Support for stateless transaction execution
- 🎯 **Confidence Scoring**: ML classification with fallback heuristics

### Technical Details
- **Reth Version**: v1.6.0 (latest stable)
- **Chain ID**: 42069 (Monmouth testnet)
- **Consensus**: Engine API compatible (EigenLayer/AVS ready)
- **Storage**: MDBX (default) + TrieDB (optional via `--features triedb`)
- **Languages**: Rust 2021 edition with async/await throughout
- **Protocols**: gRPC for ExEx communication, JSON-RPC for Engine API

### Architecture Benefits
- **Upstream Compatible**: Zero Reth source modifications, easy to follow updates
- **Modular ExEx**: Services run independently, can be updated without node restarts  
- **Standard APIs**: Engine API works with any consensus layer implementation
- **Extension Points**: All customizations via official Reth NodeBuilder APIs
- **Feature Gating**: Optional components don't affect core functionality

### Development
- **Workspace**: 8 focused crates with clear separation of concerns
- **Testing**: Unit tests across all crates with mock implementations
- **Documentation**: Comprehensive README with setup and configuration guides
- **Scripts**: Development utilities and testing helpers

### Known Limitations
- Dependency version conflicts between Reth and Alloy (resolution in progress)
- Remote ExEx services need manual connection to gRPC endpoints
- EigenLayer/AVS consensus integration requires external setup
- Full compilation pending dependency resolution

### Next Steps
- Resolve Reth/Alloy version compatibility issues
- Integration testing with existing SVM and RAG ExEx services
- EigenLayer/AVS consensus layer integration
- Production deployment and performance optimization