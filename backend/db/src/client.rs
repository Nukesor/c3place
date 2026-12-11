use std::time::Duration;

use sea_orm::{
    ConnectOptions,
    Database,
    DatabaseConnection,
    DatabaseTransaction,
    DbErr,
    TransactionTrait,
};

/// A helper struct to interact with the database via the ORM.
///
/// All database operations are implemented as functions on the DbClient, and the DbClient enforces
/// a transaction to exist, which ensures that all operations are executed in the scope of a
/// transaction.
///
/// SeaOrm transactions auto-rollback in case they aren't committed, so unwanted data changes
/// shouldn't happen.
pub struct DbClient {
    pub tx: DatabaseTransaction,
}

impl DbClient {
    pub async fn new(tx: DatabaseTransaction) -> Result<Self, DbErr> {
        Ok(Self { tx })
    }

    pub async fn commit(self) -> Result<(), DbErr> {
        self.tx.commit().await
    }

    pub async fn from_db(db: &DatabaseConnection) -> Result<Self, DbErr> {
        let tx = db.begin().await?;
        Ok(DbClient { tx })
    }

    /// Create a one-off connection with a transaction.
    /// Useful for testing and development.
    pub async fn from_url(url: &str) -> Result<Self, DbErr> {
        let db = Database::connect(url).await?;
        let tx = db.begin().await?;

        Ok(Self { tx })
    }
}
