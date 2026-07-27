use crate::community::model::{self, CommunityWithSettings, Member};
use crate::community::dto as comm_dto;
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

    for tag in &body.tags {
        sqlx::query!(
            r#"
            INSERT INTO community.community_tags (community_id, tag_name)
            VALUES ($1, $2)
            "#,
            community_id,
            tag
        )
        .execute(tx.as_mut())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to insert community tag");
            CommunityError::Internal
        })?;
    }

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

pub async fn get_community_tags(
    conn: &sqlx::PgPool,
    community_id: &str,
) -> Result<Vec<String>, CommunityError> {
    let rows = sqlx::query!(
        r#"
        SELECT tag_name FROM community.community_tags
        WHERE community_id = $1
        "#,
        community_id
    )
    .fetch_all(conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to fetch community tags");
        CommunityError::Internal
    })?;

    Ok(rows.into_iter().map(|r| r.tag_name).collect())
}

pub async fn get_tags_for_communities(
    conn: &sqlx::PgPool,
    community_ids: &[String],
) -> Result<std::collections::HashMap<String, Vec<String>>, CommunityError> {
    let mut map = std::collections::HashMap::new();
    if community_ids.is_empty() {
        return Ok(map);
    }

    let rows = sqlx::query!(
        r#"
        SELECT community_id, tag_name FROM community.community_tags
        WHERE community_id = ANY($1)
        "#,
        community_ids
    )
    .fetch_all(conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to fetch tags for communities batch");
        CommunityError::Internal
    })?;

    for row in rows {
        map.entry(row.community_id)
            .or_insert_with(Vec::new)
            .push(row.tag_name);
    }

    Ok(map)
}

pub async fn get_trending_communities(
    conn: &sqlx::PgPool,
    limit: i64,
) -> Result<Vec<comm_dto::TrendingCommunityDto>, CommunityError> {
    struct Row {
        id: String,
        name: String,
        slug: String,
        description: Option<String>,
        avatar_url: Option<String>,
        banner_url: Option<String>,
        member_count: i32,
        is_private: bool,
        is_paid: bool,
        require_approval: bool,
        score: i32,
        rank: i32,
        created_at: chrono::NaiveDateTime,
    }

    let rows = sqlx::query_as!(
        Row,
        r#"
        SELECT 
            c.id,
            c.name,
            c.slug,
            c.description,
            c.avatar_url,
            c.banner_url,
            c.member_count,
            c.is_private,
            c.is_paid,
            COALESCE(cs.require_approval, false) AS "require_approval!",
            t.score,
            t.rank,
            c.created_at
        FROM community.trending_communities t
        JOIN community.communities c ON c.id = t.community_id
        LEFT JOIN community.community_settings cs ON cs.community_id = c.id
        WHERE c.is_deleted = false
          AND c.is_private = false
          AND c.is_paid = false
        ORDER BY t.rank ASC
        LIMIT $1
        "#,
        limit
    )
    .fetch_all(conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to fetch trending communities");
        CommunityError::Internal
    })?;

    let community_ids: Vec<String> = rows.iter().map(|r| r.id.clone()).collect();
    let tags_map = get_tags_for_communities(conn, &community_ids).await?;

    let dtos = rows
        .into_iter()
        .map(|r| comm_dto::TrendingCommunityDto {
            tags: tags_map.get(&r.id).cloned().unwrap_or_default(),
            id: r.id,
            name: r.name,
            slug: r.slug,
            description: r.description,
            avatar_url: r.avatar_url,
            banner_url: r.banner_url,
            member_count: r.member_count,
            is_private: r.is_private,
            is_paid: r.is_paid,
            require_approval: r.require_approval,
            score: r.score,
            rank: r.rank,
            created_at: r.created_at,
        })
        .collect();

    Ok(dtos)
}

