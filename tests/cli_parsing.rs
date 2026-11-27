mod common;

use common::*;

#[test]
fn parses_comment_with_explicit_review_identity() {
    let a = svec(&[
        "pr",
        "comment",
        "42",
        "--profile",
        "work",
        "--file",
        "/Sources/App.swift",
        "--line",
        "8",
        "--end-line",
        "10",
        "--side",
        "right",
        "--body-file",
        "/tmp/body",
        "--commit",
        &"a".repeat(40),
        "--iteration",
        "3",
        "--change-id",
        "17",
    ]);
    assert_eq!(
        cli::parse(&a).unwrap(),
        CliCommand::PrComment {
            target: PullRequestTarget::Number(42),
            profile: Some("work".into()),
            file: "/Sources/App.swift".into(),
            line: 8,
            end_line: 10,
            side: "right".into(),
            body_file: "/tmp/body".into(),
            commit: "a".repeat(40),
            iteration: 3,
            change_id: 17
        }
    )
}
#[test]
fn omitted_target_means_current_branch() {
    assert_eq!(
        cli::parse(&svec(&["pr", "show"])).unwrap(),
        CliCommand::PrShow {
            target: PullRequestTarget::CurrentBranch,
            profile: None
        }
    );
    assert_eq!(
        cli::parse(&svec(&["pr", "clone", "--directory", "/tmp/review"])).unwrap(),
        CliCommand::PrClone {
            target: PullRequestTarget::CurrentBranch,
            profile: None,
            directory: Some("/tmp/review".into())
        }
    )
}
#[test]
fn rejects_implicit_comment_identity_and_duplicate_options() {
    assert!(
        cli::parse(&svec(&[
            "pr",
            "comment",
            "1",
            "--file",
            "a",
            "--line",
            "1",
            "--side",
            "right",
            "--body-file",
            "b"
        ]))
        .is_err()
    );
    assert!(
        cli::parse(&svec(&[
            "pr",
            "show",
            "1",
            "--profile",
            "a",
            "--profile",
            "b"
        ]))
        .is_err()
    )
}
#[test]
fn auth_grammar() {
    assert_eq!(
        cli::parse(&svec(&[
            "auth",
            "add",
            "work",
            "--org",
            "https://dev.azure.com/acme",
            "--no-browser"
        ]))
        .unwrap(),
        CliCommand::AuthAdd {
            name: "work".into(),
            organization: "https://dev.azure.com/acme".into(),
            open_browser: false
        }
    );
    assert_eq!(
        cli::parse(&svec(&["auth", "status"])).unwrap(),
        CliCommand::AuthStatus { check: false }
    );
    assert!(cli::parse(&svec(&["auth", "add", "work"])).is_err());
    assert!(cli::parse(&svec(&["auth", "add", "work", "--org", "a", "--org", "b"])).is_err())
}

#[test]
fn parses_top_level_comment_without_file_anchor() {
    let commit = "a".repeat(40);
    assert_eq!(
        cli::parse(&svec(&[
            "pr",
            "comment",
            "42",
            "--top-level",
            "--profile",
            "work",
            "--body-file",
            "/tmp/body",
            "--commit",
            &commit
        ]))
        .unwrap(),
        CliCommand::PrTopLevelComment {
            target: PullRequestTarget::Number(42),
            profile: Some("work".into()),
            body_file: "/tmp/body".into(),
            commit: commit.clone()
        }
    );
    assert!(matches!(
        cli::parse(&svec(&[
            "pr",
            "comment",
            "--top-level",
            "--body-file",
            "/tmp/body",
            "--commit",
            &commit
        ]))
        .unwrap(),
        CliCommand::PrTopLevelComment {
            target: PullRequestTarget::CurrentBranch,
            ..
        }
    ));
}

#[test]
fn top_level_comment_rejects_missing_identity_and_mixed_anchors() {
    let commit = "a".repeat(40);
    let base = svec(&[
        "pr",
        "comment",
        "42",
        "--top-level",
        "--body-file",
        "/tmp/body",
        "--commit",
        &commit,
    ]);
    for (option, value) in [
        ("--file", "/file"),
        ("--line", "1"),
        ("--end-line", "2"),
        ("--side", "right"),
        ("--iteration", "1"),
        ("--change-id", "1"),
    ] {
        let mut args = base.clone();
        args.extend(svec(&[option, value]));
        assert!(cli::parse(&args).is_err(), "accepted {option}");
    }
    assert!(
        cli::parse(&svec(&[
            "pr",
            "comment",
            "--top-level",
            "--body-file",
            "/tmp/body"
        ]))
        .is_err()
    );
    assert!(
        cli::parse(&svec(&[
            "pr",
            "comment",
            "--top-level",
            "--commit",
            &commit
        ]))
        .is_err()
    );
    assert!(
        cli::parse(&svec(&[
            "pr",
            "comment",
            "--top-level",
            "--body-file",
            "/tmp/body",
            "--commit",
            "invalid"
        ]))
        .is_err()
    );
    let mut duplicate = base;
    duplicate.push("--top-level".into());
    assert!(cli::parse(&duplicate).is_err());
}

