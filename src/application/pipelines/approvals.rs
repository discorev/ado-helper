//! Pipeline approvals (Approvals and Checks on YAML environments and other protected resources).
//!
//! The approvals API names the run an approval belongs to but not the stage, the resource it
//! guards or its timeout. Those come from the run's timeline (approval record → checkpoint →
//! stage), the checkpoint's check suite (approval check run → check configuration and resource)
//! and the check configuration (`timeout`, in minutes).

use super::{
    Application, Organization, PipelineTarget, build_url, integer, resolve_definition, write_json,
};
use ado_core::{
    Error, Result,
    ado_client::{AdoClient, HttpTransport},
};
use serde_json::{Value, json};
use std::collections::HashMap;

impl Application {
    pub(in crate::application) fn pipeline_approvals(
        &self,
        pipeline: Option<&str>,
        run: Option<PipelineTarget>,
        profile: Option<&str>,
        project: Option<&str>,
    ) -> Result<()> {
        let scope = match &run {
            Some(run) => self.pipeline_scope(run, profile, project)?,
            None => self.work_item_scope(profile, project)?,
        };
        let client = self.pipeline_client(&scope)?;
        let definition = pipeline
            .map(|pipeline| resolve_definition(&client, &scope.project, pipeline))
            .transpose()?;
        write_json(&Value::Array(list(
            &client,
            &scope.organization,
            &scope.project,
            definition,
            run.map(|run| run.id()),
        )?))
    }

    pub(in crate::application) fn pipeline_approval(
        &self,
        id: &str,
        approve: bool,
        comment: &str,
        profile: Option<&str>,
        project: Option<&str>,
    ) -> Result<()> {
        let scope = self.work_item_scope(profile, project)?;
        let client = self.pipeline_client(&scope)?;
        let (output, result) = decide(
            &client,
            &scope.organization,
            &scope.project,
            id,
            approve,
            comment,
        )?;
        write_json(&output)?;
        result
    }
}

/// Pending approvals, newest first, optionally narrowed to a pipeline definition or run.
fn list<T: HttpTransport>(
    client: &AdoClient<T>,
    organization: &Organization,
    project: &str,
    definition: Option<i64>,
    run: Option<i64>,
) -> Result<Vec<Value>> {
    let mut approvals = client
        .approvals(project, &[], Some("pending"))?
        .into_iter()
        .filter(|approval| {
            definition.is_none_or(|id| pipeline_id(approval) == Some(id))
                && run.is_none_or(|id| run_id(approval) == Some(id))
        })
        .collect::<Vec<_>>();
    approvals.sort_by(|a, b| b["createdOn"].as_str().cmp(&a["createdOn"].as_str()));
    let mut context = Context::new(client, organization, project);
    approvals
        .iter()
        .map(|approval| context.output(approval))
        .collect()
}

/// Approves or rejects a pending approval the caller may act on. Returns the updated approval's
/// output, plus an error to report after printing it if Azure DevOps did not record the decision.
fn decide<T: HttpTransport>(
    client: &AdoClient<T>,
    organization: &Organization,
    project: &str,
    id: &str,
    approve: bool,
    comment: &str,
) -> Result<(Value, Result<()>)> {
    let current = client.approvals(project, &[id], None)?;
    let [current] = current.as_slice() else {
        return Err(Error(format!(
            "Approval {id} was not found in project '{project}'."
        )));
    };
    let status = current["status"].as_str().unwrap_or_default();
    if !status.eq_ignore_ascii_case("pending") {
        return Err(Error(format!(
            "Approval {id} is {status}, not pending; nothing was changed."
        )));
    }
    if !can_approve(current) {
        return Err(Error(format!(
            "The authenticated user is not allowed to approve or reject approval {id} (permissions: {}); nothing was changed.",
            current["permissions"].as_str().unwrap_or("none")
        )));
    }
    let requested = if approve { "approved" } else { "rejected" };
    let updated = client.update_approval(project, id, requested, comment)?;
    let output = Context::new(client, organization, project).output(&updated)?;
    let status = updated["status"].as_str().unwrap_or_default();
    // With several required approvers, one approval leaves the overall status pending.
    let result = if status == requested || (approve && status == "pending") {
        Ok(())
    } else {
        Err(Error(format!(
            "Azure DevOps reports approval {id} as {status} after the {requested} request; check it with 'ado pipeline approvals'."
        )))
    };
    Ok((output, result))
}

/// Lookups shared across approvals, cached because stacked runs share check configurations.
struct Context<'a, T: HttpTransport> {
    client: &'a AdoClient<T>,
    organization: &'a Organization,
    project: &'a str,
    timelines: HashMap<i64, Vec<Value>>,
    suites: HashMap<String, Value>,
    configurations: HashMap<i64, Value>,
}

