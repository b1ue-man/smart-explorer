pub fn open_url(url: &str) -> Result<(), String> {
    open_url_with("xdg-open", url)
}

fn open_url_with(program: &str, url: &str) -> Result<(), String> {
    let mut child = std::process::Command::new(program)
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|error| {
            format!("Browser konnte nicht über {program} gestartet werden: {error}")
        })?;
    let _ = std::thread::Builder::new()
        .name("se-url-open-reap".into())
        .spawn(move || {
            let _ = child.wait();
        });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::open_url_with;

    #[test]
    fn missing_browser_launcher_reports_program_without_leaking_url() {
        let secret_url =
            "https://accounts.google.com/o/oauth2/v2/auth?state=SECRET_STATE_99&code_challenge=CHAL_77";
        let error = open_url_with("se-missing-browser-starter-r1-1-016", secret_url)
            .expect_err("missing browser starter must return an error");
        assert!(
            error.contains("se-missing-browser-starter-r1-1-016"),
            "{error}"
        );
        assert!(!error.contains("SECRET_STATE_99"), "{error}");
        assert!(!error.contains("CHAL_77"), "{error}");
        assert!(!error.contains("accounts.google.com"), "{error}");
    }
}
