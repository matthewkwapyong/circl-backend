use sqlx::PgPool;
use std::sync::Arc;
use tokio::time::{Duration, interval};
use crate::state::AppState;

pub async fn start_trending_calculator(state: Arc<AppState>) {
    let mut ticker = interval(Duration::from_secs(600)); // 10 minutes

    loop {
        ticker.tick().await;
        tracing::info!("Starting trending communities calculation job...");
        
        if let Err(e) = recalculate_trending(&state.db).await {
            tracing::error!(error = %e, "Failed to recalculate trending communities");
        } else {
            tracing::info!("Successfully updated trending communities calculation");
        }
    }
}

pub async fn recalculate_trending(pool: &PgPool) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;

    // Truncate existing trend snapshot
    sqlx::query("TRUNCATE TABLE community.trending_communities;")
        .execute(&mut *tx)
        .await?;

    // Insert new computed ranks for PUBLIC (non-paid, non-private) communities
    sqlx::query(
        r#"
        INSERT INTO community.trending_communities (community_id, score, posts_7d, comments_7d, rank, calculated_at)
        WITH activity AS (
            SELECT 
                c.id AS community_id,
                COALESCE(COUNT(DISTINCT p.id), 0) AS post_count,
                COALESCE(SUM(CASE WHEN cm.parent_id IS NULL THEN 5 ELSE 6 END), 0) AS comment_score,
                COALESCE(COUNT(DISTINCT cm.id), 0) AS comment_count,
                COALESCE(SUM(v_p.value) FILTER (WHERE v_p.value = 1), 0) * 2 AS post_vote_score,
                COALESCE(SUM(v_c.value) FILTER (WHERE v_c.value = 1), 0) * 1 AS comment_vote_score
            FROM community.communities c
            LEFT JOIN community.posts p 
                ON p.community_id = c.id 
               AND p.created_at >= NOW() - INTERVAL '7 days'
            LEFT JOIN community.comments cm 
                ON cm.post_id = p.id 
               AND cm.created_at >= NOW() - INTERVAL '7 days'
               AND cm.is_deleted = FALSE
            LEFT JOIN community.votes v_p 
                ON v_p.target_id = p.id 
               AND v_p.target_type = 'post' 
               AND v_p.created_at >= NOW() - INTERVAL '7 days'
            LEFT JOIN community.votes v_c 
                ON v_c.target_id = cm.id 
               AND v_c.target_type = 'comment' 
               AND v_c.created_at >= NOW() - INTERVAL '7 days'
            WHERE c.is_deleted = FALSE 
              AND c.is_private = FALSE 
              AND c.is_paid = FALSE
            GROUP BY c.id
        )
        SELECT 
            activity.community_id,
            CAST(post_count * 10 + comment_score + post_vote_score + comment_vote_score AS INTEGER) AS score,
            CAST(post_count AS INTEGER) AS posts_7d,
            CAST(comment_count AS INTEGER) AS comments_7d,
            CAST(DENSE_RANK() OVER (ORDER BY (post_count * 10 + comment_score + post_vote_score + comment_vote_score) DESC, c.member_count DESC) AS INTEGER) AS rank,
            NOW() AS calculated_at
        FROM activity
        JOIN community.communities c ON c.id = activity.community_id
        ORDER BY rank ASC
        LIMIT 50;
        "#
    )
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(())
}