impl<'a, T: HttpTransport> Context<'a, T> {
    fn new(client: &'a AdoClient<T>, organization: &'a Organization, project: &'a str) -> Self {
        Self {
            client,
            organization,
            project,
            timelines: HashMap::new(),
            suites: HashMap::new(),
            configurations: HashMap::new(),
        }
    }

    fn output(&mut self, approval: &Value) -> Result<Value> {
        let id = approval["id"].as_str().unwrap_or_default();
        let run = run_id(approval);
        let (stage, checkpoint) = match run {
            Some(run) => self.stage_and_checkpoint(run, id)?,
            None => (None, None),
        };
        let check = match &checkpoint {
            Some(checkpoint) => self.check_run(checkpoint, id)?,
            None => None,
        };
        let timeout = match check
            .as_ref()
            .and_then(|check| check.pointer("/checkConfigurationRef/id"))
            .and_then(integer)
        {
            Some(configuration) => self.timeout(configuration)?,
            None => None,
        };
        let created = approval["createdOn"].as_str();
        Ok(json!({
            "id": id,
            "status": approval["status"],
            "canApprove": can_approve(approval),
            "createdOn": created,
            "timeoutMinutes": timeout,
            "expiresOn": created.zip(timeout).and_then(|(created, minutes)| add_minutes(created, minutes)),
            "pipeline": {"id": pipeline_id(approval), "name": approval.pointer("/pipeline/name")},
            "run": {
                "id": run,
                "buildNumber": approval.pointer("/pipeline/owner/name"),
                "url": run.map(|run| build_url(self.organization, self.project, run)).transpose()?,
            },
            "stage": stage,
            "resource": check.as_ref().and_then(|check| check.pointer("/checkConfigurationRef/resource")),
            "instructions": approval.get("instructions"),
            "minRequiredApprovers": approval.get("minRequiredApprovers"),
            "approvers": approval["steps"].as_array().map(|steps| steps.iter().map(|step| json!({
                "displayName": step.pointer("/assignedApprover/displayName"),
                "uniqueName": step.pointer("/assignedApprover/uniqueName"),
                "status": step.get("status"),
                "actualApprover": step.pointer("/actualApprover/displayName"),
                "comment": step.get("comment"),
            })).collect::<Vec<_>>()).unwrap_or_default(),
        }))
    }

    /// Finds the approval's timeline record; its parent is the checkpoint (= check suite ID),
    /// whose parent is the stage.
    fn stage_and_checkpoint(
        &mut self,
        run: i64,
        approval: &str,
    ) -> Result<(Option<Value>, Option<String>)> {
        if !self.timelines.contains_key(&run) {
            let records = self.client.build_timeline(self.project, run)?;
            self.timelines.insert(run, records);
        }
        let records = &self.timelines[&run];
        let find = |id: &str| {
            records.iter().find(|record| {
                record["id"]
                    .as_str()
                    .is_some_and(|value| value.eq_ignore_ascii_case(id))
            })
        };
        let checkpoint = find(approval).and_then(|record| record["parentId"].as_str());
        let stage = checkpoint
            .and_then(find)
            .and_then(|record| record["parentId"].as_str())
            .and_then(find)
            .map(|stage| stage["name"].clone());
        Ok((stage, checkpoint.map(str::to_owned)))
    }

    fn check_run(&mut self, checkpoint: &str, approval: &str) -> Result<Option<Value>> {
        if !self.suites.contains_key(checkpoint) {
            let suite = self.client.check_suite(self.project, checkpoint)?;
            self.suites.insert(checkpoint.to_owned(), suite);
        }
        Ok(self.suites[checkpoint]["checkRuns"]
            .as_array()
            .and_then(|runs| {
                runs.iter().find(|run| {
                    run["id"]
                        .as_str()
                        .is_some_and(|id| id.eq_ignore_ascii_case(approval))
                })
            })
            .cloned())
    }

    fn timeout(&mut self, configuration: i64) -> Result<Option<i64>> {
        if !self.configurations.contains_key(&configuration) {
            let value = self
                .client
                .check_configuration(self.project, configuration)?;
            self.configurations.insert(configuration, value);
        }
        Ok(self.configurations[&configuration]
            .get("timeout")
            .and_then(integer)
            .filter(|minutes| *minutes > 0))
    }
}

fn pipeline_id(approval: &Value) -> Option<i64> {
    let id = approval.pointer("/pipeline/id")?;
    integer(id).or_else(|| id.as_str()?.parse().ok())
}