#[test]
fn parses_comment_edit_and_requires_expected_body() {
    let args = svec(&[
        "pr",
        "edit-comment",
        "42",
        "--thread-id",
        "7",
        "--comment-id",
        "1",
        "--body-file",
        "/tmp/new",
        "--expected-body-file",
        "/tmp/old",
    ]);
    assert_eq!(
        cli::parse(&args).unwrap(),
        CliCommand::PrEditComment {
            target: PullRequestTarget::Number(42),
            profile: None,
            thread_id: 7,
            comment_id: 1,
            body_file: "/tmp/new".into(),
            expected_body_file: "/tmp/old".into()
        }
    );
    assert!(cli::parse(&args[..args.len() - 2]).is_err());
    let mut zero = args.clone();
    zero[4] = "0".into();
    assert!(cli::parse(&zero).is_err());
}

#[test]
fn parses_comment_reply_with_and_without_explicit_parent() {
    assert_eq!(
        cli::parse(&svec(&[
            "pr",
            "comment",
            "42",
            "--thread-id",
            "7",
            "--body-file",
            "/tmp/reply",
        ]))
        .unwrap(),
        CliCommand::PrReplyComment {
            target: PullRequestTarget::Number(42),
            profile: None,
            thread_id: 7,
            parent_comment_id: None,
            body_file: "/tmp/reply".into(),
        }
    );
    assert_eq!(
        cli::parse(&svec(&[
            "pr",
            "comment",
            "--thread-id",
            "7",
            "--parent-comment-id",
            "2",
            "--body-file",
            "/tmp/reply",
            "--profile",
            "work",
        ]))
        .unwrap(),
        CliCommand::PrReplyComment {
            target: PullRequestTarget::CurrentBranch,
            profile: Some("work".into()),
            thread_id: 7,
            parent_comment_id: Some(2),
            body_file: "/tmp/reply".into(),
        }
    );
}

#[test]
fn comment_reply_rejects_mixed_modes_and_invalid_values() {
    for args in [
        svec(&[
            "pr",
            "comment",
            "42",
            "--top-level",
            "--thread-id",
            "7",
            "--body-file",
            "/tmp/reply",
        ]),
        svec(&[
            "pr",
            "comment",
            "42",
            "--thread-id",
            "7",
            "--commit",
            &"a".repeat(40),
            "--body-file",
            "/tmp/reply",
        ]),
        svec(&[
            "pr",
            "comment",
            "42",
            "--thread-id",
            "7",
            "--file",
            "/file",
            "--body-file",
            "/tmp/reply",
        ]),
        svec(&[
            "pr",
            "comment",
            "42",
            "--thread-id",
            "7",
            "--line",
            "1",
            "--body-file",
            "/tmp/reply",
        ]),
        svec(&["pr", "comment", "42", "--thread-id", "7"]),
        svec(&[
            "pr",
            "comment",
            "42",
            "--thread-id",
            "0",
            "--body-file",
            "/tmp/reply",
        ]),
        svec(&[
            "pr",
            "comment",
            "42",
            "--thread-id",
            "7",
            "--parent-comment-id",
            "0",
            "--body-file",
            "/tmp/reply",
        ]),
        svec(&[
            "pr",
            "comment",
            "42",
            "--parent-comment-id",
            "1",
            "--body-file",
            "/tmp/reply",
        ]),
        svec(&[
            "pr",
            "comment",
            "42",
            "--thread-id",
            "7",
            "--thread-id",
            "8",
            "--body-file",
            "/tmp/reply",
        ]),
    ] {
        assert!(cli::parse(&args).is_err(), "{args:?}");
    }
}

#[test]
fn parses_delete_comment_and_requires_options() {
    let args = svec(&[
        "pr",
        "delete-comment",
        "42",
        "--thread-id",
        "7",
        "--comment-id",
        "1",
        "--expected-body-file",
        "/tmp/old",
    ]);
    assert_eq!(
        cli::parse(&args).unwrap(),
        CliCommand::PrDeleteComment {
            target: PullRequestTarget::Number(42),
            profile: None,
            thread_id: 7,
            comment_id: 1,
            expected_body_file: "/tmp/old".into(),
        }
    );
    for option in ["--thread-id", "--comment-id", "--expected-body-file"] {
        let mut without_option = Vec::new();
        let mut skip_next = false;
        for value in &args {
            if skip_next {
                skip_next = false;
                continue;
            }
            if value == option {
                skip_next = true;
                continue;
            }
            without_option.push(value.clone());
        }
        assert!(cli::parse(&without_option).is_err(), "missing {option}");
    }
    let mut zero_thread = args.clone();
    zero_thread[4] = "0".into();
    assert!(cli::parse(&zero_thread).is_err());
    let mut zero_comment = args;
    zero_comment[6] = "0".into();
    assert!(cli::parse(&zero_comment).is_err());
}

#[test]
fn parses_pr_open_with_required_target() {
    assert_eq!(
        cli::parse(&svec(&["pr", "open", "42", "--profile", "work"])).unwrap(),
        CliCommand::PrOpen {
            target: PullRequestTarget::Number(42),
            profile: Some("work".into()),
        }
    );
    assert!(cli::parse(&svec(&["pr", "open"])).is_err());
}

