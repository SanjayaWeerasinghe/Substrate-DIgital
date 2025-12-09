//! RPC interface for the Digital Notarized Contract pallet.

use jsonrpsee::{
	core::{async_trait, RpcResult},
	proc_macros::rpc,
	types::error::{CallError, ErrorCode, ErrorObject},
};
use sp_api::ProvideRuntimeApi;
use sp_blockchain::HeaderBackend;
use sp_runtime::{generic::BlockId, traits::Block as BlockT};
use std::sync::Arc;
use codec::Codec;
use sp_rpc::number::NumberOrHex;

// Re-export types from the pallet
pub use pallet_digital_notarized_contract::{ContractInfo, ContractStatus, SignatureRecord};

/// Digital Notarized Contract RPC API
#[rpc(client, server)]
pub trait DigitalNotarizedContractApi<BlockHash, AccountId, Hash, BlockNumber> {
	/// Get all contracts for a specific account
	#[method(name = "digitalNotarizedContract_getContractsByPublicKey")]
	async fn get_contracts_by_public_key(
		&self,
		account_id: AccountId,
		at: Option<BlockHash>,
	) -> RpcResult<Vec<ContractInfo<AccountId, Hash, BlockNumber>>>;

	/// Check contract validity and get details for authorized parties
	#[method(name = "digitalNotarizedContract_checkContractValidity")]
	async fn check_contract_validity(
		&self,
		contract_hash: Hash,
		caller: AccountId,
		at: Option<BlockHash>,
	) -> RpcResult<Option<ContractInfo<AccountId, Hash, BlockNumber>>>;

	/// Check if caller is a valid party for the contract
	#[method(name = "digitalNotarizedContract_isValidParty")]
	async fn is_valid_party(
		&self,
		contract_hash: Hash,
		caller: AccountId,
		at: Option<BlockHash>,
	) -> RpcResult<bool>;

	/// Get contract by ID
	#[method(name = "digitalNotarizedContract_getContractById")]
	async fn get_contract_by_id(
		&self,
		contract_id: NumberOrHex,
		at: Option<BlockHash>,
	) -> RpcResult<Option<ContractInfo<AccountId, Hash, BlockNumber>>>;

	/// Get contract by hash
	#[method(name = "digitalNotarizedContract_getContractByHash")]
	async fn get_contract_by_hash(
		&self,
		contract_hash: Hash,
		at: Option<BlockHash>,
	) -> RpcResult<Option<ContractInfo<AccountId, Hash, BlockNumber>>>;

	/// Get total number of contracts
	#[method(name = "digitalNotarizedContract_getTotalContracts")]
	async fn get_total_contracts(&self, at: Option<BlockHash>) -> RpcResult<u64>;

	/// Get contract statistics (total, active, completed)
	#[method(name = "digitalNotarizedContract_getContractStatistics")]
	async fn get_contract_statistics(&self, at: Option<BlockHash>) -> RpcResult<(u64, u64, u64)>;

	/// Get contracts by status
	#[method(name = "digitalNotarizedContract_getContractsByStatus")]
	async fn get_contracts_by_status(
		&self,
		status: u8,
		limit: u32,
		at: Option<BlockHash>,
	) -> RpcResult<Vec<ContractInfo<AccountId, Hash, BlockNumber>>>;

	/// Get signature details for a contract
	#[method(name = "digitalNotarizedContract_getContractSignatures")]
	async fn get_contract_signatures(
		&self,
		contract_hash: Hash,
		caller: AccountId,
		at: Option<BlockHash>,
	) -> RpcResult<Option<Vec<SignatureRecord<AccountId, BlockNumber>>>>;

	/// Check if a specific party has signed a contract
	#[method(name = "digitalNotarizedContract_hasPartySigned")]
	async fn has_party_signed(
		&self,
		contract_hash: Hash,
		party: AccountId,
		at: Option<BlockHash>,
	) -> RpcResult<bool>;

	/// Get contracts requiring attention from a specific party
	#[method(name = "digitalNotarizedContract_getPendingContractsForParty")]
	async fn get_pending_contracts_for_party(
		&self,
		party: AccountId,
		at: Option<BlockHash>,
	) -> RpcResult<Vec<ContractInfo<AccountId, Hash, BlockNumber>>>;
}

