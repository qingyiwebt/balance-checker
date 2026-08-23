use std::{net::SocketAddr, sync::Arc};

use axum::{
    Router,
    extract::State,
    http::{HeaderMap, StatusCode, header::AUTHORIZATION},
    response::IntoResponse,
    routing::{get, post},
};
use chrono::{Local, Utc};
use reqwest::Client;
use sea_orm::{
    ActiveModelTrait,
    ActiveValue::{NotSet, Set},
    ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, QueryOrder,
};
use thiserror::Error;
use tokio::task::JoinSet;
use tower_http::trace::TraceLayer;
use tracing::{error, info};

use crate::{
    balance_history,
    config::{Config, Upstream},
    upstream::{newapi::SelfResponse as NewApiSelfResponse, sub2api::UsageResponse},
};

struct AppState {
    config: Config,
    db: DatabaseConnection,
    client: Client,
}

#[derive(Debug, Error)]
enum AppError {
    #[error("database error: {0}")]
    Database(#[from] sea_orm::DbErr),
    #[error("upstream request failed: {0}")]
    Request(#[from] reqwest::Error),
    #[error("invalid upstream factor")]
    InvalidFactor,
    #[error("new-api upstream requires user_id")]
    MissingUserId,
}

impl IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        error!("{self}");
        (StatusCode::BAD_GATEWAY, self.to_string()).into_response()
    }
}

pub async fn run(config: Config, db: DatabaseConnection) -> Result<(), std::io::Error> {
    let address: SocketAddr = config.listen_addr.parse().map_err(std::io::Error::other)?;
    let state = Arc::new(AppState {
        config,
        db,
        client: Client::new(),
    });
    let app = Router::new()
        .route("/tick", post(tick))
        .route("/balance", get(balance))
        .route("/balance.delta", get(balance_delta))
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    info!(%address, "balance checker listening");
    let listener = tokio::net::TcpListener::bind(address).await?;
    axum::serve(listener, app).await
}

async fn tick(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<StatusCode, AppError> {
    if !authorized(&headers, &state.config.auth_key) {
        return Ok(StatusCode::UNAUTHORIZED);
    }

    let mut tasks = JoinSet::new();
    for upstream in &state.config.upstream {
        let client = state.client.clone();
        let upstream = upstream.clone();
        tasks.spawn(async move {
            let result = fetch_upstream(&client, &upstream).await;
            (upstream, result)
        });
    }

    let mut total = 0.0;
    while let Some(result) = tasks.join_next().await {
        match result {
            Ok((_upstream, Ok(value))) => total += value,
            Ok((upstream, Err(error))) => {
                error!(
                    upstream_type = %upstream.kind,
                    upstream_url = %upstream.url,
                    %error,
                    "upstream failed; treating as zero"
                );
            }
            Err(error) => {
                error!(%error, "upstream task failed; treating as zero");
            }
        }
    }

    let now = Utc::now();
    let cutoff = now - chrono::Duration::hours(state.config.max_hours);
    balance_history::ActiveModel {
        id: NotSet,
        recorded_at: Set(now),
        balance: Set(total),
    }
    .insert(&state.db)
    .await?;
    balance_history::Entity::delete_many()
        .filter(balance_history::Column::RecordedAt.lt(cutoff))
        .exec(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

fn authorized(headers: &HeaderMap, auth_key: &str) -> bool {
    let expected = format!("Bearer {auth_key}");
    headers.get(AUTHORIZATION).and_then(|v| v.to_str().ok()) == Some(expected.as_str())
}

async fn fetch_upstream(client: &Client, upstream: &Upstream) -> Result<f64, AppError> {
    let mut value = match upstream.kind.as_str() {
        "sub2api" => fetch_sub2api(client, upstream).await?,
        "new-api" => fetch_new_api(client, upstream).await?,
        other => {
            error!(
                upstream_type = other,
                "unsupported upstream type; treating as zero"
            );
            0.0
        }
    };
    if let Some(factor) = upstream.factor {
        if !factor.is_finite() || factor == 0.0 {
            return Err(AppError::InvalidFactor);
        }
        value /= factor;
    }
    Ok(value)
}

async fn fetch_sub2api(client: &Client, upstream: &Upstream) -> Result<f64, AppError> {
    let url = format!("{}/v1/usage", upstream.url.trim_end_matches('/'));
    let response = client
        .get(url)
        .bearer_auth(&upstream.api_key)
        .send()
        .await?
        .error_for_status()?;
    Ok(response.json::<UsageResponse>().await?.balance)
}

async fn fetch_new_api(client: &Client, upstream: &Upstream) -> Result<f64, AppError> {
    let user_id = upstream.user_id.as_deref().ok_or(AppError::MissingUserId)?;
    let url = format!("{}/api/user/self", upstream.url.trim_end_matches('/'));
    let response = client
        .get(url)
        .bearer_auth(&upstream.api_key)
        .header("New-Api-User", user_id)
        .send()
        .await?
        .error_for_status()?;
    Ok(response.json::<NewApiSelfResponse>().await?.data.quota / 500_000.0)
}

async fn balance(State(state): State<Arc<AppState>>) -> Result<String, AppError> {
    Ok(balance_history::Entity::find()
        .order_by_desc(balance_history::Column::RecordedAt)
        .one(&state.db)
        .await?
        .map(|record| format_balance(record.balance))
        .unwrap_or_else(|| "0".to_owned()))
}

async fn balance_delta(State(state): State<Arc<AppState>>) -> Result<String, AppError> {
    let rows = balance_history::Entity::find()
        .order_by_asc(balance_history::Column::RecordedAt)
        .all(&state.db)
        .await?;
    let mut output = String::new();
    for row in rows {
        let local = row.recorded_at.with_timezone(&Local);
        output.push_str(&format!(
            "{} {}\n",
            local.format("%Y-%m-%d %H:%M:%S"),
            format_balance(row.balance)
        ));
    }
    Ok(output)
}

fn format_balance(balance: f64) -> String {
    let mut text = format!("{balance:.12}");
    text.truncate(text.trim_end_matches('0').trim_end_matches('.').len());
    text
}