#[test]
fn parses_pr_vote_and_validates_choice() {
    assert_eq!(
        cli::parse(&svec(&[
            "pr",
            "vote",
            "42",
            "--vote",
            "approve-with-suggestions",
            "--profile",
            "work",
        ]))
        .unwrap(),
        CliCommand::PrVote {
            target: PullRequestTarget::Number(42),
            vote: "approve-with-suggestions".into(),
            profile: Some("work".into()),
        }
    );
    assert_eq!(
        cli::parse(&svec(&["pr", "vote", "--vote", "reset"])).unwrap(),
        CliCommand::PrVote {
            target: PullRequestTarget::CurrentBranch,
            vote: "reset".into(),
            profile: None,
        }
    );
    for args in [
        svec(&["pr", "vote"]),
        svec(&["pr", "vote", "--vote", "strongly-approve"]),
        svec(&["pr", "vote", "--vote", "approve", "--vote", "reject"]),
    ] {
        assert!(cli::parse(&args).is_err());
    }
}

#[test]
fn parses_pr_thread_status_and_validates_choice() {
    assert_eq!(
        cli::parse(&svec(&[
            "pr",
            "thread-status",
            "42",
            "--thread-id",
            "7",
            "--status",
            "wontfix",
            "--profile",
            "work",
        ]))
        .unwrap(),
        CliCommand::PrThreadStatus {
            target: PullRequestTarget::Number(42),
            thread_id: 7,
            status: "wontfix".into(),
            profile: Some("work".into()),
        }
    );
    for args in [
        svec(&["pr", "thread-status", "--status", "active"]),
        svec(&["pr", "thread-status", "--thread-id", "7"]),
        svec(&[
            "pr",
            "thread-status",
            "--thread-id",
            "0",
            "--status",
            "active",
        ]),
        svec(&[
            "pr",
            "thread-status",
            "--thread-id",
            "7",
            "--status",
            "invalid",
        ]),
    ] {
        assert!(cli::parse(&args).is_err());
    }
}

#[test]
fn parses_pr_query_with_defaults_and_filters() {
    assert_eq!(
        cli::parse(&svec(&["pr", "query"])).unwrap(),
        CliCommand::PrQuery {
            status: "active".into(),
            creator: None,
            reviewer: None,
            source: None,
            target: None,
            top: 100,
            profile: None,
        }
    );
    assert_eq!(
        cli::parse(&svec(&[
            "pr",
            "query",
            "--status",
            "completed",
            "--creator",
            "me",
            "--reviewer",
            "ada@example.test",
            "--source",
            "topic",
            "--target",
            "main",
            "--top",
            "25",
            "--profile",
            "work",
        ]))
        .unwrap(),
        CliCommand::PrQuery {
            status: "completed".into(),
            creator: Some("me".into()),
            reviewer: Some("ada@example.test".into()),
            source: Some("topic".into()),
            target: Some("main".into()),
            top: 25,
            profile: Some("work".into()),
        }
    );
    for args in [
        svec(&["pr", "query", "42"]),
        svec(&["pr", "query", "--status", "invalid"]),
        svec(&["pr", "query", "--top", "0"]),
    ] {
        assert!(cli::parse(&args).is_err());
    }
}

#[test]
fn parses_pr_create_with_repeatable_reviewers_and_work_items() {
    assert_eq!(
        cli::parse(&svec(&[
            "pr",
            "create",
            "--source",
            "topic",
            "--target",
            "main",
            "--title",
            "Add search",
            "--description-file",
            "/tmp/description",
            "--draft",
            "--reviewer",
            "ada@example.test",
            "--reviewer",
            "grace@example.test",
            "--work-item",
            "12",
            "--work-item",
            "13",
            "--tags",
            "api,urgent",
            "--profile",
            "work",
        ]))
        .unwrap(),
        CliCommand::PrCreate {
            source: Some("topic".into()),
            target: Some("main".into()),
            title: "Add search".into(),
            description_file: Some("/tmp/description".into()),
            draft: true,
            reviewers: vec!["ada@example.test".into(), "grace@example.test".into()],
            force: false,
            work_items: vec![12, 13],
            tags: Some("api,urgent".into()),
            auto_complete: None,
            profile: Some("work".into()),
        }
    );
    assert!(cli::parse(&svec(&["pr", "create"])).is_err());
    assert!(
        cli::parse(&svec(&[
            "pr",
            "create",
            "--title",
            "Title",
            "--work-item",
            "0"
        ]))
        .is_err()
    );
}

#[test]
fn parses_pr_create_force_and_rejects_it_without_a_reviewer() {
    assert_eq!(
        cli::parse(&svec(&[
            "pr",
            "create",
            "--title",
            "Title",
            "--reviewer",
            "ada@example.test",
            "--force",
        ]))
        .unwrap(),
        CliCommand::PrCreate {
            source: None,
            target: None,
            title: "Title".into(),
            description_file: None,
            draft: false,
            reviewers: vec!["ada@example.test".into()],
            force: true,
            work_items: vec![],
            tags: None,
            auto_complete: None,
            profile: None,
        }
    );
    for args in [
        svec(&["pr", "create", "--title", "Title", "--force"]),
        svec(&[
            "pr",
            "create",
            "--title",
            "Title",
            "--reviewer",
            "ada@example.test",
            "--force",
            "--force",
        ]),
    ] {
        assert!(cli::parse(&args).is_err(), "{args:?}");
    }
}

