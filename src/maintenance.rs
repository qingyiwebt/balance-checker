use sea_orm::{DatabaseConnection, Schema};

use crate::balance_history;

pub async fn initialize_database(db: &DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    Schema::new(db.get_database_backend())
        .builder()
        .register(balance_history::Entity)
        .sync(db)
        .await
}
