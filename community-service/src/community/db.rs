use crate::community::model::{self, CommunityWithSettings, Member};
use crate::{
    error::CommunityError,
    community::dto::CreateCommunity,
    dto::{self, pagination::PaginationParams},
};
use chrono::NaiveDateTime;
use sqlx;
use sqlx::PgPool;

pub async fn get_community_with_settings(
    conn: &PgPool,
    community_id: &str,
) -> Result<Option<CommunityWithSettings>, CommunityError> {
    let community = sqlx::query_as::<_, model::CommunityWithSettings>(
        "SELECT * FROM community.communities c
        	 JOIN community.community_settings cs ON c.id = cs.community_id
        WHERE id = $1 AND is_deleted = false",
    )
    .bind(&community_id)
    .fetch_optional(conn)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to fetch community"
        );
        CommunityError::Internal
    })?;
    Ok(community)
}
pub async fn get_community_with_settings_slug(
    conn: &PgPool,
    community_id: &str,
) -> Result<Option<CommunityWithSettings>, CommunityError> {
    let community = sqlx::query_as::<_, model::CommunityWithSettings>(
        "SELECT * FROM community.communities c
        	 JOIN community.community_settings cs ON c.id = cs.community_id AND is_deleted = false
        WHERE slug = $1",
    )
    .bind(&community_id)
    .fetch_optional(conn)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to fetch community"
        );
        CommunityError::Internal
    })?;
    Ok(community)
}

pub async fn create_community(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    community_id: &str,
    user: &dto::requests::User,
    body: &CreateCommunity,
    avatar_url: Option<String>,
    banner_url: Option<String>,
) -> Result<(), CommunityError> {
    let slug = crate::generate_slug(&body.slug);
    sqlx::query!(r#"
    	INSERT INTO community.communities (id,owner_id,name,slug, description,avatar_url,banner_url,is_private,is_paid)
    	VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
    "#,
    community_id, user.id, body.name, slug, body.description, avatar_url,banner_url, body.is_private, body.is_paid)
    .execute(tx.as_mut())
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to insert community"
        );
        CommunityError::Internal
    })?;
    Ok(())
}
pub async fn create_default_community_settings(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    community_id: &str,
    body: &CreateCommunity,
) -> Result<(), CommunityError> {
    sqlx::query!(
        r#"
			INSERT INTO community.community_settings (community_id,allow_posts,allow_comments,require_approval)
			VALUES ($1,$2,$3,$4)
			"#,
        community_id,body.allow_posts,body.allow_comments,body.require_approval,
    )
    .execute(tx.as_mut())
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to insert <|user_cursor|>"
        );
        CommunityError::Internal
    })?;
    Ok(())
}
// pub async fn create_community_subsciption(
//     tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
//     community_id: &str,
//     body: &CommunitySubscriptionOption,
// ) -> Result<(), CommunityError> {

//     sqlx::query!(
//         r#"
// 			INSERT INTO community.subscription_plans (id,community_id,name,description,price,currency,interval)
// 			VALUES ($1,$2,$3,$4,$5,$6,$7)
// 			"#,
// 			cuid2(),community_id,"","",body.price,body.currency,body.billing_interval
//     )
//     .execute(tx.as_mut())
//     .await
//     .map_err(|e| {
//         tracing::error!(
//             error = %e,
//             "Failed to insert <|user_cursor|>"
//         );
//         CommunityError::Internal
//     })?;
//     Ok(())
// }
pub async fn add_member(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    community_id: &str,
    user_id: &str,
    role: &str,
    state: &str,
) -> Result<(), CommunityError> {
    sqlx::query!(
        r#"
    	INSERT INTO community.members(community_id,user_id,role,state)
     	VALUES ($1,$2,$3,$4)
    "#,
        community_id,
        user_id,
        role,
        state
    )
    .execute(tx.as_mut())
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to insert community.member"
        );
        CommunityError::Internal
    })?;
    if state == "pending" {
        return Ok(());
    }
    sqlx::query!(
        r#"
      	UPDATE community.communities SET member_count = member_count + 1 where id = $1 AND is_deleted = false
      "#,
        community_id,
    )
    .execute(tx.as_mut())
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to insert community.member"
        );
        CommunityError::Internal
    })?;
    Ok(())
}

pub async fn get_member(
    conn: &PgPool,
    community_id: &str,
    user_id: &str,
) -> Result<Option<Member>, CommunityError> {
    sqlx::query_as::<_, Member>(
        "SELECT * FROM community.members m 
        LEFT JOIN community.users u on m.user_id = u.id
         WHERE m.community_id = $1 AND m.user_id = $2",
    )
    .bind(community_id)
    .bind(user_id)
    .fetch_optional(conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to fetch member");
        CommunityError::Internal
    })
}

