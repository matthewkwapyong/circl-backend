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
            WHERE community_id = $1 AND p.created_at < $2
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
            WHERE p.community_id = $1 ORDER BY p.created_at DESC LIMIT $2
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
            WHERE c.slug = $2 AND p.id = $3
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
        	SELECT inserted.*,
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
    sqlx::query!(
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
	println!("{:?},{:?}",post_id,comment_id);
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
        sqlx::query!(
            r#"INSERT INTO community.votes (target_id, user_id, target_type, value) VALUES ($1, $2, 'comment', 1)"#,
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
        sqlx::query("UPDATE community.comments SET likes = likes + 1 WHERE id = $1")
            .bind(comment_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| {
                tracing::error!(
                    error = %e,
                    "Failed to update vote count"
                );
                CommunityError::Internal
            })?;
    } else if action == &LikeAction::Unlike {
        sqlx::query!(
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