pub async fn get_new_public_communities(
    conn: &sqlx::PgPool,
    limit: i64,
) -> Result<Vec<model::Community>, CommunityError> {
    let communities = sqlx::query_as::<_, model::Community>(
        r#"
        SELECT id, owner_id, name, slug, description, avatar_url, banner_url, is_private, is_paid, member_count, created_at, updated_at
        FROM community.communities
        WHERE is_deleted = false
          AND is_private = false
          AND is_paid = false
        ORDER BY created_at DESC
        LIMIT $1
        "#,
    )
    .bind(limit)
    .fetch_all(conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to fetch new public communities");
        CommunityError::Internal
    })?;
    Ok(communities)
}

pub async fn get_explore_popular_posts(
    conn: &sqlx::PgPool,
    limit: i64,
) -> Result<Vec<comm_dto::ExplorePostDto>, CommunityError> {
    struct PostRow {
        id: String,
        community_id: String,
        community_name: String,
        community_slug: String,
        community_avatar_url: Option<String>,
        author_id: String,
        author_username: Option<String>,
        author_avatar_url: Option<String>,
        post_type: String,
        title: Option<String>,
        body: Option<String>,
        link_url: Option<String>,
        likes: i32,
        comment_count: i32,
        created_at: chrono::NaiveDateTime,
    }

    let rows = sqlx::query_as!(
        PostRow,
        r#"
        SELECT 
            p.id,
            p.community_id,
            c.name AS community_name,
            c.slug AS community_slug,
            c.avatar_url AS community_avatar_url,
            p.author_id,
            u.username AS author_username,
            u.avatar_url AS author_avatar_url,
            p.post_type,
            p.title,
            p.body,
            p.link_url,
            p.likes,
            p.comment_count,
            p.created_at
        FROM community.posts p
        JOIN community.communities c ON c.id = p.community_id
        LEFT JOIN community.users u ON u.id = p.author_id
        WHERE c.is_deleted = false
          AND c.is_private = false
          AND c.is_paid = false
          AND p.is_locked = false
        ORDER BY (p.likes * 2 + p.comment_count * 5) DESC, p.created_at DESC
        LIMIT $1
        "#,
        limit
    )
    .fetch_all(conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to fetch explore popular posts");
        CommunityError::Internal
    })?;

    Ok(rows
        .into_iter()
        .map(|r| comm_dto::ExplorePostDto {
            id: r.id,
            community_id: r.community_id,
            community_name: r.community_name,
            community_slug: r.community_slug,
            community_avatar_url: r.community_avatar_url,
            author_id: r.author_id,
            author_username: r.author_username,
            author_avatar_url: r.author_avatar_url,
            post_type: r.post_type,
            title: r.title,
            body: r.body,
            link_url: r.link_url,
            likes: r.likes,
            comment_count: r.comment_count,
            created_at: r.created_at,
        })
        .collect())
}

pub async fn get_communities_by_tag(
    conn: &sqlx::PgPool,
    tag: &str,
    limit: i64,
) -> Result<Vec<model::Community>, CommunityError> {
    let communities = sqlx::query_as::<_, model::Community>(
        r#"
        SELECT c.id, c.owner_id, c.name, c.slug, c.description, c.avatar_url, c.banner_url, c.is_private, c.is_paid, c.member_count, c.created_at, c.updated_at
        FROM community.communities c
        JOIN community.community_tags ct ON ct.community_id = c.id
        WHERE c.is_deleted = false
          AND c.is_private = false
          AND c.is_paid = false
          AND LOWER(ct.tag_name) = LOWER($1)
        ORDER BY c.member_count DESC, c.created_at DESC
        LIMIT $2
        "#,
    )
    .bind(tag)
    .bind(limit)
    .fetch_all(conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to fetch communities by tag");
        CommunityError::Internal
    })?;

    Ok(communities)
}

