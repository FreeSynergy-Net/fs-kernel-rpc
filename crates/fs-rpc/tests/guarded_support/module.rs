//! The contract side of `Notes`: what the door asks the fake module (split from `mod.rs`, 300-line rule).

use super::*;
use fs_kernel_interfaces::module::kinds;
use fs_kernel_interfaces::module::{AnsweredType, ServedKey, TargetType};

impl ModuleRead for Notes {
    fn declared(&self) -> &Declaration {
        &self.declared
    }
    fn level(&self) -> u32 {
        2
    }
    fn provider(&self) -> &str {
        self.provider
    }
    fn rules(&self) -> &dyn RightsRules {
        &self.rules
    }

    async fn page(&self, _: &Context, q: PageQuery) -> Result<Page, Refusal> {
        self.spy.page()?;
        // The one served entry of `notes@1.0`: the type `Note`. An asker that names another type gets `unknown-form`; one that
        // names none gets this entry, as before; the echo tells which entry answered.
        let served = ServedKey::new(TargetType::parse("Note").unwrap(), "notes@1.0.0").unwrap();
        let Some(served) = q.pick([(&served, &served)]) else {
            return Err(Refusal::saying(&kinds::UNKNOWN_FORM, "not this type"));
        };
        let notes = self.notes.borrow();
        let mut ids: Vec<&String> = notes.keys().collect();
        ids.sort();
        let mut page = Page::default();
        page.may = vec![CREATE.into(), SET.into()];
        page.records = ids
            .into_iter()
            .map(|id| {
                let n = &notes[id];
                let mut r = RecordView::default();
                r.id = id.clone();
                r.may = vec![SET.into()];
                r.values = vec![Value::new("text", &n.text), Value::new("secret", &n.secret)];
                r
            })
            .collect();
        self.spy.paginate(&mut page, &q.cursor);
        page.answered = AnsweredType::of(served);
        Ok(page)
    }

    async fn blob(&self, _: &Context, record: &str, field: &str) -> Result<Blob, Refusal> {
        self.spy.blob(record, field)?;
        let mut b = Blob::default();
        b.media_type = "text/plain".into();
        b.bytes = b"scribble".to_vec();
        Ok(b)
    }

    async fn changes(&self, cx: &Context, q: ChangesQuery) -> Result<ChangePage, Refusal> {
        self.queries.borrow_mut().push(q.clone());
        let mut page = ChangePage::default();
        page.changes = self
            .log
            .borrow()
            .iter()
            .filter(|c| q.run.is_empty() && c.origin.program() == cx.claimed().program)
            .cloned()
            .collect();
        if self.huge_change.get() {
            page.changes.push(ChangeRef::new(
                &"a".repeat(33 * 1024 * 1024),
                "note-1",
                "1",
                "",
                Origin::new("", "", "", ""),
                ChangeKind::Create,
                Utc::from_millis(1),
            ));
        }
        Ok(page)
    }

    fn feed(&self, sink: ChangeFeed) {
        self.spy.calls.borrow_mut().push("feed");
        self.sinks.borrow_mut().push(sink);
    }

    fn on_feed_break(&self, sink: FeedBreak) {
        self.spy.calls.borrow_mut().push("break");
        self.spy.breaks.borrow_mut().push(sink);
    }

    async fn resolve_scope(&self, _: &Context, _: &str, scope: &str) -> Result<String, Refusal> {
        self.spy.resolve(scope)
    }

    /// Form `notes@1.0.0` (or empty = all); a scope is the id of one note (empty = all).
    fn follows(&self, _: &Context, form: &str, scope: &str) -> Result<Follow, Refusal> {
        if !form.is_empty() && form != "notes@1.0.0" {
            return Err(Refusal::saying(&kinds::UNKNOWN_FORM, ""));
        }
        self.spy.followed.borrow_mut().push(scope.to_owned());
        if scope.is_empty() {
            return Ok(Follow::all());
        }
        let scope = scope.to_owned();
        Ok(Follow::by(move |c| c.object == scope))
    }
}

