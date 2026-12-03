use axum::{Json, extract::State};
use m18_residences_shared_rs::{auth::Admin, error::ApiError, extract::ValidJson};

use crate::{
    app::AppState,
    billing::services::billing_setting_service::{self, BillingSettings},
};

/// GET /api/billing-settings (admin)
pub async fn get_billing_settings(
    State(state): State<AppState>,
    _admin: Admin,
) -> Result<Json<BillingSettings>, ApiError> {
    Ok(Json(billing_setting_service::get(&state.db).await?))
}

/// PUT /api/billing-settings (admin)
pub async fn update_billing_settings(
    State(state): State<AppState>,
    _admin: Admin,
    ValidJson(input): ValidJson<BillingSettings>,
) -> Result<Json<BillingSettings>, ApiError> {
    Ok(Json(
        billing_setting_service::update(&state.db, input).await?,
    ))
}
