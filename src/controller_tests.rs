use super::*;

#[test]
fn rate_limit_updates_are_live_and_failures_do_not_break_chat() {
    let mut app = chat_fixture();
    app.ready = true;
    app.pending.insert(910, Pending::RateLimits);
    app.process(json!({"id":910,"error":{"code":-32601,"message":"unsupported"}}));
    assert!(app.ready && app.error.is_none());
    assert!(app.rate_limits.error.is_some());
    app.notification(json!({"method":"account/rateLimits/updated","params":{"rateLimits":{"limitId":"codex","primary":{"usedPercent":42,"windowDurationMins":300}}}}));
    assert_eq!(
        app.rate_limits.buckets["codex"]
            .primary
            .as_ref()
            .unwrap()
            .used_percent,
        42.
    );
    assert!(app.rate_limits.error.is_none());
}

#[test]
fn browser_login_refreshes_auth_and_supports_cancel_and_retry() {
    let mut app = chat_fixture();
    app.connect(&Wake::default());
    pump_until(&mut app, |a| a.ready && a.pending.is_empty());
    app.send(json!({"method":"test/sign_out"}));
    pump_until(&mut app, |a| a.needs_auth);
    assert!(!app.can_send());
    app.rpc(
        "account/login/start",
        json!({"type":"chatgpt"}),
        Pending::Login,
    );
    pump_until(&mut app, |a| a.auth_url.is_some());
    assert_eq!(app.login_id.as_deref(), Some("test-login"));
    app.rpc(
        "account/login/cancel",
        json!({"loginId":"test-login"}),
        Pending::CancelLogin,
    );
    pump_until(&mut app, |a| a.login_id.is_none() && a.pending.is_empty());
    assert!(app.needs_auth);
    assert!(app.auth_url.is_none());
    app.rpc(
        "account/login/start",
        json!({"type":"chatgpt"}),
        Pending::Login,
    );
    pump_until(&mut app, |a| a.auth_url.is_some());
    app.send(json!({"method":"test/login_complete"}));
    pump_until(&mut app, |a| !a.needs_auth && a.pending.is_empty());
    assert!(app.auth_url.is_none() && app.login_id.is_none());
    assert!(app.can_send());
    app.disconnect();
    assert!(!app.needs_auth && app.login_id.is_none());
}

#[test]
fn malformed_login_response_does_not_offer_an_unsafe_browser_link() {
    let mut app = chat_fixture();
    app.pending.insert(900, Pending::Login);
    app.process(json!({"id":900,"result":{"authUrl":"file:///sensitive-file"}}));
    assert!(app.auth_url.is_none());
    assert!(app.error.as_ref().unwrap().contains("로그인 주소"));
}

fn chat_fixture() -> MiniApp {
    let mut app = MiniApp::new(
        &Wake::default(),
        Settings {
            cwd: crate::transport::test_cwd().into(),
            ..Default::default()
        },
        format!("{}/tests/mock_codex.py", env!("CARGO_MANIFEST_DIR")),
    );
    app.models = vec![
        json!({"model":"test-model","isDefault":true,"defaultReasoningEffort":"medium","supportedReasoningEfforts":[{"reasoningEffort":"low"},{"reasoningEffort":"medium"},{"reasoningEffort":"high"}]}),
        json!({"model":"other-model","defaultReasoningEffort":"low","supportedReasoningEfforts":[{"reasoningEffort":"low"}]}),
    ];
    app.settings.model = "test-model".into();
    app
}

#[test]
fn serial_queue_waits_for_background_turn_and_preserves_a_new_draft() {
    let mut app = live_worker();
    app.new_chat();
    pump_until(&mut app, |a| a.ready);
    app.prompt = "queued task".into();
    app.submit();
    assert!(!app.busy);
    assert_eq!(app.queued_job.as_ref().unwrap().prompt, "queued task");
    assert_eq!(app.running_count(), 1);
    app.prompt = "newer draft".into();
    app.sessions[0]
        .backend
        .as_ref()
        .unwrap()
        .send(json!({"method":"test/finish"}))
        .unwrap();
    pump_until(&mut app, |a| {
        a.queued_job.is_none() && a.thread_id.is_some()
    });
    pump_until(&mut app, |a| !a.busy && !a.loading);
    assert_eq!(app.prompt, "newer draft");
    assert!(
        !app.transcript
            .messages
            .iter()
            .any(|m| m.title == "전송 실패")
    );
    assert!(
        app.transcript
            .messages
            .iter()
            .any(|m| m.body == "queued task")
    );
}