pub async fn get_members(
    conn: &PgPool,
    community_id: &str,
    paginate: PaginationParams,
) -> Result<Vec<Member>, CommunityError> {
    if let Some(cursor) = paginate.cursor {
        // let c = NaiveDateTime::from_str(&cursor);
        let cursor = NaiveDateTime::parse_from_str(&cursor, "%Y-%m-%d %H:%M:%S%.f")
            .expect("invalid datetime");
        sqlx::query_as::<_, Member>(
            "SELECT * FROM community.members m
            LEFT JOIN community.users u on m.user_id = u.id
         WHERE community_id = $1
         AND joined_at < $2
         order by joined_at desc
         limit $3
         ",
        )
        .bind(community_id)
        .bind(cursor)
        .bind(paginate.limit)
        .fetch_all(conn)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to fetch members");
            CommunityError::Internal
        })
    } else {
        sqlx::query_as::<_, Member>(
            "SELECT * FROM community.members m
            LEFT JOIN community.users u on m.user_id = u.id
         WHERE community_id = $1
         order by joined_at desc
         limit $2
         ",
        )
        .bind(community_id)
        .bind(paginate.limit)
        .fetch_all(conn)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to fetch members");
            CommunityError::Internal
        })
    }
}

pub async fn verify_community_exists(
    conn: &PgPool,
    community_id: &str,
) -> Result<bool, CommunityError> {
    let community = sqlx::query_as::<_, model::Community>(
        "SELECT * FROM community.communities c WHERE id = $1 AND is_deleted = false",
    )
    .bind(&community_id)
    .fetch_optional(conn)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to fetch community"
        );
        CommunityError::Internal
    })?;

    if let Some(_) = community {
        return Ok(true);
    } else {
        return Ok(false);
    };
}
pub async fn verify_community_exists_slug(
    conn: &PgPool,
    community_slug: &str,
) -> Result<bool, CommunityError> {
    let community = sqlx::query_as::<_, model::Community>(
        "SELECT * FROM community.communities c WHERE slug = $1 AND is_deleted = false",
    )
    .bind(&community_slug)
    .fetch_optional(conn)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to fetch community"
        );
        CommunityError::Internal
    })?;

    if let Some(_) = community {
        return Ok(true);
    } else {
        return Ok(false);
    };
}
pub async fn update_member_role(
    conn: &PgPool,
    community_id: &str,
    user_id: &str,
    role: &str,
) -> Result<(), CommunityError> {
    sqlx::query!(
        r#"
       	UPDATE community.members SET role = $1
        WHERE community_id = $2 AND user_id = $3
    "#,
        community_id,
        user_id,
        role,
    )
    .execute(conn)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to update community.member"
        );
        CommunityError::Internal
    })?;
    Ok(())
}
// CREATE TABLE community.member_access (
//     user_id TEXT NOT NULL,
//     community_id TEXT NOT NULL,
//     has_access BOOLEAN NOT NULL DEFAULT FALSE,
//     expires_at TIMESTAMP,
//     PRIMARY KEY (user_id, community_id)
// );
// pub async fn verify_member_paid_access(
//     pool: &PgPool,
//     community_id: &str,
//     user_id: &str,
// ) -> Result<Option<model::MemberAccess>, CommunityError> {
// 	let access = sqlx::query!(
//         "SELECT * FROM community.members m
//          WHERE m.community_id = $1 AND m.user_id = $2",
//          community_id,user_id
//     )
//     .fetch_optional(pool)
//     .await
//     .map_err(|e| {
//         tracing::error!(error = %e, "Failed to fetch member");
//         CommunityError::Internal
//     })?;
	
//     let member_access = sqlx::query_as!(
//         model::MemberAccess,
//         "
// 		SELECT * FROM community.member_access
// 		WHERE community_id = $1 AND user_id = $2 AND has_access = TRUE",
//         community_id,
//         user_id
//     )
//     .fetch_optional(pool)
//     .await
//     .map_err(|err| {
//         tracing::error!(error=%err,"Failed to get memeber access");
//         CommunityError::Internal
//     })?;
//     Ok(access)
// }
// pub async fn cache_user(
//     pool: &PgPool,
//     user_id: &str,
//     auth_service_url: &str,
//     internal_secret: &str,
// ) {
//     let user = sqlx::query!("SELECT id from community.");
//     let http = reqwest::Client::new();
//     let res = http
//         .get(format!(
//             "{}/auth/internal/users/{}",
//             auth_service_url, user_id
//         ))
//         .header("x-internal-secret", internal_secret)
//         .send()
//         .await
//         .map_err(|e| {
//             tracing::error!(e=%e);
//             CommunityError::Internal
//         })?;

