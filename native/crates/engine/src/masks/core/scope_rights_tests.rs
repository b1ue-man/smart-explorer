//! Rights of the rule changes (plan D3): strengthening without confirmation,
//! weakening only for `VerifiedUser`, a locked list refuses the agent.
use super::admin;
use super::admin_rules;
use super::doc::StoreDoc;
use super::lock_rules::ScopeMode;
use super::model::{Actor, ListId, MaskError};

fn doc_in(mode: ScopeMode) -> (StoreDoc, ListId) {
    let mut doc = StoreDoc::new();
    let list = admin::create_list(&mut doc, "Akten").unwrap();
    admin::add_scope(&mut doc, Actor::VerifiedUser, list, "/srv/regel").unwrap();
    admin_rules::add_scope_pattern(&mut doc, Actor::VerifiedUser, list, "^/srv/rx").unwrap();
    admin_rules::set_scope_mode(&mut doc, Actor::VerifiedUser, list, mode).unwrap();
    (doc, list)
}

fn apply(change: &str, doc: &mut StoreDoc, actor: Actor, list: ListId) -> Result<(), MaskError> {
    match change {
        "add path" => admin::add_scope(doc, actor, list, "/srv/neu").map(|_| ()),
        "add regex" => admin_rules::add_scope_pattern(doc, actor, list, "neu$").map(|_| ()),
        "remove path" => admin::remove_scope(doc, actor, list, "/srv/regel"),
        "remove regex" => admin_rules::remove_scope_pattern(doc, actor, list, "^/srv/rx"),
        "to deny" => admin_rules::set_scope_mode(doc, actor, list, ScopeMode::Deny),
        "to allow" => admin_rules::set_scope_mode(doc, actor, list, ScopeMode::Allow),
        other => panic!("unknown change {other}"),
    }
}

#[test]
fn masks_scope_task_rule_rights_follow_the_mode() {
    use Actor::*;
    let strengthen = [true, true, true, true];
    let weaken = [false, false, false, true];
    let rows = [
        (ScopeMode::Allow, "add path", strengthen),
        (ScopeMode::Allow, "add regex", strengthen),
        (ScopeMode::Allow, "remove path", weaken),
        (ScopeMode::Allow, "remove regex", weaken),
        // Allow → Deny with rules frees the paths they locked.
        (ScopeMode::Allow, "to deny", weaken),
        (ScopeMode::Deny, "add path", weaken),
        (ScopeMode::Deny, "add regex", weaken),
        (ScopeMode::Deny, "remove path", strengthen),
        (ScopeMode::Deny, "remove regex", strengthen),
        (ScopeMode::Deny, "to allow", weaken),
    ];
    for (mode, change, allowed) in rows {
        for (actor, allowed) in [Agent, Cli, Gui, VerifiedUser].into_iter().zip(allowed) {
            let (mut doc, list) = doc_in(mode);
            let before = doc.config_generation;
            let result = apply(change, &mut doc, actor, list);
            assert_eq!(result.is_ok(), allowed, "{change} in {mode:?} by {actor:?}");
            if allowed {
                assert!(doc.config_generation > before, "{change}: nothing changed");
            } else {
                assert!(
                    matches!(result, Err(MaskError::NotAllowed(_))),
                    "{result:?}"
                );
                assert_eq!(
                    doc.config_generation, before,
                    "{change}: refused but changed"
                );
            }
        }
    }
}

#[test]
fn masks_scope_task_locked_list_and_mode_switch_without_rules() {
    // A list without rules may go from Allow to Deny without confirmation.
    let mut doc = StoreDoc::new();
    let list = admin::create_list(&mut doc, "Leer").unwrap();
    assert!(!doc.lockdown());
    admin_rules::set_scope_mode(&mut doc, Actor::Agent, list, ScopeMode::Deny).unwrap();
    assert!(doc.lockdown(), "a Deny list locks everything");
    assert!(admin_rules::set_scope_mode(&mut doc, Actor::Agent, list, ScopeMode::Allow).is_err());
    // A locked list refuses every change of the agent, also strengthening.
    let (mut doc, list) = doc_in(ScopeMode::Allow);
    admin::set_locked(&mut doc, Actor::Agent, list, true).unwrap();
    for change in ["add path", "add regex"] {
        assert!(
            matches!(
                apply(change, &mut doc, Actor::Agent, list),
                Err(MaskError::Locked(_))
            ),
            "{change}"
        );
        assert!(
            apply(change, &mut doc, Actor::Cli, list).is_ok(),
            "{change}"
        );
    }
    // An invalid regex is refused before any right is checked.
    assert!(matches!(
        admin_rules::add_scope_pattern(&mut doc, Actor::VerifiedUser, list, "(x"),
        Err(MaskError::InvalidScope(_))
    ));
    // The summary shows mode and both kinds of rules.
    let summary = &admin::summaries(&doc)[0];
    assert_eq!(summary.scope_mode, ScopeMode::Allow);
    assert_eq!(summary.scope_patterns, ["^/srv/rx", "neu$"]);
    assert!(summary.scopes.contains(&"/srv/regel".to_string()));
}