#[test]
fn unreachable_first_queued_project_does_not_block_later_work() {
    let mut app = chat_fixture();
    app.connect(&Wake::default());
    pump_until(&mut app, |a| a.ready);
    app.queued_job = Some(QueuedJob {
        order: 2,
        prompt: "hold".into(),
        model: "mock-model".into(),
        effort: "low".into(),
    });
    app.sessions.push(Session {
        cwd: concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mock_codex.py").into(),
        queued_job: Some(QueuedJob {
            order: 1,
            prompt: "unreachable project".into(),
            model: "mock-model".into(),
            effort: "low".into(),
        }),
        ..Default::default()
    });
    app.sessions.push(Session {
        cwd: crate::transport::test_cwd().into(),
        queued_job: Some(QueuedJob {
            order: 3,
            prompt: "later job".into(),
            model: "mock-model".into(),
            effort: "low".into(),
        }),
        ..Default::default()
    });

    pump_until(&mut app, |a| a.busy && a.turn_id.is_some());

    assert_eq!(app.running_count(), 1);
    assert!(app.queued_job.is_none());
    assert!(app.sessions[0].error.is_some());
    assert_eq!(app.sessions[0].queued_job.as_ref().unwrap().order, 1);
    assert_eq!(app.sessions[1].queued_job.as_ref().unwrap().order, 3);
}

#[test]
fn new_chat_parks_queued_work_and_disconnect_restores_text() {
    let mut app = chat_fixture();
    app.queued_job = Some(QueuedJob {
        order: 1,
        prompt: "waiting".into(),
        model: "m".into(),
        effort: "low".into(),
    });
    app.new_chat();
    assert!(app.queued_job.is_none());
    assert_eq!(
        app.sessions[0].queued_job.as_ref().unwrap().prompt,
        "waiting"
    );
    app.activate_session(0);
    app.disconnect();
    assert_eq!(app.prompt, "waiting");
    assert!(app.queued_job.is_none());
}

#[test]
fn history_pages_prepend_deduplicate_and_keep_a_bounded_window() {
    let mut app = chat_fixture();
    app.transcript.put("new", "CODEX", "newest", false, false);
    app.pending.insert(1, Pending::History { older: true });
    app.process(json!({"id":1,"result":{"data":[{"items":[{"id":"old","type":"agentMessage","text":"older"},{"id":"new","type":"agentMessage","text":"duplicate"}]}],"nextCursor":"page-2"}}));
    assert_eq!(app.history_cursor.as_deref(), Some("page-2"));
    assert_eq!(app.transcript.messages[0].body, "older");
    assert_eq!(app.transcript.messages[1].body, "newest");
    for i in 0..160 {
        app.transcript
            .put(&format!("m{i}"), "CODEX", "body", false, false);
    }
    app.pending.insert(2, Pending::History { older: true });
    app.process(json!({"id":2,"result":{"data":[{"items":[{"id":"earliest","type":"agentMessage","text":"keep this page"}]}],"nextCursor":null}}));
    assert_eq!(app.transcript.messages[0].id, "earliest");
    assert!(app.transcript.messages.len() <= 160);
    assert!(app.history_cursor.is_none());
}

#[test]
fn model_pages_merge_without_duplicates() {
    let mut app = chat_fixture();
    app.models.clear();
    app.pending.insert(1, Pending::Models);
    app.process(json!({"id":1,"result":{"data":[{"model":"a"}],"nextCursor":null}}));
    app.pending.insert(2, Pending::Models);
    app.process(json!({"id":2,"result":{"data":[{"model":"a"},{"model":"b"}],"nextCursor":null}}));
    assert_eq!(app.models.len(), 2);
}

#[test]
fn auto_approval_never_invents_missing_permissions_or_accepts_truncated_previews() {
    let mut app = chat_fixture();
    app.server_request(json!({"id":1,"method":"item/permissions/requestApproval","params":{"reason":"permission needed"}}));
    assert!(automatic_approval(app.approvals.front().unwrap()).is_none());
    app.approvals.clear();
    app.server_request(json!({"id":2,"method":"item/commandExecution/requestApproval","params":{"command":"x".repeat(state::MAX_BODY+1)}}));
    assert!(automatic_approval(app.approvals.front().unwrap()).is_none());
    app.approvals.clear();
    app.server_request(json!({"id":3,"method":"item/commandExecution/requestApproval","params":{"command":"cargo test","availableDecisions":["decline"]}}));
    assert!(automatic_approval(app.approvals.front().unwrap()).is_none());
}

