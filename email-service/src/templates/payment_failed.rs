
pub fn payment_failed_template(community_name: &str) -> (String, String) {
    let subject = "Payment Failed".to_string();
    let html = format!(
        r#"
        <h1>Payment Failed</h1>
        <p> your payment to {community_name} failed</p>
        "#,
    );
    (subject, html)
}