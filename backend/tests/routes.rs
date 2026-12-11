use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
};
use polaris_backend::{
    app::build_router,
    config::AppConfig,
    state::AppState,
    store::{DisputeModel, EscrowModel, EscrowStatus, MilestoneModel, MilestoneStatus},
};
use serde_json::Value;
use tower::ServiceExt;

fn test_state() -> AppState {
    AppState::new(AppConfig {
        host: "127.0.0.1".to_string(),
        port: 0,
        rpc_url: "https://soroban-testnet.stellar.org".to_string(),
        contract_id: format!("C{}", "A".repeat(55)),
        network_passphrase: "Test SDF Network ; September 2015".to_string(),
        cors_allowed_origins: vec!["http://localhost:3000".to_string()],
        indexer_enabled: false,
        indexer_start_ledger: 0,
        indexer_poll_interval_secs: 5,
    })
}

fn sample_escrow() -> EscrowModel {
    EscrowModel {
        id: 7,
        client: "GCLIENT".to_string(),
        contractor: "GCONTRACTOR".to_string(),
        arbiter: "GARBITER".to_string(),
        token: "CUSDC".to_string(),
        total_amount: 5_0000000,
        remaining_balance: 2_5000000,
        released_amount: 2_5000000,
        refunded_amount: 0,
        status: EscrowStatus::Active,
        milestones: vec![MilestoneModel {
            index: 0,
            description: "Deliverable".to_string(),
            amount: 2_5000000,
            deadline: 1_800_000_000,
            status: MilestoneStatus::Submitted,
            proof_hash: "ipfs://proof".to_string(),
            submitted_at: 1_700_000_000,
            approved_at: 0,
        }],
        created_at: 1_700_000_000,
        title: "Test escrow".to_string(),
    }
}

async fn get(app: axum::Router, uri: &str) -> (StatusCode, Option<String>, Vec<u8>) {
    let response = app
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    let body = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    (status, content_type, body.to_vec())
}

#[tokio::test]
async fn health_reports_live_process_info() {
    let state = test_state();
    let (status, _, body) = get(build_router(state), "/health").await;
    let json: Value = serde_json::from_slice(&body).unwrap();

    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["status"], "healthy");
    assert_eq!(json["service"], "polaris-backend");
    assert_eq!(json["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(json["indexer"]["enabled"], false);
    assert!(json["uptime_seconds"].as_u64().is_some());
}

#[tokio::test]
async fn metrics_are_prometheus_text_with_live_counts() {
    let state = test_state();
    state.store.insert_escrow(sample_escrow()).await;

    let (status, content_type, body) = get(build_router(state), "/metrics").await;
    let text = String::from_utf8(body).unwrap();

    assert_eq!(status, StatusCode::OK);
    assert!(content_type.unwrap().starts_with("text/plain"));
    assert!(text.contains("polaris_escrows_total 1"));
    assert!(text.contains("polaris_latest_indexed_ledger"));
}

#[tokio::test]
async fn escrows_are_listed_and_fetched_by_id() {
    let state = test_state();
    state.store.insert_escrow(sample_escrow()).await;

    let (status, _, body) = get(build_router(state.clone()), "/api/v1/escrows").await;
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["count"], 1);
    assert_eq!(json["data"][0]["title"], "Test escrow");

    let (status, _, body) = get(build_router(state), "/api/v1/escrows/7").await;
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["data"]["id"], 7);
    assert_eq!(json["data"]["refunded_amount"], 0);
}

#[tokio::test]
async fn missing_escrows_return_structured_errors() {
    let (status, _, body) = get(build_router(test_state()), "/api/v1/escrows/99").await;
    let json: Value = serde_json::from_slice(&body).unwrap();

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(json["status"], "error");
    assert_eq!(json["error"]["code"], "not_found");
}

const ALICE: &str = "GAAQCAIBAEAQCAIBAEAQCAIBAEAQCAIBAEAQCAIBAEAQCAIBAEAQDZ7H";
const BOB: &str = "GABAEAQCAIBAEAQCAIBAEAQCAIBAEAQCAIBAEAQCAIBAEAQCAIBAEJXA";
const CAROL: &str = "GABQGAYDAMBQGAYDAMBQGAYDAMBQGAYDAMBQGAYDAMBQGAYDAMBQHGPC";
const ARBITER: &str = "GACAIBAEAQCAIBAEAQCAIBAEAQCAIBAEAQCAIBAEAQCAIBAEAQCAJJHP";
const CONTRACT: &str = "CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAABSC4";

async fn state_with_escrows() -> AppState {
    let state = test_state();
    for (id, client, contractor, status) in [
        (1, ALICE, BOB, EscrowStatus::Active),
        (2, BOB, ALICE, EscrowStatus::Disputed),
        (3, ALICE, BOB, EscrowStatus::Completed),
        (4, BOB, CAROL, EscrowStatus::Refunded),
    ] {
        let escrow = EscrowModel {
            id,
            client: client.to_string(),
            contractor: contractor.to_string(),
            arbiter: ARBITER.to_string(),
            status,
            ..sample_escrow()
        };
        state.store.insert_escrow(escrow).await;
    }
    state
}

