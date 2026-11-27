use super::{AdoClient, HttpRequest, HttpTransport, integer, invalid_response, pagination};
use crate::{Error, Result, git::validate_ref};
use serde_json::{Value, json};
use std::collections::HashSet;

impl<T: HttpTransport> AdoClient<T> {
    pub fn repository(&self, project: &str, repository: &str) -> Result<Value> {
        self.validate_resource(project, repository, 1)?;
        self.get_object(
            &[project, "_apis", "git", "repositories", repository],
            &[],
            true,
        )
    }

    pub fn branch_tip(
        &self,
        project: &str,
        repository: &str,
        reference: &str,
    ) -> Result<Option<String>> {
        self.validate_resource(project, repository, 1)?;
        validate_ref(reference)?;
        let filter = reference.strip_prefix("refs/").unwrap_or(reference);
        let object = self.get_object(
            &[project, "_apis", "git", "repositories", repository, "refs"],
            &[("filter", filter)],
            true,
        )?;
        let values = object
            .get("value")
            .and_then(Value::as_array)
            .ok_or_else(invalid_response)?;
        let matching = values
            .iter()
            .filter(|value| value.get("name").and_then(Value::as_str) == Some(reference))
            .collect::<Vec<_>>();
        if matching.len() > 1 {
            return Err(invalid_response());
        }
        matching
            .first()
            .map(|value| {
                value
                    .get("objectId")
                    .and_then(Value::as_str)
                    .filter(|id| crate::git::is_commit_sha(id))
                    .map(|id| id.to_ascii_lowercase())
                    .ok_or_else(invalid_response)
            })
            .transpose()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn query_pull_requests(
        &self,
        project: &str,
        repository: &str,
        status: &str,
        creator: Option<&str>,
        reviewer: Option<&str>,
        source_ref: Option<&str>,
        target_ref: Option<&str>,
        top: i64,
    ) -> Result<Vec<Value>> {
        self.validate_resource(project, repository, 1)?;
        if !["active", "completed", "abandoned", "all"].contains(&status) {
            return Err(Error("Pull request status is invalid.".into()));
        }
        if top <= 0 {
            return Err(Error("Pull request top must be greater than zero.".into()));
        }
        if creator.is_some_and(str::is_empty) || reviewer.is_some_and(str::is_empty) {
            return Err(Error("Pull request identity must not be empty.".into()));
        }
        if let Some(reference) = source_ref {
            validate_ref(reference)?;
        }
        if let Some(reference) = target_ref {
            validate_ref(reference)?;
        }

        let mut results = Vec::new();
        let mut skip = 0_i64;
        let mut seen = HashSet::new();
        while results.len() < top as usize {
            let remaining = top - results.len() as i64;
            let page_size = remaining.min(100);
            let top_value = page_size.to_string();
            let skip_value = skip.to_string();
            let mut query = vec![
                ("$top", top_value.as_str()),
                ("$skip", skip_value.as_str()),
                ("searchCriteria.status", status),
            ];
            if let Some(value) = source_ref {
                query.push(("searchCriteria.sourceRefName", value));
            }
            if let Some(value) = target_ref {
                query.push(("searchCriteria.targetRefName", value));
            }
            let object = self.get_object(
                &[
                    project,
                    "_apis",
                    "git",
                    "repositories",
                    repository,
                    "pullrequests",
                ],
                &query,
                true,
            )?;
            let page = object
                .get("value")
                .and_then(Value::as_array)
                .ok_or_else(invalid_response)?;
            results.extend(
                page.iter()
                    .filter(|pull_request| pull_request_matches(pull_request, creator, reviewer))
                    .cloned(),
            );
            if page.len() < page_size as usize {
                break;
            }
            let fingerprint = serde_json::to_vec(page).map_err(|_| invalid_response())?;
            if !seen.insert(fingerprint) {
                return Err(pagination());
            }
            skip = skip.checked_add(page_size).ok_or_else(pagination)?;
        }
        results.truncate(top as usize);
        Ok(results)
    }

    pub fn create_pull_request(
        &self,
        project: &str,
        repository: &str,
        body: &Value,
    ) -> Result<Value> {
        self.validate_resource(project, repository, 1)?;
        if !body.is_object() {
            return Err(Error("Pull request body must be an object.".into()));
        }
        self.send_object(
            "POST",
            &[
                project,
                "_apis",
                "git",
                "repositories",
                repository,
                "pullrequests",
            ],
            body,
        )
    }

    pub fn update_pull_request(
        &self,
        project: &str,
        repository: &str,
        id: i64,
        body: &Value,
    ) -> Result<Value> {
        self.validate_resource(project, repository, id)?;
        if body.as_object().is_none_or(serde_json::Map::is_empty) {
            return Err(Error("Pull request update must not be empty.".into()));
        }
        self.send_object(
            "PATCH",
            &[
                project,
                "_apis",
                "git",
                "repositories",
                repository,
                "pullrequests",
                &id.to_string(),
            ],
            body,
        )
    }

    /// Adds the reviewer as optional with vote 0, unless they are already a reviewer and `force` is false, in which case they are left unchanged.
    pub fn add_pull_request_reviewer(
        &self,
        project: &str,
        repository: &str,
        id: i64,
        reviewer: &str,
        force: bool,
    ) -> Result<String> {
        self.validate_resource(project, repository, id)?;
        if reviewer.trim().is_empty() {
            return Err(Error("Reviewer identity must not be empty.".into()));
        }
        let reviewer_id = self.identity_id(reviewer)?;
        if !force {
            let pull_request = self.pull_request(id)?;
            if reviewer_entry(&pull_request, &reviewer_id).is_some() {
                return Ok(reviewer_id);
            }
        }
        self.send_object(
            "PUT",
            &[
                project,
                "_apis",
                "git",
                "repositories",
                repository,
                "pullrequests",
                &id.to_string(),
                "reviewers",
                &reviewer_id,
            ],
            &json!({"vote": 0}),
        )?;
        Ok(reviewer_id)
    }

    /// Adds the reviewer as required, or marks an existing reviewer required, keeping any vote they have cast.
    pub fn require_pull_request_reviewer(
        &self,
        project: &str,
        repository: &str,
        id: i64,
        reviewer: &str,
    ) -> Result<(String, i32)> {
        self.validate_resource(project, repository, id)?;
        if reviewer.trim().is_empty() {
            return Err(Error("Reviewer identity must not be empty.".into()));
        }
        let reviewer_id = self.identity_id(reviewer)?;
        // A fresh read right before the PUT keeps the window for a concurrent vote small.
        let pull_request = self.pull_request(id)?;
        let vote = current_reviewer_vote(&pull_request, &reviewer_id);
        self.set_pull_request_vote(project, repository, id, &reviewer_id, vote, Some(true))?;
        Ok((reviewer_id, vote))
    }

    pub fn set_pull_request_vote(
        &self,
        project: &str,
        repository: &str,
        id: i64,
        reviewer_id: &str,
        vote: i32,
        is_required: Option<bool>,
    ) -> Result<Value> {
        self.validate_resource(project, repository, id)?;
        if reviewer_id.trim().is_empty() {
            return Err(Error("Reviewer identity must not be empty.".into()));
        }
        let mut body = json!({"vote": vote});
        if let Some(required) = is_required {
            body["isRequired"] = json!(required);
        }
        self.send_object(
            "PUT",
            &[
                project,
                "_apis",
                "git",
                "repositories",
                repository,
                "pullrequests",
                &id.to_string(),
                "reviewers",
                reviewer_id,
            ],
            &body,
        )
    }

    pub fn pull_request_labels(
        &self,
        project: &str,
        repository: &str,
        id: i64,
    ) -> Result<Vec<Value>> {
        self.validate_resource(project, repository, id)?;
        let object = self.get_object(
            &[
                project,
                "_apis",
                "git",
                "repositories",
                repository,
                "pullrequests",
                &id.to_string(),
                "labels",
            ],
            &[],
            true,
        )?;
        object
            .get("value")
            .and_then(Value::as_array)
            .cloned()
            .ok_or_else(invalid_response)
    }

    /// IDs of the work items linked to the pull request. Azure DevOps returns them as strings.
    pub fn pull_request_work_items(
        &self,
        project: &str,
        repository: &str,
        id: i64,
    ) -> Result<Vec<i64>> {
        self.validate_resource(project, repository, id)?;
        let object = self.get_object(
            &[
                project,
                "_apis",
                "git",
                "repositories",
                repository,
                "pullrequests",
                &id.to_string(),
                "workitems",
            ],
            &[],
            true,
        )?;
        object
            .get("value")
            .and_then(Value::as_array)
            .ok_or_else(invalid_response)?
            .iter()
            .map(|item| {
                let id = item.get("id").ok_or_else(invalid_response)?;
                id.as_str()
                    .and_then(|id| id.parse::<i64>().ok())
                    .or_else(|| integer(id))
                    .filter(|id| *id > 0)
                    .ok_or_else(invalid_response)
            })
            .collect()
    }

    pub fn add_pull_request_label(
        &self,
        project: &str,
        repository: &str,
        id: i64,
        label: &str,
    ) -> Result<Value> {
        self.validate_resource(project, repository, id)?;
        if label.is_empty() {
            return Err(Error("Pull request label must not be empty.".into()));
        }
        self.send_object(
            "POST",
            &[
                project,
                "_apis",
                "git",
                "repositories",
                repository,
                "pullrequests",
                &id.to_string(),
                "labels",
            ],
            &json!({"name": label}),
        )
    }

    pub fn delete_pull_request_label(
        &self,
        project: &str,
        repository: &str,
        id: i64,
        label_id: &str,
    ) -> Result<()> {
        self.validate_resource(project, repository, id)?;
        if label_id.is_empty() {
            return Err(Error("Pull request label ID must not be empty.".into()));
        }
        self.send_empty(
            "DELETE",
            &[
                project,
                "_apis",
                "git",
                "repositories",
                repository,
                "pullrequests",
                &id.to_string(),
                "labels",
                label_id,
            ],
            &[],
            Some("7.1"),
        )
    }

    /// Lists branch-policy evaluations for the pull request's code review artifact. The policy
    /// evaluations API is preview-only, so this pins `7.1-preview.1` instead of the usual `7.1`.
    pub fn policy_evaluations(&self, project_id: &str, pull_request_id: i64) -> Result<Vec<Value>> {
        if project_id.is_empty() {
            return Err(Error("Project must not be empty.".into()));
        }
        if pull_request_id <= 0 {
            return Err(Error("Pull request ID must be greater than zero.".into()));
        }
        let artifact_id =
            format!("vstfs:///CodeReview/CodeReviewId/{project_id}/{pull_request_id}");
        let object = self
            .get_object_response_version(
                &[project_id, "_apis", "policy", "evaluations"],
                &[
                    ("artifactId", artifact_id.as_str()),
                    ("includeNotApplicable", "true"),
                ],
                Some("7.1-preview.1"),
            )?
            .0;
        object
            .get("value")
            .and_then(Value::as_array)
            .cloned()
            .ok_or_else(invalid_response)
    }

    /// Lists files attached to a pull request (images embedded in its description and comments).
    /// The attachments API is preview-only, so this pins `7.1-preview.1`.
    pub fn pull_request_attachments(
        &self,
        project: &str,
        repository: &str,
        pull_request_id: i64,
    ) -> Result<Vec<Value>> {
        self.validate_resource(project, repository, pull_request_id)?;
        let id = pull_request_id.to_string();
        let path = attachments_path(project, repository, &id);
        self.get_object_response_version(&path, &[], Some(ATTACHMENTS_API_VERSION))?
            .0
            .get("value")
            .and_then(Value::as_array)
            .cloned()
            .ok_or_else(invalid_response)
    }

    /// Downloads one pull request attachment's raw bytes by file name.
    pub fn pull_request_attachment(
        &self,
        project: &str,
        repository: &str,
        pull_request_id: i64,
        name: &str,
    ) -> Result<Vec<u8>> {
        let request = self.attachment_request("GET", project, repository, pull_request_id, name)?;
        Ok(self.perform(&request)?.body)
    }

    /// Reads an attachment's size without downloading it, because the list endpoint does not
    /// report sizes (and Azure DevOps rejects HEAD here). Requests the first byte: a 206 reply
    /// carries the total in Content-Range; a server that ignores Range sends the whole file.
    pub fn pull_request_attachment_size(
        &self,
        project: &str,
        repository: &str,
        pull_request_id: i64,
        name: &str,
    ) -> Result<u64> {
        let mut request =
            self.attachment_request("GET", project, repository, pull_request_id, name)?;
        request.headers.insert("Range".into(), "bytes=0-0".into());
        let response = self.perform(&request)?;
        if response.status != 206 {
            return Ok(response.body.len() as u64);
        }
        response
            .headers
            .get("content-range")
            .and_then(|range| range.rsplit_once('/'))
            .and_then(|(_, total)| total.parse().ok())
            .ok_or_else(invalid_response)
    }

    fn attachment_request(
        &self,
        method: &str,
        project: &str,
        repository: &str,
        pull_request_id: i64,
        name: &str,
    ) -> Result<HttpRequest> {
        self.validate_resource(project, repository, pull_request_id)?;
        validate_attachment_name(name)?;
        let id = pull_request_id.to_string();
        let mut path = attachments_path(project, repository, &id);
        path.push(name);
        let mut request =
            self.make_request_version(method, &path, &[], Some(ATTACHMENTS_API_VERSION))?;
        request
            .headers
            .insert("Accept".into(), "application/octet-stream".into());
        Ok(request)
    }
}

const ATTACHMENTS_API_VERSION: &str = "7.1-preview.1";

fn attachments_path<'a>(project: &'a str, repository: &'a str, id: &'a str) -> Vec<&'a str> {
    vec![
        project,
        "_apis",
        "git",
        "repositories",
        repository,
        "pullRequests",
        id,
        "attachments",
    ]
}