/// Runtime API trait for the Digital Notarized Contract pallet
sp_api::decl_runtime_apis! {
	/// The API to interact with Digital Notarized Contract pallet.
	pub trait DigitalNotarizedContractRuntimeApi<AccountId, Hash, BlockNumber> where
		AccountId: Codec,
		Hash: Codec,
		BlockNumber: Codec,
	{
		/// Get all contracts for a specific account
		fn get_contracts_by_public_key(account_id: AccountId) -> Vec<ContractInfo<AccountId, Hash, BlockNumber>>;

		/// Check contract validity and get details
		fn check_contract_validity(contract_hash: Hash, caller: AccountId) -> Option<ContractInfo<AccountId, Hash, BlockNumber>>;

		/// Check if caller is a valid party
		fn is_valid_party(contract_hash: Hash, caller: AccountId) -> bool;

		/// Get contract by ID
		fn get_contract_by_id(contract_id: u64) -> Option<ContractInfo<AccountId, Hash, BlockNumber>>;

		/// Get contract by hash
		fn get_contract_by_hash(contract_hash: Hash) -> Option<ContractInfo<AccountId, Hash, BlockNumber>>;

		/// Get total number of contracts
		fn get_total_contracts() -> u64;

		/// Get contract statistics
		fn get_contract_statistics() -> (u64, u64, u64);

		/// Get contracts by status
		fn get_contracts_by_status(status: ContractStatus, limit: u32) -> Vec<ContractInfo<AccountId, Hash, BlockNumber>>;

		/// Get contract signatures
		fn get_contract_signatures(contract_hash: Hash, caller: AccountId) -> Option<Vec<SignatureRecord<AccountId, BlockNumber>>>;

		/// Check if party has signed
		fn has_party_signed(contract_hash: Hash, party: AccountId) -> bool;

		/// Get pending contracts for party
		fn get_pending_contracts_for_party(party: AccountId) -> Vec<ContractInfo<AccountId, Hash, BlockNumber>>;
	}
}

/// RPC implementation
pub struct DigitalNotarizedContractRpc<C, Block> {
	/// Shared reference to the client.
	client: Arc<C>,
	_marker: std::marker::PhantomData<Block>,
}

impl<C, Block> DigitalNotarizedContractRpc<C, Block> {
	/// Create new `DigitalNotarizedContractRpc` instance with the given reference to the client.
	pub fn new(client: Arc<C>) -> Self {
		Self { client, _marker: Default::default() }
	}
}

#[async_trait]
impl<C, Block, AccountId, Hash, BlockNumber>
	DigitalNotarizedContractApiServer<Block::Hash, AccountId, Hash, BlockNumber>
	for DigitalNotarizedContractRpc<C, Block>
