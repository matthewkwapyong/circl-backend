use crate::dto;
use crate::posts::dto::{self as post_dto, LikeAction};
use crate::posts::model::{self, Post, PostMedia};
use crate::{dto::pagination, error::CommunityError};
use chrono::NaiveDateTime;
use cuid::cuid2;
use sqlx::types::Json;

pub async fn get_posts(
    db: &sqlx::PgPool,
    community_id: &str,
    pagination: pagination::PaginationParams,
    user_id: &str,
) -> Result<Vec<Post>, CommunityError> {
    let mut post_list: Vec<Post> = vec![];
    if let Some(cursor) = pagination.cursor {
        let cursor = NaiveDateTime::parse_from_str(&cursor, "%Y-%m-%d %H:%M:%S%.f")
            .expect("invalid datetime");
        let posts = sqlx::query_as!(
            Post,
            r#"SELECT
            p.*,
            c.slug AS slug,
            (v.user_id IS NOT NULL) AS is_liked,
            (
                SELECT jsonb_agg(jsonb_build_object(
                    'id', pm.id,
                    'post_id', pm.post_id,
                    'media_type', pm.media_type,
                    'url', pm.url,
                    'position', pm.position
                ))
                FROM community.post_media pm
                WHERE pm.post_id = p.id
            ) AS "media!: Option<Json<Vec<PostMedia>>>",
            (
                SELECT jsonb_build_object(
                    'id', u.id,
                    'username', u.username
                )
                FROM community.users u
                WHERE u.id = p.author_id
            ) AS "author!: Option<Json<dto::user::User>>"

            FROM community.posts p
            left join community.communities c on p.community_id = c.id
            left join community.votes v on v.target_id = p.id and v.user_id = $4
            WHERE p.community_id = $1 AND p.created_at < $2 AND p.is_locked = false
            ORDER BY p.created_at DESC
            LIMIT $3"#,
            community_id,
            cursor,
            pagination.limit,
            user_id
        )
        .fetch_all(db)
        .await
        .map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed to fetch posts"
            );
            CommunityError::Internal
        })?;
        post_list = posts;
    } else {
        let posts = sqlx::query_as!(
            Post,
            r#"SELECT
            p.*,
            c.slug AS slug,
            (v.user_id IS NOT NULL) AS is_liked,
            (
                SELECT jsonb_agg(jsonb_build_object(
                    'id', pm.id,
                    'post_id', pm.post_id,
                    'media_type', pm.media_type,
                    'url', pm.url,
                    'position', pm.position
                ))
                FROM community.post_media pm
                WHERE pm.post_id = p.id
            ) AS "media!: Option<Json<Vec<PostMedia>>>",
            (
                SELECT jsonb_build_object(
                    'id', u.id,
                    'username', u.username
                )
                FROM community.users u
                WHERE u.id = p.author_id
            ) AS "author!: Option<Json<dto::user::User>>"

            FROM community.posts p
            left join community.communities c on p.community_id = c.id
            left join community.votes v on v.target_id = p.id and v.user_id = $3
            WHERE p.community_id = $1 AND p.is_locked = false ORDER BY p.created_at DESC LIMIT $2
            "#,
            community_id,
            pagination.limit,
            user_id
        )
        .fetch_all(db)
        .await
        .map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed to fetch posts"
            );
            CommunityError::Internal
        })?;
        post_list = posts;
    }
    Ok(post_list)
}
pub async fn get_post(
    db: &sqlx::PgPool,
    community_slug: &str,
    user_id: &str,
    post_id: &str,
) -> Result<Option<Post>, CommunityError> {
    let post = sqlx::query_as!(
        Post,
        r#"SELECT
            p.*,
            c.slug AS slug,
            (v.user_id IS NOT NULL) AS is_liked,
            (
                SELECT jsonb_agg(jsonb_build_object(
                    'id', pm.id,
                    'post_id', pm.post_id,
                    'media_type', pm.media_type,
                    'url', pm.url,
                    'position', pm.position
                ))
                FROM community.post_media pm
                WHERE pm.post_id = p.id
            ) AS "media!: Option<Json<Vec<PostMedia>>>",
            (
                SELECT jsonb_build_object(
                    'id', u.id,
                    'username', u.username
                )
                FROM community.users u
                WHERE u.id = p.author_id
            ) AS "author!: Option<Json<dto::user::User>>"

            FROM community.posts p
            left join community.communities c on p.community_id = c.id
            left join community.votes v on v.target_id = p.id and v.user_id = $1
            WHERE c.slug = $2 AND p.id = $3 AND p.is_locked = false
            "#,
        user_id,
        community_slug,
        post_id
    )
    .fetch_optional(db)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to fetch posts"
        );
        CommunityError::Internal
    })?;
    Ok(post)
}