#[test]
fn followup_failure_keeps_the_newer_draft_and_reconciles_local_echo() {
    let mut app = chat_fixture();
    app.backend = Some(Backend::start_command(crate::transport::mock_command(), || {}).unwrap());
    app.ready = true;
    hold_turn(&mut app);
    app.prompt = "reject".into();
    app.submit();
    app.prompt = "newer draft".into();
    receive_until(&mut app, |a| a.error.is_some());
    assert_eq!(app.prompt, "newer draft");
    assert!(app.busy);
    assert!(
        app.transcript
            .messages
            .iter()
            .any(|m| m.body == "reject" && m.tool)
    );
    assert!(
        !app.transcript
            .messages
            .iter()
            .any(|m| m.body == "reject" && !m.tool)
    );
}

#[test]
fn reasoning_effort_uses_the_models_supported_default() {
    let mut app = chat_fixture();
    app.settings.effort = "unsupported".into();
    assert_eq!(app.effective_effort(), "medium");
    app.settings.effort.clear();
    app.active_efficiency.effort = "high".into();
    assert_eq!(app.effective_effort(), "high");
}

#[test]
fn manual_compaction_waits_for_the_same_execution_budget() {
    let mut app = live_worker();
    app.new_chat();
    pump_until(&mut app, |a| a.ready);
    app.thread_id = Some("mock-thread".into());
    app.compact();
    assert!(app.compact_due && !app.busy);
    assert_eq!(app.running_count(), 1);
    app.sessions[0]
        .backend
        .as_ref()
        .unwrap()
        .send(json!({"method":"test/finish"}))
        .unwrap();
    pump_until(&mut app, |a| {
        !a.sessions[0].busy && !a.compact_due && !a.busy
    });
    assert_eq!(app.status, "컨텍스트 압축 완료");
}

#[test]
fn quitting_finalizes_background_usage_and_reaps_every_owned_backend() {
    let mut app = live_worker();
    app.new_chat();
    pump_until(&mut app, |a| a.ready);
    app.shutdown();
    assert!(app.backend.is_none() && app.sessions.is_empty());
    assert!(
        app.meter
            .records
            .iter()
            .any(|r| r.thread == "worker-a" && r.status == "disconnected")
    );
}
#[test]
fn empty_instructions_allow_new_and_resumed_chats() {
    let mut app = chat_fixture();
    app.settings.projects[0].instructions = " \n ".into();
    app.backend = Some(
        Backend::start(
            &format!("{}/tests/mock_codex.py", env!("CARGO_MANIFEST_DIR")),
            crate::transport::test_cwd(),
            || {},
        )
        .unwrap(),
    );
    app.ready = true;
    let mut params = json!({});
    app.project_instructions(&mut params);
    assert!(params.get("developerInstructions").is_none());
    app.prompt = "run".into();
    app.submit();
    assert!(!app.pending.is_empty());
    assert!(app.loading);
    assert_eq!(app.queued_prompt.as_deref(), Some("run"));
    assert!(app.project_editor.is_none());
    app.loading = false;
    app.pending.clear();
    app.settings.remember("old", "old");
    app.resume(app.settings.recent[0].clone());
    assert!(app.loading);
    assert!(!app.pending.is_empty());
    assert!(app.project_editor.is_none());
}

#[test]
fn automatic_compaction_uses_last_usage_and_finishes_via_notifications() {
    let mut app = chat_fixture();
    let command = crate::transport::mock_command();
    app.backend = Some(Backend::start_command(command, || {}).unwrap());
    app.ready = true;
    app.thread_id = Some("mock-thread".into());
    app.busy = true;
    let usage = |n| json!({"method":"thread/tokenUsage/updated","params":{"threadId":"mock-thread","tokenUsage":{"modelContextWindow":1000,"total":{"totalTokens":999999},"last":{"totalTokens":n}}}});
    app.notification(usage(799));
    assert!(!app.compact_due);
    app.notification(usage(800));
    assert!(app.compact_due);
    assert!(!app.compacting);
    app.notification(json!({"method":"turn/completed","params":{"threadId":"mock-thread","turn":{"id":"normal","status":"completed"}}}));
    assert!(app.compacting && app.busy);
    let deadline = Instant::now() + Duration::from_secs(5);
    while app.compacting && Instant::now() < deadline {
        let event = app
            .backend
            .as_ref()
            .unwrap()
            .incoming
            .recv_timeout(Duration::from_secs(2))
            .unwrap();
        if let Event::Message(v) = event {
            app.process(v);
        }
    }
    assert!(!app.compacting && !app.busy && !app.compact_due);
    assert_eq!(app.status, "컨텍스트 압축 완료");
    app.new_chat();
    assert!(!app.compact_due);
}

