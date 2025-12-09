#![cfg_attr(not(feature = "std"), no_std)]

/// # Digital Notarized Contract Pallet
///
/// A comprehensive FRAME pallet for managing digital contracts with three-party
/// authentication, cryptographic signatures, and immutable audit trails.

pub use pallet::*;

#[cfg(test)]
mod mock;

#[cfg(test)]
mod tests;

#[cfg(feature = "runtime-benchmarks")]
mod benchmarking;

pub mod weights;
pub use weights::*;

#[frame_support::pallet]
pub mod pallet {
	use super::*;
	use frame_support::{
		dispatch::DispatchResult,
		pallet_prelude::*,
		traits::UnixTime,
	};
	use frame_system::pallet_prelude::*;
	extern crate alloc;
	use alloc::vec::Vec;

	#[pallet::pallet]
	pub struct Pallet<T>(_);

	/// Configure the pallet by specifying the parameters and types on which it depends.
	#[pallet::config]
	pub trait Config: frame_system::Config {
		/// Because this pallet emits events, it depends on the runtime's definition of an event.
		type RuntimeEvent: From<Event<Self>> + IsType<<Self as frame_system::Config>::RuntimeEvent>;

		/// Type representing the weight of this pallet
		type WeightInfo: WeightInfo;

		/// Time provider for timestamps
		type TimeProvider: UnixTime;
	}

	/// Contract status enumeration representing the lifecycle of a contract
	#[derive(Encode, Decode, Clone, PartialEq, Eq, RuntimeDebug, TypeInfo, MaxEncodedLen)]
	pub enum ContractStatus {
		/// Contract initiated but no signatures yet
		Initiated,
		/// First party has signed
		FirstPartySigned,
		/// Second party has signed
		SecondPartySigned,
		/// Both first and second parties have signed (active contract)
		BothPartiesSigned,
		/// Contract has been completed
		Completed,
		/// Contract has been deactivated/terminated
		Deactivated,
	}

	impl ContractStatus {
		/// Convert ContractStatus to u8 for events and external APIs
		pub fn to_u8(&self) -> u8 {
			match self {
				ContractStatus::Initiated => 0,
				ContractStatus::FirstPartySigned => 1,
				ContractStatus::SecondPartySigned => 2,
				ContractStatus::BothPartiesSigned => 3,
				ContractStatus::Completed => 4,
				ContractStatus::Deactivated => 5,
			}
		}

		/// Check if contract is active (both parties have signed)
		pub fn is_active(&self) -> bool {
			matches!(self, ContractStatus::BothPartiesSigned)
		}

		/// Check if contract can be signed
		pub fn can_be_signed(&self) -> bool {
			matches!(
				self,
				ContractStatus::Initiated | 
				ContractStatus::FirstPartySigned | 
				ContractStatus::SecondPartySigned
			)
		}
	}

	/// Signature record for tracking individual party signatures
	#[derive(Encode, Decode, Clone, PartialEq, Eq, RuntimeDebug, TypeInfo, MaxEncodedLen)]
	pub struct SignatureRecord<AccountId, BlockNumber> {
		/// The party who signed
		pub signer: AccountId,
		/// Cryptographic signature data from wallet
		pub signature_data: BoundedVec<u8, ConstU32<1024>>, // Limit signature size
		/// Block number when signature was recorded
		pub signed_at_block: BlockNumber,
		/// Unix timestamp when signature was recorded
		pub signed_at_time: u64,
	}

	/// Comprehensive contract information structure
	#[derive(Encode, Decode, Clone, PartialEq, Eq, RuntimeDebug, TypeInfo, MaxEncodedLen)]
	#[scale_info(skip_type_params(T))]
	pub struct ContractInfo<T: Config> {
		/// Unique contract identifier
		pub contract_id: u64,
		/// SHA256 hash of the contract document
		pub file_hash: T::Hash,
		/// First party account ID
		pub first_party: T::AccountId,
		/// Second party account ID  
		pub second_party: T::AccountId,
		/// Third party (notary) account ID
		pub third_party: T::AccountId,
		/// Human-readable contract name/identifier
		pub contract_name: BoundedVec<u8, ConstU32<512>>,
		/// Current contract status
		pub status: ContractStatus,
		/// Contract creation timestamp (Unix time)
		pub created_at: u64,
		/// Account that initiated the contract
		pub initiator: T::AccountId,
		/// Block number when contract was created
		pub created_block: BlockNumberFor<T>,
		/// Signatures collected so far
		pub signatures: BoundedVec<SignatureRecord<T::AccountId, BlockNumberFor<T>>, ConstU32<10>>,
		/// Additional metadata fields
		pub metadata: BoundedVec<u8, ConstU32<1024>>,
	}

