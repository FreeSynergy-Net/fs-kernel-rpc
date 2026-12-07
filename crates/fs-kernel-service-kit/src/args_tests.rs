//! Tests of `args.rs`: every refusal with its exact words.
//!
//! Pattern: none, tests.

use super::*;

const RULES: ArgRules<'static> = ArgRules {
    refused: &[
        Refused {
            path: "order",
            why: "the place is given by the neighbour cards `after` and `before` (record ids), never by a number",
        },
        Refused {
            path: "index",
            why: "never by a number",
        },
    ],
    uid_max: 255,
};

fn list(of: &[(&str, &str)]) -> Vec<(String, String)> {
    of.iter()
        .map(|(p, t)| ((*p).to_owned(), (*t).to_owned()))
        .collect()
}

fn refused<T: std::fmt::Debug>(got: Result<T, Failure>) -> String {
    let p = got.expect_err("must be refused");
    assert_eq!(p.problem_type, "form-source-bad-arguments");
    assert_eq!(p.title, "Bad arguments");
    assert_eq!(p.status, 400);
    p.detail.clone()
}

#[test]
fn allowed_values_come_back_by_path() {
    let values = [Value::new("name", "a"), Value::new("after", "")];
    let got = RULES
        .text_args(&pairs(&values), &["name", "after"])
        .expect("allowed");
    assert_eq!(got.len(), 2);
    assert_eq!(got["name"], "a");
    assert_eq!(got["after"], "");
}

#[test]
fn a_refused_path_says_the_reason_of_the_module_even_if_allowed() {
    let got = RULES.text_args(&list(&[("order", "1")]), &["order"]);
    assert_eq!(
        refused(got),
        "\"order\" is not taken: the place is given by the neighbour cards `after` and `before` (record ids), never by a number"
    );
    let got = RULES.text_args(&list(&[("index", "-1")]), &["name"]);
    assert_eq!(refused(got), "\"index\" is not taken: never by a number");
}

#[test]
fn unknown_and_doubled_arguments_are_refused() {
    let got = RULES.text_args(&list(&[("x", "1")]), &["id", "name"]);
    assert_eq!(refused(got), "unknown argument \"x\" (allowed: id, name)");
    let got = RULES.text_args(&list(&[("id", "1"), ("id", "1")]), &["id"]);
    assert_eq!(refused(got), "argument \"id\" given twice");
}

#[test]
fn a_missing_argument_is_refused_and_an_empty_optional_is_none() {
    let mut got = BTreeMap::from([("a".to_owned(), String::new())]);
    assert_eq!(take_optional(&mut got, "a"), None);
    assert_eq!(take_optional(&mut got, "b"), None);
    assert_eq!(refused(take(&mut got, "name")), "`name` is missing");
    got.insert("name".to_owned(), "n".to_owned());
    assert_eq!(take(&mut got, "name").expect("there"), "n");
    assert!(got.is_empty());
}

#[test]
fn the_id_limit_is_the_one_of_the_module() {
    let rules = ArgRules {
        refused: &[],
        uid_max: 3,
    };
    assert!(rules.check_uid("abc").is_ok());
    for uid in ["", "abcd"] {
        assert_eq!(
            refused(rules.check_uid(uid)),
            "`record` must be a uid of 1 to 3 bytes"
        );
    }
}

#[test]
fn expect_is_empty_or_a_revision() {
    assert_eq!(parse_expect("").expect("any"), None);
    assert_eq!(parse_expect("7").expect("revision"), Some(7));
    assert_eq!(
        refused(parse_expect("-1")),
        "`expect` is not a revision (decimal text)"
    );
}

#[test]
fn a_step_is_whole_or_not_there() {
    assert_eq!(parse_step("", "").expect("none"), None);
    let both = Some(("r".to_owned(), "s".to_owned()));
    assert_eq!(parse_step("r", "s").expect("step"), both);
    for (run, step) in [("r", ""), ("", "s")] {
        assert_eq!(
            refused(parse_step(run, step)),
            "`step.run` and `step.step` are both given or both empty"
        );
    }
}