#[test]
fn parses_pr_update_and_requires_a_field() {
    assert_eq!(
        cli::parse(&svec(&[
            "pr",
            "update",
            "42",
            "--title",
            "New title",
            "--description-file",
            "/tmp/description",
            "--status",
            "active",
            "--ready",
            "--add-reviewer",
            "ada@example.test",
            "--add-reviewer",
            "grace@example.test",
            "--add-required-reviewer",
            "nick@example.test",
            "--add-required-reviewer",
            "olga@example.test",
            "--tags",
            "api,ready",
            "--profile",
            "work",
        ]))
        .unwrap(),
        CliCommand::PrUpdate {
            target: PullRequestTarget::Number(42),
            title: Some("New title".into()),
            description_file: Some("/tmp/description".into()),
            status: Some("active".into()),
            draft: Some(false),
            add_reviewers: vec!["ada@example.test".into(), "grace@example.test".into()],
            add_required_reviewers: vec!["nick@example.test".into(), "olga@example.test".into()],
            force: false,
            tags: Some("api,ready".into()),
            target_branch: None,
            add_work_items: vec![],
            profile: Some("work".into()),
        }
    );
    assert_eq!(
        cli::parse(&svec(&["pr", "update", "--draft"])).unwrap(),
        CliCommand::PrUpdate {
            target: PullRequestTarget::CurrentBranch,
            title: None,
            description_file: None,
            status: None,
            draft: Some(true),
            add_reviewers: vec![],
            add_required_reviewers: vec![],
            force: false,
            tags: None,
            target_branch: None,
            add_work_items: vec![],
            profile: None,
        }
    );
    assert_eq!(
        cli::parse(&svec(&["pr", "update", "42", "--target", "main"])).unwrap(),
        CliCommand::PrUpdate {
            target: PullRequestTarget::Number(42),
            title: None,
            description_file: None,
            status: None,
            draft: None,
            add_reviewers: vec![],
            add_required_reviewers: vec![],
            force: false,
            tags: None,
            target_branch: Some("main".into()),
            add_work_items: vec![],
            profile: None,
        }
    );
    assert_eq!(
        cli::parse(&svec(&[
            "pr",
            "update",
            "42",
            "--add-required-reviewer",
            "nick@example.test",
        ]))
        .unwrap(),
        CliCommand::PrUpdate {
            target: PullRequestTarget::Number(42),
            title: None,
            description_file: None,
            status: None,
            draft: None,
            add_reviewers: vec![],
            add_required_reviewers: vec!["nick@example.test".into()],
            force: false,
            tags: None,
            target_branch: None,
            add_work_items: vec![],
            profile: None,
        }
    );
    for args in [
        svec(&["pr", "update", "42", "--target", " "]),
        svec(&["pr", "update"]),
        svec(&["pr", "update", "42", "--status", "completed"]),
        svec(&["pr", "update", "42", "--draft", "--ready"]),
        svec(&["pr", "update", "42", "--add-required-reviewer", " "]),
        svec(&[
            "pr",
            "update",
            "42",
            "--add-reviewer",
            "Nick@Example.test",
            "--add-required-reviewer",
            "nick@example.test",
        ]),
    ] {
        assert!(cli::parse(&args).is_err());
    }
}

#[test]
fn parses_pr_update_add_work_item_dedupes_and_rejects_invalid_ids() {
    assert_eq!(
        cli::parse(&svec(&[
            "pr",
            "update",
            "42",
            "--add-work-item",
            "13",
            "--add-work-item",
            "12",
            "--add-work-item",
            "13",
        ]))
        .unwrap(),
        CliCommand::PrUpdate {
            target: PullRequestTarget::Number(42),
            title: None,
            description_file: None,
            status: None,
            draft: None,
            add_reviewers: vec![],
            add_required_reviewers: vec![],
            force: false,
            tags: None,
            target_branch: None,
            add_work_items: vec![13, 12],
            profile: None,
        }
    );
    for id in ["0", "-1", "abc", ""] {
        assert_eq!(
            cli::parse(&svec(&["pr", "update", "42", "--add-work-item", id]))
                .unwrap_err()
                .to_string(),
            "--add-work-item must be a positive integer."
        );
    }
}

#[test]
fn parses_pr_update_force_and_rejects_it_without_add_reviewer() {
    assert_eq!(
        cli::parse(&svec(&[
            "pr",
            "update",
            "42",
            "--add-reviewer",
            "ada@example.test",
            "--force",
        ]))
        .unwrap(),
        CliCommand::PrUpdate {
            target: PullRequestTarget::Number(42),
            title: None,
            description_file: None,
            status: None,
            draft: None,
            add_reviewers: vec!["ada@example.test".into()],
            add_required_reviewers: vec![],
            force: true,
            tags: None,
            target_branch: None,
            add_work_items: vec![],
            profile: None,
        }
    );
    for args in [
        svec(&["pr", "update", "42", "--force"]),
        svec(&[
            "pr",
            "update",
            "42",
            "--add-required-reviewer",
            "nick@example.test",
            "--force",
        ]),
        svec(&[
            "pr",
            "update",
            "42",
            "--add-reviewer",
            "ada@example.test",
            "--force",
            "--force",
        ]),
    ] {
        assert!(cli::parse(&args).is_err(), "{args:?}");
    }
}