pub async fn delete_post(
    db: &sqlx::PgPool,
    post_id: &str,
    community_id: &str,
) -> Result<(), CommunityError> {
    sqlx::query("DELETE FROM community.posts WHERE id = $1 AND community_id = $2")
        .bind(post_id)
        .bind(community_id)
        .execute(db)
        .await
        .map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed to delete post"
            );
            CommunityError::Internal
        })?;
    Ok(())
}

pub async fn internal_get_post(
    db: &sqlx::PgPool,
    post_id: &str,
    community_id: &str,
) -> Result<Option<Post>, CommunityError> {
    let post = sqlx::query_as::<_, Post>(
        "SELECT p.*,
        	(FALSE) AS is_liked,
         	(NULL) AS slug,
          	(NULL) AS media,
           	(NULL) AS author
            FROM community.posts p
            WHERE p.id = $1 AND p.community_id = $2
            ",
    )
    .bind(post_id)
    .bind(community_id)
    .fetch_optional(db)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to fetch post"
        );
        CommunityError::Internal
    })?;
    Ok(post)
}
pub async fn check_post_exists(db: &sqlx::PgPool, post_id: &str) -> Result<bool, CommunityError> {
    let result = sqlx::query("SELECT 1 FROM community.posts WHERE id = $1")
        .bind(post_id)
        .fetch_optional(db)
        .await
        .map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed to check post existence"
            );
            CommunityError::Internal
        })?
        .is_some();
    Ok(result)
}
pub async fn like_post(
    db: &sqlx::PgPool,
    post_id: &str,
    user_id: &str,
    action: &LikeAction,
) -> Result<(), CommunityError> {
    let mut tx = db.begin().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to begin transaction"
        );
        CommunityError::Internal
    })?;
    if action == &LikeAction::Like {
        sqlx::query(
            "INSERT INTO community.votes (user_id, target_id, target_type, value) VALUES ($1, $2, 'post', 1)",
        )
        .bind(user_id)
        .bind(post_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed to insert vote"
            );
            CommunityError::Internal
        })?;
        sqlx::query("UPDATE community.posts SET likes = likes + 1 WHERE id = $1")
            .bind(post_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| {
                tracing::error!(
                    error = %e,
                    "Failed to update vote count"
                );
                CommunityError::Internal
            })?;
    } else {
        sqlx::query("DELETE FROM community.votes WHERE user_id = $1 AND target_id = $2 AND target_type = 'post'")
            .bind(user_id)
            .bind(post_id)
            .execute(&mut *tx)
            .await.map_err(|e| {
                tracing::error!(
                    error = %e,
                    "Failed to delete vote"
                );
                CommunityError::Internal
            })?;
        sqlx::query("UPDATE community.posts SET likes = likes - 1 WHERE id = $1 AND likes > 0")
            .bind(post_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| {
                tracing::error!(
                    error = %e,
                    "Failed to update vote count"
                );
                CommunityError::Internal
            })?;
    }
    tx.commit().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to commit transaction"
        );
        CommunityError::Internal
    })?;
    Ok(())
}