pub async fn get_communities_by_tag_sections(
    conn: &sqlx::PgPool,
    tag_filter: Option<&str>,
) -> Result<Vec<comm_dto::TagSectionDto>, CommunityError> {
    struct TagRow {
        tag_name: String,
        id: String,
        owner_id: String,
        name: String,
        slug: String,
        description: Option<String>,
        avatar_url: Option<String>,
        banner_url: Option<String>,
        is_private: bool,
        is_paid: bool,
        member_count: i32,
        created_at: chrono::NaiveDateTime,
        updated_at: chrono::NaiveDateTime,
    }

    let rows = if let Some(tag) = tag_filter {
        sqlx::query_as!(
            TagRow,
            r#"
            SELECT 
                ct.tag_name,
                c.id, c.owner_id, c.name, c.slug, c.description, c.avatar_url, c.banner_url, c.is_private, c.is_paid, c.member_count, c.created_at, c.updated_at
            FROM community.community_tags ct
            JOIN community.communities c ON c.id = ct.community_id
            WHERE c.is_deleted = false
              AND c.is_private = false
              AND c.is_paid = false
              AND LOWER(ct.tag_name) = LOWER($1)
            ORDER BY ct.tag_name ASC, c.member_count DESC, c.created_at DESC
            "#,
            tag
        )
        .fetch_all(conn)
        .await
    } else {
        sqlx::query_as!(
            TagRow,
            r#"
            SELECT 
                ct.tag_name,
                c.id, c.owner_id, c.name, c.slug, c.description, c.avatar_url, c.banner_url, c.is_private, c.is_paid, c.member_count, c.created_at, c.updated_at
            FROM community.community_tags ct
            JOIN community.communities c ON c.id = ct.community_id
            WHERE c.is_deleted = false
              AND c.is_private = false
              AND c.is_paid = false
            ORDER BY ct.tag_name ASC, c.member_count DESC, c.created_at DESC
            "#
        )
        .fetch_all(conn)
        .await
    }
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to fetch communities by tag sections");
        CommunityError::Internal
    })?;

    let mut map: std::collections::BTreeMap<String, Vec<model::Community>> = std::collections::BTreeMap::new();
    for row in rows {
        map.entry(row.tag_name).or_default().push(model::Community {
            id: row.id,
            owner_id: row.owner_id,
            name: row.name,
            slug: row.slug,
            description: row.description,
            avatar_url: row.avatar_url,
            banner_url: row.banner_url,
            is_private: row.is_private,
            is_paid: row.is_paid,
            member_count: row.member_count,
            created_at: row.created_at,
            updated_at: row.updated_at,
        });
    }

    let sections = map
        .into_iter()
        .map(|(tag, communities)| comm_dto::TagSectionDto { tag, communities })
        .collect();

    Ok(sections)
}

pub async fn get_admin_community_metrics(
    conn: &sqlx::PgPool,
) -> Result<comm_dto::AdminCommunityMetricsDto, CommunityError> {
    let total_communities = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM community.communities WHERE is_deleted = false"
    )
    .fetch_one(conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to get total communities");
        CommunityError::Internal
    })?
    .unwrap_or(0);

    let total_posts = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM community.posts"
    )
    .fetch_one(conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to get total posts");
        CommunityError::Internal
    })?
    .unwrap_or(0);

    let public_communities = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM community.communities WHERE is_deleted = false AND is_private = false"
    )
    .fetch_one(conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to get public communities count");
        CommunityError::Internal
    })?
    .unwrap_or(0);

    let private_communities = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM community.communities WHERE is_deleted = false AND is_private = true"
    )
    .fetch_one(conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to get private communities count");
        CommunityError::Internal
    })?
    .unwrap_or(0);

    Ok(comm_dto::AdminCommunityMetricsDto {
        total_communities,
        total_posts,
        public_communities,
        private_communities,
    })
}

