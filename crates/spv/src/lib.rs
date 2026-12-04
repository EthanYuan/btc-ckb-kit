#![no_std]
#![forbid(unsafe_code)]

//! Verify witness-stripped transactions against the SPV instance pinned by a CKB input.

use btc_tx::StrippedTransaction;
use ckb_bitcoin_spv_verifier::types::{packed, prelude::*};
use ckb_std::{
    ckb_constants::Source,
    high_level::{load_cell_data, load_cell_type_hash},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(i8)]
pub enum Error {
    CellDep = 10,
    WrongInstance = 11,
    ClientEncoding = 12,
    TransactionEncoding = 13,
    ProofEncoding = 14,
    InvalidProof = 15,
}

/// The specific cell dep selected for this transaction. Reuse it for proofs that must share a chain.
pub struct Client(packed::SpvClient);

impl Client {
    /// Load a live dep by index, then check its type hash against the one committed by the application.
    /// A same-instance Info cell does not have the client encoding.
    pub fn load(dep_index: usize, expected_type_hash: &[u8; 32]) -> Result<Self, Error> {
        let actual = load_cell_type_hash(dep_index, Source::CellDep).map_err(|_| Error::CellDep)?;
        if actual.as_ref() != Some(expected_type_hash) {
            return Err(Error::WrongInstance);
        }
        let data = load_cell_data(dep_index, Source::CellDep).map_err(|_| Error::CellDep)?;
        packed::SpvClient::from_slice(&data)
            .map(Self)
            .map_err(|_| Error::ClientEncoding)
    }

    /// Compute the txid from the submitted bytes and verify its position at the requested minimum depth.
    pub fn verify<'a>(
        &self,
        stripped: &'a [u8],
        proof: &[u8],
        minimum_depth: u32,
    ) -> Result<Inclusion<'a>, Error> {
        let transaction =
            StrippedTransaction::parse(stripped).map_err(|_| Error::TransactionEncoding)?;
        let proof =
            packed::TransactionProofReader::from_slice(proof).map_err(|_| Error::ProofEncoding)?;
        self.0
            .verify_transaction(&transaction.txid(), proof, minimum_depth)
            .map_err(|_| Error::InvalidProof)?;
        let height: u32 = proof.height().unpack();
        let tip: u32 = self.0.headers_mmr_root().max_height().unpack();
        Ok(Inclusion {
            transaction,
            height,
            tx_index: proof.tx_index().unpack(),
            depth: tip - height,
        })
    }
}

/// Facts from a verified inclusion. Depth counts blocks strictly above the transaction.
#[derive(Debug)]
#[non_exhaustive]
pub struct Inclusion<'a> {
    pub transaction: StrippedTransaction<'a>,
    pub height: u32,
    pub tx_index: u32,
    pub depth: u32,
}
