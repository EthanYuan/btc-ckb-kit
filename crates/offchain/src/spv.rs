//! Fetch Bitcoin proofs and bind them to a live client of the registered CKB instance.

use std::{collections::HashSet, num::NonZeroUsize};

use bitcoin::{hashes::Hash, Txid};
use btc_tx::{ParseError, StrippedTransaction};
use ckb_bitcoin_spv_verifier::types::{packed, prelude::*};
use ckb_jsonrpc_types::{CellOutput, CellWithStatus, JsonBytes, OutPoint, Script};
use ckb_types::prelude::Entity as CkbEntity;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use thiserror::Error;

use crate::rpc::{Rpc, RpcError};

#[derive(Debug, Error)]
pub enum Error {
    #[error(transparent)]
    Rpc(#[from] RpcError),
    #[error("unexpected RPC result: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid witness-stripped Bitcoin transaction: {0}")]
    Transaction(#[from] ParseError),
    #[error("supply at least one transaction")]
    NoTransactions,
    #[error("Bitcoin height plus minimum depth exceeds u32")]
    HeightOverflow,
    #[error("SPV type script does not match the registered instance")]
    WrongInstance,
    #[error("expected a live SPV Client cell with its data")]
    InvalidClient,
    #[error("proof height or transaction index differs from the requested position")]
    WrongPosition,
    #[error("the Bitcoin proof failed verification at the requested minimum depth")]
    InvalidProof,
    #[error("the service did not return a common live Client within the attempt limit")]
    NoCommonClient,
    #[error("CKB indexer returned a non-advancing cursor")]
    InvalidCursor,
}

/// Heights and block indexes are zero-based. Depth counts blocks strictly above the transaction.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct ProofRequest {
    pub txid: Txid,
    pub height: u32,
    pub index: u32,
    pub minimum_depth: u32,
}

impl ProofRequest {
    pub fn new(
        stripped: &[u8],
        height: u32,
        index: u32,
        minimum_depth: u32,
    ) -> Result<Self, Error> {
        let txid = Txid::from_byte_array(StrippedTransaction::parse(stripped)?.txid());
        Ok(Self {
            txid,
            height,
            index,
            minimum_depth,
        })
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ServiceProof {
    pub spv_client: OutPoint,
    pub proof: JsonBytes,
}

/// Proof bytes, in request order, verified against one exact live cell.
#[derive(Debug)]
pub struct VerifiedProofs {
    pub client: OutPoint,
    pub tip_height: u32,
    pub proofs: Vec<JsonBytes>,
}

/// Verified candidates are ordered by total proof bytes. Unavailable candidates remain unresolved.
#[derive(Debug, Default)]
pub struct Alternatives {
    pub verified: Vec<VerifiedProofs>,
    pub unavailable: Vec<OutPoint>,
}

/// Calls the public three-argument method. The service chooses a Client at or above the minimum depth.
pub fn service_proof(
    service: &dyn Rpc,
    request: &ProofRequest,
    minimum_depth: u32,
) -> Result<ServiceProof, Error> {
    Ok(serde_json::from_value(service.call(
        "getTxProof",
        json!([request.txid.to_string(), request.index, minimum_depth]),
    )?)?)
}

pub struct ProofClient<'a> {
    ckb: &'a dyn Rpc,
    script: Script,
}

impl<'a> ProofClient<'a> {
    /// Supply the full registered type script and the type hash selected by the application.
    pub fn new(
        ckb: &'a dyn Rpc,
        script: Script,
        expected_type_hash: [u8; 32],
    ) -> Result<Self, Error> {
        let packed: ckb_types::packed::Script = script.clone().into();
        if packed.calc_script_hash().as_slice() != expected_type_hash {
            return Err(Error::WrongInstance);
        }
        Ok(Self { ckb, script })
    }

    /// Align all depths to the same target height; on rotation or differing outpoints, refetch the group.
    pub fn fetch(
        &self,
        service: &dyn Rpc,
        requests: &[ProofRequest],
        attempts: NonZeroUsize,
    ) -> Result<VerifiedProofs, Error> {
        let target = target_height(requests)?;
        for _ in 0..attempts.get() {
            let mut replies = Vec::with_capacity(requests.len());
            for r in requests {
                replies.push(service_proof(service, r, target - r.height)?);
            }
            let point = replies[0].spv_client.clone();
            if replies.iter().any(|r| r.spv_client != point) {
                continue;
            }
            if let Some(client) = self.live_client(&point)? {
                return verify(&client, &point, requests, replies, target);
            }
        }
        Err(Error::NoCommonClient)
    }

