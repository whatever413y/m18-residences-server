use axum::{Router, routing::get};

use crate::{
    app::AppState,
    billing::handlers::billing_setting_handler::{get_billing_settings, update_billing_settings},
};

/// `/api/billing-settings`: admin only (the handlers' `Admin` extractor).
pub fn billing_setting_routes() -> Router<AppState> {
    Router::new().route(
        "/api/billing-settings",
        get(get_billing_settings).put(update_billing_settings),
    )
}