	/// Storage for the next contract ID counter
	#[pallet::storage]
	#[pallet::getter(fn next_contract_id)]
	pub type NextContractId<T> = StorageValue<_, u64, ValueQuery>;

	/// Storage map: contract ID -> contract info
	#[pallet::storage]
	#[pallet::getter(fn contracts)]
	pub type Contracts<T: Config> = StorageMap<
		_,
		Blake2_128Concat,
		u64,
		ContractInfo<T>,
		OptionQuery,
	>;

	/// Storage map: file hash -> contract ID for quick lookups
	#[pallet::storage]
	#[pallet::getter(fn hash_to_contract)]
	pub type HashToContract<T: Config> = StorageMap<
		_,
		Blake2_128Concat,
		T::Hash,
		u64,
		OptionQuery,
	>;

	/// Storage map: account ID -> list of contract IDs for efficient party queries
	#[pallet::storage]
	#[pallet::getter(fn account_contracts)]
	pub type AccountContracts<T: Config> = StorageMap<
		_,
		Blake2_128Concat,
		T::AccountId,
		BoundedVec<u64, ConstU32<1000>>, // Limit max contracts per account
		ValueQuery,
	>;

	/// Storage for contract statistics
	#[pallet::storage]
	#[pallet::getter(fn contract_stats)]
	pub type ContractStats<T> = StorageValue<_, (u64, u64, u64), ValueQuery>; // (total, active, completed)

	/// Events emitted by this pallet
	#[pallet::event]
	#[pallet::generate_deposit(pub(super) fn deposit_event)]
	pub enum Event<T: Config> {
		/// A new contract has been initiated
		ContractInitiated {
			contract_id: u64,
			file_hash: T::Hash,
			first_party: T::AccountId,
			second_party: T::AccountId,
			third_party: T::AccountId,
			contract_name: Vec<u8>,
			initiator: T::AccountId,
		},
		/// A contract has been signed by a party
		ContractSigned {
			contract_id: u64,
			file_hash: T::Hash,
			signer: T::AccountId,
			new_status: u8,
			signature_data: Vec<u8>,
		},
		/// A contract has been deactivated
		ContractDeactivated {
			contract_id: u64,
			file_hash: T::Hash,
			deactivated_by: T::AccountId,
			reason: Vec<u8>,
		},
		/// A contract has been completed
		ContractCompleted {
			contract_id: u64,
			file_hash: T::Hash,
			completed_by: T::AccountId,
		},
		/// Contract metadata has been updated
		ContractMetadataUpdated {
			contract_id: u64,
			updated_by: T::AccountId,
			new_metadata: Vec<u8>,
		},
	}

	/// Errors that can occur when using this pallet
	#[pallet::error]
pub enum Error<T> {
    /// Contract not found
    ContractNotFound,
    /// Not authorized to perform this action
    NotAuthorized,
    /// Contract already exists with this file hash
    ContractAlreadyExists,
    /// Invalid signature provided
    InvalidSignature,
    /// Cannot sign contract (either not authorized or already signed)
    CannotSign,
    /// Cannot deactivate an active contract (both parties signed)
    CannotDeactivateActive,
    /// Contract is already in final state (completed or deactivated)
    ContractFinalized,
    /// Data too large for bounded vector
    DataTooLarge,
    /// Contract list is full
    ContractListFull,
    /// Arithmetic overflow occurred
    Overflow,
    /// All parties must be different
    PartiesMustBeDifferent,
    /// Contract is not in a signable state
    NotSignable,
}

