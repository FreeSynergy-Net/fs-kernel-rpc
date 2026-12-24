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

/// The failed call in words: a problem of the remote side says its status, type and detail (so `Unreachable` names `404
/// form-source-unknown-form`, not only "failed"); anything else is the text of the error as it is.
fn words(e: &capnp::Error) -> String {
    Problem::from_error(e).map_or_else(
        || e.to_string(),
        |p| format!("{} {}: {}", p.status, p.problem_type, p.detail),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The form is asked by its versioned name: `<name>@<major>.<minor>.<patch>` (the bare `me` is refused by person with 404).
    #[test]
    fn the_form_of_me_is_a_versioned_name() {
        let (name, version) = FORM_ME.split_once('@').expect("a versioned form name");
        assert_eq!(name, "me");
        let parts: Vec<_> = version.split('.').collect();
        assert_eq!(parts.len(), 3, "{version}");
        assert!(parts.iter().all(|p| p.parse::<u32>().is_ok()), "{version}");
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
}