impl ModuleCore for Notes {
    async fn apply(&self, sent: &Stamped) -> Result<Applied, Refusal> {
        let (cx, cmd) = (sent.who(), &sent.command().what);
        self.applied.borrow_mut().push(cx.clone());
        self.sent.borrow_mut().push(sent.clone());
        let (id, rev, kind) = if cmd.command == CREATE {
            let id = format!("note-{}", self.notes.borrow().len() + 1);
            self.rules
                .owners
                .lock()
                .unwrap()
                .insert(id.clone(), cx.person().clone());
            self.notes.borrow_mut().insert(
                id.clone(),
                Note {
                    text: value(cmd, "text").unwrap_or_default().into(),
                    secret: value(cmd, "secret").unwrap_or_default().into(),
                    rev: 1,
                },
            );
            (id, 1, ChangeKind::Create)
        } else {
            let id = cmd.record.clone().unwrap_or_default();
            let mut notes = self.notes.borrow_mut();
            let Some(note) = notes.get_mut(&id) else {
                return Err(Refusal::saying(&kinds::UNKNOWN_RECORD, ""));
            };
            if let Some(expect) = &cmd.expect {
                if expect.wire() != note.rev.to_string() {
                    let by_object = self
                        .conflict_by
                        .borrow()
                        .clone()
                        .unwrap_or_else(|| id.clone());
                    let by = ChangeRef::new(
                        "00000000-0000-7000-8000-0000000000ff",
                        &by_object,
                        &note.rev.to_string(),
                        expect.wire(),
                        Origin::new("urn:uuid:other", "other", "", ""),
                        ChangeKind::Update,
                        Utc::from_millis(1),
                    );
                    let clash = if let Some(mine) = value(cmd, "secret") {
                        FieldClash::new("secret", &note.secret, mine)
                            .on(&self.spy.record_named(&id))
                    } else {
                        FieldClash::new("text", &note.text, value(cmd, "text").unwrap_or_default())
                            .on(&self.spy.record_named(&id))
                    };
                    return Err(Refusal::conflict(
                        "changed-since",
                        Conflict::new(by, vec![clash]),
                    ));
                }
            }
            note.text = value(cmd, "text").unwrap_or_default().into();
            note.rev += 1;
            (id, note.rev, ChangeKind::Update)
        };
        let change = self.change(cx, &id, rev, kind);
        self.log.borrow_mut().push(change.clone());
        self.announce(&change);
        let mut applied = Applied::default();
        applied.record = id;
        applied.change = Some(change);
        Ok(applied)
    }

    async fn command_of(&self, _: &Context, change: &str) -> Result<Option<String>, Refusal> {
        self.undo.asked.set(self.undo.asked.get() + 1);
        if self.undo.lookup_fails.get() {
            return Err(undo::secret_conflict(
                change,
                &self.notes.borrow()["note-1"].secret,
                &self.spy.record_named("note-1"),
            ));
        }
        Ok(self.undo.made_by.borrow().clone())
    }

    /// The bytes of `note.create` and the like: size asked TWICE (the door answers the second from its memory), then read in
    /// chunks of four; what came is kept with the stamp.
    async fn apply_with_blob(
        &self,
        sent: &Stamped,
        source: &impl PulledBlob,
    ) -> Result<Applied, Refusal> {
        let (first, second) = (source.size().await?, source.size().await?);
        assert_eq!(first.bytes, second.bytes);
        let mut got = Vec::new();
        loop {
            let part = source.read(got.len() as u64, 4).await?;
            if part.is_empty() {
                break;
            }
            got.extend(part);
        }
        self.blobs.borrow_mut().push((sent.clone(), got));
        Ok(Applied::default())
    }

    async fn revert(
        &self,
        cleared: ClearedRevert<'_>,
        _: StepRef,
        _: Utc,
    ) -> Result<Applied, Refusal> {
        let (cx, change) = (cleared.cx(), cleared.change());
        self.undo.reverted.set(self.undo.reverted.get() + 1);
        if self.revert_conflict.get() {
            return Err(undo::secret_conflict(
                change,
                &self.notes.borrow()["note-1"].secret,
                &self.spy.record_named("note-1"),
            ));
        }
        let mut applied = Applied::default();
        applied.text = format!("reverted {change} for {}", cx.claimed().program);
        Ok(applied)
    }
}