/// An attachment name must be a plain file name: it becomes a URL path segment here and a file
/// name when downloading into a directory, so separators, `.`/`..` and control characters are
/// rejected.
pub fn validate_attachment_name(name: &str) -> Result<()> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains(['/', '\\'])
        || name.chars().any(char::is_control)
    {
        return Err(Error(format!(
            "'{}' is not a valid attachment file name.",
            name.escape_default()
        )));
    }
    Ok(())
}

fn pull_request_matches(
    pull_request: &Value,
    creator: Option<&str>,
    reviewer: Option<&str>,
) -> bool {
    creator.is_none_or(|expected| {
        pull_request
            .get("createdBy")
            .is_some_and(|identity| identity_matches(identity, expected))
    }) && reviewer.is_none_or(|expected| {
        pull_request
            .get("reviewers")
            .and_then(Value::as_array)
            .is_some_and(|reviewers| {
                reviewers
                    .iter()
                    .any(|identity| identity_matches(identity, expected))
            })
    })
}

pub fn reviewer_entry<'a>(pull_request: &'a Value, reviewer_id: &str) -> Option<&'a Value> {
    pull_request
        .get("reviewers")
        .and_then(Value::as_array)?
        .iter()
        .find(|reviewer| {
            reviewer
                .get("id")
                .and_then(Value::as_str)
                .is_some_and(|id| id.eq_ignore_ascii_case(reviewer_id))
        })
}

fn current_reviewer_vote(pull_request: &Value, reviewer_id: &str) -> i32 {
    reviewer_entry(pull_request, reviewer_id)
        .and_then(|reviewer| reviewer.get("vote"))
        .and_then(Value::as_i64)
        .map(|vote| vote as i32)
        .unwrap_or(0)
}

fn identity_matches(identity: &Value, expected: &str) -> bool {
    ["id", "uniqueName", "displayName"]
        .into_iter()
        .filter_map(|name| identity.get(name).and_then(Value::as_str))
        .any(|value| value.eq_ignore_ascii_case(expected))
}
