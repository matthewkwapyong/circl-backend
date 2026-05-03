pub fn password_reset_template(link: &str) -> (String, String)  {
    let subject = "Password Reset".to_string();
    let html = format!(
        r#"<!DOCTYPE html>
        	<html>
        	<head>
        		<title>Password Reset</title>
        	</head>
        	<body>
        	<p>You requested a password reset. Use the following Link to reset your password:</p>
        	<a href="{}">Reset Password</a>
        	</body>
        	</html>
        "#,
        link
    );
    (subject, html)
}
