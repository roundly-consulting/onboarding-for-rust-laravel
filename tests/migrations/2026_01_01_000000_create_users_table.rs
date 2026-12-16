//! The host's users table.

use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("users", |table| {
            table.id();
            table.string("name").default("");
            table.string("password").default("");
            table.string("remember_token").nullable();
            table.string("avatar_path").nullable();
            table.string("bio").nullable();
            table.boolean("is_admin").default("0");
            table.boolean("toured").default("0");
            table.timestamps();
        })
        .await
}