pub async fn get_admin_communities(
    conn: &sqlx::PgPool,
    search: Option<&str>,
) -> Result<Vec<comm_dto::AdminCommunityDto>, CommunityError> {
    struct AdminCommRow {
        id: String,
        name: String,
        slug: String,
        description: Option<String>,
        avatar_url: Option<String>,
        is_private: bool,
        is_paid: bool,
        member_count: i32,
        created_at: chrono::NaiveDateTime,
    }

    let rows = if let Some(q) = search {
        let pattern = format!("%{}%", q);
        sqlx::query_as!(
            AdminCommRow,
            r#"
            SELECT id, name, slug, description, avatar_url, is_private, is_paid, member_count, created_at
            FROM community.communities
            WHERE is_deleted = false AND (name ILIKE $1 OR slug ILIKE $1)
            ORDER BY created_at DESC
            LIMIT 100
            "#,
            pattern
        )
        .fetch_all(conn)
        .await
    } else {
        sqlx::query_as!(
            AdminCommRow,
            r#"
            SELECT id, name, slug, description, avatar_url, is_private, is_paid, member_count, created_at
            FROM community.communities
            WHERE is_deleted = false
            ORDER BY created_at DESC
            LIMIT 100
            "#
        )
        .fetch_all(conn)
        .await
    }
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to fetch admin communities");
        CommunityError::Internal
    })?;

    Ok(rows
        .into_iter()
        .map(|r| comm_dto::AdminCommunityDto {
            id: r.id,
            name: r.name,
            slug: r.slug,
            description: r.description,
            avatar_url: r.avatar_url,
            is_private: r.is_private,
            is_paid: r.is_paid,
            member_count: r.member_count,
            created_at: r.created_at,
        })
        .collect())
}

pub async fn update_community_privacy(
    conn: &sqlx::PgPool,
    community_id: &str,
    is_private: bool,
) -> Result<bool, CommunityError> {
    let res = sqlx::query!(
        "UPDATE community.communities SET is_private = $1, updated_at = now() WHERE id = $2 AND is_deleted = false",
        is_private,
        community_id
    )
    .execute(conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to update community privacy");
        CommunityError::Internal
    })?;

    Ok(res.rows_affected() > 0)
}

pub async fn delete_community_admin(
    conn: &sqlx::PgPool,
    community_id: &str,
) -> Result<bool, CommunityError> {
    let res = sqlx::query!(
        "UPDATE community.communities SET is_deleted = true, updated_at = now() WHERE id = $1 AND is_deleted = false",
        community_id
    )
    .execute(conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to soft delete community");
        CommunityError::Internal
    })?;

    Ok(res.rows_affected() > 0)
}

pub async fn search_communities_and_posts(
    conn: &sqlx::PgPool,
    query_str: &str,
) -> Result<comm_dto::GlobalSearchResultDto, CommunityError> {
    let pattern = format!("%{}%", query_str.trim());

    let communities = sqlx::query_as!(
        comm_dto::CommunitySearchItemDto,
        r#"
        SELECT id, name, slug, description, avatar_url, member_count, is_private
        FROM community.communities
        WHERE is_deleted = false 
          AND is_private = false
          AND (name ILIKE $1 OR slug ILIKE $1 OR description ILIKE $1)
        ORDER BY member_count DESC
        LIMIT 5
        "#,
        pattern
    )
    .fetch_all(conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to search communities");
        CommunityError::Internal
    })?;

    let posts = sqlx::query_as!(
        comm_dto::PostSearchItemDto,
        r#"
        SELECT 
            p.id, p.community_id, c.name AS community_name, c.slug AS community_slug,
            p.author_id, p.title, p.body, p.likes, p.comment_count, p.created_at
        FROM community.posts p
        JOIN community.communities c ON c.id = p.community_id
        WHERE c.is_deleted = false 
          AND c.is_private = false
          AND p.is_locked = false
          AND (p.title ILIKE $1 OR p.body ILIKE $1 OR c.name ILIKE $1 OR c.slug ILIKE $1)
        ORDER BY p.likes DESC, p.created_at DESC
        LIMIT 5
        "#,
        pattern
    )
    .fetch_all(conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to search posts");
        CommunityError::Internal
    })?;

    Ok(comm_dto::GlobalSearchResultDto {
        communities,
        posts,
    })
}




