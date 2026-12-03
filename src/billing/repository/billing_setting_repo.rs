//! The one `billing_setting` row (id 1, seeded by migration 0008).
use m18_residences_db::entities::billing_setting;
use sea_orm::{ColumnTrait, DatabaseConnection, DbErr, EntityTrait, QueryFilter, Set};

/// The row's id: the table holds only this one.
const ID: i32 = 1;

pub async fn get(db: &DatabaseConnection) -> Result<Option<billing_setting::Model>, DbErr> {
    billing_setting::Entity::find_by_id(ID).one(db).await
}

/// Sets the default electricity rate; the number of rows changed (0 when the row is missing).
pub async fn set_electricity_rate(db: &DatabaseConnection, rate: i32) -> Result<u64, DbErr> {
    let update = billing_setting::Entity::update_many()
        .set(billing_setting::ActiveModel {
            electricity_rate: Set(rate),
            updated_at: Set(chrono::Utc::now().naive_utc()),
            ..Default::default()
        })
        .filter(billing_setting::Column::Id.eq(ID));
    Ok(update.exec(db).await?.rows_affected)
}