#[test]
fn parses_pr_complete_defaults_and_validates_strategy() {
    assert_eq!(
        cli::parse(&svec(&["pr", "complete", "42"])).unwrap(),
        CliCommand::PrComplete {
            target: PullRequestTarget::Number(42),
            merge_strategy: "no-fast-forward".into(),
            delete_source_branch: false,
            profile: None,
        }
    );
    assert_eq!(
        cli::parse(&svec(&[
            "pr",
            "complete",
            "--merge-strategy",
            "rebase-merge",
            "--delete-source-branch",
            "--profile",
            "work",
        ]))
        .unwrap(),
        CliCommand::PrComplete {
            target: PullRequestTarget::CurrentBranch,
            merge_strategy: "rebase-merge".into(),
            delete_source_branch: true,
            profile: Some("work".into()),
        }
    );
    for strategy in ["squash", "rebase", "no-fast-forward"] {
        assert!(cli::parse(&svec(&["pr", "complete", "--merge-strategy", strategy])).is_ok());
    }
    for args in [
        svec(&["pr", "complete", "42", "--merge-strategy", "fast-forward"]),
        svec(&["pr", "complete", "42", "--merge-strategy"]),
        svec(&[
            "pr",
            "complete",
            "42",
            "--delete-source-branch",
            "--delete-source-branch",
        ]),
        svec(&["pr", "complete", "42", "43"]),
    ] {
        assert!(cli::parse(&args).is_err(), "{args:?}");
    }
}

#[test]
fn parses_pr_auto_complete_defaults_and_validates_strategy() {
    assert_eq!(
        cli::parse(&svec(&["pr", "auto-complete", "62039"])).unwrap(),
        CliCommand::PrAutoComplete {
            target: PullRequestTarget::Number(62039),
            options: Some(AutoCompleteOptions {
                merge_strategy: "noFastForward".into(),
                delete_source_branch: true,
            }),
            profile: None,
        }
    );
    for (input, expected) in [
        ("noFastForward", "noFastForward"),
        ("squash", "squash"),
        ("SQUASH", "squash"),
        ("rebase", "rebase"),
        ("rebaseMerge", "rebaseMerge"),
        ("rebase-merge", "rebaseMerge"),
    ] {
        assert_eq!(
            cli::parse(&svec(&[
                "pr",
                "auto-complete",
                "62039",
                "--merge-strategy",
                input,
            ]))
            .unwrap(),
            CliCommand::PrAutoComplete {
                target: PullRequestTarget::Number(62039),
                options: Some(AutoCompleteOptions {
                    merge_strategy: expected.into(),
                    delete_source_branch: true,
                }),
                profile: None,
            },
            "{input}"
        );
    }
    assert_eq!(
        cli::parse(&svec(&[
            "pr",
            "auto-complete",
            "62039",
            "--keep-source-branch",
            "--profile",
            "work",
        ]))
        .unwrap(),
        CliCommand::PrAutoComplete {
            target: PullRequestTarget::Number(62039),
            options: Some(AutoCompleteOptions {
                merge_strategy: "noFastForward".into(),
                delete_source_branch: false,
            }),
            profile: Some("work".into()),
        }
    );
    assert_eq!(
        cli::parse(&svec(&["pr", "auto-complete", "62039", "--clear"])).unwrap(),
        CliCommand::PrAutoComplete {
            target: PullRequestTarget::Number(62039),
            options: None,
            profile: None,
        }
    );
    for args in [
        svec(&[
            "pr",
            "auto-complete",
            "62039",
            "--merge-strategy",
            "fast-forward",
        ]),
        svec(&[
            "pr",
            "auto-complete",
            "62039",
            "--delete-source-branch",
            "--keep-source-branch",
        ]),
        svec(&[
            "pr",
            "auto-complete",
            "62039",
            "--clear",
            "--merge-strategy",
            "squash",
        ]),
        svec(&[
            "pr",
            "auto-complete",
            "62039",
            "--clear",
            "--delete-source-branch",
        ]),
        svec(&[
            "pr",
            "auto-complete",
            "62039",
            "--clear",
            "--keep-source-branch",
        ]),
    ] {
        assert!(cli::parse(&args).is_err(), "{args:?}");
    }
}

#[test]
fn parses_pr_create_auto_complete_options_and_rejects_them_without_the_flag() {
    assert_eq!(
        cli::parse(&svec(&[
            "pr",
            "create",
            "--title",
            "Title",
            "--auto-complete",
        ]))
        .unwrap(),
        CliCommand::PrCreate {
            source: None,
            target: None,
            title: "Title".into(),
            description_file: None,
            draft: false,
            reviewers: vec![],
            force: false,
            work_items: vec![],
            tags: None,
            auto_complete: Some(AutoCompleteOptions {
                merge_strategy: "noFastForward".into(),
                delete_source_branch: true,
            }),
            profile: None,
        }
    );
    assert_eq!(
        cli::parse(&svec(&[
            "pr",
            "create",
            "--title",
            "Title",
            "--auto-complete",
            "--merge-strategy",
            "squash",
            "--keep-source-branch",
        ]))
        .unwrap(),
        CliCommand::PrCreate {
            source: None,
            target: None,
            title: "Title".into(),
            description_file: None,
            draft: false,
            reviewers: vec![],
            force: false,
            work_items: vec![],
            tags: None,
            auto_complete: Some(AutoCompleteOptions {
                merge_strategy: "squash".into(),
                delete_source_branch: false,
            }),
            profile: None,
        }
    );
    for args in [
        svec(&[
            "pr",
            "create",
            "--title",
            "Title",
            "--merge-strategy",
            "squash",
        ]),
        svec(&["pr", "create", "--title", "Title", "--delete-source-branch"]),
        svec(&["pr", "create", "--title", "Title", "--keep-source-branch"]),
        svec(&[
            "pr",
            "create",
            "--title",
            "Title",
            "--auto-complete",
            "--delete-source-branch",
            "--keep-source-branch",
        ]),
    ] {
        assert!(cli::parse(&args).is_err(), "{args:?}");
    }
}