async fn get_json(state: &AppState, uri: &str) -> (StatusCode, Value) {
    let (status, _, body) = get(build_router(state.clone()), uri).await;
    (status, serde_json::from_slice(&body).unwrap())
}

fn ids(json: &Value) -> Vec<u64> {
    json["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|escrow| escrow["id"].as_u64().unwrap())
        .collect()
}

#[tokio::test]
async fn escrows_are_filtered_by_status_party_and_role() {
    let state = state_with_escrows().await;

    let cases: Vec<(String, Vec<u64>)> = vec![
        ("status=active".to_string(), vec![1]),
        ("status=disputed".to_string(), vec![2]),
        ("status=completed".to_string(), vec![3]),
        ("status=refunded".to_string(), vec![4]),
        (format!("party={ALICE}"), vec![1, 2, 3]),
        (format!("party={ALICE}&role=client"), vec![1, 3]),
        (format!("party={ALICE}&role=contractor"), vec![2]),
        (format!("party={ALICE}&role=arbiter"), vec![]),
        (format!("party={ARBITER}&role=arbiter"), vec![1, 2, 3, 4]),
        (format!("party={ALICE}&role=client&status=active"), vec![1]),
    ];
    for (query, expected) in cases {
        let (status, json) = get_json(&state, &format!("/api/v1/escrows?{query}")).await;
        assert_eq!(status, StatusCode::OK, "{query}");
        assert_eq!(ids(&json), expected, "{query}");
        assert_eq!(json["total"], expected.len(), "{query}");
    }
}

#[tokio::test]
async fn escrow_pagination_is_bounded_and_reports_metadata() {
    let state = state_with_escrows().await;

    let (status, json) = get_json(&state, "/api/v1/escrows?limit=2&offset=1").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ids(&json), vec![2, 3]);
    assert_eq!(json["count"], 2);
    assert_eq!(json["total"], 4);
    assert_eq!(json["limit"], 2);
    assert_eq!(json["offset"], 1);

    let (status, json) = get_json(&state, "/api/v1/escrows?offset=10").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["count"], 0);
    assert_eq!(json["total"], 4);

    for id in 5..=101 {
        let mut escrow = sample_escrow();
        escrow.id = id;
        state.store.insert_escrow(escrow).await;
    }
    for uri in ["/api/v1/escrows", "/api/v1/escrows?limit=500"] {
        let (status, json) = get_json(&state, uri).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["count"], 100);
        assert_eq!(json["total"], 101);
        assert_eq!(json["limit"], 100);
        assert_eq!(json["offset"], 0);
    }
}

#[tokio::test]
async fn invalid_escrow_queries_return_structured_errors() {
    let state = state_with_escrows().await;

    for query in [
        "status=unknown".to_string(),
        format!("party={ALICE}&role=admin"),
        "role=client".to_string(),
        "party=GABC".to_string(),
        format!("party={CONTRACT}"),
        format!("party={}", ALICE.to_lowercase()),
        // Well-formed address whose last checksum character is wrong.
        format!("party={}A", &ALICE[..55]),
        "limit=0".to_string(),
        "limit=-1".to_string(),
        "offset=abc".to_string(),
    ] {
        let (status, json) = get_json(&state, &format!("/api/v1/escrows?{query}")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}");
        assert_eq!(json["status"], "error", "{query}");
        assert_eq!(json["error"]["code"], "bad_request", "{query}");
    }
}

#[tokio::test]
async fn disputes_are_fetched_by_escrow_id() {
    let state = state_with_escrows().await;
    let dispute = DisputeModel {
        escrow_id: 2,
        initiator: BOB.to_string(),
        reason: "Incomplete deliverable".to_string(),
        raised_at: 1_700_000_100,
        resolved_at: 0,
        client_payout: 0,
        contractor_payout: 0,
    };
    state.store.record_dispute(dispute).await;

    let (status, json) = get_json(&state, "/api/v1/escrows/2/dispute").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["status"], "success");
    assert_eq!(json["data"]["escrow_id"], 2);
    assert_eq!(json["data"]["initiator"], BOB);
    assert_eq!(json["data"]["reason"], "Incomplete deliverable");

    for uri in ["/api/v1/escrows/1/dispute", "/api/v1/escrows/99/dispute"] {
        let (status, json) = get_json(&state, uri).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(json["error"]["code"], "not_found");
    }
}

#[tokio::test]
async fn anchor_quotes_validate_input_and_are_marked_indicative() {
    let state = test_state();

    let (status, _, body) = get(
        build_router(state.clone()),
        "/api/v1/anchors/quote?source_asset=USDC&dest_currency=NGN&amount=500",
    )
    .await;
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["quote"]["indicative"], true);
    assert_eq!(json["quote"]["dest_currency"], "NGN");

    let (status, _, body) = get(
        build_router(state.clone()),
        "/api/v1/anchors/quote?source_asset=USDC&dest_currency=USD&amount=500",
    )
    .await;
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"]["code"], "bad_request");

    let (status, _, _) = get(
        build_router(state),
        "/api/v1/anchors/quote?source_asset=USDC&dest_currency=NGN&amount=-5",
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
