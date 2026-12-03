//! Native SQLite for tests: a fresh in-memory database per call, with the D1
//! migrations applied, so every test is isolated and tests can run in parallel.
use std::{sync::Arc, time::Duration};

use sea_orm::{
    ConnectOptions, ConnectionTrait, Database, DatabaseConnection, DbErr, Statement,
    TransactionTrait,
};

use crate::{Atomic, Db, schema::MIGRATIONS};

/// An empty database with the current schema.
pub async fn connect_in_memory() -> Result<Db, DbErr> {
    let mut options = ConnectOptions::new("sqlite::memory:");
    // Every connection to `sqlite::memory:` is its own database: keep exactly one, forever.
    options
        .max_connections(1)
        .min_connections(1)
        .idle_timeout(Duration::from_secs(24 * 60 * 60))
        .max_lifetime(Duration::from_secs(24 * 60 * 60))
        .sqlx_logging(false);
    let conn = Database::connect(options).await?;
    // D1 enforces foreign keys; make sure this connection does too.
    conn.execute_unprepared("PRAGMA foreign_keys = ON").await?;
    for (_, sql) in MIGRATIONS {
        conn.execute_unprepared(sql).await?;
    }
    Ok(Db::new(conn.clone(), Arc::new(SqliteAtomic(conn))))
}

/// [`Atomic`] as one SQLite transaction; dropping it on error rolls back.
struct SqliteAtomic(DatabaseConnection);

#[async_trait::async_trait]
impl Atomic for SqliteAtomic {
    async fn run(&self, statements: Vec<Statement>) -> Result<(), DbErr> {
        let txn = self.0.begin().await?;
        for statement in statements {
            txn.execute_raw(statement).await?;
        }
        txn.commit().await
    }
}

#[cfg(test)]
mod tests {
    use sea_orm::{ConnectionTrait, DbBackend, Statement};

    use super::connect_in_memory;

    #[tokio::test]
    async fn applies_the_schema_and_enforces_foreign_keys() {
        let db = connect_in_memory().await.unwrap();
        let fk = db
            .conn()
            .execute_unprepared("INSERT INTO tenant (room_id, name) VALUES (999, 'nobody')")
            .await
            .expect_err("a tenant without its room must be refused");
        assert!(
            fk.to_string().contains("FOREIGN KEY constraint failed"),
            "{fk}"
        );
    }

    /// Migration 0008 seeds the default rate and gives older bills a rate only where it is exact.
    #[tokio::test]
    async fn electricity_rate_migration_backfills_exact_rates_only() {
        use sea_orm::Database;

        use crate::schema::MIGRATIONS;

        let conn = Database::connect("sqlite::memory:").await.unwrap();
        let (before, rest) = MIGRATIONS.split_at(7);
        assert_eq!(rest[0].0, "0008_electricity_rate.sql");
        for (_, sql) in before {
            conn.execute_unprepared(sql).await.unwrap();
        }
        // Readings of 50, 40 and 0 kWh; bills at ₱17 (exact), ₱850 over 40 kWh (21.25: not exact), with no
        // consumption, and without electric charges.
        conn.execute_unprepared(
            "INSERT INTO room (id, name, rent) VALUES (1, 'R', 1);
             INSERT INTO tenant (id, room_id, name) VALUES (1, 1, 'T');
             INSERT INTO electricity_reading (id, tenant_id, room_id, prev_reading, curr_reading, consumption)
                 VALUES (1, 1, 1, 100, 150, 50), (2, 1, 1, 150, 190, 40), (3, 1, 1, 190, 190, 0), (4, 1, 1, 190, 200, 10);
             INSERT INTO bill (id, reading_id, tenant_id, electric_charges, total_amount)
                 VALUES (1, 1, 1, 850, 850), (2, 2, 1, 850, 850), (3, 3, 1, 0, 0), (4, 4, 1, 0, 0);",
        )
        .await
        .unwrap();
        conn.execute_unprepared(rest[0].1).await.unwrap();

        async fn rate(conn: &sea_orm::DatabaseConnection, table: &str, id: i32) -> Option<i32> {
            let sql = format!("SELECT electricity_rate FROM {table} WHERE id = {id}");
            let row = conn
                .query_one_raw(Statement::from_string(DbBackend::Sqlite, sql))
                .await
                .unwrap()
                .unwrap();
            row.try_get_by_index::<Option<i32>>(0).unwrap()
        }
        assert_eq!(rate(&conn, "billing_setting", 1).await, Some(17));
        assert_eq!(rate(&conn, "bill", 1).await, Some(17));
        for id in 2..=4 {
            assert_eq!(rate(&conn, "bill", id).await, None, "bill {id}");
        }
        conn.execute_unprepared("INSERT INTO billing_setting (id, electricity_rate) VALUES (2, 1)")
            .await
            .expect_err("one settings row only");
    }

    #[tokio::test]
    async fn atomic_rolls_back_everything_on_failure() {
        let db = connect_in_memory().await.unwrap();
        let insert = |name: &str| {
            Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "INSERT INTO room (name, rent) VALUES (?, 1)",
                [name.into()],
            )
        };
        let err = db
            .atomic(vec![insert("A"), insert("A")])
            .await
            .expect_err("duplicate name");
        assert!(
            err.to_string().contains("UNIQUE constraint failed"),
            "{err}"
        );
        let rows = db
            .conn()
            .query_all_raw(Statement::from_string(
                DbBackend::Sqlite,
                "SELECT id FROM room",
            ))
            .await
            .unwrap();
        assert!(
            rows.is_empty(),
            "the first insert must have been rolled back"
        );

        db.atomic(vec![insert("A"), insert("B")]).await.unwrap();
        let rows = db
            .conn()
            .query_all_raw(Statement::from_string(
                DbBackend::Sqlite,
                "SELECT id FROM room",
            ))
            .await
            .unwrap();
        assert_eq!(rows.len(), 2);
    }
}