#[test]
fn parses_work_item_queries_and_validates_source_and_top() {
    assert_eq!(
        cli::parse(&svec(&[
            "wi",
            "query",
            "--search",
            "broken build",
            "--top",
            "25",
            "--profile",
            "work",
            "--project",
            "Web App",
        ]))
        .unwrap(),
        CliCommand::WiQuery {
            query: WorkItemQuery::Search("broken build".into()),
            top: 25,
            profile: Some("work".into()),
            project: Some("Web App".into()),
        }
    );
    assert_eq!(
        cli::parse(&svec(&["wi", "query", "--wiql-file", "/tmp/query"])).unwrap(),
        CliCommand::WiQuery {
            query: WorkItemQuery::WiqlFile("/tmp/query".into()),
            top: 100,
            profile: None,
            project: None,
        }
    );
    assert!(cli::parse(&svec(&["wi", "query"])).is_err());
    assert!(
        cli::parse(&svec(&[
            "wi",
            "query",
            "--wiql",
            "SELECT [System.Id] FROM WorkItems",
            "--search",
            "bug"
        ]))
        .is_err()
    );
    for top in ["0", "-1", "not-a-number"] {
        assert!(
            cli::parse(&svec(&["wi", "query", "--search", "bug", "--top", top])).is_err(),
            "accepted top {top}"
        );
    }
}

#[test]
fn parses_work_item_read_comment_and_open_commands() {
    assert_eq!(
        cli::parse(&svec(&[
            "wi",
            "show",
            "7",
            "--project",
            "Project",
            "--profile",
            "work"
        ]))
        .unwrap(),
        CliCommand::WiShow {
            id: 7,
            profile: Some("work".into()),
            project: Some("Project".into()),
        }
    );
    assert_eq!(
        cli::parse(&svec(&["wi", "comments", "8"])).unwrap(),
        CliCommand::WiComments {
            id: 8,
            profile: None,
            project: None,
        }
    );
    assert_eq!(
        cli::parse(&svec(&["wi", "comment", "9", "--body-file", "/tmp/body"])).unwrap(),
        CliCommand::WiComment {
            id: 9,
            body_file: "/tmp/body".into(),
            profile: None,
            project: None,
        }
    );
    assert_eq!(
        cli::parse(&svec(&["wi", "open", "10", "--project", "P"])).unwrap(),
        CliCommand::WiOpen {
            id: 10,
            profile: None,
            project: Some("P".into()),
        }
    );
    for args in [
        svec(&["wi", "show"]),
        svec(&["wi", "comments", "0"]),
        svec(&["wi", "comment", "1"]),
        svec(&["wi", "open", "invalid"]),
    ] {
        assert!(cli::parse(&args).is_err());
    }
}

#[test]
fn parses_work_item_create_and_requires_type_and_title() {
    assert_eq!(
        cli::parse(&svec(&[
            "wi",
            "create",
            "--type",
            "User Story",
            "--title",
            "Add search",
            "--description-file",
            "/tmp/description",
            "--assign-to",
            "ada@example.test",
            "--tags",
            "api;urgent",
            "--priority",
            "2",
            "--area",
            "Web App\\Payments",
            "--iteration",
            "Web App\\Sprint 1",
            "--field",
            "Custom.Severity=High",
            "--field",
            "Custom.Notes=a=b"
        ]))
        .unwrap(),
        CliCommand::WiCreate {
            work_item_type: "User Story".into(),
            title: "Add search".into(),
            description_file: Some("/tmp/description".into()),
            assign_to: Some("ada@example.test".into()),
            tags: Some("api;urgent".into()),
            priority: Some(2),
            area: Some("Web App\\Payments".into()),
            iteration: Some("Web App\\Sprint 1".into()),
            fields: vec![
                ("Custom.Severity".into(), "High".into()),
                ("Custom.Notes".into(), "a=b".into()),
            ],
            links: vec![],
            profile: None,
            project: None,
        }
    );
    assert!(cli::parse(&svec(&["wi", "create", "--title", "Title"])).is_err());
    assert!(cli::parse(&svec(&["wi", "create", "--type", "Bug"])).is_err());
    assert!(
        cli::parse(&svec(&[
            "wi",
            "create",
            "--type",
            "Bug",
            "--title",
            "T",
            "--priority",
            "5"
        ]))
        .is_err()
    );
}

#[test]
fn parses_repeatable_custom_field_assignments_and_rejects_invalid_forms() {
    assert_eq!(
        cli::parse(&svec(&[
            "wi",
            "create",
            "--type",
            "Bug",
            "--title",
            "T",
            "--field",
            "Custom.Severity=",
        ]))
        .unwrap(),
        CliCommand::WiCreate {
            work_item_type: "Bug".into(),
            title: "T".into(),
            description_file: None,
            assign_to: None,
            tags: None,
            priority: None,
            area: None,
            iteration: None,
            fields: vec![("Custom.Severity".into(), "".into())],
            links: vec![],
            profile: None,
            project: None,
        }
    );
    for field in [
        "NoEquals",
        "=NoReference",
        "Has Space=value",
        "Custom/Slash=value",
    ] {
        assert!(
            cli::parse(&svec(&[
                "wi", "create", "--type", "Bug", "--title", "T", "--field", field
            ]))
            .is_err(),
            "accepted invalid --field {field}"
        );
    }
}