fn run_id(approval: &Value) -> Option<i64> {
    approval.pointer("/pipeline/owner/id").and_then(integer)
}

/// `permissions` is a flags enum serialised as e.g. "view, update".
fn can_approve(approval: &Value) -> bool {
    approval["permissions"].as_str().is_some_and(|permissions| {
        permissions
            .split(',')
            .any(|permission| permission.trim().eq_ignore_ascii_case("update"))
    })
}

/// Adds minutes to an ISO 8601 UTC timestamp ("YYYY-MM-DDTHH:MM:SS[.fff]Z"), returning whole
/// seconds. Returns None for any other format rather than guessing.
fn add_minutes(timestamp: &str, minutes: i64) -> Option<String> {
    let (date, time) = timestamp.strip_suffix('Z')?.split_once('T')?;
    let time = time.split_once('.').map_or(time, |(whole, _)| whole);
    let mut date = date.split('-').map(str::parse::<i64>);
    let (year, month, day) = (date.next()?.ok()?, date.next()?.ok()?, date.next()?.ok()?);
    let mut time = time.split(':').map(str::parse::<i64>);
    let (hour, minute, second) = (time.next()?.ok()?, time.next()?.ok()?, time.next()?.ok()?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 {
        return None;
    }
    let seconds = days_from_civil(year, month, day) * 86_400
        + hour * 3_600
        + minute * 60
        + second
        + minutes.checked_mul(60)?;
    let (year, month, day) = civil_from_days(seconds.div_euclid(86_400));
    let seconds = seconds.rem_euclid(86_400);
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        seconds / 3_600,
        seconds % 3_600 / 60,
        seconds % 60
    ))
}

// Howard Hinnant's proleptic Gregorian day-count algorithms.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    (year_of_era + era * 400 + i64::from(month <= 2), month, day)
}

#[cfg(test)]
mod tests {
    use super::{add_minutes, can_approve, decide, list};
    use ado_core::{
        Result,
        ado_client::{AdoClient, HttpRequest, HttpResponse, HttpTransport},
        organization::Organization,
    };
    use serde_json::{Value, json};
    use std::sync::Mutex;

    const A1: &str = "11111111-1111-1111-1111-111111111111";
    const A2: &str = "22222222-2222-2222-2222-222222222222";
    const CHECKPOINT1: &str = "c1c1c1c1-0000-0000-0000-000000000001";
    const CHECKPOINT2: &str = "c2c2c2c2-0000-0000-0000-000000000002";

    /// Replays canned responses in order and records every request it sees.
    struct Script {
        responses: Mutex<Vec<(u16, Value)>>,
        requests: Mutex<Vec<HttpRequest>>,
    }

    impl HttpTransport for Script {
        fn send(&self, request: &HttpRequest) -> Result<HttpResponse> {
            self.requests.lock().unwrap().push(request.clone());
            let mut responses = self.responses.lock().unwrap();
            assert!(!responses.is_empty(), "unexpected request {}", request.url);
            let (status, body) = responses.remove(0);
            Ok(HttpResponse {
                status,
                url: request.url.clone(),
                headers: Default::default(),
                body: serde_json::to_vec(&body).unwrap(),
            })
        }
    }

    fn scripted(responses: Vec<(u16, Value)>) -> AdoClient<Script> {
        AdoClient::with_transport(
            Organization::parse("acme").unwrap(),
            "token",
            Script {
                responses: Mutex::new(responses),
                requests: Mutex::new(Vec::new()),
            },
        )
    }

    /// (method, path, query without api-version) for each request sent.
    fn requests(client: &AdoClient<Script>) -> Vec<(String, String, String)> {
        client
            .transport
            .requests
            .lock()
            .unwrap()
            .iter()
            .map(|request| {
                let query = request
                    .url
                    .query_pairs()
                    .filter(|(key, _)| key != "api-version")
                    .map(|(key, value)| format!("{key}={value}"))
                    .collect::<Vec<_>>()
                    .join("&");
                (request.method.clone(), request.url.path().to_owned(), query)
            })
            .collect()
    }

    fn approval(id: &str, run: i64, pipeline: &str, created: &str, status: &str) -> Value {
        json!({
            "id": id, "status": status, "createdOn": created, "permissions": "view, update",
            "minRequiredApprovers": 1,
            "pipeline": {"id": pipeline, "name": "example-cd", "owner": {"id": run, "name": format!("2026.{run}")}},
            "steps": [{"assignedApprover": {"displayName": "Ada Example", "uniqueName": "ada@example.com"}, "status": status}],
        })
    }

