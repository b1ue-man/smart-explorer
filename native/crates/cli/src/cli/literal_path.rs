//! Never let Win32 silently redirect a literal component to a sibling.
pub(in crate::cli) fn check_literal(spec: &str) -> Result<(), String> {
    if spec.trim().is_empty() {
        return Err("a path must not be blank".into());
    }
    if cfg!(windows)
        && spec
            .split(['/', '\\'])
            .any(|name| !matches!(name, "." | "..") && name.ends_with([' ', '.']))
    {
        return Err(format!(
            "Windows cannot address this literal path: {spec:?}"
        ));
    }
    Ok(())
}

#[test]
fn m8_literal_paths_reject_blank_input_without_normalizing_saved_names() {
    assert!(check_literal("").is_err());
    assert!(check_literal("  ").is_err());
    assert!(super::join_under("  ", "x").is_err());
    assert!(super::join_under("/a", "  ").is_err());
    assert_eq!(super::join_under("/a ", " x ").unwrap(), "/a / x ");
    assert_eq!(super::join_under("/a ", "").unwrap(), "/a ");
    assert_eq!(check_literal("name ").is_err(), cfg!(windows));
}