pub async fn create_comment(
    db: &sqlx::PgPool,
    post_id: &str,
    user_id: &str,
    comment: post_dto::Comment,
) -> Result<model::Comment, CommunityError> {
    let mut tx = db.begin().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to begin transaction"
        );
        CommunityError::Internal
    })?;
    let comment_id = cuid2();
    let comment = sqlx::query_as!(
        model::Comment,
        // "INSERT INTO community.comments (id, post_id, author_id, parent_id, body) VALUES ($1, $2, $3, $4, $5) RETURNING *"
        r#"
        	WITH inserted AS (
        		INSERT INTO community.comments (id, post_id, author_id, parent_id, body) VALUES ($1, $2, $3, $4, $5) RETURNING *
        	)
        	SELECT 
         inserted.id as "id!",
             		inserted.post_id as "post_id!",
             		inserted.author_id as "author_id!",
             		inserted.parent_id,
             		inserted.body as "body!",
             		inserted.likes as "likes!",
             		inserted.is_deleted as "is_deleted!",
             		inserted.created_at as "created_at!",
             		inserted.updated_at as "updated_at!",
         	(FALSE) AS is_liked,
        	jsonb_build_object(
               'id', u.id,
               'username', u.username
             ) as "author!: Option<Json<dto::user::User>>"
         FROM inserted
        	LEFT JOIN community.users u ON inserted.author_id = u.id
        "#
        , comment_id, post_id, user_id, comment.parent_id, comment.body
	).fetch_one(&mut *tx).await.map_err(|e|{
		tracing::error!(
            error = %e,
            "Failed to insert comment"
        );
        CommunityError::Internal
    })?;

    sqlx::query("UPDATE community.posts SET comment_count = comment_count + 1 WHERE id = $1")
        .bind(post_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to increment comment_count");
            CommunityError::Internal
        })?;

    tx.commit().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to commit transaction"
        );
        CommunityError::Internal
    })?;
    Ok(comment)
}

pub async fn update_comment(
    db: &sqlx::PgPool,
    post_id: &str,
    comment_id: &str,
    body: &str,
) -> Result<(), CommunityError> {
    let mut tx = db.begin().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to begin transaction"
        );
        CommunityError::Internal
    })?;
    sqlx::query!(
        "UPDATE community.comments SET body = $1 WHERE id = $2 and post_id = $3",
        body,
        comment_id,
        post_id
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to execute update query"
        );
        CommunityError::Internal
    })?;
    tx.commit().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to commit transaction"
        );
        CommunityError::Internal
    })?;
    Ok(())
}

pub async fn delete_comment(
    db: &sqlx::PgPool,
    post_id: &str,
    comment_id: &str,
) -> Result<(), CommunityError> {
    let mut tx = db.begin().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to begin transaction"
        );
        CommunityError::Internal
    })?;
    let result = sqlx::query!(
        "DELETE FROM community.comments WHERE id = $1 and post_id = $2",
        comment_id,
        post_id
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to execute delete query"
        );
        CommunityError::Internal
    })?;
    if result.rows_affected() > 0 {
        sqlx::query(
            "UPDATE community.posts SET comment_count = GREATEST(comment_count - 1, 0) WHERE id = $1"
        )
        .bind(post_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to decrement comment_count");
            CommunityError::Internal
        })?;
    }

    tx.commit().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to commit transaction"
        );
        CommunityError::Internal
    })?;
    Ok(())
}

pub async fn get_comments(
    db: &sqlx::PgPool,
    post_id: &str,
    user_id: &str,
    pagination: pagination::PaginationParams,
) -> Result<Vec<model::Comment>, CommunityError> {
    if let Some(cursor) = pagination.cursor {
        let cursor = NaiveDateTime::parse_from_str(&cursor, "%Y-%m-%d %H:%M:%S%.f")
            .expect("invalid datetime");
        sqlx::query_as!(
            model::Comment,
            r#"SELECT c.*,
            (v.user_id IS NOT NULL) AS is_liked,
      		jsonb_build_object(
              'id', u.id,
              'username', u.username
            ) as "author!: Option<Json<dto::user::User>>"
      		FROM community.comments c
        	left join community.users u on u.id = c.author_id
        	left join community.votes v on v.target_id = c.id and v.user_id = $1
         	WHERE c.post_id = $2 AND c.created_at < $3 AND c.parent_id is NULL ORDER BY created_at desc LIMIT $4"#,
            user_id,
            post_id,
            cursor,
            pagination.limit
        )
        .fetch_all(db)
        .await
        .map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed to fetch comments"
            );
            CommunityError::Internal
        })
    } else {
        sqlx::query_as!(
            model::Comment,
            r#"SELECT
            c.* ,
            (v.user_id IS NOT NULL) AS is_liked,
           	jsonb_build_object(
                  'id', u.id,
                  'username', u.username
                ) as "author!: Option<Json<dto::user::User>>"
            FROM community.comments c
           	left join community.users u on u.id = c.author_id
            left join community.votes v on v.target_id = c.id and v.user_id = $1
            WHERE post_id = $2  AND c.parent_id IS NULL	 ORDER BY id ASC LIMIT $3"#,
            user_id,
            post_id,
            pagination.limit.unwrap_or(10)
        )
        .fetch_all(db)
        .await
        .map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed to fetch comments"
            );
            CommunityError::Internal
        })
    }
}