#[test]
fn parses_work_item_update_and_requires_a_field() {
    assert_eq!(
        cli::parse(&svec(&[
            "wi",
            "update",
            "12",
            "--state",
            "Active",
            "--title",
            "New title",
            "--assign-to",
            "ada@example.test",
            "--tags",
            "one;two",
            "--description-file",
            "/tmp/description"
        ]))
        .unwrap(),
        CliCommand::WiUpdate {
            id: 12,
            state: Some("Active".into()),
            title: Some("New title".into()),
            assign_to: Some("ada@example.test".into()),
            tags: Some("one;two".into()),
            description_file: Some("/tmp/description".into()),
            area: None,
            iteration: None,
            fields: vec![],
            links: vec![],
            remove_links: vec![],
            profile: None,
            project: None,
        }
    );
    assert_eq!(
        cli::parse(&svec(&[
            "wi",
            "update",
            "12",
            "--area",
            "Web App\\Payments",
            "--iteration",
            "Web App\\Sprint 1"
        ]))
        .unwrap(),
        CliCommand::WiUpdate {
            id: 12,
            state: None,
            title: None,
            assign_to: None,
            tags: None,
            description_file: None,
            area: Some("Web App\\Payments".into()),
            iteration: Some("Web App\\Sprint 1".into()),
            fields: vec![],
            links: vec![],
            remove_links: vec![],
            profile: None,
            project: None,
        }
    );
    assert_eq!(
        cli::parse(&svec(&[
            "wi",
            "update",
            "12",
            "--field",
            "Custom.Severity=High"
        ]))
        .unwrap(),
        CliCommand::WiUpdate {
            id: 12,
            state: None,
            title: None,
            assign_to: None,
            tags: None,
            description_file: None,
            area: None,
            iteration: None,
            fields: vec![("Custom.Severity".into(), "High".into())],
            links: vec![],
            remove_links: vec![],
            profile: None,
            project: None,
        }
    );
    assert!(cli::parse(&svec(&["wi", "update", "12"])).is_err());
}

#[test]
fn parses_repeatable_work_item_links_dedupes_and_rejects_invalid_forms() {
    assert_eq!(
        cli::parse(&svec(&[
            "wi",
            "create",
            "--type",
            "Task",
            "--title",
            "T",
            "--link",
            "parent:1",
            "--link",
            "related:2",
            "--link",
            "parent:1",
        ]))
        .unwrap(),
        CliCommand::WiCreate {
            work_item_type: "Task".into(),
            title: "T".into(),
            description_file: None,
            assign_to: None,
            tags: None,
            priority: None,
            area: None,
            iteration: None,
            fields: vec![],
            links: vec![
                WorkItemLink {
                    link_type: LinkType::Parent,
                    id: 1,
                },
                WorkItemLink {
                    link_type: LinkType::Related,
                    id: 2,
                },
            ],
            profile: None,
            project: None,
        }
    );
    assert_eq!(
        cli::parse(&svec(&[
            "wi",
            "update",
            "12",
            "--link",
            "successor:5",
            "--remove-link",
            "predecessor:6",
        ]))
        .unwrap(),
        CliCommand::WiUpdate {
            id: 12,
            state: None,
            title: None,
            assign_to: None,
            tags: None,
            description_file: None,
            area: None,
            iteration: None,
            fields: vec![],
            links: vec![WorkItemLink {
                link_type: LinkType::Successor,
                id: 5,
            }],
            remove_links: vec![WorkItemLink {
                link_type: LinkType::Predecessor,
                id: 6,
            }],
            profile: None,
            project: None,
        }
    );
    // --link alone counts as a field option.
    assert!(cli::parse(&svec(&["wi", "update", "12", "--link", "related:5"])).is_ok());
    // wi create has no existing relations, so --remove-link is not accepted there.
    assert!(
        cli::parse(&svec(&[
            "wi",
            "create",
            "--type",
            "Bug",
            "--title",
            "T",
            "--remove-link",
            "related:5"
        ]))
        .is_err()
    );
    for value in ["related:0", "related:-1", "nope:1", "related", "related:x"] {
        assert!(
            cli::parse(&svec(&["wi", "update", "12", "--link", value])).is_err(),
            "accepted invalid --link {value}"
        );
    }
    assert!(
        cli::parse(&svec(&[
            "wi",
            "update",
            "12",
            "--link",
            "related:5",
            "--remove-link",
            "related:5",
        ]))
        .is_err()
    );
}

#[test]
fn parses_work_item_fields_and_requires_type() {
    assert_eq!(
        cli::parse(&svec(&[
            "wi",
            "fields",
            "--type",
            "User Story",
            "--project",
            "Web App",
            "--profile",
            "work"
        ]))
        .unwrap(),
        CliCommand::WiFields {
            work_item_type: "User Story".into(),
            profile: Some("work".into()),
            project: Some("Web App".into()),
        }
    );
    assert!(cli::parse(&svec(&["wi", "fields"])).is_err());
    assert!(cli::parse(&svec(&["wi", "fields", "--type", ""])).is_err());
}

