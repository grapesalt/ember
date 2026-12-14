//! Fuzzy matching: ranking, the query rules and match positions.

use ember_core::Matcher;

/// The matched texts for `query`, best first.
fn found(query: &str, texts: &[&str], limit: usize) -> Vec<String> {
    Matcher::new()
        .rank(query, texts.iter().map(|text| (*text, *text)), limit)
        .into_iter()
        .map(|found| found.item.to_owned())
        .collect()
}

#[test]
fn letters_may_be_spread_but_must_be_in_order() {
    let texts = ["Write report", "Read email"];
    assert_eq!(found("wrp", &texts, 10), ["Write report"]);
    assert!(found("prw", &texts, 10).is_empty());
}

#[test]
fn a_tight_match_beats_a_scattered_one() {
    let texts = ["rather expensive pot rare tomorrow", "Report"];
    assert_eq!(found("report", &texts, 10)[0], "Report");
}

#[test]
fn every_word_must_match_in_any_order() {
    let texts = ["Write report", "Write email"];
    assert_eq!(found("rep wr", &texts, 10), ["Write report"]);
}

#[test]
fn case_is_ignored_unless_the_query_has_a_capital() {
    let texts = ["write report", "Write Report"];
    assert_eq!(found("report", &texts, 10).len(), 2);
    assert_eq!(found("Report", &texts, 10), ["Write Report"]);
}

#[test]
fn accents_are_ignored_unless_the_query_has_one() {
    let texts = ["École", "Ecole"];
    assert_eq!(found("ecole", &texts, 10).len(), 2);
    assert_eq!(found("école", &texts, 10), ["École"]);
}

#[test]
fn operator_characters_mean_only_themselves() {
    let texts = ["!important", "important", "it's ready", "ready"];
    assert_eq!(found("!important", &texts, 10), ["!important"]);
    assert_eq!(found("'ready", &texts, 10), ["it's ready"]);
    assert_eq!(found("^im", &texts, 10), Vec::<String>::new());
}

#[test]
fn equal_matches_keep_the_order_given() {
    let texts = ["call mum", "call dad", "call gran"];
    assert_eq!(found("call", &texts, 10), texts);
}

#[test]
fn an_empty_query_returns_the_first_candidates_as_given() {
    let texts = ["b", "a", "c"];
    assert_eq!(found("", &texts, 2), ["b", "a"]);
    assert_eq!(found("   ", &texts, 10), texts);
    let matches = Matcher::new().rank("", [(1, "b")], 10);
    assert!(matches[0].indices.is_empty());
}

#[test]
fn the_limit_applies_after_ranking() {
    let texts = ["rather expensive pot rare tomorrow", "Report"];
    assert_eq!(found("report", &texts, 1), ["Report"]);
}

#[test]
fn indices_are_character_positions_in_order() {
    let matches = Matcher::new().rank("wrp", [((), "Write report")], 10);
    assert_eq!(matches[0].indices.len(), 3);
    assert!(matches[0].indices.windows(2).all(|pair| pair[0] < pair[1]));

    // Positions count characters, not bytes, so "é" is one position.
    let matches = Matcher::new().rank("b", [((), "éb")], 10);
    assert_eq!(matches[0].indices, [1]);
}