    fn live_client(&self, point: &OutPoint) -> Result<Option<packed::SpvClient>, Error> {
        let value = self.ckb.call("get_live_cell", json!([point, true]))?;
        let cell: CellWithStatus = serde_json::from_value(value)?;
        match cell.status.as_str() {
            "dead" | "unknown" => return Ok(None),
            "live" => {}
            _ => return Err(Error::InvalidClient),
        }
        let info = cell.cell.ok_or(Error::InvalidClient)?;
        if info.output.type_.as_ref() != Some(&self.script) {
            return Err(Error::WrongInstance);
        }
        let data = info.data.ok_or(Error::InvalidClient)?;
        Ok(Some(
            packed::SpvClient::from_slice(data.content.as_bytes())
                .map_err(|_| Error::InvalidClient)?,
        ))
    }

    /// Try each eligible live Client with a source that can supply proofs for the requested outpoint.
    /// Return None from the callback when that source cannot serve the candidate.
    pub fn alternatives(
        &self,
        requests: &[ProofRequest],
        mut obtain: impl FnMut(&OutPoint, &ProofRequest, u32) -> Result<Option<ServiceProof>, Error>,
    ) -> Result<Alternatives, Error> {
        let target = target_height(requests)?;
        let earliest = requests
            .iter()
            .map(|r| r.height)
            .min()
            .ok_or(Error::NoTransactions)?;
        let mut result = Alternatives::default();
        for point in self.eligible(earliest, target)? {
            let mut replies = Vec::with_capacity(requests.len());
            for r in requests {
                match obtain(&point, r, target - r.height)? {
                    Some(reply) if reply.spv_client == point => replies.push(reply),
                    _ => break,
                }
            }
            if replies.len() == requests.len() {
                if let Some(client) = self.live_client(&point)? {
                    result
                        .verified
                        .push(verify(&client, &point, requests, replies, target)?);
                    continue;
                }
            }
            result.unavailable.push(point);
        }
        result.verified.sort_by_key(|group| {
            group
                .proofs
                .iter()
                .map(|p| p.as_bytes().len())
                .sum::<usize>()
        });
        Ok(result)
    }

    fn eligible(&self, earliest: u32, target: u32) -> Result<Vec<OutPoint>, Error> {
        #[derive(Deserialize)]
        struct Indexed {
            output: CellOutput,
            out_point: OutPoint,
            output_data: JsonBytes,
        }
        #[derive(Deserialize)]
        struct Page {
            objects: Vec<Indexed>,
            last_cursor: JsonBytes,
        }
        let search = json!({"script":self.script,"script_type":"type","script_search_mode":"exact","with_data":true});
        let mut cursor = None;
        let mut cursors = HashSet::new();
        let mut seen = HashSet::new();
        let mut points = Vec::new();
        loop {
            let mut params = vec![search.clone(), json!("asc"), json!("0x40")];
            if let Some(c) = cursor.take() {
                params.push(c);
            }
            let page: Page =
                serde_json::from_value(self.ckb.call("get_cells", Value::Array(params))?)?;
            if page.objects.is_empty() {
                break;
            }
            if !cursors.insert(page.last_cursor.clone()) {
                return Err(Error::InvalidCursor);
            }
            cursor = Some(json!(page.last_cursor));
            for cell in page.objects {
                if cell.output.type_.as_ref() != Some(&self.script) {
                    return Err(Error::WrongInstance);
                }
                let data = cell.output_data.as_bytes();
                if packed::SpvInfo::from_slice(data).is_ok() {
                    continue;
                }
                let client =
                    packed::SpvClient::from_slice(data).map_err(|_| Error::InvalidClient)?;
                let root = client.headers_mmr_root();
                let first: u32 = root.min_height().unpack();
                let last: u32 = root.max_height().unpack();
                if first <= earliest && last >= target && seen.insert(cell.out_point.clone()) {
                    points.push(cell.out_point);
                }
            }
        }
        Ok(points)
    }
}

fn target_height(requests: &[ProofRequest]) -> Result<u32, Error> {
    if requests.is_empty() {
        return Err(Error::NoTransactions);
    }
    let mut target = 0;
    for request in requests {
        let minimum_tip = request
            .height
            .checked_add(request.minimum_depth)
            .ok_or(Error::HeightOverflow)?;
        target = target.max(minimum_tip);
    }
    Ok(target)
}

fn verify(
    client: &packed::SpvClient,
    point: &OutPoint,
    requests: &[ProofRequest],
    replies: Vec<ServiceProof>,
    target: u32,
) -> Result<VerifiedProofs, Error> {
    let mut proofs = Vec::with_capacity(replies.len());
    for (r, reply) in requests.iter().zip(replies) {
        let raw = packed::TransactionProofReader::from_slice(reply.proof.as_bytes())
            .map_err(|_| Error::InvalidProof)?;
        let height: u32 = raw.height().unpack();
        let index: u32 = raw.tx_index().unpack();
        if height != r.height || index != r.index {
            return Err(Error::WrongPosition);
        }
        client
            .verify_transaction(&r.txid.to_byte_array(), raw, target - r.height)
            .map_err(|_| Error::InvalidProof)?;
        proofs.push(reply.proof);
    }
    Ok(VerifiedProofs {
        client: point.clone(),
        tip_height: client.headers_mmr_root().max_height().unpack(),
        proofs,
    })
}
