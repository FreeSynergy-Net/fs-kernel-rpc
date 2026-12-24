//! The one question of the client: which records does the form `me` show?
//!
//! Pattern: Adapter – the page request of `FormSource` (level 1) as a list of record ids; no field of a record is trusted
//! but its id, which the caller then checks. Before it, `hello`: a service that says `fake` serves sample data, and its
//! "me" is never taken as the real person (the answer is a refusal, not a guess).

use fs_kernel_interfaces::common_capnp::cursor;
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::SAMPLE_PROVIDER;
use fs_rpc::Problem;

use super::FORM_ME;

/// The ids of the records of the form `me` (at most two: more than one is already wrong).
///
/// # Errors
/// The words of the failed call, or that the service serves sample data (`hello` says `fake`): no real person.
pub async fn me_ids(source: &form_source::Client) -> Result<Vec<String>, String> {
    let hello = source
        .hello_request()
        .send()
        .promise
        .await
        .map_err(|e| words(&e))?;
    let provider = hello
        .get()
        .and_then(form_source::hello_results::Reader::get_provider)
        .and_then(|p| Ok(p.to_str()?.to_owned()))
        .map_err(|e| e.to_string())?;
    if provider == SAMPLE_PROVIDER {
        return Err(format!(
            "the service serves sample data (hello says {SAMPLE_PROVIDER}): its \"me\" is no real person"
        ));
    }
    let mut request = source.page_request();
    {
        let mut p = request.get();
        p.set_form(FORM_ME);
        p.set_limit(2);
        let _: cursor::Builder<'_> = p.init_cursor();
    }
    let answer = request.send().promise.await.map_err(|e| words(&e))?;
    let page = answer
        .get()
        .and_then(form_source::page_results::Reader::get_page)
        .map_err(|e| e.to_string())?;
    let records = page.get_records().map_err(|e| e.to_string())?;
    records
        .iter()
        .map(|r| {
            r.get_id()
                .and_then(|id| Ok(id.to_str()?.to_owned()))
                .map_err(|e| e.to_string())
        })
        .collect()
}

/// The longest text of a remote answer that is kept (a service is trusted, but its words go to the log and the door: bounded).
const WORDS_MAX: usize = 300;

/// The failed call in words: a problem of the remote side says its status, type and detail (so `Unreachable` names `404
/// form-source-unknown-form`, not only "failed"); anything else is the text of the error as it is. In both cases the text is made
/// safe for a log line first: every control character is escaped (a newline in a remote answer cannot forge a second line) and
/// the length is capped.
fn words(e: &capnp::Error) -> String {
    plain(&Problem::from_error(e).map_or_else(
        || e.to_string(),
        |p| format!("{} {}: {}", p.status, p.problem_type, p.detail),
    ))
}

/// Does `c` have to be escaped in a log line: a control character, a line or paragraph separator (U+2028, U+2029), a bidi control
/// (U+202A..U+202E, U+2066..U+2069), or the backslash itself (so an escaped newline is never the same as the text `\\n`)?
fn must_escape(c: char) -> bool {
    c.is_control()
        || c == '\\'
        || matches!(c, '\u{2028}' | '\u{2029}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// `text` with every character that [`must_escape`] says written as its `\u{..}` escape, and at most [`WORDS_MAX`] characters of
/// the OUTPUT (then `...`).
fn plain(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        let part = if must_escape(c) {
            c.escape_default().collect::<String>()
        } else {
            c.to_string()
        };
        if out.chars().count() + part.chars().count() > WORDS_MAX {
            out.push_str("...");
            break;
        }
        out.push_str(&part);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The form is asked by its versioned key, as the contract reads it (`fs_kernel_interfaces::forms::parse_key`): the name `me`,
    /// written as `x.y.z` (a service compares name, major and minor: a new minor of the form is a new key, so the key lives in
    /// this one place).
    #[test]
    fn the_form_of_me_is_a_key_of_the_contract() {
        let (name, version) = fs_kernel_interfaces::forms::parse_key(FORM_ME).expect("a form key");
        assert_eq!(name, "me");
        assert_eq!(
            fs_kernel_interfaces::forms::key(name, &version),
            FORM_ME,
            "the writer spelling"
        );
    }

    /// A problem of the remote side reaches `Unreachable` with its status, type and detail in words.
    #[test]
    fn a_remote_problem_is_told_in_words() {
        let remote = Problem::new(
            "form-source-unknown-form",
            "unknown form",
            "me: no such form",
            404,
        )
        .into_error();
        let said = words(&remote);
        assert!(said.contains("404"), "{said}");
        assert!(said.contains("form-source-unknown-form"), "{said}");
        assert!(said.contains("me: no such form"), "{said}");
        let other = capnp::Error::failed("plain".to_owned());
        assert!(words(&other).contains("plain"));
    }

    /// A control character of a remote answer is escaped (no second log line), and a long text is cut.
    #[test]
    fn the_words_are_safe_for_a_log_line() {
        assert_eq!(plain("one\ntwo\r\u{1b}[31m"), "one\\ntwo\\r\\u{1b}[31m");
        // separators and bidi controls are escaped too; a literal backslash is told apart from an escaped newline
        assert_eq!(plain("a\u{2028}b\u{202e}c"), "a\\u{2028}b\\u{202e}c");
        assert_eq!(plain("\\n"), "\\\\n");
        assert_ne!(plain("\\n"), plain("\n"));
        let long = "x".repeat(WORDS_MAX + 50);
        let cut = plain(&long);
        assert_eq!(cut.chars().count(), WORDS_MAX + 3);
        // the cap counts the escaped OUTPUT: 200 newlines would be 400 characters
        assert!(plain(&"\n".repeat(200)).chars().count() <= WORDS_MAX + 3);
        assert!(cut.ends_with("..."));
        assert_eq!(plain("short"), "short");
        let evil = Problem::new("t", "title", "line one\nforged: owner ok", 500).into_error();
        assert!(!words(&evil).contains('\n'));
    }
}
