use crate::{dto::SessionUser, model::User};
use cuid::cuid2;
use sqlx::{PgConnection, PgPool, Postgres, Transaction};

pub async fn query_create_user(
    executor: &mut PgConnection,
    user: User,
) -> sqlx::Result<User> {
    let rec = sqlx::query!(
        r#"INSERT INTO users (id, firstname,lastname,username, email, password_hash, created_at,email_verified)
               VALUES ($1, $2, $3, $4, $5, $6, $7,$8) RETURNING status, updated_at"#,
        user.id,
        user.firstname,
        user.lastname,
        user.username,
        user.email,
        user.password_hash,
        user.created_at,
        user.email_verified
    )
    .fetch_one(&mut *executor)
    .await?;

    // Assign default 'user' role (role_id = 3)
    sqlx::query!(
        r#"INSERT INTO user_roles (user_id, role_id) VALUES ($1, 3) ON CONFLICT DO NOTHING"#,
        user.id
    )
    .execute(&mut *executor)
    .await?;

    Ok(User {
    id: user.id,
    firstname: user.firstname,
    lastname: user.lastname,
    email: user.email,
    username: user.username,
    password_hash: user.password_hash,
    has_profile_picture: false,
    status: rec.status,
    email_verified: user.email_verified,
    created_at: user.created_at,
    updated_at: rec.updated_at,
})
}
pub async fn create_email_verification_token(
    pool: &mut Transaction<'_, Postgres>,
    user_id: &str,
) -> Result<String, sqlx::Error> {
    let token = cuid2();
    let expires_at = chrono::Utc::now() + chrono::Duration::hours(24);
    sqlx::query!(
        r#"
        INSERT INTO user_tokens (id, user_id, token, token_type, expires_at)
        VALUES ($1,$2,$3,'email_verification',$4)
        "#,
        cuid2(),
        user_id,
        token,
        expires_at.naive_utc()
    )
    .execute(pool.as_mut())
    .await?;
    Ok(token)
}

pub async fn verify_email_token(pool: &PgPool, token: &str) -> Result<bool, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    let row = sqlx::query!(
        r#"
        SELECT user_id FROM user_tokens
        WHERE token = $1
          AND token_type = 'email_verification'
          AND used = false
          AND expires_at > now()
        "#,
        token
    )
    .fetch_optional(&mut *transaction)
    .await?;

    if let Some(rec) = row {
        // Mark email verified
        sqlx::query!(
            "UPDATE users SET email_verified = true WHERE id = $1",
            rec.user_id
        )
        .execute(&mut *transaction)
        .await?;
        // Mark token as used
        sqlx::query!("UPDATE user_tokens SET used = true WHERE token = $1", token)
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
        Ok(true)
    } else {
        transaction.rollback().await?;
        Ok(false)
    }
}