pub async fn get_reply_comments(
    db: &sqlx::PgPool,
    post_id: &str,
    user_id: &str,
    parent_id: &str,
    pagination: pagination::PaginationParams,
) -> Result<Vec<model::Comment>, CommunityError> {
    if let Some(cursor) = pagination.cursor {
        let cursor = NaiveDateTime::parse_from_str(&cursor, "%Y-%m-%d %H:%M:%S%.f")
            .expect("invalid datetime");
        sqlx::query_as!(
            model::Comment,
            r#"SELECT c.*,
            (v.user_id IS NOT NULL) AS is_liked,
      		jsonb_build_object(
              'id', u.id,
              'username', u.username
            ) as "author!: Option<Json<dto::user::User>>"
      		FROM community.comments c
        	left join community.users u on u.id = c.author_id
        	left join community.votes v on v.target_id = c.id and v.user_id = $1

         	WHERE c.post_id = $2 AND c.created_at < $3 AND c.parent_id = $4 ORDER BY created_at desc LIMIT $5"#,
            user_id,
            post_id,
            cursor,
            parent_id,
            pagination.limit
        )
        .fetch_all(db)
        .await
        .map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed to fetch reply comments"
            );
            CommunityError::Internal
        })
    } else {
        sqlx::query_as!(
            model::Comment,
            r#"SELECT
            c.* ,
            (v.user_id IS NOT NULL) AS is_liked,
           	jsonb_build_object(
                  'id', u.id,
                  'username', u.username
                ) as "author!: Option<Json<dto::user::User>>"
            FROM community.comments c
           	left join community.users u on u.id = c.author_id
            left join community.votes v on v.target_id = c.id and v.user_id = $1
            WHERE post_id = $2  AND c.parent_id = $3 ORDER BY id ASC LIMIT $4"#,
            user_id,
            post_id,
            parent_id,
            pagination.limit.unwrap_or(10)
        )
        .fetch_all(db)
        .await
        .map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed to fetch reply comments"
            );
            CommunityError::Internal
        })
    }
}

pub async fn get_comment(
    db: &sqlx::PgPool,
    post_id: &str,
    comment_id: &str,
) -> Result<Option<model::Comment>, CommunityError> {
    let comment = sqlx::query_as!(
        model::Comment,
        r#"SELECT c.*,
      		(FALSE) AS is_liked,
      		jsonb_build_object(
        		'id', u.id,
              'username', u.username
            ) as "author!: Option<Json<dto::user::User>>"
      		FROM community.comments c
      		left join community.users u on u.id = c.author_id
        	WHERE c.id = $1 AND c.post_id = $2"#,
        comment_id,
        post_id,
    )
    .fetch_optional(db)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to fetch commentsa"
        );
        CommunityError::Internal
    });
    comment
}

pub async fn check_comment_exists(
    db: &sqlx::PgPool,
    comment_id: &str,
) -> Result<bool, CommunityError> {
    let result = sqlx::query("SELECT 1 FROM community.posts WHERE id = $1")
        .bind(comment_id)
        .fetch_optional(db)
        .await
        .map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed to check post existence"
            );
            CommunityError::Internal
        })?
        .is_some();
    Ok(result)
}

pub async fn like_comment(
    db: &sqlx::PgPool,
    comment_id: &str,
    user_id: &str,
    action: &LikeAction,
) -> Result<(), CommunityError> {
    let mut tx = db.begin().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to begin transaction"
        );
        CommunityError::Internal
    })?;
    if action == &LikeAction::Like {
        let result = sqlx::query!(
            r#"INSERT INTO community.votes (target_id, user_id, target_type, value) VALUES ($1, $2, 'comment', 1)
              ON CONFLICT (target_id, user_id,target_type) DO NOTHING
            "#,
            comment_id,
            user_id
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed to like comment"
            );
            CommunityError::Internal
        })?;
        if result.rows_affected() > 0 {
            sqlx::query("UPDATE community.comments SET likes = likes + 1 WHERE id = $1")
                .bind(comment_id)
                .execute(&mut *tx)
                .await
                .map_err(|e| {
                    tracing::error!(error = %e, "Failed to increment like count");
                    CommunityError::Internal
                })?;
        }
    } else if action == &LikeAction::Unlike {
        let result = sqlx::query!(
            r#"DELETE FROM community.votes WHERE target_id = $1 AND user_id = $2 AND target_type = 'comment'"#,
            comment_id,
            user_id
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed to unlike comment"
            );
            CommunityError::Internal
        })?;
        if result.rows_affected() > 0 {
            sqlx::query("UPDATE community.comments SET likes = likes - 1 WHERE id = $1")
                .bind(comment_id)
                .execute(&mut *tx)
                .await
                .map_err(|e| {
                    tracing::error!(
                        error = %e,
                        "Failed to unlike comment"
                    );
                    CommunityError::Internal
                })?;
        }
    }
    tx.commit().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to commit transaction"
        );
        CommunityError::Internal
    })?;
    Ok(())
}

