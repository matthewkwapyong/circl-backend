pub fn verification_email(link: &str) -> (String, String) {
    let subject = "Verify your email".to_string();
    let html = format!(
        r#"
        <h1>Welcome!</h1>
        <p>Click the link below to verify your email:</p>
        <a href="{link}">
            Verify Email
        </a>
        <p>This link expires in 24 hours.</p>
    "#
    );
    (subject, html)
}