#[test]
fn parses_pr_checks_defaults_and_target_forms() {
    assert_eq!(
        cli::parse(&svec(&["pr", "checks"])).unwrap(),
        CliCommand::PrChecks {
            target: PullRequestTarget::CurrentBranch,
            wait: false,
            timeout: 1800,
            interval: 15,
            profile: None,
        }
    );
    assert_eq!(
        cli::parse(&svec(&["pr", "checks", "42"])).unwrap(),
        CliCommand::PrChecks {
            target: PullRequestTarget::Number(42),
            wait: false,
            timeout: 1800,
            interval: 15,
            profile: None,
        }
    );
    assert_eq!(
        cli::parse(&svec(&[
            "pr",
            "checks",
            "https://dev.azure.com/acme/Project/_git/Repo/pullrequest/42",
        ]))
        .unwrap(),
        CliCommand::PrChecks {
            target: PullRequestTarget::Url(
                "https://dev.azure.com/acme/Project/_git/Repo/pullrequest/42".into()
            ),
            wait: false,
            timeout: 1800,
            interval: 15,
            profile: None,
        }
    );
}

#[test]
fn parses_pr_checks_wait_with_timeout_and_interval() {
    assert_eq!(
        cli::parse(&svec(&[
            "pr",
            "checks",
            "42",
            "--wait",
            "--timeout",
            "60",
            "--interval",
            "10",
            "--profile",
            "work",
        ]))
        .unwrap(),
        CliCommand::PrChecks {
            target: PullRequestTarget::Number(42),
            wait: true,
            timeout: 60,
            interval: 10,
            profile: Some("work".into()),
        }
    );
}

#[test]
fn pr_checks_rejects_short_interval_zero_timeout_and_timing_options_without_wait() {
    for args in [
        svec(&["pr", "checks", "42", "--wait", "--interval", "4"]),
        svec(&["pr", "checks", "42", "--wait", "--timeout", "0"]),
        svec(&["pr", "checks", "42", "--timeout", "60"]),
        svec(&["pr", "checks", "42", "--interval", "10"]),
        svec(&["pr", "checks", "42", "--wait", "--wait"]),
        svec(&["pr", "checks", "42", "43"]),
    ] {
        assert!(cli::parse(&args).is_err(), "{args:?}");
    }
}

#[test]
fn parses_pr_attachments_with_every_target_form() {
    assert_eq!(
        cli::parse(&svec(&["pr", "attachments"])).unwrap(),
        CliCommand::PrAttachments {
            target: PullRequestTarget::CurrentBranch,
            profile: None,
        }
    );
    let url = "https://dev.azure.com/acme/Project/_git/Repo/pullrequest/42";
    assert_eq!(
        cli::parse(&svec(&["pr", "attachments", url, "--profile", "work"])).unwrap(),
        CliCommand::PrAttachments {
            target: PullRequestTarget::Url(url.into()),
            profile: Some("work".into()),
        }
    );
    assert!(cli::parse(&svec(&["pr", "attachments", "0"])).is_err());
    assert!(cli::parse(&svec(&["pr", "attachments", "42", "--name", "a.png"])).is_err());
}

#[test]
fn parses_pr_download_attachments_destinations() {
    assert_eq!(
        cli::parse(&svec(&[
            "pr",
            "download-attachments",
            "42",
            "--directory",
            "/tmp/shots"
        ]))
        .unwrap(),
        CliCommand::PrDownloadAttachments {
            target: PullRequestTarget::Number(42),
            profile: None,
            name: None,
            destination: AttachmentDestination::Directory("/tmp/shots".into()),
        }
    );
    assert_eq!(
        cli::parse(&svec(&[
            "pr",
            "download-attachments",
            "--name",
            "screenshot.png",
            "--directory",
            "/tmp/shots",
            "--profile",
            "work",
        ]))
        .unwrap(),
        CliCommand::PrDownloadAttachments {
            target: PullRequestTarget::CurrentBranch,
            profile: Some("work".into()),
            name: Some("screenshot.png".into()),
            destination: AttachmentDestination::Directory("/tmp/shots".into()),
        }
    );
    assert_eq!(
        cli::parse(&svec(&[
            "pr",
            "download-attachments",
            "42",
            "--name",
            "screenshot.png",
            "--output",
            "/tmp/one.png",
        ]))
        .unwrap(),
        CliCommand::PrDownloadAttachments {
            target: PullRequestTarget::Number(42),
            profile: None,
            name: Some("screenshot.png".into()),
            destination: AttachmentDestination::File("/tmp/one.png".into()),
        }
    );
}

#[test]
fn pr_download_attachments_rejects_missing_or_conflicting_destinations() {
    let error = |args: &[&str]| {
        let mut all = vec!["pr", "download-attachments"];
        all.extend_from_slice(args);
        cli::parse(&svec(&all)).unwrap_err().to_string()
    };
    assert!(error(&["42"]).contains("requires --directory PATH or --name NAME --output PATH"));
    assert!(error(&["42", "--output", "/tmp/a.png"]).contains("--output requires --name"));
    assert!(
        error(&[
            "42",
            "--name",
            "a.png",
            "--directory",
            "/tmp",
            "--output",
            "/tmp/a.png"
        ])
        .contains("only one of --directory or --output")
    );
    assert!(
        error(&["42", "--directory", "/a", "--directory", "/b"]).contains("only be specified once")
    );
}
