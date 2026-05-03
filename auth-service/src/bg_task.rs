use sqlx::PgPool;

use tracing;
use sqlx;

pub fn start_cleanup_job(pool: PgPool) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(
            tokio::time::Duration::from_secs(60 * 60 * 24) // every 24 hours
        );

        loop {
            interval.tick().await;

            match sqlx::query!(
                "DELETE FROM refresh_tokens 
                 WHERE expires_at < now()"
            )
            .execute(&pool)
            .await
            {
                Ok(result) => {
                    tracing::info!(
                        deleted = result.rows_affected(),
                        "Cleaned up expired refresh tokens"
                    );
                }
                Err(e) => {
                    tracing::error!(
                        error = %e,
                        "Failed to clean up expired refresh tokens"
                    );
                }
            }
        }
    });
}