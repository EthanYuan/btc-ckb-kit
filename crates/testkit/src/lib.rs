//! Native, offline fixtures built from historical Bitcoin blocks for testing CKB consumers.

use bitcoin::consensus::{deserialize, serialize};
use ckb_bitcoin_spv_prover::{BlockProofGenerator, DummyService};
use ckb_bitcoin_spv_verifier::types::{core, packed, prelude::*};

/// Witness-stripped transaction, inclusion proof and the specific client that verifies it.
pub struct SpvFixture {
    pub transaction: Vec<u8>,
    pub proof: packed::TransactionProof,
    pub client: packed::SpvClient,
}

/// Build the coinbase (index 0) or ordinary spend (index 1) at mainnet height 100801.
/// The client covers heights 100800 through 100803, giving both transactions depth 2.
///
/// # Panics
/// Panics on any other index or if the archived block or headers fail validation.
pub fn mainnet_100801(tx_index: u32) -> SpvFixture {
    const HEADERS: &str = include_str!("../../../vectors/spv-mainnet/100800-100803.headers.hex");
    const BLOCK: &str = include_str!("../../../vectors/spv-mainnet/100801.block.hex");
    let headers: Vec<core::Header> = HEADERS
        .lines()
        .map(|line| deserialize(&hex::decode(line).expect("hex header")).expect("Bitcoin header"))
        .collect();
    let block = BlockProofGenerator::from_slice(&hex::decode(BLOCK.trim()).expect("hex block"))
        .expect("Bitcoin block");
    assert_eq!(block.as_ref().header, headers[1]);
    assert!(block.as_ref().check_merkle_root());
    headers[0]
        .validate_pow(headers[0].target())
        .expect("bootstrap PoW");

    let mut service = DummyService::bootstrap(100_800, headers[0]).expect("bootstrap client");
    let initial: packed::SpvClient = service.tip_client().pack();
    let update = service
        .update(headers[1..].to_vec())
        .expect("append headers");
    let client = service.tip_client().pack();
    initial
        .verify_new_client(&client, update, 0)
        .map_err(|error| error as i8)
        .expect("verified mainnet update");

    let header_proof = service
        .generate_header_proof(100_801)
        .expect("MMR proof")
        .expect("covered height");
    let merkle_block = block
        .generate_txoutproof_via_indexes(&[tx_index])
        .expect("transaction index 0 or 1");
    let proof = packed::TransactionProof::new_builder()
        .height(100_801_u32.pack())
        .tx_index(tx_index.pack())
        .header_proof(header_proof.pack())
        .transaction_proof(core::Bytes::from(merkle_block).pack())
        .build();
    let transaction = serialize_stripped(
        block
            .get_transaction(tx_index as usize)
            .expect("included transaction"),
    );
    SpvFixture {
        transaction,
        proof,
        client,
    }
}

fn serialize_stripped(tx: &bitcoin::Transaction) -> Vec<u8> {
    let mut stripped = tx.clone();
    for input in &mut stripped.input {
        input.witness.clear();
    }
    serialize(&stripped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bitcoin::hashes::Hash;
    use btc_tx::StrippedTransaction;

    #[test]
    fn section_4_1_proof_transaction_omits_every_inputs_witness() {
        let full =
            hex::decode(include_str!("../../../vectors/481824-12.witness.hex").trim()).unwrap();
        let expected =
            hex::decode(include_str!("../../../vectors/481824-12.stripped.hex").trim()).unwrap();
        let mut tx: bitcoin::Transaction = deserialize(&full).unwrap();
        assert_eq!(serialize_stripped(&tx), expected);
        assert_ne!(serialize(&tx), expected);

        // Exercise more than one witness-bearing input as well.
        tx.input.push(tx.input[0].clone());
        let stripped = serialize_stripped(&tx);
        assert_eq!(
            StrippedTransaction::parse(&stripped).unwrap().txid(),
            tx.txid().to_byte_array()
        );
    }
}
