mod common;

use common::*;

#[test]
fn identity_uses_account_property_fallback() {
    let m = Mock::new(|r, _| {
        assert_eq!(r.url.path(), "/acme/_apis/connectionData");
        assert_eq!(query(r)["connectOptions"], "1");
        assert_eq!(r.headers["Authorization"], "Basic OnRlc3QtdG9rZW4=");
        Ok(response(
            r,
            200,
            &json!({"authenticatedUser":{"id":"identity-id","providerDisplayName":"Ada Lovelace","properties":{"Account":{"$value":"ada@example.test"}}}}),
            &[],
        ))
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "test-token", m);
    assert_eq!(
        c.identity().unwrap(),
        AdoIdentity {
            id: "identity-id".into(),
            display_name: "Ada Lovelace".into(),
            unique_name: "ada@example.test".into(),
        }
    );
    assert_eq!(c.transport.count(), 1)
}
#[test]
fn pull_request_uses_org_level_endpoint() {
    let m = Mock::new(|r, _| {
        assert_eq!(r.url.path(), "/acme/_apis/git/pullrequests/99");
        assert_eq!(query(r)["api-version"], "7.1");
        Ok(response(r, 200, &json!({"pullRequestId":99}), &[]))
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert_eq!(c.pull_request(99).unwrap()["pullRequestId"], 99)
}
#[test]
fn file_content_pins_commit_and_escapes_path() {
    let commit = "ABCDEF0123456789ABCDEF0123456789ABCDEF01";
    let m = Mock::new(move |r, _| {
        assert_eq!(r.method, "GET");
        assert_eq!(r.headers["Accept"], "application/json");
        assert!(
            r.url
                .as_str()
                .contains("/My%20Project/_apis/git/repositories/repo%2Fname/items")
        );
        let q = query(r);
        assert_eq!(q["path"], "/Sources/A & B.swift");
        assert_eq!(q["includeContent"], "true");
        assert_eq!(q["includeContentMetadata"], "true");
        assert_eq!(q["versionDescriptor.versionType"], "commit");
        assert_eq!(q["versionDescriptor.version"], commit.to_ascii_lowercase());
        assert_eq!(q["api-version"], "7.1");
        Ok(response(
            r,
            200,
            &json!({"gitObjectType":"blob","isFolder":false,"contentMetadata":{"isBinary":false},"content":"first\nsecond\n"}),
            &[],
        ))
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert_eq!(
        c.file_content("My Project", "repo/name", "Sources/A & B.swift", commit)
            .unwrap(),
        "first\nsecond\n"
    )
}
#[test]
fn file_content_rejects_binary_and_folder() {
    for p in [
        json!({"gitObjectType":"blob","isFolder":false,"contentMetadata":{"isBinary":true},"content":"AAEC"}),
        json!({"gitObjectType":"tree","isFolder":true,"contentMetadata":{"isBinary":false}}),
    ] {
        let m = Mock::new(move |r, _| Ok(response(r, 200, &p, &[])));
        let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
        assert_eq!(
            c.file_content("Project", "Repo", "/file.bin", &"a".repeat(40))
                .unwrap_err()
                .to_string(),
            "Azure DevOps returned a response in an unexpected format."
        )
    }
}
#[test]
fn file_content_rejects_invalid_commit_without_request() {
    let m = Mock::new(|_, _| panic!("request"));
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert_eq!(
        c.file_content("Project", "Repo", "/file.swift", "main")
            .unwrap_err()
            .to_string(),
        "Commit must be a 40-character hexadecimal SHA."
    );
    assert_eq!(c.transport.count(), 0)
}
#[test]
fn path_components_and_source_branch_escaped_as_data() {
    let m = Mock::new(|r, _| {
        assert!(
            r.url
                .as_str()
                .contains("/A%20Project/_apis/git/repositories/repo%2Fname/pullrequests")
        );
        assert_eq!(
            query(r)["searchCriteria.sourceRefName"],
            "refs/heads/feature & fix"
        );
        assert_eq!(query(r)["searchCriteria.status"], "active");
        Ok(response(r, 200, &json!({"value":[]}), &[]))
    });
    AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m)
        .list_pull_requests("A Project", "repo/name", Some("refs/heads/feature & fix"))
        .unwrap();
}
#[test]
fn changes_flattens_next_skip_pages() {
    let m = Mock::new(|r, i| {
        if i == 0 {
            let q = query(r);
            assert_eq!(q["$top"], "2000");
            assert!(!q.contains_key("$skip"));
            Ok(response(
                r,
                200,
                &json!({"changeEntries":[{"changeTrackingId":1}],"nextSkip":1,"nextTop":25}),
                &[],
            ))
        } else {
            let q = query(r);
            assert_eq!(q["$top"], "25");
            assert_eq!(q["$skip"], "1");
            Ok(response(
                r,
                200,
                &json!({"changeEntries":[{"changeTrackingId":2}],"nextSkip":0}),
                &[],
            ))
        }
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    let v = c.changes("Project", "Repo", 4, 3).unwrap();
    assert_eq!(
        v.iter()
            .map(|item| item["changeTrackingId"].as_i64().unwrap())
            .collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert_eq!(c.transport.count(), 2)
}
#[test]
fn threads_follows_continuation_header() {
    let token = "next token&opaque=yes";
    let m = Mock::new(move |r, i| {
        if i == 0 {
            assert!(!query(r).contains_key("continuationToken"));
            Ok(response(
                r,
                200,
                &json!({"value":[{"id":1}]}),
                &[("x-ms-continuationtoken", token)],
            ))
        } else {
            assert_eq!(query(r)["continuationToken"], token);
            Ok(response(r, 200, &json!({"value":[{"id":2}]}), &[]))
        }
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    let threads = c.threads("Project", "Repo", 4).unwrap();
    assert_eq!(
        threads
            .iter()
            .map(|item| item["id"].as_i64().unwrap())
            .collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert_eq!(c.transport.count(), 2)
}
#[test]
fn create_thread_builds_side_and_iteration_context() {
    let m = Mock::new(|r, _| {
        assert_eq!(r.method, "POST");
        let b: Value = serde_json::from_slice(r.body.as_ref().unwrap()).unwrap();
        assert_eq!(b["comments"][0]["content"], "Please adjust this");
        assert_eq!(b["threadContext"]["filePath"], "/Sources/App.swift");
        assert!(b["threadContext"]["leftFileStart"].is_null());
        assert_eq!(b["threadContext"]["rightFileStart"]["line"], 12);
        assert_eq!(b["threadContext"]["rightFileEnd"]["line"], 14);
        assert_eq!(b["pullRequestThreadContext"]["changeTrackingId"], 31);
        assert_eq!(
            b["pullRequestThreadContext"]["iterationContext"]["firstComparingIteration"],
            5
        );
        assert_eq!(
            b["pullRequestThreadContext"]["iterationContext"]["secondComparingIteration"],
            5
        );
        Ok(response(r, 200, &json!({"id":123}), &[]))
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert_eq!(
        c.create_thread(
            "Project",
            "Repo",
            4,
            "Please adjust this",
            "/Sources/App.swift",
            12,
            14,
            "right",
            5,
            31
        )
        .unwrap()["id"],
        123
    );
    assert_eq!(c.transport.count(), 1)
}
#[test]
fn mutation_not_retried_and_error_hides_body_token() {
    let secret = "super-secret-token";
    let m = Mock::new(move |r, _| {
        Ok(HttpResponse {
            status: 503,
            url: r.url.clone(),
            headers: HashMap::new(),
            body: format!("private {secret}").into_bytes(),
        })
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), secret, m);
    let e = c
        .create_thread("Project", "Repo", 4, "body", "/file", 1, 1, "left", 1, 1)
        .unwrap_err()
        .to_string();
    assert!(e.contains("503"));
    assert!(!e.contains(secret));
    assert!(!e.contains("private"));
    assert_eq!(c.transport.count(), 1)
}
#[test]
fn cross_host_response_rejected_without_token() {
    let m = Mock::new(|_r, _| {
        Ok(HttpResponse {
            status: 200,
            url: url::Url::parse("https://evil.example/capture").unwrap(),
            headers: HashMap::new(),
            body: json!({"value":[]}).to_string().into_bytes(),
        })
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "redirect-secret", m);
    let e = c.threads("Project", "Repo", 4).unwrap_err().to_string();
    assert_eq!(
        e,
        "Azure DevOps redirected the request. Redirects are disabled for authenticated requests."
    );
    assert!(!e.contains("redirect-secret"))
}
#[test]
fn same_host_redirect_also_rejected() {
    let m = Mock::new(|r, _| {
        let mut u = r.url.clone();
        u.set_path("/another-organization/_apis/git/pullrequests/4");
        Ok(HttpResponse {
            status: 200,
            url: u,
            headers: HashMap::new(),
            body: json!({"pullRequestId":4}).to_string().into_bytes(),
        })
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "secret", m);
    assert_eq!(
        c.pull_request(4).unwrap_err().to_string(),
        "Azure DevOps redirected the request. Redirects are disabled for authenticated requests."
    )
}
#[test]
fn list_pull_requests_stops_repeating_full_page() {
    let page = Value::Array((0..100).map(|i| json!({"pullRequestId":i})).collect());
    let m = Mock::new(move |r, i| {
        assert_eq!(query(r)["$skip"], (i * 100).to_string());
        Ok(response(r, 200, &json!({"value":page}), &[]))
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "secret", m);
    assert_eq!(
        c.list_pull_requests("Project", "Repo", None)
            .unwrap_err()
            .to_string(),
        "Azure DevOps returned an invalid or repeating pagination cursor."
    );
    assert_eq!(c.transport.count(), 2)
}

#[test]
fn top_level_comment_has_no_inline_or_iteration_context() {
    let m = Mock::new(|r, _| {
        assert_eq!(r.method, "POST");
        assert_eq!(
            r.url.path(),
            "/acme/Project/_apis/git/repositories/Repo/pullRequests/4/threads"
        );
        let body: Value = serde_json::from_slice(r.body.as_ref().unwrap()).unwrap();
        assert_eq!(
            body,
            json!({"comments": [{"parentCommentId": 0, "content": "Scope?\n\nPlease align.", "commentType": 1}], "status": 1})
        );
        Ok(response(r, 200, &json!({"id": 123}), &[]))
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert_eq!(
        c.create_top_level_thread("Project", "Repo", 4, "Scope?\n\nPlease align.")
            .unwrap()["id"],
        123
    );
    assert_eq!(c.transport.count(), 1);
}

#[test]
fn top_level_comment_validates_input_without_sending() {
    let m = Mock::new(|_, _| panic!("invalid comment must not be sent"));
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert!(
        c.create_top_level_thread("Project", "Repo", 4, " \n ")
            .is_err()
    );
    assert!(
        c.create_top_level_thread("Project", "Repo", 0, "body")
            .is_err()
    );
    assert!(c.create_top_level_thread("", "Repo", 4, "body").is_err());
    assert_eq!(c.transport.count(), 0);
}

#[test]
fn top_level_comment_failure_is_not_retried_or_leaked() {
    let m = Mock::new(|r, _| {
        Ok(HttpResponse {
            status: 503,
            url: r.url.clone(),
            headers: HashMap::new(),
            body: b"private token detail".to_vec(),
        })
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    let error = c
        .create_top_level_thread("Project", "Repo", 4, "body")
        .unwrap_err()
        .to_string();
    assert!(error.contains("503"));
    assert!(!error.contains("private"));
    assert_eq!(c.transport.count(), 1);
}

#[test]
fn http_error_includes_trimmed_and_capped_azure_devops_message() {
    let m = Mock::new(|r, index| {
        let message = if index == 0 {
            "  The chosen merge type is forbidden by policy.  ".to_owned()
        } else {
            "x".repeat(500)
        };
        Ok(response(r, 403, &json!({"message": message}), &[]))
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert_eq!(
        c.pull_request(42).unwrap_err().to_string(),
        "Azure DevOps denied access (HTTP 403). Check the profile's PAT scopes and account permissions for this repository. Azure DevOps said: The chosen merge type is forbidden by policy."
    );
    let capped = c.pull_request(42).unwrap_err().to_string();
    assert!(capped.ends_with(&format!("Azure DevOps said: {}", "x".repeat(400))));
}

#[test]
fn comment_edit_patches_only_content_at_exact_comment() {
    let m = Mock::new(|r, _| {
        assert_eq!(r.method, "PATCH");
        assert_eq!(
            r.url.path(),
            "/acme/Project/_apis/git/repositories/Repo/pullRequests/4/threads/7/comments/1"
        );
        let body: Value = serde_json::from_slice(r.body.as_ref().unwrap()).unwrap();
        assert_eq!(body, json!({"content": "revised"}));
        Ok(response(
            r,
            200,
            &json!({"id": 1, "content": "revised"}),
            &[],
        ))
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert!(
        c.update_comment("Project", "Repo", 4, 0, 1, "revised")
            .is_err()
    );
    assert!(
        c.update_comment("Project", "Repo", 4, 7, 0, "revised")
            .is_err()
    );
    assert!(c.update_comment("Project", "Repo", 4, 7, 1, " ").is_err());
    assert_eq!(c.transport.count(), 0);
    assert_eq!(
        c.update_comment("Project", "Repo", 4, 7, 1, "revised")
            .unwrap()["content"],
        "revised"
    );
    assert_eq!(c.transport.count(), 1);
}

#[test]
fn comment_reply_posts_content_parent_and_comment_type() {
    let m = Mock::new(|r, _| {
        assert_eq!(r.method, "POST");
        assert_eq!(
            r.url.path(),
            "/acme/Project/_apis/git/repositories/Repo/pullRequests/4/threads/7/comments"
        );
        let body: Value = serde_json::from_slice(r.body.as_ref().unwrap()).unwrap();
        assert_eq!(
            body,
            json!({"content": "On it", "parentCommentId": 1, "commentType": 1})
        );
        Ok(response(r, 200, &json!({"id": 9, "content": "On it"}), &[]))
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert_eq!(
        c.create_comment("Project", "Repo", 4, 7, 1, "On it")
            .unwrap()["id"],
        9
    );
    assert_eq!(c.transport.count(), 1);
}

#[test]
fn comment_reply_validates_input_without_sending() {
    let m = Mock::new(|_, _| panic!("invalid reply must not be sent"));
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert!(
        c.create_comment("Project", "Repo", 4, 0, 1, "On it")
            .is_err()
    );
    assert!(
        c.create_comment("Project", "Repo", 4, 7, 0, "On it")
            .is_err()
    );
    assert!(
        c.create_comment("Project", "Repo", 4, 7, 1, " \n ")
            .is_err()
    );
    assert!(
        c.create_comment("Project", "Repo", 0, 7, 1, "On it")
            .is_err()
    );
    assert!(c.create_comment("", "Repo", 4, 7, 1, "On it").is_err());
    assert_eq!(c.transport.count(), 0);
}

#[test]
fn comment_reply_failure_is_not_retried_or_leaked() {
    let m = Mock::new(|r, _| {
        Ok(HttpResponse {
            status: 503,
            url: r.url.clone(),
            headers: HashMap::new(),
            body: b"private reply token".to_vec(),
        })
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    let error = c
        .create_comment("Project", "Repo", 4, 7, 1, "On it")
        .unwrap_err()
        .to_string();
    assert!(error.contains("503"));
    assert!(!error.contains("private"));
    assert_eq!(c.transport.count(), 1);
}

#[test]
fn comment_delete_sends_no_body_at_exact_comment() {
    let m = Mock::new(|r, _| {
        assert_eq!(r.method, "DELETE");
        assert_eq!(
            r.url.path(),
            "/acme/Project/_apis/git/repositories/Repo/pullRequests/4/threads/7/comments/1"
        );
        assert_eq!(query(r)["api-version"], "7.1");
        assert!(r.body.is_none());
        Ok(response(r, 204, &json!({}), &[]))
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    c.delete_comment("Project", "Repo", 4, 7, 1).unwrap();
    assert_eq!(c.transport.count(), 1);
}

#[test]
fn comment_delete_validates_input_without_sending() {
    let m = Mock::new(|_, _| panic!("invalid deletion must not be sent"));
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert!(c.delete_comment("Project", "Repo", 4, 0, 1).is_err());
    assert!(c.delete_comment("Project", "Repo", 4, 7, 0).is_err());
    assert!(c.delete_comment("Project", "Repo", 0, 7, 1).is_err());
    assert!(c.delete_comment("", "Repo", 4, 7, 1).is_err());
    assert_eq!(c.transport.count(), 0);
}

#[test]
fn wiql_batches_work_item_reads_and_preserves_query_order() {
    let expected: Vec<i64> = (1..=201).rev().collect();
    let expected_for_mock = expected.clone();
    let m = Mock::new(move |r, index| match index {
        0 => {
            assert_eq!(r.method, "POST");
            assert_eq!(r.url.path(), "/acme/My%20Project/_apis/wit/wiql");
            let q = query(r);
            assert_eq!(q["api-version"], "7.1");
            assert_eq!(q["$top"], "250");
            let body: Value = serde_json::from_slice(r.body.as_ref().unwrap()).unwrap();
            assert_eq!(body, json!({"query": "SELECT [System.Id] FROM WorkItems"}));
            Ok(response(
                r,
                200,
                &json!({"workItems": expected_for_mock.iter().map(|id| json!({"id": id})).collect::<Vec<_>>() }),
                &[],
            ))
        }
        1 | 2 => {
            assert_eq!(r.method, "GET");
            assert_eq!(r.url.path(), "/acme/My%20Project/_apis/wit/workitems");
            let q = query(r);
            let ids = q["ids"]
                .split(',')
                .map(|id| id.parse::<i64>().unwrap())
                .collect::<Vec<_>>();
            assert!(ids.len() <= 200);
            assert_eq!(
                q["fields"],
                "System.Id,System.WorkItemType,System.Title,System.State,System.AssignedTo,System.AreaPath,System.IterationPath,System.Tags"
            );
            let mut response_items = ids
                .iter()
                .map(|id| json!({"id": id, "fields": {"System.Title": format!("Item {id}")}}))
                .collect::<Vec<_>>();
            response_items.reverse();
            Ok(response(r, 200, &json!({"value": response_items}), &[]))
        }
        _ => panic!("unexpected request"),
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    let ids = c
        .wiql("My Project", "SELECT [System.Id] FROM WorkItems", 250)
        .unwrap();
    let items = c.work_items("My Project", &ids).unwrap();
    assert_eq!(
        items
            .iter()
            .map(|item| item["id"].as_i64().unwrap())
            .collect::<Vec<_>>(),
        expected
    );
    assert_eq!(c.transport.count(), 3);
}

#[test]
fn work_item_type_fields_requests_allowed_values_and_encodes_the_type_name() {
    let m = Mock::new(|r, _| {
        assert_eq!(r.method, "GET");
        assert_eq!(
            r.url.path(),
            "/acme/My%20Project/_apis/wit/workitemtypes/User%20Story/fields"
        );
        let q = query(r);
        assert_eq!(q["$expand"], "allowedValues");
        assert_eq!(q["api-version"], "7.1");
        Ok(response(
            r,
            200,
            &json!({"value": [
                {"name": "Severity", "referenceName": "Custom.Severity", "allowedValues": ["High", "Low"]},
                {"name": "Title", "referenceName": "System.Title", "allowedValues": []},
            ]}),
            &[],
        ))
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    let fields = c.work_item_type_fields("My Project", "User Story").unwrap();
    assert_eq!(
        fields,
        vec![
            json!({"name": "Severity", "referenceName": "Custom.Severity", "allowedValues": ["High", "Low"]}),
            json!({"name": "Title", "referenceName": "System.Title", "allowedValues": []}),
        ]
    );
    assert_eq!(c.transport.count(), 1);
}

#[test]
fn work_item_type_fields_validates_input_without_sending() {
    let m = Mock::new(|_, _| panic!("invalid request must not be sent"));
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert!(c.work_item_type_fields("", "Bug").is_err());
    assert!(c.work_item_type_fields("Project", "").is_err());
    assert_eq!(c.transport.count(), 0);
}

#[test]
fn work_item_comments_use_preview_version_and_follow_continuation() {
    let m = Mock::new(|r, index| {
        assert_eq!(
            r.url.path(),
            "/acme/Project/_apis/wit/workItems/42/comments"
        );
        assert_eq!(query(r)["api-version"], "7.1-preview.4");
        if index == 0 {
            assert!(!query(r).contains_key("continuationToken"));
            Ok(response(
                r,
                200,
                &json!({"comments": [{"id": 1}], "continuationToken": "next token&opaque=yes"}),
                &[],
            ))
        } else {
            assert_eq!(query(r)["continuationToken"], "next token&opaque=yes");
            Ok(response(r, 200, &json!({"comments": [{"id": 2}]}), &[]))
        }
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert_eq!(
        c.work_item_comments("Project", 42)
            .unwrap()
            .iter()
            .map(|comment| comment["id"].as_i64().unwrap())
            .collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert_eq!(c.transport.count(), 2);
}

#[test]
fn work_item_comment_create_and_update_send_expected_patch_content_types() {
    let m = Mock::new(|r, index| match index {
        0 => {
            assert_eq!(r.method, "POST");
            assert_eq!(
                r.url.path(),
                "/acme/Project/_apis/wit/workItems/42/comments"
            );
            assert_eq!(query(r)["api-version"], "7.1-preview.4");
            assert_eq!(r.headers["Content-Type"], "application/json");
            let body: Value = serde_json::from_slice(r.body.as_ref().unwrap()).unwrap();
            assert_eq!(body, json!({"text": "Looks good"}));
            Ok(response(
                r,
                200,
                &json!({"id": 7, "text": "Looks good"}),
                &[],
            ))
        }
        1 => {
            assert_eq!(r.method, "POST");
            assert_eq!(
                r.url.path(),
                "/acme/Project/_apis/wit/workitems/$User%20Story"
            );
            assert_eq!(query(r)["$expand"], "relations");
            assert_eq!(r.headers["Content-Type"], "application/json-patch+json");
            let body: Value = serde_json::from_slice(r.body.as_ref().unwrap()).unwrap();
            assert_eq!(
                body,
                json!([
                    {"op": "add", "path": "/fields/System.Title", "value": "New story"},
                    {"op": "add", "path": "/fields/System.Tags", "value": "api;urgent"}
                ])
            );
            Ok(response(r, 200, &json!({"id": 8, "fields": {}}), &[]))
        }
        2 => {
            assert_eq!(r.method, "PATCH");
            assert_eq!(r.url.path(), "/acme/Project/_apis/wit/workitems/8");
            assert_eq!(query(r)["$expand"], "relations");
            assert_eq!(r.headers["Content-Type"], "application/json-patch+json");
            let body: Value = serde_json::from_slice(r.body.as_ref().unwrap()).unwrap();
            assert_eq!(
                body,
                json!([{"op": "add", "path": "/fields/System.State", "value": "Active"}])
            );
            Ok(response(r, 200, &json!({"id": 8, "fields": {}}), &[]))
        }
        _ => panic!("unexpected request"),
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert_eq!(
        c.add_work_item_comment("Project", 42, "Looks good")
            .unwrap()["id"],
        7
    );
    c.create_work_item(
        "Project",
        "User Story",
        &json!([
            {"op": "add", "path": "/fields/System.Title", "value": "New story"},
            {"op": "add", "path": "/fields/System.Tags", "value": "api;urgent"}
        ]),
    )
    .unwrap();
    c.update_work_item(
        "Project",
        8,
        &json!([{"op": "add", "path": "/fields/System.State", "value": "Active"}]),
    )
    .unwrap();
    assert_eq!(c.transport.count(), 3);
}

#[test]
fn work_item_search_escapes_single_quotes_in_wiql() {
    let m = Mock::new(|r, _| {
        let body: Value = serde_json::from_slice(r.body.as_ref().unwrap()).unwrap();
        assert_eq!(
            body["query"],
            "SELECT [System.Id] FROM WorkItems WHERE [System.TeamProject] = @project AND ([System.Title] CONTAINS 'owner''s bug' OR [System.Description] CONTAINS 'owner''s bug') ORDER BY [System.ChangedDate] DESC"
        );
        Ok(response(r, 200, &json!({"workItems": []}), &[]))
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert!(
        c.search_work_items("Project", "owner's bug", 100)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn pull_request_query_builds_repository_filters_and_top() {
    let m = Mock::new(|r, _| {
        assert_eq!(r.method, "GET");
        assert_eq!(
            r.url.path(),
            "/acme/My%20Project/_apis/git/repositories/Repo%20Name/pullrequests"
        );
        let q = query(r);
        assert_eq!(q["$top"], "25");
        assert_eq!(q["$skip"], "0");
        assert_eq!(q["searchCriteria.status"], "completed");
        assert!(!q.contains_key("searchCriteria.creatorId"));
        assert!(!q.contains_key("searchCriteria.reviewerId"));
        assert_eq!(q["searchCriteria.sourceRefName"], "refs/heads/topic");
        assert_eq!(q["searchCriteria.targetRefName"], "refs/heads/main");
        assert_eq!(q["api-version"], "7.1");
        Ok(response(
            r,
            200,
            &json!({"value": [{
                "pullRequestId": 42,
                "createdBy": {"id": "creator-id"},
                "reviewers": [{"id": "reviewer-id"}]
            }]}),
            &[],
        ))
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert_eq!(
        c.query_pull_requests(
            "My Project",
            "Repo Name",
            "completed",
            Some("creator-id"),
            Some("reviewer-id"),
            Some("refs/heads/topic"),
            Some("refs/heads/main"),
            25,
        )
        .unwrap()[0]["pullRequestId"],
        42
    );
}

#[test]
fn pull_request_create_update_and_related_mutations_build_expected_requests() {
    let m = Mock::new(|r, index| match index {
        0 => {
            assert_eq!(r.method, "POST");
            assert_eq!(
                r.url.path(),
                "/acme/Project/_apis/git/repositories/Repo/pullrequests"
            );
            assert_eq!(r.headers["Content-Type"], "application/json");
            let body: Value = serde_json::from_slice(r.body.as_ref().unwrap()).unwrap();
            assert_eq!(body["sourceRefName"], "refs/heads/topic");
            assert!(body.get("reviewers").is_none());
            assert_eq!(body["workItemRefs"][0]["id"], "99");
            Ok(response(r, 200, &json!({"pullRequestId": 42}), &[]))
        }
        1 => {
            assert_eq!(r.method, "PATCH");
            assert_eq!(
                r.url.path(),
                "/acme/Project/_apis/git/repositories/Repo/pullrequests/42"
            );
            let body: Value = serde_json::from_slice(r.body.as_ref().unwrap()).unwrap();
            assert_eq!(body, json!({"isDraft": false, "status": "active"}));
            Ok(response(r, 200, &json!({"pullRequestId": 42}), &[]))
        }
        2 => {
            assert_eq!(r.method, "GET");
            assert_eq!(r.url.host_str(), Some("vssps.dev.azure.com"));
            assert_eq!(r.url.path(), "/acme/_apis/identities");
            let q = query(r);
            assert_eq!(q["searchFilter"], "General");
            assert_eq!(q["filterValue"], "ada@example.test");
            assert_eq!(q["api-version"], "7.1");
            Ok(response(
                r,
                200,
                &json!({"count": 1, "value": [{"id": REVIEWER_ID}]}),
                &[],
            ))
        }
        3 => {
            assert_eq!(r.method, "GET");
            assert_eq!(r.url.host_str(), Some("dev.azure.com"));
            assert_eq!(r.url.path(), "/acme/_apis/git/pullrequests/42");
            Ok(response(
                r,
                200,
                &json!({"pullRequestId": 42, "reviewers": []}),
                &[],
            ))
        }
        4 => {
            assert_eq!(r.method, "PUT");
            assert_eq!(r.url.host_str(), Some("dev.azure.com"));
            assert_eq!(
                r.url.path(),
                format!(
                    "/acme/Project/_apis/git/repositories/Repo/pullrequests/42/reviewers/{REVIEWER_ID}"
                )
            );
            let body: Value = serde_json::from_slice(r.body.as_ref().unwrap()).unwrap();
            assert_eq!(body, json!({"vote": 0}));
            Ok(response(
                r,
                200,
                &json!({"id": REVIEWER_ID, "vote": 0}),
                &[],
            ))
        }
        5 => {
            assert_eq!(r.method, "POST");
            assert!(r.url.path().ends_with("/pullrequests/42/labels"));
            let body: Value = serde_json::from_slice(r.body.as_ref().unwrap()).unwrap();
            assert_eq!(body, json!({"name": "urgent"}));
            Ok(response(r, 200, &json!({"id": "label-id"}), &[]))
        }
        6 => {
            assert_eq!(r.method, "DELETE");
            assert!(r.url.path().ends_with("/pullrequests/42/labels/label-id"));
            assert!(r.body.is_none());
            Ok(response(r, 204, &json!({}), &[]))
        }
        _ => panic!("unexpected request"),
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    c.create_pull_request(
        "Project",
        "Repo",
        &json!({
            "sourceRefName": "refs/heads/topic",
            "targetRefName": "refs/heads/main",
            "title": "Title",
            "workItemRefs": [{"id": "99"}],
        }),
    )
    .unwrap();
    c.update_pull_request(
        "Project",
        "Repo",
        42,
        &json!({"isDraft": false, "status": "active"}),
    )
    .unwrap();
    c.add_pull_request_reviewer("Project", "Repo", 42, "ada@example.test", false)
        .unwrap();
    c.add_pull_request_label("Project", "Repo", 42, "urgent")
        .unwrap();
    c.delete_pull_request_label("Project", "Repo", 42, "label-id")
        .unwrap();
    assert_eq!(c.transport.count(), 7);
}

const REVIEWER_ID: &str = "c272bad6-876b-6b0b-9869-2b60aa5a36f9";

#[test]
fn reviewer_guid_skips_identity_lookup() {
    let m = Mock::new(|r, _| {
        assert_eq!(r.method, "PUT");
        assert!(
            r.url
                .path()
                .ends_with(&format!("/pullrequests/42/reviewers/{REVIEWER_ID}"))
        );
        Ok(response(r, 200, &json!({"id": REVIEWER_ID}), &[]))
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    c.add_pull_request_reviewer(
        "Project",
        "Repo",
        42,
        &REVIEWER_ID.to_ascii_uppercase(),
        true,
    )
    .unwrap();
    assert_eq!(c.transport.count(), 1);
}

#[test]
fn reviewer_lookup_rejects_missing_or_ambiguous_identities() {
    for (status, matches, expected) in [
        (200, json!([]), "No Azure DevOps identity matches 'ada'."),
        (
            200,
            json!([{"id": "a"}, {"id": "b"}]),
            "'ada' matches 2 Azure DevOps identities; pass the identity ID instead.",
        ),
        (
            401,
            json!([]),
            "Could not look up the Azure DevOps identity 'ada': Azure DevOps rejected authentication (HTTP 401). Renew the affected profile with 'ado auth update NAME'. Resolving emails and names needs the PAT's Identity (Read) scope; an identity GUID skips the lookup.",
        ),
    ] {
        let m = Mock::new(move |r, _| {
            assert_eq!(r.url.path(), "/acme/_apis/identities");
            Ok(response(r, status, &json!({"value": matches}), &[]))
        });
        let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
        assert_eq!(
            c.add_pull_request_reviewer("Project", "Repo", 42, "ada", true)
                .unwrap_err()
                .0,
            expected
        );
        assert_eq!(c.transport.count(), 1);
    }
}

#[test]
fn add_pull_request_reviewer_skips_an_existing_reviewer_by_default() {
    let m = Mock::new(|r, index| match index {
        0 => {
            assert_eq!(r.method, "GET");
            assert_eq!(r.url.host_str(), Some("vssps.dev.azure.com"));
            assert_eq!(r.url.path(), "/acme/_apis/identities");
            assert_eq!(query(r)["filterValue"], "ada@example.test");
            Ok(response(
                r,
                200,
                &json!({"value": [{"id": REVIEWER_ID}]}),
                &[],
            ))
        }
        1 => {
            assert_eq!(r.method, "GET");
            assert_eq!(r.url.host_str(), Some("dev.azure.com"));
            assert_eq!(r.url.path(), "/acme/_apis/git/pullrequests/42");
            Ok(response(
                r,
                200,
                &json!({
                    "pullRequestId": 42,
                    "reviewers": [{"id": REVIEWER_ID.to_ascii_uppercase()}],
                }),
                &[],
            ))
        }
        _ => panic!("unexpected request"),
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert_eq!(
        c.add_pull_request_reviewer("Project", "Repo", 42, "ada@example.test", false)
            .unwrap(),
        REVIEWER_ID
    );
    assert_eq!(c.transport.count(), 2);
}

#[test]
fn add_pull_request_reviewer_adds_a_new_reviewer_by_default() {
    let m = Mock::new(|r, index| match index {
        0 => {
            assert_eq!(r.method, "GET");
            assert_eq!(r.url.path(), "/acme/_apis/git/pullrequests/42");
            Ok(response(
                r,
                200,
                &json!({"pullRequestId": 42, "reviewers": []}),
                &[],
            ))
        }
        1 => {
            assert_eq!(r.method, "PUT");
            assert_eq!(
                r.url.path(),
                format!(
                    "/acme/Project/_apis/git/repositories/Repo/pullrequests/42/reviewers/{REVIEWER_ID}"
                )
            );
            let body: Value = serde_json::from_slice(r.body.as_ref().unwrap()).unwrap();
            assert_eq!(body, json!({"vote": 0}));
            Ok(response(r, 200, &json!({"id": REVIEWER_ID}), &[]))
        }
        _ => panic!("unexpected request"),
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert_eq!(
        c.add_pull_request_reviewer(
            "Project",
            "Repo",
            42,
            &REVIEWER_ID.to_ascii_uppercase(),
            false
        )
        .unwrap(),
        REVIEWER_ID
    );
    assert_eq!(c.transport.count(), 2);
}

#[test]
fn add_pull_request_reviewer_forces_an_existing_reviewer_without_reading_the_pull_request() {
    let m = Mock::new(|r, _| {
        assert_eq!(r.method, "PUT");
        assert_eq!(
            r.url.path(),
            format!(
                "/acme/Project/_apis/git/repositories/Repo/pullrequests/42/reviewers/{REVIEWER_ID}"
            )
        );
        let body: Value = serde_json::from_slice(r.body.as_ref().unwrap()).unwrap();
        assert_eq!(body, json!({"vote": 0}));
        Ok(response(r, 200, &json!({"id": REVIEWER_ID}), &[]))
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert_eq!(
        c.add_pull_request_reviewer(
            "Project",
            "Repo",
            42,
            &REVIEWER_ID.to_ascii_uppercase(),
            true
        )
        .unwrap(),
        REVIEWER_ID
    );
    assert_eq!(c.transport.count(), 1);
}

#[test]
fn require_pull_request_reviewer_keeps_existing_vote_and_matches_id_case_insensitively() {
    let m = Mock::new(|r, index| match index {
        0 => {
            assert_eq!(r.method, "GET");
            assert_eq!(r.url.host_str(), Some("vssps.dev.azure.com"));
            assert_eq!(r.url.path(), "/acme/_apis/identities");
            assert_eq!(query(r)["filterValue"], "ada@example.test");
            Ok(response(
                r,
                200,
                &json!({"value": [{"id": REVIEWER_ID}]}),
                &[],
            ))
        }
        1 => {
            assert_eq!(r.method, "GET");
            assert_eq!(r.url.host_str(), Some("dev.azure.com"));
            assert_eq!(r.url.path(), "/acme/_apis/git/pullrequests/42");
            Ok(response(
                r,
                200,
                &json!({
                    "pullRequestId": 42,
                    "reviewers": [{"id": REVIEWER_ID.to_ascii_uppercase(), "vote": 5}],
                }),
                &[],
            ))
        }
        2 => {
            assert_eq!(r.method, "PUT");
            assert_eq!(r.url.host_str(), Some("dev.azure.com"));
            assert_eq!(
                r.url.path(),
                format!(
                    "/acme/Project/_apis/git/repositories/Repo/pullrequests/42/reviewers/{REVIEWER_ID}"
                )
            );
            let body: Value = serde_json::from_slice(r.body.as_ref().unwrap()).unwrap();
            assert_eq!(body, json!({"vote": 5, "isRequired": true}));
            Ok(response(
                r,
                200,
                &json!({"id": REVIEWER_ID, "vote": 5, "isRequired": true}),
                &[],
            ))
        }
        _ => panic!("unexpected request"),
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert_eq!(
        c.require_pull_request_reviewer("Project", "Repo", 42, "ada@example.test")
            .unwrap(),
        (REVIEWER_ID.to_string(), 5)
    );
    assert_eq!(c.transport.count(), 3);
}

#[test]
fn require_pull_request_reviewer_defaults_vote_to_zero_for_new_reviewer_guid() {
    let m = Mock::new(|r, index| match index {
        0 => {
            assert_eq!(r.method, "GET");
            assert_eq!(r.url.path(), "/acme/_apis/git/pullrequests/42");
            Ok(response(
                r,
                200,
                &json!({"pullRequestId": 42, "reviewers": []}),
                &[],
            ))
        }
        1 => {
            assert_eq!(r.method, "PUT");
            assert_eq!(
                r.url.path(),
                format!(
                    "/acme/Project/_apis/git/repositories/Repo/pullrequests/42/reviewers/{REVIEWER_ID}"
                )
            );
            let body: Value = serde_json::from_slice(r.body.as_ref().unwrap()).unwrap();
            assert_eq!(body, json!({"vote": 0, "isRequired": true}));
            Ok(response(
                r,
                200,
                &json!({"id": REVIEWER_ID, "vote": 0, "isRequired": true}),
                &[],
            ))
        }
        _ => panic!("unexpected request"),
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert_eq!(
        c.require_pull_request_reviewer("Project", "Repo", 42, &REVIEWER_ID.to_ascii_uppercase())
            .unwrap(),
        (REVIEWER_ID.to_string(), 0)
    );
    assert_eq!(c.transport.count(), 2);
}

#[test]
fn require_pull_request_reviewer_rejects_empty_reviewer_without_sending() {
    let m = Mock::new(|r, _| panic!("unexpected request to {}", r.url));
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert!(
        c.require_pull_request_reviewer("Project", "Repo", 42, "  ")
            .is_err()
    );
    assert_eq!(c.transport.count(), 0);
}

#[test]
fn update_pull_request_sends_completion_and_retarget_bodies() {
    let m = Mock::new(|r, index| {
        assert_eq!(r.method, "PATCH");
        assert_eq!(
            r.url.path(),
            "/acme/Project/_apis/git/repositories/Repo/pullrequests/42"
        );
        assert_eq!(r.url.query(), Some("api-version=7.1"));
        let body: Value = serde_json::from_slice(r.body.as_ref().unwrap()).unwrap();
        match index {
            0 => assert_eq!(
                body,
                json!({"status": "completed", "lastMergeSourceCommit": {"commitId": "abc"}, "completionOptions": {"mergeStrategy": "noFastForward", "deleteSourceBranch": false}})
            ),
            1 => assert_eq!(body, json!({"targetRefName": "refs/heads/main"})),
            2 => assert_eq!(body, json!({"mergeStatus": "queued"})),
            _ => panic!("unexpected request"),
        }
        Ok(response(r, 200, &json!({"pullRequestId": 42}), &[]))
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    for body in [
        json!({"status": "completed", "lastMergeSourceCommit": {"commitId": "abc"}, "completionOptions": {"mergeStrategy": "noFastForward", "deleteSourceBranch": false}}),
        json!({"targetRefName": "refs/heads/main"}),
        json!({"mergeStatus": "queued"}),
    ] {
        c.update_pull_request("Project", "Repo", 42, &body).unwrap();
    }
    assert_eq!(c.transport.count(), 3);
}
#[test]
fn pull_request_work_items_and_relation_link_build_expected_requests() {
    let artifact = "vstfs:///Git/PullRequestId/proj-guid%2Frepo-guid%2F42";
    let m = Mock::new(move |r, index| match index {
        0 => {
            assert_eq!(r.method, "GET");
            assert_eq!(
                r.url.path(),
                "/acme/Project/_apis/git/repositories/Repo/pullrequests/42/workitems"
            );
            assert_eq!(r.url.query(), Some("api-version=7.1"));
            assert!(r.body.is_none());
            Ok(response(
                r,
                200,
                &json!({"count": 2, "value": [
                    {"id": "12", "url": "https://dev.azure.com/acme/_apis/wit/workItems/12"},
                    {"id": "13", "url": "https://dev.azure.com/acme/_apis/wit/workItems/13"}
                ]}),
                &[],
            ))
        }
        1 => {
            assert_eq!(r.method, "GET");
            assert_eq!(r.url.path(), "/acme/Project/_apis/wit/workitems/12");
            let q = query(r);
            assert_eq!(q["$expand"], "relations");
            assert_eq!(q["api-version"], "7.1");
            Ok(response(
                r,
                200,
                &json!({"id": 12, "relations": [{"rel": "ArtifactLink", "url": artifact}]}),
                &[],
            ))
        }
        2 => {
            assert_eq!(r.method, "PATCH");
            assert_eq!(r.url.path(), "/acme/Project/_apis/wit/workitems/13");
            assert_eq!(query(r)["api-version"], "7.1");
            assert_eq!(r.headers["Content-Type"], "application/json-patch+json");
            let body: Value = serde_json::from_slice(r.body.as_ref().unwrap()).unwrap();
            assert_eq!(
                body,
                json!([{
                    "op": "add",
                    "path": "/relations/-",
                    "value": {
                        "rel": "ArtifactLink",
                        "url": artifact,
                        "attributes": {"name": "Pull Request"}
                    }
                }])
            );
            Ok(response(r, 200, &json!({"id": 13, "relations": []}), &[]))
        }
        _ => panic!("unexpected request"),
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert_eq!(
        c.pull_request_work_items("Project", "Repo", 42).unwrap(),
        vec![12, 13]
    );
    let item = c.work_item_with_relations("Project", 12).unwrap();
    assert_eq!(item["relations"][0]["url"], artifact);
    c.update_work_item(
        "Project",
        13,
        &json!([{
            "op": "add",
            "path": "/relations/-",
            "value": {"rel": "ArtifactLink", "url": artifact, "attributes": {"name": "Pull Request"}}
        }]),
    )
    .unwrap();
    assert_eq!(c.transport.count(), 3);
}
#[test]
fn pull_request_work_items_rejects_malformed_ids() {
    for value in [
        json!({"value": [{"url": "x"}]}),
        json!({"value": [{"id": "zero"}]}),
    ] {
        let m = Mock::new(move |r, _| Ok(response(r, 200, &value, &[])));
        let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
        assert!(c.pull_request_work_items("Project", "Repo", 42).is_err());
    }
}
#[test]
fn set_pull_request_vote_sends_vote_and_optional_is_required() {
    let m = Mock::new(|r, index| {
        assert_eq!(r.method, "PUT");
        assert_eq!(
            r.url.path(),
            "/acme/Project/_apis/git/repositories/Repo/pullrequests/42/reviewers/ollie"
        );
        let body: Value = serde_json::from_slice(r.body.as_ref().unwrap()).unwrap();
        match index {
            0 => assert_eq!(body, json!({"vote": 10, "isRequired": true})),
            1 => assert_eq!(body, json!({"vote": -10})),
            _ => panic!("unexpected request"),
        }
        Ok(response(
            r,
            200,
            &json!({"id": "ollie", "vote": body["vote"]}),
            &[],
        ))
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert_eq!(
        c.set_pull_request_vote("Project", "Repo", 42, "ollie", 10, Some(true))
            .unwrap()["vote"],
        10
    );
    assert_eq!(
        c.set_pull_request_vote("Project", "Repo", 42, "ollie", -10, None)
            .unwrap()["vote"],
        -10
    );
    assert_eq!(c.transport.count(), 2);
}

#[test]
fn set_pull_request_vote_rejects_empty_reviewer_without_sending() {
    let m = Mock::new(|r, _| panic!("unexpected request to {}", r.url));
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert!(
        c.set_pull_request_vote("Project", "Repo", 42, "  ", 10, None)
            .is_err()
    );
    assert_eq!(c.transport.count(), 0);
}

#[test]
fn update_thread_status_patches_only_status() {
    let m = Mock::new(|r, _| {
        assert_eq!(r.method, "PATCH");
        assert_eq!(
            r.url.path(),
            "/acme/Project/_apis/git/repositories/Repo/pullRequests/4/threads/7"
        );
        let body: Value = serde_json::from_slice(r.body.as_ref().unwrap()).unwrap();
        assert_eq!(body, json!({"status": "wontFix"}));
        Ok(response(
            r,
            200,
            &json!({"id": 7, "status": "wontFix"}),
            &[],
        ))
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert!(
        c.update_thread_status("Project", "Repo", 4, 0, "wontFix")
            .is_err()
    );
    assert_eq!(c.transport.count(), 0);
    assert_eq!(
        c.update_thread_status("Project", "Repo", 4, 7, "wontFix")
            .unwrap()["status"],
        "wontFix"
    );
    assert_eq!(c.transport.count(), 1);
}

#[test]
fn repository_and_branch_requests_parse_expected_values() {
    let m = Mock::new(|r, index| match index {
        0 => {
            assert_eq!(r.url.path(), "/acme/Project/_apis/git/repositories/Repo");
            Ok(response(
                r,
                200,
                &json!({"defaultBranch": "refs/heads/main"}),
                &[],
            ))
        }
        1 => {
            assert!(r.url.path().ends_with("/repositories/Repo/refs"));
            assert_eq!(query(r)["filter"], "heads/topic");
            Ok(response(
                r,
                200,
                &json!({"value": [{"name": "refs/heads/topic", "objectId": "a".repeat(40)}]}),
                &[],
            ))
        }
        _ => panic!("unexpected request"),
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert_eq!(
        c.repository("Project", "Repo").unwrap()["defaultBranch"],
        "refs/heads/main"
    );
    assert_eq!(
        c.branch_tip("Project", "Repo", "refs/heads/topic")
            .unwrap()
            .unwrap(),
        "a".repeat(40)
    );
}
#[test]
fn policy_evaluations_builds_artifact_id_and_uses_preview_version() {
    let project = "11111111-1111-1111-1111-111111111111";
    let m = Mock::new(move |r, _| {
        assert_eq!(
            r.url.path(),
            format!("/acme/{project}/_apis/policy/evaluations")
        );
        let q = query(r);
        assert_eq!(
            q["artifactId"],
            format!("vstfs:///CodeReview/CodeReviewId/{project}/42")
        );
        assert_eq!(q["includeNotApplicable"], "true");
        assert_eq!(q["api-version"], "7.1-preview.1");
        Ok(response(
            r,
            200,
            &json!({"value": [{"evaluationId": "a", "status": "approved"}]}),
            &[],
        ))
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    let evaluations = c.policy_evaluations(project, 42).unwrap();
    assert_eq!(evaluations.len(), 1);
    assert_eq!(evaluations[0]["status"], "approved");
    assert_eq!(c.transport.count(), 1)
}
#[test]
fn policy_evaluations_rejects_bad_input_without_sending() {
    let m = Mock::new(|_, _| panic!("request"));
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert!(c.policy_evaluations("", 42).is_err());
    assert!(c.policy_evaluations("Project", 0).is_err());
    assert!(c.policy_evaluations("Project", -1).is_err());
    assert_eq!(c.transport.count(), 0)
}

fn raw(request: &HttpRequest, status: u16, body: &[u8], headers: &[(&str, &str)]) -> HttpResponse {
    HttpResponse {
        status,
        url: request.url.clone(),
        headers: headers
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect(),
        body: body.to_vec(),
    }
}
#[test]
fn pull_request_attachments_list_uses_preview_version() {
    let m = Mock::new(|r, _| {
        assert_eq!(r.method, "GET");
        assert_eq!(
            r.url.path(),
            "/acme/My%20Project/_apis/git/repositories/repo-id/pullRequests/7/attachments"
        );
        assert_eq!(query(r)["api-version"], "7.1-preview.1");
        Ok(response(
            r,
            200,
            &json!({"count":2,"value":[{"id":1,"displayName":"a.png"},{"id":2,"displayName":"b.png"}]}),
            &[],
        ))
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    let list = c
        .pull_request_attachments("My Project", "repo-id", 7)
        .unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[1]["displayName"], "b.png");
    assert_eq!(c.transport.count(), 1)
}
#[test]
fn pull_request_attachment_downloads_raw_bytes_at_escaped_name() {
    let png = [0x89, b'P', b'N', b'G', 0, 0xff];
    let m = Mock::new(move |r, _| {
        assert_eq!(r.method, "GET");
        assert_eq!(
            r.url.path(),
            "/acme/Project/_apis/git/repositories/Repo/pullRequests/7/attachments/shot%20one%23.png"
        );
        assert_eq!(query(r)["api-version"], "7.1-preview.1");
        assert_eq!(r.headers["Accept"], "application/octet-stream");
        assert!(!r.headers.contains_key("Range"));
        Ok(raw(r, 200, &png, &[]))
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert_eq!(
        c.pull_request_attachment("Project", "Repo", 7, "shot one#.png")
            .unwrap(),
        png
    );
}
#[test]
fn pull_request_attachment_size_reads_content_range_or_falls_back_to_body() {
    let m = Mock::new(|r, i| {
        assert_eq!(r.headers["Range"], "bytes=0-0");
        if i == 0 {
            Ok(raw(r, 206, b"x", &[("content-range", "bytes 0-0/123456")]))
        } else {
            Ok(raw(r, 200, b"whole file", &[]))
        }
    });
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert_eq!(
        c.pull_request_attachment_size("P", "R", 7, "a.png")
            .unwrap(),
        123456
    );
    assert_eq!(
        c.pull_request_attachment_size("P", "R", 7, "a.png")
            .unwrap(),
        10
    );
}
#[test]
fn pull_request_attachment_size_rejects_206_without_a_total() {
    let m = Mock::new(|r, _| Ok(raw(r, 206, b"x", &[("content-range", "bytes 0-0/*")])));
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    assert!(
        c.pull_request_attachment_size("P", "R", 7, "a.png")
            .is_err()
    );
}
#[test]
fn pull_request_attachment_rejects_unsafe_names_without_sending() {
    let m = Mock::new(|_, _| panic!("no request expected"));
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), "token", m);
    for name in ["", ".", "..", "../x.png", "a/b.png", "a\\b.png", "a\nb.png"] {
        assert!(
            c.pull_request_attachment("P", "R", 7, name).is_err(),
            "{name:?}"
        );
        assert!(
            c.pull_request_attachment_size("P", "R", 7, name).is_err(),
            "{name:?}"
        );
    }
    assert!(c.pull_request_attachment("P", "R", 0, "a.png").is_err());
    assert_eq!(c.transport.count(), 0)
}
#[test]
fn pull_request_attachment_error_hides_body_and_token() {
    let secret = "attachment-secret-token";
    let m = Mock::new(move |r, _| Ok(raw(r, 404, format!("private {secret}").as_bytes(), &[])));
    let c = AdoClient::with_transport(Organization::parse("acme").unwrap(), secret, m);
    let e = c
        .pull_request_attachment("P", "R", 7, "missing.png")
        .unwrap_err()
        .to_string();
    assert!(e.contains("404") && e.contains("missing.png"));
    assert!(!e.contains(secret) && !e.contains("private"));
}