    fn timeline(approval: &str, checkpoint: &str) -> Value {
        json!({"records": [
            {"id": "stage", "type": "Stage", "name": "Deploy"},
            {"id": checkpoint, "parentId": "stage", "type": "Checkpoint", "name": "Checkpoint"},
            {"id": approval, "parentId": checkpoint, "type": "Checkpoint.Approval", "name": "Checkpoint.Approval"},
        ]})
    }

    fn suite(approval: &str) -> Value {
        json!({"checkRuns": [
            {"id": "33333333-3333-3333-3333-333333333333", "checkConfigurationRef": {"id": 9, "resource": {"type": "environment", "id": "7", "name": "example-dev"}}},
            {"id": approval, "checkConfigurationRef": {"id": 8, "resource": {"type": "environment", "id": "7", "name": "example-dev"}}},
        ]})
    }

    #[test]
    fn list_filters_sorts_newest_first_and_adds_stage_resource_and_expiry() {
        let client = scripted(vec![
            (
                200,
                json!({"value": [
                    approval(A1, 101, "4", "2026-12-09T15:00:00Z", "pending"),
                    approval(A2, 102, "4", "2026-12-09T16:00:00.5Z", "pending"),
                    approval("44444444-4444-4444-4444-444444444444", 103, "5", "2026-12-09T17:00:00Z", "pending"),
                ]}),
            ),
            (200, timeline(A2, CHECKPOINT2)),
            (200, suite(A2)),
            (200, json!({"id": 8, "timeout": 240})),
            (200, timeline(A1, CHECKPOINT1)),
            (200, suite(A1)),
        ]);
        let output = list(
            &client,
            &Organization::parse("acme").unwrap(),
            "Example Project",
            Some(4),
            None,
        )
        .unwrap();
        assert_eq!(
            output[0],
            json!({
                "id": A2, "status": "pending", "canApprove": true,
                "createdOn": "2026-12-09T16:00:00.5Z", "timeoutMinutes": 240,
                "expiresOn": "2026-12-09T20:00:00Z",
                "pipeline": {"id": 4, "name": "example-cd"},
                "run": {"id": 102, "buildNumber": "2026.102", "url": "https://dev.azure.com/acme/Example%20Project/_build/results?buildId=102"},
                "stage": "Deploy",
                "resource": {"type": "environment", "id": "7", "name": "example-dev"},
                "instructions": null, "minRequiredApprovers": 1,
                "approvers": [{"displayName": "Ada Example", "uniqueName": "ada@example.com", "status": "pending", "actualApprover": null, "comment": null}],
            })
        );
        assert_eq!(output[1]["id"], A1);
        assert_eq!(output[1]["expiresOn"], "2026-12-09T19:00:00Z");
        assert_eq!(output.len(), 2);
        let requests = requests(&client);
        assert_eq!(
            requests[0],
            (
                "GET".into(),
                "/acme/Example%20Project/_apis/pipelines/approvals".into(),
                "$expand=steps,permissions&state=pending".into()
            )
        );
        assert_eq!(
            requests[1].1,
            "/acme/Example%20Project/_apis/build/builds/102/timeline"
        );
        assert_eq!(
            requests[2].1,
            format!("/acme/Example%20Project/_apis/pipelines/checks/runs/{CHECKPOINT2}")
        );
        assert_eq!(requests[2].2, "$expand=resources");
        assert_eq!(
            requests[3].1,
            "/acme/Example%20Project/_apis/pipelines/checks/configurations/8"
        );
        // The second run reuses the cached check configuration.
        assert_eq!(requests.len(), 6);
    }

    #[test]
    fn list_narrows_to_a_run_and_tolerates_missing_context() {
        let client = scripted(vec![
            (
                200,
                json!({"value": [
                    approval(A1, 101, "4", "2026-12-09T15:00:00Z", "pending"),
                    approval(A2, 102, "4", "2026-12-09T16:00:00Z", "pending"),
                ]}),
            ),
            (200, json!({"records": []})),
        ]);
        let output = list(
            &client,
            &Organization::parse("acme").unwrap(),
            "Project",
            None,
            Some(101),
        )
        .unwrap();
        assert_eq!(output.len(), 1);
        assert_eq!(output[0]["id"], A1);
        for field in ["stage", "resource", "timeoutMinutes", "expiresOn"] {
            assert!(output[0][field].is_null(), "{field}");
        }
    }

