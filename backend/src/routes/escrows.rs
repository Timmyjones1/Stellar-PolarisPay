use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use crate::store::{EscrowModel, EscrowStatus};
use axum::{
    extract::{rejection::QueryRejection, Path, Query, State},
    Json,
};
use serde::Deserialize;
use serde_json::json;

/// Largest page served; also the page size when `limit` is omitted.
const MAX_PAGE_LIMIT: usize = 100;

/// StrKey version byte for account IDs, which encodes to a leading `G`.
const ACCOUNT_ID_VERSION: u8 = 6 << 3;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartyRole {
    Client,
    Contractor,
    Arbiter,
}

#[derive(Deserialize)]
pub struct ListEscrowsQuery {
    pub status: Option<EscrowStatus>,
    pub party: Option<String>,
    pub role: Option<PartyRole>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

impl ListEscrowsQuery {
    fn matches(&self, escrow: &EscrowModel) -> bool {
        let status_matches = match &self.status {
            Some(status) => escrow.status == *status,
            None => true,
        };
        let party_matches = match &self.party {
            Some(party) => match self.role {
                Some(PartyRole::Client) => escrow.client == *party,
                Some(PartyRole::Contractor) => escrow.contractor == *party,
                Some(PartyRole::Arbiter) => escrow.arbiter == *party,
                None => [&escrow.client, &escrow.contractor, &escrow.arbiter].contains(&party),
            },
            None => true,
        };
        status_matches && party_matches
    }
}

/// Lists escrows ordered by ID, optionally filtered by status and party.
///
/// `count` is the size of the returned page, while `total` is the number of
/// escrows matching the filters. Limits above `MAX_PAGE_LIMIT` are capped.
pub async fn list_escrows(
    State(state): State<AppState>,
    query: Result<Query<ListEscrowsQuery>, QueryRejection>,
) -> ApiResult<Json<serde_json::Value>> {
    let Query(query) = query.map_err(|rejection| ApiError::bad_request(rejection.body_text()))?;

    if let Some(party) = &query.party {
        validate_party(party)?;
    } else if query.role.is_some() {
        return Err(ApiError::bad_request("role requires a party address"));
    }

    let limit = query.limit.unwrap_or(MAX_PAGE_LIMIT).min(MAX_PAGE_LIMIT);
    if limit == 0 {
        return Err(ApiError::bad_request("limit must be at least 1"));
    }
    let offset = query.offset.unwrap_or(0);

    let mut list = state.store.list_escrows().await;
    list.retain(|escrow| query.matches(escrow));
    let total = list.len();
    let page: Vec<EscrowModel> = list.into_iter().skip(offset).take(limit).collect();

    Ok(Json(json!({
        "status": "success",
        "data": page,
        "count": page.len(),
        "total": total,
        "limit": limit,
        "offset": offset
    })))
}

pub async fn get_escrow(
    State(state): State<AppState>,
    Path(id): Path<u64>,
) -> ApiResult<Json<serde_json::Value>> {
    let escrow = state
        .store
        .get_escrow(id)
        .await
        .ok_or_else(|| ApiError::not_found(format!("escrow {id} not found")))?;

    Ok(Json(json!({ "status": "success", "data": escrow })))
}

pub async fn get_dispute(
    State(state): State<AppState>,
    Path(id): Path<u64>,
) -> ApiResult<Json<serde_json::Value>> {
    let dispute = state
        .store
        .get_dispute(id)
        .await
        .ok_or_else(|| ApiError::not_found(format!("dispute for escrow {id} not found")))?;

    Ok(Json(json!({ "status": "success", "data": dispute })))
}

fn validate_party(party: &str) -> ApiResult<()> {
    if !is_account_id(party) {
        return Err(ApiError::bad_request(
            "party must be a valid 56-character Stellar address starting with G",
        ));
    }
    Ok(())
}

/// Account IDs are 56-character base32 StrKey strings holding a version byte,
/// a 32-byte public key, and a little-endian CRC16-XModem checksum.
fn is_account_id(address: &str) -> bool {
    if address.len() != 56 {
        return false;
    }

    let mut decoded = Vec::with_capacity(35);
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for byte in address.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'2'..=b'7' => byte - b'2' + 26,
            _ => return false,
        };
        buffer = (buffer << 5) | u32::from(value);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            decoded.push((buffer >> bits) as u8);
        }
    }

    let (payload, checksum) = decoded.split_at(33);
    payload[0] == ACCOUNT_ID_VERSION && checksum == crc16_xmodem(payload).to_le_bytes()
}

fn crc16_xmodem(data: &[u8]) -> u16 {
    let mut crc = 0u16;
    for byte in data {
        crc ^= u16::from(*byte) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}