where
	Block: BlockT,
	C: Send + Sync + 'static + ProvideRuntimeApi<Block> + HeaderBackend<Block>,
	C::Api: DigitalNotarizedContractRuntimeApi<Block, AccountId, Hash, BlockNumber>,
	AccountId: Clone + std::fmt::Display + Codec + Send + 'static,
	Hash: Clone + std::fmt::Display + Codec + Send + 'static,
	BlockNumber: Clone + std::fmt::Display + Codec + Send + 'static,
{
	async fn get_contracts_by_public_key(
		&self,
		account_id: AccountId,
		at: Option<Block::Hash>,
	) -> RpcResult<Vec<ContractInfo<AccountId, Hash, BlockNumber>>> {
		let api = self.client.runtime_api();
		let at = at.unwrap_or_else(|| self.client.info().best_hash);

		api.get_contracts_by_public_key(at, account_id)
			.map_err(runtime_error_into_rpc_err)
	}

	async fn check_contract_validity(
		&self,
		contract_hash: Hash,
		caller: AccountId,
		at: Option<Block::Hash>,
	) -> RpcResult<Option<ContractInfo<AccountId, Hash, BlockNumber>>> {
		let api = self.client.runtime_api();
		let at = at.unwrap_or_else(|| self.client.info().best_hash);

		api.check_contract_validity(at, contract_hash, caller)
			.map_err(runtime_error_into_rpc_err)
	}

	async fn is_valid_party(
		&self,
		contract_hash: Hash,
		caller: AccountId,
		at: Option<Block::Hash>,
	) -> RpcResult<bool> {
		let api = self.client.runtime_api();
		let at = at.unwrap_or_else(|| self.client.info().best_hash);

		api.is_valid_party(at, contract_hash, caller)
			.map_err(runtime_error_into_rpc_err)
	}

	async fn get_contract_by_id(
		&self,
		contract_id: NumberOrHex,
		at: Option<Block::Hash>,
	) -> RpcResult<Option<ContractInfo<AccountId, Hash, BlockNumber>>> {
		let api = self.client.runtime_api();
		let at = at.unwrap_or_else(|| self.client.info().best_hash);

		let id: u64 = contract_id.into();
		api.get_contract_by_id(at, id)
			.map_err(runtime_error_into_rpc_err)
	}

	async fn get_contract_by_hash(
		&self,
		contract_hash: Hash,
		at: Option<Block::Hash>,
	) -> RpcResult<Option<ContractInfo<AccountId, Hash, BlockNumber>>> {
		let api = self.client.runtime_api();
		let at = at.unwrap_or_else(|| self.client.info().best_hash);

		api.get_contract_by_hash(at, contract_hash)
			.map_err(runtime_error_into_rpc_err)
	}

	async fn get_total_contracts(&self, at: Option<Block::Hash>) -> RpcResult<u64> {
		let api = self.client.runtime_api();
		let at = at.unwrap_or_else(|| self.client.info().best_hash);

		api.get_total_contracts(at)
			.map_err(runtime_error_into_rpc_err)
	}

	async fn get_contract_statistics(&self, at: Option<Block::Hash>) -> RpcResult<(u64, u64, u64)> {
		let api = self.client.runtime_api();
		let at = at.unwrap_or_else(|| self.client.info().best_hash);

		api.get_contract_statistics(at)
			.map_err(runtime_error_into_rpc_err)
	}

	async fn get_contracts_by_status(
		&self,
		status: u8,
		limit: u32,
		at: Option<Block::Hash>,
	) -> RpcResult<Vec<ContractInfo<AccountId, Hash, BlockNumber>>> {
		let api = self.client.runtime_api();
		let at = at.unwrap_or_else(|| self.client.info().best_hash);

		let contract_status = match status {
			0 => ContractStatus::Initiated,
			1 => ContractStatus::FirstPartySigned,
			2 => ContractStatus::SecondPartySigned,
			3 => ContractStatus::BothPartiesSigned,
			4 => ContractStatus::Completed,
			5 => ContractStatus::Deactivated,
			_ => return Err(CallError::Custom(ErrorObject::owned(
				ErrorCode::InvalidParams.code(),
				"Invalid contract status",
				None::<()>,
			)).into()),
		};

		api.get_contracts_by_status(at, contract_status, limit)
			.map_err(runtime_error_into_rpc_err)
	}

	async fn get_contract_signatures(
		&self,
		contract_hash: Hash,
		caller: AccountId,
		at: Option<Block::Hash>,
	) -> RpcResult<Option<Vec<SignatureRecord<AccountId, BlockNumber>>>> {
		let api = self.client.runtime_api();
		let at = at.unwrap_or_else(|| self.client.info().best_hash);

		api.get_contract_signatures(at, contract_hash, caller)
			.map_err(runtime_error_into_rpc_err)
	}

	async fn has_party_signed(
		&self,
		contract_hash: Hash,
		party: AccountId,
		at: Option<Block::Hash>,
	) -> RpcResult<bool> {
		let api = self.client.runtime_api();
		let at = at.unwrap_or_else(|| self.client.info().best_hash);

		api.has_party_signed(at, contract_hash, party)
			.map_err(runtime_error_into_rpc_err)
	}

	async fn get_pending_contracts_for_party(
		&self,
		party: AccountId,
		at: Option<Block::Hash>,
	) -> RpcResult<Vec<ContractInfo<AccountId, Hash, BlockNumber>>> {
		let api = self.client.runtime_api();
		let at = at.unwrap_or_else(|| self.client.info().best_hash);

		api.get_pending_contracts_for_party(at, party)
			.map_err(runtime_error_into_rpc_err)
	}
}

/// Converts a runtime trap into an RPC error.
fn runtime_error_into_rpc_err(err: impl std::fmt::Debug) -> JsonRpseeError {
	CallError::Custom(ErrorObject::owned(
		ErrorCode::InternalError.code(),
		"Runtime trapped",
		Some(format!("{:?}", err)),
	)).into()
}

type JsonRpseeError = jsonrpsee::core::Error;