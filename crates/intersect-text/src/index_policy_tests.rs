use super::*;

#[test]
fn evaluation_indexes_declared_query_dependencies_and_opposite_endpoints() {
    let ecore = include_str!("../assets/fixtures/library/library.ecore")
        .replace("copies", "inventory")
        .replace("BookCopy/library", "BookCopy/catalog")
        .replace("name=\"library\" eType", "name=\"catalog\" eType");
    let grammar =
        include_str!("../assets/fixtures/library/library.xtext").replace("copies", "inventory");
    // Count reads a collection directly; it must not cause every contained
    // member to receive a secondary index entry. Incoming validation does query.
    let semantics = include_str!("../assets/fixtures/library/library-behavior.rcore")
        .replace("count(`copies`)", "count(`members`)")
        .replace("self.`copy`, \"copy\"", "self.`member`, \"member\"");
    let package = compile_migrated_fixture(&ecore, &grammar, &semantics).unwrap();
    assert_eq!(
        evaluation_index_policy(&package),
        storage::IndexPolicy::selected(["name", "copy", "member", "inventory", "catalog"])
    );
}

#[test]
fn evaluation_indexes_native_v82_unique_scalar_collections_for_append_membership() {
    let ecore = include_str!("../../../fixtures/xtext/scalar-collections/collections.ecore");
    let mut package = compile_migrated_fixture(
        ecore,
        r#"grammar audit.IndexedCollections with org.eclipse.xtext.common.Terminals
           import "urn:intersect:xtext:mini-kerml:terminal-spellings:1" as k
           Model returns k::Model: 'root' name=ID;"#,
        r#"rcore 1; package emptyRules version "1";"#,
    )
    .unwrap();
    assert_eq!(
        evaluation_index_policy(&package),
        storage::IndexPolicy::selected(["name"])
    );
    package.grammar.as_mut().unwrap().profile = grammar::Profile::NativeV82;
    assert_eq!(
        evaluation_index_policy(&package),
        storage::IndexPolicy::selected(["name", "labels", "numbers"])
    );
}