    #[test]
    fn decide_reads_then_patches_one_approval_with_comment() {
        let mut approved = approval(A1, 101, "4", "2026-12-09T15:00:00Z", "approved");
        approved["steps"][0]["comment"] = json!("Ship it");
        approved["steps"][0]["actualApprover"] = json!({"displayName": "Ada Example"});
        let client = scripted(vec![
            (
                200,
                json!({"value": [approval(A1, 101, "4", "2026-12-09T15:00:00Z", "pending")]}),
            ),
            (200, json!({"count": 1, "value": [approved]})),
            (200, timeline(A1, CHECKPOINT1)),
            (200, suite(A1)),
            (200, json!({"id": 8, "timeout": 60})),
        ]);
        let (output, result) = decide(
            &client,
            &Organization::parse("acme").unwrap(),
            "Project",
            A1,
            true,
            "Ship it",
        )
        .unwrap();
        result.unwrap();
        assert_eq!(output["status"], "approved");
        assert_eq!(output["approvers"][0]["comment"], "Ship it");
        assert_eq!(output["approvers"][0]["actualApprover"], "Ada Example");
        let sent = client.transport.requests.lock().unwrap();
        assert_eq!(
            sent[0]
                .url
                .query_pairs()
                .find(|(key, _)| key == "approvalIds")
                .unwrap()
                .1,
            A1
        );
        assert_eq!(sent[1].method, "PATCH");
        assert_eq!(
            sent[1].url.path(),
            "/acme/Project/_apis/pipelines/approvals"
        );
        assert_eq!(sent[1].headers["Content-Type"], "application/json");
        let body: Value = serde_json::from_slice(sent[1].body.as_ref().unwrap()).unwrap();
        assert_eq!(
            body,
            json!([{"approvalId": A1, "status": "approved", "comment": "Ship it"}])
        );
    }

    #[test]
    fn decide_refuses_without_patching_when_not_pending_not_permitted_or_missing() {
        let organization = Organization::parse("acme").unwrap();
        let mut view_only = approval(A1, 101, "4", "2026-12-09T15:00:00Z", "pending");
        view_only["permissions"] = json!("view");
        for (current, message) in [
            (
                json!({"value": [approval(A1, 101, "4", "2026-12-09T15:00:00Z", "approved")]}),
                "is approved, not pending",
            ),
            (json!({"value": [view_only]}), "not allowed"),
            (json!({"value": []}), "was not found"),
        ] {
            let client = scripted(vec![(200, current)]);
            let error =
                decide(&client, &organization, "Project", A1, false, "Superseded").unwrap_err();
            assert!(error.0.contains(message), "{}", error.0);
            assert_eq!(client.transport.requests.lock().unwrap().len(), 1);
        }
    }

    #[test]
    fn decide_reports_a_decision_azure_devops_did_not_record() {
        let client = scripted(vec![
            (
                200,
                json!({"value": [approval(A1, 101, "4", "2026-12-09T15:00:00Z", "pending")]}),
            ),
            (
                200,
                json!({"value": [approval(A1, 101, "4", "2026-12-09T15:00:00Z", "pending")]}),
            ),
            (200, json!({"records": []})),
        ]);
        let (output, result) = decide(
            &client,
            &Organization::parse("acme").unwrap(),
            "Project",
            A1,
            false,
            "Superseded by a newer run",
        )
        .unwrap();
        assert_eq!(output["status"], "pending");
        assert!(
            result
                .unwrap_err()
                .0
                .contains("as pending after the rejected request")
        );
    }

    #[test]
    fn add_minutes_handles_fractions_and_day_month_and_leap_rollover() {
        assert_eq!(
            add_minutes("2026-12-09T15:04:58.987Z", 240).as_deref(),
            Some("2026-12-09T19:04:58Z")
        );
        assert_eq!(
            add_minutes("2026-12-31T23:30:00Z", 60).as_deref(),
            Some("2027-01-01T00:30:00Z")
        );
        assert_eq!(
            add_minutes("2028-02-28T12:00:00Z", 1_440).as_deref(),
            Some("2028-02-29T12:00:00Z")
        );
        assert_eq!(
            add_minutes("2026-02-28T12:00:00Z", 43_200).as_deref(),
            Some("2026-03-30T12:00:00Z")
        );
        assert_eq!(add_minutes("2026-12-09 15:04:58", 1), None);
        assert_eq!(add_minutes("2026-13-09T15:04:58Z", 1), None);
    }

    #[test]
    fn can_approve_requires_update_permission() {
        assert!(can_approve(&json!({"permissions": "update"})));
        assert!(can_approve(&json!({"permissions": "view, Update"})));
        assert!(!can_approve(&json!({"permissions": "view"})));
        assert!(!can_approve(&json!({})));
    }
}
