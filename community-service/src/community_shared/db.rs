use crate::community::model;
use crate::error::CommunityError;
use sqlx::PgPool;

pub async fn verify_member_paid_access(
    pool: PgPool,
    community_id: &str,
    user_id: &str,
) -> Result<Option<model::MemberAccess>, CommunityError> {
    let member_access = sqlx::query_as!(
        model::MemberAccess,
        "
		SELECT * FROM community.member_access
		WHERE community_id = $1 AND user_id = $2 AND has_access = TRUE",
        community_id,
        user_id
    )
    .fetch_optional(&pool)
    .await
    .map_err(|err| {
        tracing::error!(error=%err,"Failed to get memeber access");
        CommunityError::Internal
    })?;
    Ok(member_access)
}