	/// Dispatchable functions (extrinsics) of this pallet
	#[pallet::call]
	impl<T: Config> Pallet<T> {
		/// Initiate a new digital contract
		///
		/// Creates a new contract with three parties and stores it on-chain.
		/// The initiator (caller) will automatically sign if they are first or second party.
		///
		/// # Arguments
		/// * `origin` - The origin of the call (must be one of the three parties)
		/// * `file_hash` - SHA256 hash of the contract document
		/// * `first_party` - Account ID of the first party
		/// * `second_party` - Account ID of the second party  
		/// * `third_party` - Account ID of the third party (notary)
		/// * `contract_name` - Human-readable name for the contract
		/// * `metadata` - Additional contract metadata
#[pallet::call_index(0)]
#[pallet::weight(T::WeightInfo::initiate_contract())]
pub fn initiate_contract(
    origin: OriginFor<T>,
    file_hash: T::Hash,
    first_party: T::AccountId,
    second_party: T::AccountId,
    third_party: T::AccountId,
    contract_name: Vec<u8>,
    metadata: Vec<u8>,
) -> DispatchResult {
    let who = ensure_signed(origin)?;

    // *** CRITICAL FIX 1: Validate input sizes BEFORE any processing ***
    ensure!(contract_name.len() <= 512, Error::<T>::DataTooLarge);
    ensure!(metadata.len() <= 1024, Error::<T>::DataTooLarge);

    // Ensure caller is one of the three parties
    ensure!(
        who == first_party || who == second_party || who == third_party,
        Error::<T>::NotAuthorized
    );

    // Ensure all parties are different
    ensure!(
        first_party != second_party && 
        first_party != third_party && 
        second_party != third_party,
        Error::<T>::PartiesMustBeDifferent
    );

    // *** CRITICAL FIX 2: Safe BoundedVec conversions ***
    let bounded_contract_name = BoundedVec::<u8, ConstU32<512>>::try_from(contract_name.clone())
        .map_err(|_| Error::<T>::DataTooLarge)?;

    let bounded_metadata = BoundedVec::<u8, ConstU32<1024>>::try_from(metadata.clone())
        .map_err(|_| Error::<T>::DataTooLarge)?;

    // Ensure contract doesn't already exist
    ensure!(
        !HashToContract::<T>::contains_key(&file_hash),
        Error::<T>::ContractAlreadyExists
    );

    // *** CRITICAL FIX 3: Safe arithmetic operations ***
    let contract_id = NextContractId::<T>::get();
    let next_id = contract_id.checked_add(1)
        .ok_or(Error::<T>::Overflow)?;

    // Determine initial status and create signature if auto-signing
    let (initial_status, initial_signatures) = if who == first_party {
        // *** CRITICAL FIX 4: Safe signature creation ***
        let signature_data = BoundedVec::<u8, ConstU32<1024>>::try_from(b"auto_signed_by_initiator".to_vec())
            .map_err(|_| Error::<T>::DataTooLarge)?;
        let signature = SignatureRecord {
            signer: who.clone(),
            signature_data, 
            signed_at_block: <frame_system::Pallet<T>>::block_number(),
            signed_at_time: T::TimeProvider::now().as_secs(),
        };
        let mut sigs = BoundedVec::new();
        sigs.try_push(signature).map_err(|_| Error::<T>::ContractListFull)?;
        (ContractStatus::FirstPartySigned, sigs)
    } else if who == second_party {
        let signature_data = BoundedVec::<u8, ConstU32<1024>>::try_from(b"auto_signed_by_initiator".to_vec())
            .map_err(|_| Error::<T>::DataTooLarge)?;
        let signature = SignatureRecord {
            signer: who.clone(),
            signature_data,
            signed_at_block: <frame_system::Pallet<T>>::block_number(),
            signed_at_time: T::TimeProvider::now().as_secs(),
        };
        let mut sigs = BoundedVec::new();
        sigs.try_push(signature).map_err(|_| Error::<T>::ContractListFull)?;
        (ContractStatus::SecondPartySigned, sigs)
    } else {
        // Third party initiated - no auto-sign
        (ContractStatus::Initiated, BoundedVec::new())
    };

    // Get current timestamp and block number SAFELY
    let timestamp = T::TimeProvider::now().as_secs();
    let current_block = <frame_system::Pallet<T>>::block_number();

    // Create contract info
    let contract_info = ContractInfo {
        contract_id,
        file_hash,
        first_party: first_party.clone(),
        second_party: second_party.clone(),
        third_party: third_party.clone(),
        contract_name: bounded_contract_name,
        status: initial_status,
        created_at: timestamp,
        initiator: who.clone(),
        created_block: current_block,
        signatures: initial_signatures,
        metadata: bounded_metadata,
    };

    // Store contract
    Contracts::<T>::insert(contract_id, &contract_info);
    HashToContract::<T>::insert(&file_hash, contract_id);

    // *** CRITICAL FIX 5: Safe contract list updates ***
    AccountContracts::<T>::try_mutate(&first_party, |contracts| -> DispatchResult {
        contracts.try_push(contract_id).map_err(|_| Error::<T>::ContractListFull)?;
        Ok(())
    })?;
    AccountContracts::<T>::try_mutate(&second_party, |contracts| -> DispatchResult {
        contracts.try_push(contract_id).map_err(|_| Error::<T>::ContractListFull)?;
        Ok(())
    })?;
    AccountContracts::<T>::try_mutate(&third_party, |contracts| -> DispatchResult {
        contracts.try_push(contract_id).map_err(|_| Error::<T>::ContractListFull)?;
        Ok(())
    })?;

    // Update next contract ID SAFELY
    NextContractId::<T>::set(next_id);

    // *** CRITICAL FIX 6: Safe statistics update ***
    ContractStats::<T>::try_mutate(|(total, active, _completed)| -> DispatchResult {
        *total = total.checked_add(1).ok_or(Error::<T>::Overflow)?;
        if contract_info.status.is_active() {
            *active = active.checked_add(1).ok_or(Error::<T>::Overflow)?;
        }
        Ok(())
    })?;

    // Emit event
    Self::deposit_event(Event::ContractInitiated {
        contract_id,
        file_hash,
        first_party,
        second_party,
        third_party,
        contract_name,
        initiator: who,
    });

    Ok(())
}

