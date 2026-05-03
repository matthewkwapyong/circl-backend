use crate::{
    dto::{ SessionUser},
    jwt::RefreshClaims,
    model::{ User},
};
use cuid::cuid2;
use sqlx::{PgPool, Postgres, Transaction};

pub async fn query_create_user<'e, E>(executor: E, user: User) -> sqlx::Result<User>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    let rec = sqlx::query!(
        r#"INSERT INTO users (id, firstname,lastname,username, email, password_hash, created_at,email_verified)
               VALUES ($1, $2, $3, $4, $5, $6, $7,$8) RETURNING *"#,
        user.id,
        user.firstname,
        user.lastname,
        user.username,
        user.email,
        user.password_hash,
        user.created_at,
        user.email_verified
    )
    .fetch_one(executor)
    .await?;

    Ok(User {
        id: rec.id,
        firstname: rec.firstname,
        lastname: rec.lastname,
        email: rec.email,
        username: rec.username,
        password_hash: rec.password_hash,
        status: rec.status,
        email_verified: rec.email_verified,
        created_at: rec.created_at,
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
    sqlx::query_as!(
        SessionUser,
        r#"Select id,firstname,lastname,email,email_verified,username from users where id = $1"#,
        user_id
    )
    .fetch_optional(pool)
    .await
    // Ok(AuthUser {
    //     id: rec.id,
    //     email: rec.email,
    //     email_verified: rec.email_verified,
    //     username: rec.username,
    // })
}

pub async fn find_user_by_oauth(
    pool: &PgPool,
    provider: &str,
    provider_user_id: &str,
) -> sqlx::Result<Option<User>> {
    let record = sqlx::query_as!(
        User,
        r#"
        SELECT u.*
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