// pub async fn get_comments(
//     db: &sqlx::PgPool,
//     community_id: &str,
//     post_id: &str,
// ) -> Result<Vec<Comment>, CommunityError> {
//     sqlx::query_as!(
//         Comment,
//         r#"SELECT * FROM community.comments WHERE community_id = $1 AND post_id = $2"#,
//         community_id,
//         post_id
//     )
//     .fetch_all(db)
//     .await
//     .map_err(|e| {
//         tracing::error!(
//             error = %e,
//             "Failed to fetch comments"
//         );
//         CommunityError::Internal
//     })
// }

pub async fn get_feed_posts(
    db: &sqlx::PgPool,
    user_id: &str,
    sort: &str,
    pagination: pagination::PaginationParams,
) -> Result<Vec<Post>, CommunityError> {
    let limit = pagination.limit.unwrap_or(10);

    if sort == "top" {
        if let Some(cursor_str) = pagination.cursor {
            let parts: Vec<&str> = cursor_str.splitn(2, '_').collect();
            if parts.len() < 2 {
                return Err(CommunityError::InvalidInput("Invalid pagination cursor".to_string()));
            }
            let likes_cursor: i32 = parts[0].parse().map_err(|_| {
                CommunityError::InvalidInput("Invalid pagination cursor".to_string())
            })?;
            let created_at_cursor = NaiveDateTime::parse_from_str(parts[1], "%Y-%m-%d %H:%M:%S%.f")
                .map_err(|_| {
                    CommunityError::InvalidInput("Invalid pagination cursor".to_string())
                })?;

            let posts = sqlx::query_as!(
                Post,
                r#"SELECT
                p.*,
                c.slug AS slug,
                (v.user_id IS NOT NULL) AS is_liked,
                (
                    SELECT jsonb_agg(jsonb_build_object(
                        'id', pm.id,
                        'post_id', pm.post_id,
                        'media_type', pm.media_type,
                        'url', pm.url,
                        'position', pm.position
                    ))
                    FROM community.post_media pm
                    WHERE pm.post_id = p.id
                ) AS "media!: Option<Json<Vec<PostMedia>>>",
                (
                    SELECT jsonb_build_object(
                        'id', u.id,
                        'username', u.username
                    )
                    FROM community.users u
                    WHERE u.id = p.author_id
                ) AS "author!: Option<Json<dto::user::User>>"

                FROM community.posts p
                JOIN community.members m ON p.community_id = m.community_id
                LEFT JOIN community.communities c ON p.community_id = c.id
                LEFT JOIN community.votes v ON v.target_id = p.id AND v.user_id = $1
                WHERE m.user_id = $1 AND c.is_deleted = false AND m.state = 'accepted'
                  AND (p.likes < $2 OR (p.likes = $2 AND p.created_at < $3))
                ORDER BY p.likes DESC, p.created_at DESC
                LIMIT $4"#,
                user_id,
                likes_cursor,
                created_at_cursor,
                limit
            )
            .fetch_all(db)
            .await
            .map_err(|e| {
                tracing::error!(error = %e, "Failed to fetch top feed posts with cursor");
                CommunityError::Internal
            })?;
            Ok(posts)
        } else {
            let posts = sqlx::query_as!(
                Post,
                r#"SELECT
                p.*,
                c.slug AS slug,
                (v.user_id IS NOT NULL) AS is_liked,
                (
                    SELECT jsonb_agg(jsonb_build_object(
                        'id', pm.id,
                        'post_id', pm.post_id,
                        'media_type', pm.media_type,
                        'url', pm.url,
                        'position', pm.position
                    ))
                    FROM community.post_media pm
                    WHERE pm.post_id = p.id
                ) AS "media!: Option<Json<Vec<PostMedia>>>",
                (
                    SELECT jsonb_build_object(
                        'id', u.id,
                        'username', u.username
                    )
                    FROM community.users u
                    WHERE u.id = p.author_id
                ) AS "author!: Option<Json<dto::user::User>>"

                FROM community.posts p
                JOIN community.members m ON p.community_id = m.community_id
                LEFT JOIN community.communities c ON p.community_id = c.id
                LEFT JOIN community.votes v ON v.target_id = p.id AND v.user_id = $1
                WHERE m.user_id = $1 AND c.is_deleted = false AND m.state = 'accepted'
                ORDER BY p.likes DESC, p.created_at DESC
                LIMIT $2"#,
                user_id,
                limit
            )
            .fetch_all(db)
            .await
            .map_err(|e| {
                tracing::error!(error = %e, "Failed to fetch top feed posts");
                CommunityError::Internal
            })?;
            Ok(posts)
        }
    } else {
        // default to "new"
        if let Some(cursor_str) = pagination.cursor {
            let cursor = NaiveDateTime::parse_from_str(&cursor_str, "%Y-%m-%d %H:%M:%S%.f")
                .map_err(|_| {
                    CommunityError::InvalidInput("Invalid pagination cursor".to_string())
                })?;
            let posts = sqlx::query_as!(
                Post,
                r#"SELECT
                p.*,
                c.slug AS slug,
                (v.user_id IS NOT NULL) AS is_liked,
                (
                    SELECT jsonb_agg(jsonb_build_object(
                        'id', pm.id,
                        'post_id', pm.post_id,
                        'media_type', pm.media_type,
                        'url', pm.url,
                        'position', pm.position
                    ))
                    FROM community.post_media pm
                    WHERE pm.post_id = p.id
                ) AS "media!: Option<Json<Vec<PostMedia>>>",
                (
                    SELECT jsonb_build_object(
                        'id', u.id,
                        'username', u.username
                    )
                    FROM community.users u
                    WHERE u.id = p.author_id
                ) AS "author!: Option<Json<dto::user::User>>"

                FROM community.posts p
                JOIN community.members m ON p.community_id = m.community_id
                LEFT JOIN community.communities c ON p.community_id = c.id
                LEFT JOIN community.votes v ON v.target_id = p.id AND v.user_id = $1
                WHERE m.user_id = $1 AND c.is_deleted = false AND m.state = 'accepted'
                  AND p.created_at < $2
                ORDER BY p.created_at DESC
                LIMIT $3"#,
                user_id,
                cursor,
                limit
            )
            .fetch_all(db)
            .await
            .map_err(|e| {
                tracing::error!(error = %e, "Failed to fetch new feed posts with cursor");
                CommunityError::Internal
            })?;
            Ok(posts)
        } else {
            let posts = sqlx::query_as!(
                Post,
                r#"SELECT
                p.*,
                c.slug AS slug,
                (v.user_id IS NOT NULL) AS is_liked,
                (
                    SELECT jsonb_agg(jsonb_build_object(
                        'id', pm.id,
                        'post_id', pm.post_id,
                        'media_type', pm.media_type,
                        'url', pm.url,
                        'position', pm.position
                    ))
                    FROM community.post_media pm
                    WHERE pm.post_id = p.id
                ) AS "media!: Option<Json<Vec<PostMedia>>>",
                (
                    SELECT jsonb_build_object(
                        'id', u.id,
                        'username', u.username
                    )
                    FROM community.users u
                    WHERE u.id = p.author_id
                ) AS "author!: Option<Json<dto::user::User>>"

                FROM community.posts p
                JOIN community.members m ON p.community_id = m.community_id
                LEFT JOIN community.communities c ON p.community_id = c.id
                LEFT JOIN community.votes v ON v.target_id = p.id AND v.user_id = $1
                WHERE m.user_id = $1 AND c.is_deleted = false AND m.state = 'accepted'
                ORDER BY p.created_at DESC
                LIMIT $2"#,
                user_id,
                limit
            )
            .fetch_all(db)
            .await
            .map_err(|e| {
                tracing::error!(error = %e, "Failed to fetch new feed posts");
                CommunityError::Internal
            })?;
            Ok(posts)
        }
    }
}