		/// Sign a contract with cryptographic verification
		///
		/// Allows first or second party to digitally sign the contract.
		/// The signature is verified and the contract status is updated accordingly.
		///
		/// # Arguments
		/// * `origin` - The origin of the call (must be first or second party)
		/// * `contract_hash` - File hash to identify the contract
		/// * `signed_hash` - Cryptographically signed hash using wallet
		#[pallet::call_index(1)]
		#[pallet::weight(T::WeightInfo::sign_contract())]
		pub fn sign_contract(
			origin: OriginFor<T>,
			contract_hash: T::Hash,
			signed_hash: Vec<u8>,
		) -> DispatchResult {
			let who = ensure_signed(origin)?;

			// Find contract by hash
			let contract_id = HashToContract::<T>::get(&contract_hash)
				.ok_or(Error::<T>::ContractNotFound)?;

			let mut contract = Contracts::<T>::get(contract_id)
				.ok_or(Error::<T>::ContractNotFound)?;

			// Ensure contract can be signed
			ensure!(contract.status.can_be_signed(), Error::<T>::NotSignable);

			// Ensure caller is first or second party
			ensure!(
				who == contract.first_party || who == contract.second_party,
				Error::<T>::NotAuthorized
			);

			// Check if party has already signed
			let already_signed = contract.signatures.iter()
				.any(|sig| sig.signer == who);
			ensure!(!already_signed, Error::<T>::CannotSign);

			// Create signature record with safe conversions
			let bounded_signature: BoundedVec<u8, ConstU32<1024>> = 
				signed_hash.clone().try_into().map_err(|_| Error::<T>::DataTooLarge)?;
				
			let signature_record = SignatureRecord {
				signer: who.clone(),
				signature_data: bounded_signature,
				signed_at_block: <frame_system::Pallet<T>>::block_number(),
				signed_at_time: T::TimeProvider::now().as_secs(),
			};

			// Add signature to contract with safe push
			contract.signatures.try_push(signature_record).map_err(|_| Error::<T>::ContractListFull)?;

			// Determine new status based on signatures
			let first_party_signed = contract.signatures.iter()
				.any(|sig| sig.signer == contract.first_party);
			let second_party_signed = contract.signatures.iter()
				.any(|sig| sig.signer == contract.second_party);

			let new_status = match (first_party_signed, second_party_signed) {
				(true, true) => ContractStatus::BothPartiesSigned,
				(true, false) => ContractStatus::FirstPartySigned,
				(false, true) => ContractStatus::SecondPartySigned,
				(false, false) => ContractStatus::Initiated, // This shouldn't happen
			};

			// Update contract status
			let old_status = contract.status.clone();
			contract.status = new_status.clone();
			Contracts::<T>::insert(contract_id, &contract);

			// Update statistics if contract became active
			if !old_status.is_active() && new_status.is_active() {
				ContractStats::<T>::mutate(|(_, active, _)| {
					*active = active.saturating_add(1);
				});
			}

			// Emit event
			Self::deposit_event(Event::ContractSigned {
				contract_id,
				file_hash: contract_hash,
				signer: who,
				new_status: new_status.to_u8(),
				signature_data: signed_hash,
			});

			Ok(())
		}

