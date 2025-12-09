//! Benchmarking setup for pallet-digital-notarized-contract

use super::*;

#[allow(unused)]
use crate::Pallet as DigitalNotarizedContract;
use frame_benchmarking::v2::*;
use frame_system::RawOrigin;
extern crate alloc;
use alloc::vec;

#[benchmarks]
mod benchmarks {
	use super::*;

	#[benchmark]
	fn initiate_contract() {
		let first_party: T::AccountId = whitelisted_caller();
		let second_party: T::AccountId = account("second_party", 0, 0);
		let third_party: T::AccountId = account("third_party", 0, 0);
		let contract_hash = T::Hashing::hash_of(&1u32);
		let contract_name = vec![b'a'; 100]; // Reasonable test size
		let metadata = vec![b'x'; 50];

		#[extrinsic_call]
		initiate_contract(
			RawOrigin::Signed(first_party.clone()),
			contract_hash,
			first_party,
			second_party,
			third_party,
			contract_name,
			metadata,
		);

		// Verify the contract was stored
		assert!(HashToContract::<T>::contains_key(&contract_hash));
	}

	#[benchmark]
	fn sign_contract() {
		let first_party: T::AccountId = whitelisted_caller();
		let second_party: T::AccountId = account("second_party", 0, 0);
		let third_party: T::AccountId = account("third_party", 0, 0);
		let contract_hash = T::Hashing::hash_of(&1u32);
		let contract_name = vec![b'a'; 100];
		let metadata = vec![b'x'; 50];

		// Set up: create a contract initiated by third party (no auto-sign)
		let _ = DigitalNotarizedContract::<T>::initiate_contract(
			RawOrigin::Signed(third_party.clone()).into(),
			contract_hash,
			first_party.clone(),
			second_party,
			third_party,
			contract_name,
			metadata,
		);

		let signed_hash = vec![b'x'; 64]; // Mock signature

		#[extrinsic_call]
		sign_contract(
			RawOrigin::Signed(first_party),
			contract_hash,
			signed_hash,
		);

		// Verify the contract status was updated
		let contract_id = HashToContract::<T>::get(&contract_hash).unwrap();
		let contract = Contracts::<T>::get(contract_id).unwrap();
		assert_eq!(contract.status, ContractStatus::FirstPartySigned);
	}

	#[benchmark]
	fn deactivate_contract() {
		let first_party: T::AccountId = whitelisted_caller();
		let second_party: T::AccountId = account("second_party", 0, 0);
		let third_party: T::AccountId = account("third_party", 0, 0);
		let contract_hash = T::Hashing::hash_of(&1u32);
		let contract_name = vec![b'a'; 100];
		let metadata = vec![b'x'; 50];

		// Set up: create a contract (third party initiates, no auto-sign)
		let _ = DigitalNotarizedContract::<T>::initiate_contract(
			RawOrigin::Signed(third_party.clone()).into(),
			contract_hash,
			first_party.clone(),
			second_party,
			third_party,
			contract_name,
			metadata,
		);

		let reason = vec![b'r'; 20];

		#[extrinsic_call]
		deactivate_contract(
			RawOrigin::Signed(first_party),
			contract_hash,
			reason,
		);

		// Verify the contract was deactivated
		let contract_id = HashToContract::<T>::get(&contract_hash).unwrap();
		let contract = Contracts::<T>::get(contract_id).unwrap();
		assert_eq!(contract.status, ContractStatus::Deactivated);
	}

	#[benchmark]
	fn complete_contract() {
		let first_party: T::AccountId = whitelisted_caller();
		let second_party: T::AccountId = account("second_party", 0, 0);
		let third_party: T::AccountId = account("third_party", 0, 0);
		let contract_hash = T::Hashing::hash_of(&1u32);
		let contract_name = vec![b'a'; 100];
		let metadata = vec![b'x'; 50];

		// Set up: create a contract and get both parties to sign
		let _ = DigitalNotarizedContract::<T>::initiate_contract(
			RawOrigin::Signed(first_party.clone()).into(),
			contract_hash,
			first_party.clone(),
			second_party.clone(),
			third_party.clone(),
			contract_name,
			metadata,
		);

		// Second party signs to make it active
		let _ = DigitalNotarizedContract::<T>::sign_contract(
			RawOrigin::Signed(second_party).into(),
			contract_hash,
			vec![b'y'; 64],
		);

		#[extrinsic_call]
		complete_contract(
			RawOrigin::Signed(third_party),
			contract_hash,
		);

		// Verify the contract was completed
		let contract_id = HashToContract::<T>::get(&contract_hash).unwrap();
		let contract = Contracts::<T>::get(contract_id).unwrap();
		assert_eq!(contract.status, ContractStatus::Completed);
	}

	#[benchmark]
	fn update_metadata() {
		let first_party: T::AccountId = whitelisted_caller();
		let second_party: T::AccountId = account("second_party", 0, 0);
		let third_party: T::AccountId = account("third_party", 0, 0);
		let contract_hash = T::Hashing::hash_of(&1u32);
		let contract_name = vec![b'a'; 100];
		let metadata = vec![b'x'; 50];

		// Set up: create a contract
		let _ = DigitalNotarizedContract::<T>::initiate_contract(
			RawOrigin::Signed(first_party.clone()).into(),
			contract_hash,
			first_party.clone(),
			second_party,
			third_party,
			contract_name,
			metadata,
		);

		let new_metadata = vec![b'n'; 75];

		#[extrinsic_call]
		update_metadata(
			RawOrigin::Signed(first_party),
			contract_hash,
			new_metadata,
		);

		// Verify the metadata was updated
		let contract_id = HashToContract::<T>::get(&contract_hash).unwrap();
		let contract = Contracts::<T>::get(contract_id).unwrap();
		assert_eq!(contract.metadata, vec![b'n'; 75]);
	}

	impl_benchmark_test_suite!(DigitalNotarizedContract, crate::mock::new_test_ext(), crate::mock::Test);
}