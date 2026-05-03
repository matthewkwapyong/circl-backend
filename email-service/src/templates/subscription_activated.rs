pub fn subscription_activated_template(
    community_name: &str,
    interval: &str,
    current_period_end: &str,
) -> (String, String) {
    let subject = "Subscription Activated".to_string();
    let html = format!(
        r#"
        <h1>Subscription Activated!</h1>
        <p> You have successfully subscribed to {} community</p>
        <p> {interval} time periody</p>
        <p>ending {current_period_end}</p>
    "#,
        community_name
    );
    (subject, html)
}