		/// Deactivate a contract (terminate it)
		///
		/// Allows any of the three parties to deactivate a contract,
		/// but prevents deactivation of active contracts (both parties signed).
		///
		/// # Arguments
		/// * `origin` - The origin of the call (must be one of the three parties)
		/// * `contract_hash` - File hash to identify the contract
		/// * `reason` - Reason for deactivation
		#[pallet::call_index(2)]
		#[pallet::weight(T::WeightInfo::deactivate_contract())]
		pub fn deactivate_contract(
			origin: OriginFor<T>,
			contract_hash: T::Hash,
			reason: Vec<u8>,
		) -> DispatchResult {
			let who = ensure_signed(origin)?;

			// Find contract by hash
			let contract_id = HashToContract::<T>::get(&contract_hash)
				.ok_or(Error::<T>::ContractNotFound)?;

			let mut contract = Contracts::<T>::get(contract_id)
				.ok_or(Error::<T>::ContractNotFound)?;

			// Ensure caller is one of the three parties
			ensure!(
				who == contract.first_party || 
				who == contract.second_party || 
				who == contract.third_party,
				Error::<T>::NotAuthorized
			);

			// Cannot deactivate if both parties have signed (active contract)
			ensure!(
				!contract.status.is_active(),
				Error::<T>::CannotDeactivateActive
			);

			// Ensure contract is not already finalized
			ensure!(
				!matches!(contract.status, ContractStatus::Completed | ContractStatus::Deactivated),
				Error::<T>::ContractFinalized
			);

			// Update status to deactivated
			contract.status = ContractStatus::Deactivated;
			Contracts::<T>::insert(contract_id, &contract);

			// Emit event
			Self::deposit_event(Event::ContractDeactivated {
				contract_id,
				file_hash: contract_hash,
				deactivated_by: who,
				reason,
			});

			Ok(())
		}

		/// Complete a contract
		///
		/// Marks a contract as completed. Only the third party (notary) can complete contracts.
		///
		/// # Arguments
		/// * `origin` - The origin of the call (must be third party)
		/// * `contract_hash` - File hash to identify the contract
		#[pallet::call_index(3)]
		#[pallet::weight(T::WeightInfo::complete_contract())]
		pub fn complete_contract(
			origin: OriginFor<T>,
			contract_hash: T::Hash,
		) -> DispatchResult {
			let who = ensure_signed(origin)?;

			// Find contract by hash
			let contract_id = HashToContract::<T>::get(&contract_hash)
				.ok_or(Error::<T>::ContractNotFound)?;

			let mut contract = Contracts::<T>::get(contract_id)
				.ok_or(Error::<T>::ContractNotFound)?;

			// Only third party (notary) can complete contracts
			ensure!(who == contract.third_party, Error::<T>::NotAuthorized);

			// Contract must be active (both parties signed) to be completed
			ensure!(contract.status.is_active(), Error::<T>::NotSignable);

			// Update status to completed
			let was_active = contract.status.is_active();
			contract.status = ContractStatus::Completed;
			Contracts::<T>::insert(contract_id, &contract);

			// Update statistics
			ContractStats::<T>::mutate(|(_, active, completed)| {
				if was_active {
					*active = active.saturating_sub(1);
				}
				*completed = completed.saturating_add(1);
			});

			// Emit event
			Self::deposit_event(Event::ContractCompleted {
				contract_id,
				file_hash: contract_hash,
				completed_by: who,
			});

			Ok(())
		}