#[test]
fn followup_questions_notify_even_with_pending_requests_and_auto_accept() {
    for language in [Language::Korean, Language::English] {
        let mut app = chat_fixture();
        app.settings.language = language;
        app.hidden = true;
        app.server_request(
            json!({"id":"pending","method":"item/commandExecution/requestApproval","params":{}}),
        );
        app.desktop.sent.clear();
        app.auto_accept = true;
        for id in ["q1", "q2"] {
            app.server_request(json!({"id":id,"method":"item/tool/requestUserInput","params":{"questions":[{"id":"q","question":"Private question"}]}}));
        }
        assert_eq!(app.desktop.sent.len(), 2);
        assert_eq!(
            app.desktop.sent[0].0,
            language.text("Codex Mini · 답변 필요")
        );
        assert!(!app.desktop.sent[0].1.contains("Private question"));
        assert_eq!(app.approvals.len(), 3);
        app.settings.notifications = false;
        app.server_request(
            json!({"id":"quiet","method":"item/tool/requestUserInput","params":{"questions":[]}}),
        );
        assert_eq!(app.desktop.sent.len(), 2);
    }
}

#[test]
fn failed_auto_accept_send_keeps_request_for_retry() {
    let mut app = chat_fixture();
    app.auto_accept = true;
    app.server_request(json!({"id":"retry","method":"item/commandExecution/requestApproval","params":{"command":"ls"}}));
    assert_eq!(app.approvals.len(), 1);
    assert!(app.error.is_some());
}

#[test]
fn completion_notifies_once_while_hidden_and_preference_is_respected() {
    let mut app = chat_fixture();
    app.thread_id = Some("thread".into());
    app.busy = true;
    app.hidden = true;
    let completed = json!({"method":"turn/completed","params":{"threadId":"thread","turn":{"id":"work","status":"completed"}}});
    app.notification(completed.clone());
    app.notification(completed);
    assert_eq!(app.desktop.sent.len(), 1);
    assert!(app.desktop.sent[0].0.contains("작업 완료"));
    assert!(app.hidden);
    app.busy = true;
    app.settings.notifications = false;
    app.notification(json!({"method":"turn/completed","params":{"threadId":"thread","turn":{"id":"muted","status":"completed"}}}));
    assert_eq!(app.desktop.sent.len(), 1);
    app.settings.notifications = true;
    app.busy = true;
    app.compacting = true;
    app.notification(json!({"method":"turn/completed","params":{"threadId":"thread","turn":{"id":"compaction","status":"completed"}}}));
    assert_eq!(
        app.desktop.sent.len(),
        1,
        "compaction isn't user work completion"
    );
    app.busy = true;
    app.server_request(json!({"id":"permission","method":"item/commandExecution/requestApproval","params":{"command":"echo hello"}}));
    assert_eq!(app.desktop.sent.len(), 2);
    assert!(app.desktop.sent[1].0.contains("확인 필요"));
}

fn receive_until(app: &mut MiniApp, done: impl Fn(&MiniApp) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(4);
    while !done(app) {
        assert!(
            Instant::now() < deadline,
            "backend did not reach expected state"
        );
        match app
            .backend
            .as_ref()
            .unwrap()
            .incoming
            .recv_timeout(Duration::from_secs(2))
            .unwrap()
        {
            Event::Message(message) => app.process(message),
            other => panic!("unexpected backend event: {other:?}"),
        }
    }
}

fn hold_turn(app: &mut MiniApp) {
    app.thread_id = Some("mock-thread".into());
    app.start_turn("hold".into());
    assert_eq!(app.transcript.messages.len(), 1, "immediate local echo");
    receive_until(app, |app| {
        app.turn_id.is_some() && app.transcript.messages.iter().any(|m| m.id == "user-1")
    });
    assert_eq!(
        app.transcript.messages.len(),
        1,
        "server echo replaces local echo"
    );
}

fn live_worker() -> MiniApp {
    let mut app = chat_fixture();
    app.binary = format!("{}/tests/mock_codex.py", env!("CARGO_MANIFEST_DIR"));
    app.settings.projects[0].cwd = crate::transport::test_cwd().into();
    app.settings.cwd = crate::transport::test_cwd().into();
    let mut command = crate::transport::mock_command();
    command.env("CODEX_MINI_MOCK_THREAD", "worker-a");
    app.backend = Some(Backend::start_command(command, || {}).unwrap());
    app.ready = true;
    app.prompt = "hold".into();
    app.submit();
    pump_until(&mut app, |app| app.busy && app.turn_id.is_some());
    app
}