//     match res.status() {
//         StatusCode::OK => {
//             let user: dto::requests::User =
//                 res.json().await.map_err(|_| CommunityError::Internal)?;
//             Ok(user)
//         }
//         StatusCode::NOT_FOUND => Err(CommunityError::NotFound),
//         _ => Err(CommunityError::Internal),
//     }
// }


pub async fn get_user(pool: &PgPool, user_id: &str) -> Result<Option<model::User>, CommunityError> {
    let user = sqlx::query_as!(
        model::User,
        "SELECT * FROM community.users where id = $1",
        user_id
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to decrement member_count");
        CommunityError::Internal
    })?;
    Ok(user)
}
pub async fn upsert_paid_member(
    pool: &PgPool,
    community_id: &str,
    user_id: &str,
    role: &str,
    state: &str,
) -> Result<(), CommunityError> {
    let existing = get_member(pool, community_id, user_id).await?;
    if let Some(_) = existing {
        sqlx::query!(
            r#"
            UPDATE community.members SET role = $1, state = $2
            WHERE community_id = $3 AND user_id = $4
            "#,
            role,
            state,
            community_id,
            user_id
        )
        .execute(pool)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to update community.member");
            CommunityError::Internal
        })?;
    } else {
        let mut tx = pool.begin().await.map_err(|_| CommunityError::Internal)?;
        add_member(&mut tx, community_id, user_id, role, state).await?;
        tx.commit().await.map_err(|_| CommunityError::Internal)?;
    }
    Ok(())
}

pub async fn remove_member(
    pool: &PgPool,
    community_id: &str,
    user_id: &str,
) -> Result<(), CommunityError> {
    let mut tx = pool.begin().await.map_err(|_| CommunityError::Internal)?;

    let result = sqlx::query!(
        "DELETE FROM community.members WHERE community_id = $1 AND user_id = $2 RETURNING user_id",
        community_id,
        user_id
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to remove member");
        CommunityError::Internal
    })?;

    if result.is_some() {
        sqlx::query!(
            "UPDATE community.communities SET member_count = GREATEST(0, member_count - 1) WHERE id = $1 AND is_deleted = false",
            community_id
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to decrement member_count");
            CommunityError::Internal
        })?;
    }

    tx.commit().await.map_err(|_| CommunityError::Internal)?;
    Ok(())
}

pub async fn get_community_images(
    pool: &PgPool,
    community_id: &str,
) -> Result<Vec<String>, CommunityError> {
    let mut ids: Vec<String> = vec![];
    ids.push(format!("{}-avatar", community_id));
    ids.push(format!("{}-banner", community_id));
    let community = sqlx::query!(
        "SELECT pm.id FROM community.post_media pm
     LEFT JOIN community.posts p ON p.id = pm.post_id
     WHERE p.community_id = $1",
        community_id
    )
    .fetch_all(pool)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to decrement member_count");
        CommunityError::Internal
    })?;
    for i in community {
        ids.push(i.id)
    }
    Ok(ids)
}

pub async fn get_suggested_communities(
    conn: &PgPool,
    user_id: &str,
    limit: i64,
) -> Result<Vec<model::Community>, CommunityError> {
    let communities = sqlx::query_as::<_, model::Community>(
        "SELECT id, owner_id, name, slug, description, avatar_url, banner_url, is_private, is_paid, member_count, created_at, updated_at
         FROM community.communities
         WHERE is_deleted = false
           AND id NOT IN (
               SELECT community_id FROM community.members WHERE user_id = $1
           )
         ORDER BY member_count DESC, created_at DESC
         LIMIT $2",
    )
    .bind(user_id)
    .bind(limit)
    .fetch_all(conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to fetch suggested communities");
        CommunityError::Internal
    })?;
    Ok(communities)
}

pub async fn get_active_communities(
    conn: &PgPool,
    limit: i64,
) -> Result<Vec<model::Community>, CommunityError> {
    let communities = sqlx::query_as::<_, model::Community>(
        "SELECT id, owner_id, name, slug, description, avatar_url, banner_url, is_private, is_paid, member_count, created_at, updated_at
         FROM community.communities
         WHERE is_deleted = false
         ORDER BY member_count DESC, created_at DESC
         LIMIT $1",
    )
    .bind(limit)
    .fetch_all(conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to fetch active communities");
        CommunityError::Internal
    })?;
    Ok(communities)
}