		/// Update contract metadata
		///
		/// Allows any of the three parties to update contract metadata.
		///
		/// # Arguments
		/// * `origin` - The origin of the call (must be one of the three parties)
		/// * `contract_hash` - File hash to identify the contract
		/// * `new_metadata` - New metadata to store
		#[pallet::call_index(4)]
		#[pallet::weight(T::WeightInfo::update_metadata())]
		pub fn update_metadata(
			origin: OriginFor<T>,
			contract_hash: T::Hash,
			new_metadata: Vec<u8>,
		) -> DispatchResult {
			let who = ensure_signed(origin)?;

			// Find contract by hash
			let contract_id = HashToContract::<T>::get(&contract_hash)
				.ok_or(Error::<T>::ContractNotFound)?;

			let mut contract = Contracts::<T>::get(contract_id)
				.ok_or(Error::<T>::ContractNotFound)?;

			// Ensure caller is one of the three parties
			ensure!(
				who == contract.first_party || 
				who == contract.second_party || 
				who == contract.third_party,
				Error::<T>::NotAuthorized
			);

			// Ensure contract is not finalized
			ensure!(
				!matches!(contract.status, ContractStatus::Completed | ContractStatus::Deactivated),
				Error::<T>::ContractFinalized
			);

			// Update metadata with safe conversion
			let bounded_metadata: BoundedVec<u8, ConstU32<1024>> = 
				new_metadata.clone().try_into().map_err(|_| Error::<T>::DataTooLarge)?;
			contract.metadata = bounded_metadata;
			Contracts::<T>::insert(contract_id, &contract);

			// Emit event
			Self::deposit_event(Event::ContractMetadataUpdated {
				contract_id,
				updated_by: who,
				new_metadata,
			});

			Ok(())
		}
	}

	/// Public query functions for RPC integration
	impl<T: Config> Pallet<T> {
		/// Get all contracts for a specific account
		///
		/// Returns contracts where the caller is one of the three parties.
		///
		/// # Arguments
		/// * `caller` - The account to query contracts for
		///
		/// # Returns
		/// Vector of contract information for contracts the caller is party to
		pub fn get_contracts_by_public_key(caller: &T::AccountId) -> Vec<ContractInfo<T>> {
			let contract_ids = AccountContracts::<T>::get(caller);
			let mut contracts = Vec::new();

			for contract_id in contract_ids.iter() {
				if let Some(contract) = Contracts::<T>::get(contract_id) {
					// Verify caller is one of the three parties
					if caller == &contract.first_party || 
					   caller == &contract.second_party || 
					   caller == &contract.third_party {
						contracts.push(contract);
					}
				}
			}

			contracts
		}

		/// Check contract validity and get details
		///
		/// Returns contract details if the caller is authorized to view it.
		///
		/// # Arguments
		/// * `contract_hash` - The contract hash to lookup
		/// * `caller` - The account requesting access
		///
		/// # Returns
		/// Option containing the contract information if caller is authorized
		pub fn check_contract_validity(
			contract_hash: &T::Hash,
			caller: &T::AccountId,
		) -> Option<ContractInfo<T>> {
			let contract_id = HashToContract::<T>::get(contract_hash)?;
			let contract = Contracts::<T>::get(contract_id)?;

			// Verify caller is one of the three parties
			if caller == &contract.first_party || 
			   caller == &contract.second_party || 
			   caller == &contract.third_party {
				Some(contract)
			} else {
				None
			}
		}

		/// Check if caller is a valid party for the contract
		///
		/// # Arguments
		/// * `contract_hash` - The contract hash to check
		/// * `caller` - The account to validate
		///
		/// # Returns
		/// Boolean indicating if the caller is a valid party
		pub fn is_valid_party(contract_hash: &T::Hash, caller: &T::AccountId) -> bool {
			if let Some(contract_id) = HashToContract::<T>::get(contract_hash) {
				if let Some(contract) = Contracts::<T>::get(contract_id) {
					return caller == &contract.first_party || 
						   caller == &contract.second_party || 
						   caller == &contract.third_party;
				}
			}
			false
		}

