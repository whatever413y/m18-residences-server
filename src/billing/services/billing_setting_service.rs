//! Billing defaults the admin sets: the electricity rate new bills start from.
use m18_residences_db::{Db, entities::billing_setting};
use m18_residences_shared_rs::{error::ApiError, log_ok};
use serde::{Deserialize, Serialize};

use crate::billing::repository::billing_setting_repo;

/// The highest electricity rate (whole pesos per kWh) a bill or the default may have.
pub const ELECTRICITY_RATE_MAX: i32 = 1000;

/// The body of `PUT /api/billing-settings` and the answer of both routes.
#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct BillingSettings {
    /// The rate (whole pesos per kWh) a new bill starts from.
    pub electricity_rate: i32,
}

impl From<billing_setting::Model> for BillingSettings {
    fn from(m: billing_setting::Model) -> Self {
        Self {
            electricity_rate: m.electricity_rate,
        }
    }
}

/// An electricity rate: 0 to [`ELECTRICITY_RATE_MAX`] (400 otherwise).
pub fn check_electricity_rate(rate: i32) -> Result<(), ApiError> {
    if (0..=ELECTRICITY_RATE_MAX).contains(&rate) {
        Ok(())
    } else {
        Err(ApiError::BadRequest(format!(
            "electricity_rate must be between 0 and {ELECTRICITY_RATE_MAX}"
        )))
    }
}

/// The row migration 0008 seeds is gone: a broken database, not a client error.
fn missing() -> ApiError {
    ApiError::Internal("the billing_setting row is missing (see migration 0008)".into())
}

pub async fn get(db: &Db) -> Result<BillingSettings, ApiError> {
    billing_setting_repo::get(db.conn())
        .await?
        .map(Into::into)
        .ok_or_else(missing)
}

pub async fn update(db: &Db, input: BillingSettings) -> Result<BillingSettings, ApiError> {
    check_electricity_rate(input.electricity_rate)?;
    if billing_setting_repo::set_electricity_rate(db.conn(), input.electricity_rate).await? == 0 {
        return Err(missing());
    }
    log_ok!("Default electricity rate set to {}", input.electricity_rate);
    get(db).await
}