fn pump_until(app: &mut MiniApp, ready: impl Fn(&MiniApp) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while !ready(app) {
        assert!(
            Instant::now() < deadline,
            "timed out: {} {:?}",
            app.status,
            app.error
        );
        app.tick_logic(&app.ui_context.clone());
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn new_chat_keeps_worker_and_routes_background_questions_and_completion() {
    let mut app = live_worker();
    app.settings.max_concurrent_tasks = 2;
    let first_pid = app.backend.as_ref().unwrap().pid();
    app.auto_accept = true;
    app.prompt = "worker A draft".into();
    app.new_chat();
    assert_eq!(app.sessions.len(), 1);
    assert_eq!(app.sessions[0].backend.as_ref().unwrap().pid(), first_pid);
    assert!(app.sessions[0].busy && app.sessions[0].auto_accept);
    assert!(!app.auto_accept && app.prompt.is_empty());
    assert_ne!(app.backend.as_ref().unwrap().pid(), first_pid);
    pump_until(&mut app, |app| app.ready);
    app.prompt = "hold".into();
    app.submit();
    pump_until(&mut app, |app| app.busy && app.turn_id.is_some());
    let second_pid = app.backend.as_ref().unwrap().pid();
    app.sessions[0]
        .backend
        .as_ref()
        .unwrap()
        .send(json!({"method":"test/question"}))
        .unwrap();
    pump_until(&mut app, |app| !app.sessions[0].approvals.is_empty());
    assert!(app.approvals.is_empty());
    assert!(
        app.desktop
            .sent
            .iter()
            .any(|(title, _)| title.contains("답변 필요"))
    );
    app.sessions[0]
        .backend
        .as_ref()
        .unwrap()
        .send(json!({"method":"test/finish"}))
        .unwrap();
    pump_until(&mut app, |app| !app.sessions[0].busy);
    assert!(app.busy);
    assert!(
        app.desktop
            .sent
            .iter()
            .any(|(title, _)| title.contains("작업 완료"))
    );
    assert!(
        app.meter
            .records
            .iter()
            .any(|r| r.thread == "worker-a" && r.status == "completed")
    );
    assert!(
        !app.transcript
            .messages
            .iter()
            .any(|m| m.body.contains("Background reply"))
    );
    let first = app
        .settings
        .recent
        .iter()
        .find(|r| r.id == "worker-a")
        .unwrap()
        .clone();
    assert!(
        app.sessions[0].backend.is_none(),
        "completed background conversations release their CLI process"
    );
    app.resume(first);
    assert_ne!(app.backend.as_ref().unwrap().pid(), first_pid);
    assert_eq!(app.prompt, "worker A draft");
    assert_eq!(app.models[0]["model"], "test-model");
    assert!(
        app.transcript
            .messages
            .iter()
            .any(|m| m.body.contains("Background reply"))
    );
    assert!(
        app.approvals.is_empty(),
        "completed turns clear their old questions"
    );
    assert_eq!(app.sessions[0].backend.as_ref().unwrap().pid(), second_pid);
    assert!(app.sessions[0].busy);
}

#[test]
fn switching_projects_during_thread_start_preserves_worker_and_drafts() {
    let mut app = chat_fixture();
    app.binary = format!("{}/tests/mock_codex.py", env!("CARGO_MANIFEST_DIR"));
    app.settings.cwd = crate::transport::test_cwd().into();
    app.settings.projects[0].cwd = crate::transport::test_cwd().into();
    app.backend = Some(Backend::start(&app.binary, crate::transport::test_cwd(), || {}).unwrap());
    let first_project = app.settings.active_project.unwrap();
    let first_pid = app.backend.as_ref().unwrap().pid();
    app.ready = true;
    app.prompt = "hold".into();
    app.submit();
    assert!(app.loading && app.thread_id.is_none());
    let second = app
        .settings
        .add_project("Second", crate::transport::test_cwd(), "")
        .unwrap();
    app.switch_project(second);
    pump_until(&mut app, |app| {
        app.sessions[0].busy && app.sessions[0].turn_id.is_some()
    });
    assert_eq!(app.settings.active_project, Some(second));
    assert!(app.transcript.messages.is_empty());
    assert!(
        app.sessions[0]
            .transcript
            .messages
            .iter()
            .any(|m| m.body == "hold")
    );
    assert!(
        app.settings
            .recent
            .iter()
            .any(|r| r.id == "mock-thread" && r.project_id == app.sessions[0].project_id)
    );
    assert!(!app.deferred_save);
    pump_until(&mut app, |app| app.ready);
    app.prompt = "second project draft".into();
    app.prompt_composing = true;
    app.switch_project(first_project);
    assert_eq!(app.backend.as_ref().unwrap().pid(), first_pid);
    assert!(app.busy);
    app.switch_project(second);
    assert_eq!(app.prompt, "second project draft");
    assert!(
        app.sessions
            .iter()
            .any(|s| s.project_id == Some(first_project) && s.busy)
    );
}

#[test]
fn two_projects_run_simultaneously_with_two_task_slots() {
    let mut app = live_worker();
    app.settings.max_concurrent_tasks = 2;
    let first_project = app.settings.active_project;
    let first_pid = app.backend.as_ref().unwrap().pid();
    let second_project = app
        .settings
        .add_project("Second", env!("CARGO_MANIFEST_DIR"), "")
        .unwrap();
    app.switch_project(second_project);
    pump_until(&mut app, |a| a.ready);

    app.prompt = "hold".into();
    app.submit();
    pump_until(&mut app, |a| a.busy && a.turn_id.is_some());

    assert_eq!(app.settings.active_project, Some(second_project));
    assert_eq!(app.running_count(), 2);
    assert!(app.queued_job.is_none());
    assert_ne!(app.backend.as_ref().unwrap().pid(), first_pid);
    let first = app
        .sessions
        .iter()
        .find(|s| s.project_id == first_project)
        .unwrap();
    assert!(first.busy);
    assert_eq!(first.backend.as_ref().unwrap().pid(), first_pid);
}

#[test]
fn parked_project_queue_runs_after_reconnecting_when_a_slot_opens() {
    let mut app = live_worker();
    app.settings.max_concurrent_tasks = 1;
    let first_project = app.settings.active_project.unwrap();
    let second_project = app
        .settings
        .add_project("Second", env!("CARGO_MANIFEST_DIR"), "")
        .unwrap();
    app.switch_project(second_project);
    pump_until(&mut app, |a| a.ready && a.pending.is_empty());
    app.settings.remember("second-thread", "Second chat");
    app.resume(app.settings.recent[0].clone());
    pump_until(&mut app, |a| {
        a.thread_id.as_deref() == Some("second-thread") && !a.loading && a.pending.is_empty()
    });
    app.prompt = "hold".into();
    app.submit();
    assert_eq!(app.running_count(), 1);
    assert!(app.queued_job.is_some());
    app.prompt = "second project draft".into();
    app.prompt_composing = true;
    app.switch_project(first_project);
    let queued = app.sessions.first().unwrap();
    assert_eq!(queued.project_id, Some(second_project));
    assert!(queued.queued_job.is_some() && queued.backend.is_none());

    app.sessions.resize_with(21, Session::default);
    app.tick_logic(&Wake::default());
    assert_eq!(app.sessions.len(), 20);
    assert!(app.sessions[0].queued_job.is_some());

    app.send(json!({"method":"test/finish"}));
    pump_until(&mut app, |a| {
        a.sessions[0].busy && a.sessions[0].turn_id.is_some()
    });

    assert_eq!(app.settings.active_project, Some(first_project));
    assert!(!app.busy);
    assert_eq!(app.running_count(), 1);
    let second = &app.sessions[0];
    assert_eq!(second.project_id, Some(second_project));
    assert_eq!(second.thread_id.as_deref(), Some("second-thread"));
    assert!(second.queued_job.is_none());
    assert_eq!(second.prompt, "second project draft");
}

#[test]
fn disk_chat_resume_waits_for_its_new_backend_handshake() {
    let mut app = live_worker();
    app.settings.remember("disk-chat", "previous chat");
    let recent = app
        .settings
        .recent
        .iter()
        .find(|r| r.id == "disk-chat")
        .unwrap()
        .clone();
    app.resume(recent);
    assert!(app.resume_after_connect.is_some());
    assert!(app.sessions[0].busy);
    pump_until(&mut app, |app| {
        app.thread_id.as_deref() == Some("disk-chat") && !app.loading
    });
    assert!(app.resume_after_connect.is_none());
    assert!(
        app.transcript
            .messages
            .iter()
            .any(|m| m.body.contains("복원한 대화"))
    );
    assert!(app.sessions[0].busy);
}

#[test]
fn opening_disk_chat_keeps_current_queued_work_and_waits_for_initialize() {
    let mut app = live_worker();
    app.new_chat();
    pump_until(&mut app, |a| a.ready);
    app.prompt = "queued new chat".into();
    app.submit();
    assert!(app.queued_job.is_some());
    app.settings.remember("disk-chat", "previous chat");

    app.resume(app.settings.recent[0].clone());

    assert!(app.resume_after_connect.is_some());
    assert!(
        app.pending
            .values()
            .any(|p| matches!(p, Pending::Initialize))
    );
    assert!(!app.pending.values().any(|p| matches!(p, Pending::Resume)));
    pump_until(&mut app, |a| {
        a.thread_id.as_deref() == Some("disk-chat") && !a.loading
    });
    assert!(!app.busy && app.queued_job.is_none());
    assert!(app.sessions.iter().any(|s| {
        s.queued_job
            .as_ref()
            .is_some_and(|j| j.prompt == "queued new chat")
    }));
}

#[test]
fn moving_chat_preserves_queued_work_on_the_target_chat_only() {
    let mut app = chat_fixture();
    let current_project = app.settings.active_project;
    let other_project = app
        .settings
        .add_project("Other", env!("CARGO_MANIFEST_DIR"), "")
        .unwrap();
    app.settings.remember("queued-chat", "Queued chat");
    app.settings.remember("idle-chat", "Idle chat");
    app.thread_id = Some("queued-chat".into());
    app.queued_job = Some(QueuedJob {
        order: 1,
        prompt: "keep this task".into(),
        model: "mock-model".into(),
        effort: "low".into(),
    });

    app.move_chat("queued-chat", other_project);
    assert!(app.queued_job.is_some());
    app.park_conversation();
    app.move_chat("queued-chat", other_project);
    app.move_chat("idle-chat", other_project);

    assert_eq!(app.sessions.len(), 1);
    assert_eq!(
        app.sessions[0].queued_job.as_ref().unwrap().prompt,
        "keep this task"
    );
    assert_eq!(app.settings.recent[1].project_id, current_project);
    assert_eq!(app.settings.recent[0].project_id, Some(other_project));
}

#[test]
fn failed_send_preserves_the_submitted_prompt_and_newer_draft() {
    let mut app = chat_fixture();
    app.prompt = "newer draft".into();
    app.queued_prompt = Some("queued input".into());
    app.loading = true;
    app.pending.insert(999, Pending::Start);
    app.process(json!({"id":999,"error":{"message":"failed to create thread"}}));
    assert!(!app.loading);
    assert_eq!(app.prompt, "newer draft");
    assert!(
        app.transcript
            .messages
            .iter()
            .any(|m| m.body == "queued input")
    );

    app.submitted_prompt = "turn input".into();
    app.busy = true;
    app.pending.insert(999, Pending::Turn);
    app.process(json!({"id":999,"error":{"message":"failed to start turn"}}));
    assert!(!app.busy);
    assert_eq!(app.prompt, "newer draft");
    assert!(
        app.transcript
            .messages
            .iter()
            .any(|m| m.body == "turn input")
    );

    app.queued_prompt = Some("unsubmitted input".into());
    app.prompt.clear();
    app.disconnect();
    assert_eq!(app.prompt, "unsubmitted input");
}

#[test]
fn failed_queued_resume_does_not_send_into_a_different_thread() {
    let mut app = chat_fixture();
    app.queued_job = Some(QueuedJob {
        order: 1,
        prompt: "resume this work".into(),
        model: String::new(),
        effort: String::new(),
    });
    app.loading = true;
    app.pending.insert(999, Pending::Resume);
    app.process(json!({"id":999,"error":{"message":"conversation unavailable"}}));
    assert_eq!(app.prompt, "resume this work");
    assert!(app.queued_job.is_none());
    assert!(app.thread_id.is_none());
}

#[test]
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn saved_rtk_chat_still_resumes_if_config_read_fails() {
    let mut app = chat_fixture();
    app.rtk_path = std::env::current_exe().ok();
    app.connect(&Wake::default());
    pump_until(&mut app, |app| app.ready && app.pending.is_empty());
    app.settings.remember("disk-chat", "previous chat");
    app.settings.recent[0].efficiency.rtk = true;
    app.resume(app.settings.recent[0].clone());
    let id = *app
        .pending
        .iter()
        .find(|(_, p)| matches!(p, Pending::PrepareThread { .. }))
        .unwrap()
        .0;
    app.process(json!({"id":id,"error":{"code":-32601,"message":"unsupported config read"}}));
    assert!(app.pending.values().any(|p| matches!(p, Pending::Resume)));
    pump_until(&mut app, |app| {
        app.thread_id.as_deref() == Some("disk-chat") && !app.loading
    });
    assert!(app.error.is_none());
}

#[test]
fn saved_rtk_chat_can_resume_when_the_filter_is_missing() {
    let mut app = chat_fixture();
    app.rtk_path = None;
    app.connect(&Wake::default());
    pump_until(&mut app, |app| app.ready && app.pending.is_empty());

    app.settings.remember("disk-chat", "previous chat");
    app.settings.recent[0].efficiency.rtk = true;
    app.resume(app.settings.recent[0].clone());

    assert!(app.pending.values().any(|p| matches!(p, Pending::Resume)));
    assert!(app.active_efficiency.rtk);
    pump_until(&mut app, |app| {
        app.thread_id.as_deref() == Some("disk-chat") && !app.loading
    });
    assert!(app.error.is_none());
}

#[test]
fn approval_preview_shows_scope_and_flags_truncated_content() {
    let (text, complete) = approval_preview(
        &json!({"command":"ls", "cwd":crate::transport::test_cwd(), "threadId":"private-id", "additionalPermissions":{"network":true}}),
        "",
        Language::Korean,
    );
    assert!(complete);
    assert!(
        text.contains("ls")
            && text.contains(crate::transport::test_cwd())
            && text.contains("network")
    );
    assert!(!text.contains("private-id"));
    assert!(
        !approval_preview(
            &json!({"command":"x".repeat(state::MAX_BODY+1)}),
            "",
            Language::Korean
        )
        .1
    );
}

#[test]
fn changing_project_directory_reconnects_idle_chats_without_losing_drafts() {
    let mut app = live_worker();
    app.send(json!({"method":"test/finish"}));
    pump_until(&mut app, |a| !a.busy && a.pending.is_empty());
    let original_cwd = app.settings.cwd.clone();
    let original_pid = app.backend.as_ref().unwrap().pid();
    let mut project = app.settings.active().unwrap().clone();
    app.settings.remember("parked-chat", "Parked chat");
    app.prompt = "foreground draft".into();
    let parked_backend = Backend::start(&app.binary, &original_cwd, || {}).unwrap();
    app.sessions.push(Session {
        project_id: Some(project.id),
        cwd: original_cwd.clone(),
        backend: Some(parked_backend),
        ready: true,
        thread_id: Some("parked-chat".into()),
        prompt: "parked draft".into(),
        ..Default::default()
    });
    project.cwd = std::fs::canonicalize(env!("CARGO_MANIFEST_DIR"))
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert_ne!(project.cwd, original_cwd);
    let cwd = project.cwd.clone();

    app.update_project(project).unwrap();

    assert_eq!(app.sessions[0].cwd, cwd);
    assert!(app.sessions[0].backend.is_none());
    assert_eq!(app.sessions[0].thread_id.as_deref(), Some("parked-chat"));
    assert_eq!(app.sessions[0].prompt, "parked draft");
    assert!(app.settings.recent.iter().all(|recent| recent.cwd == cwd));
    pump_until(&mut app, |a| {
        a.thread_id.as_deref() == Some("worker-a") && !a.loading
    });
    assert_eq!(app.settings.cwd, cwd);
    assert_eq!(app.prompt, "foreground draft");
    assert_ne!(app.backend.as_ref().unwrap().pid(), original_pid);

    app.activate_session(0);
    pump_until(&mut app, |a| {
        a.thread_id.as_deref() == Some("parked-chat") && !a.loading
    });
    assert_eq!(app.settings.cwd, cwd);
    assert_eq!(app.prompt, "parked draft");
}

#[test]
fn directory_edits_wait_only_for_work_in_the_edited_project() {
    let mut app = live_worker();
    let mut project = app.settings.active().unwrap().clone();
    let first_id = project.id;
    project.name = "Renamed".into();
    app.update_project(project.clone()).unwrap();
    assert_eq!(app.settings.active().unwrap().name, "Renamed");
    assert!(app.busy);

    project.cwd = env!("CARGO_MANIFEST_DIR").into();
    assert!(app.update_project(project.clone()).is_err());
    let other_id = app
        .settings
        .add_project("Other", crate::transport::test_cwd(), "")
        .unwrap();
    let mut other = app.settings.projects[1].clone();
    other.cwd.clone_from(&project.cwd);
    app.update_project(other).unwrap();
    app.switch_project(other_id);
    pump_until(&mut app, |a| a.ready && a.pending.is_empty());

    assert!(app.update_project(project.clone()).is_err());
    let working = app
        .sessions
        .iter()
        .find(|s| s.project_id == Some(first_id))
        .unwrap();
    assert!(working.busy);
    assert_ne!(working.cwd, project.cwd);
    assert_eq!(app.settings.active_project, Some(other_id));
}

#[test]
fn removing_last_project_keeps_folder_and_does_not_recreate_it_on_startup() {
    let mut app = chat_fixture();
    let id = app.settings.active_project.unwrap();
    let cwd = app.settings.cwd.clone();
    app.sessions.push(Session {
        project_id: Some(id),
        busy: true,
        ..Default::default()
    });
    assert!(!app.remove_project(id));
    app.sessions[0].busy = false;
    assert!(app.remove_project(id));
    assert!(app.sessions.is_empty());
    assert!(std::path::Path::new(&cwd).is_dir());
    app.settings.prepare_projects();
    assert!(app.settings.projects.is_empty());
    assert!(app.settings.active_project.is_none());
}