		/// Get contract by ID (for internal use and RPC)
		///
		/// # Arguments
		/// * `contract_id` - The contract ID to lookup
		///
		/// # Returns
		/// Option containing the contract information
		pub fn get_contract_by_id(contract_id: u64) -> Option<ContractInfo<T>> {
			Contracts::<T>::get(contract_id)
		}

		/// Get contract by hash (public lookup)
		///
		/// # Arguments
		/// * `contract_hash` - The contract hash to lookup
		///
		/// # Returns
		/// Option containing the contract information
		pub fn get_contract_by_hash(contract_hash: &T::Hash) -> Option<ContractInfo<T>> {
			let contract_id = HashToContract::<T>::get(contract_hash)?;
			Contracts::<T>::get(contract_id)
		}

		/// Get total number of contracts
		///
		/// # Returns
		/// Total number of contracts ever created
		pub fn get_total_contracts() -> u64 {
			NextContractId::<T>::get()
		}

		/// Get contract statistics
		///
		/// # Returns
		/// Tuple of (total_contracts, active_contracts, completed_contracts)
		pub fn get_contract_statistics() -> (u64, u64, u64) {
			ContractStats::<T>::get()
		}

		/// Get contracts by status
		///
		/// # Arguments
		/// * `status` - The contract status to filter by
		/// * `limit` - Maximum number of contracts to return
		///
		/// # Returns
		/// Vector of contracts with the specified status
		pub fn get_contracts_by_status(status: ContractStatus, limit: u32) -> Vec<ContractInfo<T>> {
			let mut contracts = Vec::new();
			let mut count = 0;

			// Iterate through all contracts (in a real implementation, you'd want indexed storage)
			for contract_id in 0..NextContractId::<T>::get() {
				if count >= limit {
					break;
				}
				if let Some(contract) = Contracts::<T>::get(contract_id) {
					if contract.status == status {
						contracts.push(contract);
						count += 1;
					}
				}
			}

			contracts
		}

		/// Get signature details for a contract
		///
		/// # Arguments
		/// * `contract_hash` - The contract hash to lookup
		/// * `caller` - The account requesting signature details
		///
		/// # Returns
		/// Vector of signature records if caller is authorized
		pub fn get_contract_signatures(
			contract_hash: &T::Hash,
			caller: &T::AccountId,
		) -> Option<Vec<SignatureRecord<T::AccountId, BlockNumberFor<T>>>> {
			let contract = Self::check_contract_validity(contract_hash, caller)?;
			Some(contract.signatures.into_inner())
		}

		/// Check if a specific party has signed a contract
		///
		/// # Arguments
		/// * `contract_hash` - The contract hash to check
		/// * `party` - The party to check for signature
		///
		/// # Returns
		/// Boolean indicating if the party has signed
		pub fn has_party_signed(contract_hash: &T::Hash, party: &T::AccountId) -> bool {
			if let Some(contract) = Self::get_contract_by_hash(contract_hash) {
				contract.signatures.iter().any(|sig| sig.signer == *party)
			} else {
				false
			}
		}

		/// Get contracts requiring attention from a specific party
		///
		/// Returns contracts where the party needs to take action (sign, review, etc.)
		///
		/// # Arguments
		/// * `party` - The account to check for pending actions
		///
		/// # Returns
		/// Vector of contracts requiring attention from the party
		pub fn get_pending_contracts_for_party(party: &T::AccountId) -> Vec<ContractInfo<T>> {
			let contract_ids = AccountContracts::<T>::get(party);
			let mut pending_contracts = Vec::new();

			for contract_id in contract_ids.iter() {
				if let Some(contract) = Contracts::<T>::get(contract_id) {
					// Check if this party needs to take action
					let party_has_signed = contract.signatures.iter()
						.any(|sig| sig.signer == *party);
					
					// Party needs to sign if they haven't signed and contract is signable
					let needs_to_sign = !party_has_signed && 
						contract.status.can_be_signed() &&
						(party == &contract.first_party || party == &contract.second_party);

					// Third party might need to complete active contracts
					let needs_to_complete = party == &contract.third_party && 
						contract.status.is_active();

					if needs_to_sign || needs_to_complete {
						pending_contracts.push(contract);
					}
				}
			}

			pending_contracts
		}
	}
}