pub async fn get_user_by_email(pool: &PgPool, email: &str) -> sqlx::Result<Option<User>> {
    sqlx::query_as::<_, User>(r#"Select * from users where email = $1"#)
        .bind(email)
        .fetch_optional(pool)
        .await
}

pub async fn get_user_auth(pool: &PgPool, user_id: &str) -> sqlx::Result<Option<SessionUser>> {
    let user_row = sqlx::query!(
        r#"SELECT id, firstname, lastname, email, email_verified, username, status FROM users WHERE id = $1"#,
        user_id
    )
    .fetch_optional(pool)
    .await?;

    let Some(user) = user_row else {
        return Ok(None);
    };

    let roles = sqlx::query_scalar!(
        r#"SELECT r.name FROM roles r JOIN user_roles ur ON ur.role_id = r.id WHERE ur.user_id = $1"#,
        user_id
    )
    .fetch_all(pool)
    .await?;

    let roles = if roles.is_empty() { vec!["user".to_string()] } else { roles };

    Ok(Some(SessionUser {
        id: user.id,
        firstname: user.firstname,
        lastname: user.lastname,
        email: user.email,
        username: user.username,
        email_verified: user.email_verified,
        status: user.status,
        roles,
    }))
}

pub async fn get_admin_metrics(pool: &PgPool) -> sqlx::Result<crate::dto::AdminAuthMetricsDto> {
    let total_users = sqlx::query_scalar!("SELECT COUNT(*) FROM users")
        .fetch_one(pool)
        .await?
        .unwrap_or(0);

    let active_users = sqlx::query_scalar!("SELECT COUNT(*) FROM users WHERE status = 'active'")
        .fetch_one(pool)
        .await?
        .unwrap_or(0);

    let suspended_users = sqlx::query_scalar!("SELECT COUNT(*) FROM users WHERE status = 'suspended'")
        .fetch_one(pool)
        .await?
        .unwrap_or(0);

    Ok(crate::dto::AdminAuthMetricsDto {
        total_users,
        active_users,
        suspended_users,
    })
}

pub async fn get_admin_users(
    pool: &PgPool,
    search: Option<&str>,
) -> sqlx::Result<Vec<crate::dto::AdminUserDto>> {
    struct UserRow {
        id: String,
        email: String,
        username: Option<String>,
        firstname: Option<String>,
        lastname: Option<String>,
        status: String,
        created_at: chrono::NaiveDateTime,
    }

    let rows = if let Some(q) = search {
        let pattern = format!("%{}%", q);
        sqlx::query_as!(
            UserRow,
            r#"
            SELECT id, email, username, firstname, lastname, status, created_at
            FROM users
            WHERE email ILIKE $1 OR username ILIKE $1 OR firstname ILIKE $1 OR lastname ILIKE $1
            ORDER BY created_at DESC
            LIMIT 100
            "#,
            pattern
        )
        .fetch_all(pool)
        .await?
    } else {
        sqlx::query_as!(
            UserRow,
            r#"
            SELECT id, email, username, firstname, lastname, status, created_at
            FROM users
            ORDER BY created_at DESC
            LIMIT 100
            "#
        )
        .fetch_all(pool)
        .await?
    };

    let mut result = Vec::with_capacity(rows.len());
    for u in rows {
        let roles = sqlx::query_scalar!(
            r#"SELECT r.name FROM roles r JOIN user_roles ur ON ur.role_id = r.id WHERE ur.user_id = $1"#,
            u.id
        )
        .fetch_all(pool)
        .await?;
        let roles = if roles.is_empty() { vec!["user".to_string()] } else { roles };

        result.push(crate::dto::AdminUserDto {
            id: u.id,
            email: u.email,
            username: u.username,
            firstname: u.firstname,
            lastname: u.lastname,
            status: u.status,
            created_at: u.created_at,
            roles,
        });
    }

    Ok(result)
}

pub async fn update_user_status(
    pool: &PgPool,
    user_id: &str,
    new_status: &str,
) -> sqlx::Result<bool> {
    let res = sqlx::query!(
        "UPDATE users SET status = $1, updated_at = now() WHERE id = $2",
        new_status,
        user_id
    )
    .execute(pool)
    .await?;

    Ok(res.rows_affected() > 0)
}

pub async fn find_user_by_oauth(
    pool: &PgPool,
    provider: &str,
    provider_user_id: &str,
) -> sqlx::Result<Option<User>> {
    let record = sqlx::query_as!(
        User,
        r#"
        SELECT
            u.id,
            u.firstname,
            u.lastname,
            u.email,
            u.password_hash,
            u.username,
            u.has_profile_picture,
            u.status,
            u.created_at,
            u.email_verified,
            u.updated_at
        FROM users u
        JOIN user_identities ui ON ui.user_id = u.id
        WHERE ui.provider = $1 AND ui.provider_user_id = $2
        "#,
        provider,
        provider_user_id
    )
    .fetch_optional(pool)
    .await?;
    Ok(record)
}

pub async fn link_oauth_identity<'e, E>(
    executor: E,
    user_id: &str,
    provider: &str,
    provider_user_id: &str,
    email: Option<&str>,
) -> sqlx::Result<()>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    sqlx::query!(
        r#"
        INSERT INTO user_identities (user_id, provider, provider_user_id, email, created_at)
        VALUES ($1, $2, $3, $4, now())
        ON CONFLICT (provider, provider_user_id) DO NOTHING
        "#,
        user_id,
        provider,
        provider_user_id,
        email
    )
    .execute(executor)
    .await?;
    Ok(())
}

// provider_user_id: String,
// ) -> sqlx::Result<Option<OauthUserInfo>> {
// let rec = sqlx::query_as::<_, OauthUserInfo>(
//     r#"
//     SELECT user_id
//     FROM user_identities
//     WHERE provider = $1 AND provider_user_id = $2;
//     "#,
// )
// .bind(provider)
// .bind(provider_user_id)
// .fetch_optional(pool)
// .await?;
// Ok(rec)
// }

// ) -> sqlx::Result<Option<RefreshToken>> {
//     sqlx::query_as!(
//         RefreshToken,
//         r"
//         SELECT token_hash, revoked, expires_at
//         FROM refresh_tokens
//         WHERE id = $1 AND user_id = $2
//         ",
//         claims.jti,
//         claims.sub
//     )
//     .fetch_optional(pool)
//     .await
// }

// pub async fn create_user_