pub async fn get_admin_posts(
    conn: &sqlx::PgPool,
    search: Option<&str>,
    community_id: Option<&str>,
) -> Result<Vec<post_dto::AdminPostDto>, CommunityError> {
    struct AdminPostRow {
        id: String,
        community_id: String,
        community_name: Option<String>,
        community_slug: Option<String>,
        author_id: String,
        title: Option<String>,
        body: Option<String>,
        likes: i32,
        comment_count: i32,
        is_pinned: bool,
        is_locked: bool,
        created_at: chrono::NaiveDateTime,
    }

    let rows = match (search, community_id) {
        (Some(q), Some(cid)) => {
            let pattern = format!("%{}%", q);
            sqlx::query_as!(
                AdminPostRow,
                r#"
                SELECT 
                    p.id, p.community_id, c.name AS community_name, c.slug AS community_slug,
                    p.author_id, p.title, p.body, p.likes, p.comment_count, p.is_pinned, p.is_locked, p.created_at
                FROM community.posts p
                LEFT JOIN community.communities c ON c.id = p.community_id
                WHERE p.community_id = $2 AND (p.title ILIKE $1 OR p.body ILIKE $1 OR c.name ILIKE $1 OR c.slug ILIKE $1)
                ORDER BY p.created_at DESC
                LIMIT 100
                "#,
                pattern,
                cid
            )
            .fetch_all(conn)
            .await
        }
        (None, Some(cid)) => {
            sqlx::query_as!(
                AdminPostRow,
                r#"
                SELECT 
                    p.id, p.community_id, c.name AS community_name, c.slug AS community_slug,
                    p.author_id, p.title, p.body, p.likes, p.comment_count, p.is_pinned, p.is_locked, p.created_at
                FROM community.posts p
                LEFT JOIN community.communities c ON c.id = p.community_id
                WHERE p.community_id = $1
                ORDER BY p.created_at DESC
                LIMIT 100
                "#,
                cid
            )
            .fetch_all(conn)
            .await
        }
        (Some(q), None) => {
            let pattern = format!("%{}%", q);
            sqlx::query_as!(
                AdminPostRow,
                r#"
                SELECT 
                    p.id, p.community_id, c.name AS community_name, c.slug AS community_slug,
                    p.author_id, p.title, p.body, p.likes, p.comment_count, p.is_pinned, p.is_locked, p.created_at
                FROM community.posts p
                LEFT JOIN community.communities c ON c.id = p.community_id
                WHERE p.title ILIKE $1 OR p.body ILIKE $1 OR c.name ILIKE $1 OR c.slug ILIKE $1
                ORDER BY p.created_at DESC
                LIMIT 100
                "#,
                pattern
            )
            .fetch_all(conn)
            .await
        }
        (None, None) => {
            sqlx::query_as!(
                AdminPostRow,
                r#"
                SELECT 
                    p.id, p.community_id, c.name AS community_name, c.slug AS community_slug,
                    p.author_id, p.title, p.body, p.likes, p.comment_count, p.is_pinned, p.is_locked, p.created_at
                FROM community.posts p
                LEFT JOIN community.communities c ON c.id = p.community_id
                ORDER BY c.name ASC, p.created_at DESC
                LIMIT 100
                "#
            )
            .fetch_all(conn)
            .await
        }
    }
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to fetch admin posts");
        CommunityError::Internal
    })?;

    Ok(rows
        .into_iter()
        .map(|r| post_dto::AdminPostDto {
            id: r.id,
            community_id: r.community_id,
            community_name: r.community_name,
            community_slug: r.community_slug,
            author_id: r.author_id,
            title: r.title,
            body: r.body,
            likes: r.likes,
            comment_count: r.comment_count,
            is_pinned: r.is_pinned,
            is_locked: r.is_locked,
            created_at: r.created_at,
        })
        .collect())
}

pub async fn update_post_locked(
    conn: &sqlx::PgPool,
    post_id: &str,
    is_locked: bool,
) -> Result<bool, CommunityError> {
    let res = sqlx::query!(
        "UPDATE community.posts SET is_locked = $1, updated_at = now() WHERE id = $2",
        is_locked,
        post_id
    )
    .execute(conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to update post is_locked");
        CommunityError::Internal
    })?;

    Ok(res.rows_affected() > 0)
}

pub async fn delete_post_admin(
    conn: &sqlx::PgPool,
    post_id: &str,
) -> Result<bool, CommunityError> {
    let res = sqlx::query!(
        "DELETE FROM community.posts WHERE id = $1",
        post_id
    )
    .execute(conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to delete post for admin");
        CommunityError::Internal
    })?;

    Ok(res.rows_affected() > 0)
}

