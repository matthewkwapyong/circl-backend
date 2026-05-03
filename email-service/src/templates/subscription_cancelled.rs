pub fn subscription_cancelled_template(community_name: &str,access_until: &str) -> (String, String) {
    let subject = "Subscription Cancelled".to_string();
    let html = format!(
        r#"
        <h1>Subscription Cancelled!</h1>
        <p> You have cancelled your subscription to {}</p>
        <p>You still have access to this community till {access_until}
        "#,
        community_name
    );
    (subject, html)
}