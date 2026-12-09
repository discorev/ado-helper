use super::{AdoClient, HttpTransport, invalid_request, invalid_response, is_guid};
use crate::{Error, Result};
use serde_json::{Value, json};

const CHECKS_API_VERSION: &str = "7.1-preview.1";

impl<T: HttpTransport> AdoClient<T> {
    /// Lists approvals (Approvals and Checks) with their steps and the caller's permissions.
    /// `ids` restricts the query to those approval IDs; `state` filters by status.
    pub fn approvals(
        &self,
        project: &str,
        ids: &[&str],
        state: Option<&str>,
    ) -> Result<Vec<Value>> {
        validate_project(project)?;
        if let Some(id) = ids.iter().find(|id| !is_guid(id)) {
            return Err(Error(format!("Approval ID '{id}' must be a GUID.")));
        }
        let ids = ids.join(",");
        let mut query = vec![("$expand", "steps,permissions")];
        if !ids.is_empty() {
            query.push(("approvalIds", &ids));
        }
        if let Some(state) = state {
            query.push(("state", state));
        }
        let object =
            self.get_object(&[project, "_apis", "pipelines", "approvals"], &query, true)?;
        values(object)
    }

    /// Approves or rejects one approval as the authenticated user and returns the updated approval.
    pub fn update_approval(
        &self,
        project: &str,
        approval_id: &str,
        status: &str,
        comment: &str,
    ) -> Result<Value> {
        validate_project(project)?;
        if !is_guid(approval_id) {
            return Err(Error(format!(
                "Approval ID '{approval_id}' must be a GUID."
            )));
        }
        if !matches!(status, "approved" | "rejected") {
            return Err(Error(
                "Approval status must be approved or rejected.".into(),
            ));
        }
        let mut request = self.make_request(
            "PATCH",
            &[project, "_apis", "pipelines", "approvals"],
            &[],
            true,
        )?;
        request
            .headers
            .insert("Content-Type".into(), "application/json".into());
        request.body = Some(
            serde_json::to_vec(
                &json!([{"approvalId": approval_id, "status": status, "comment": comment}]),
            )
            .map_err(|_| invalid_request())?,
        );
        let response = self.perform(&request)?;
        let object =
            serde_json::from_slice::<Value>(&response.body).map_err(|_| invalid_response())?;
        let mut approvals = values(object)?;
        match approvals.as_slice() {
            [approval]
                if approval
                    .get("id")
                    .and_then(Value::as_str)
                    .is_some_and(|id| id.eq_ignore_ascii_case(approval_id)) =>
            {
                Ok(approvals.remove(0))
            }
            _ => Err(invalid_response()),
        }
    }

    /// Reads a check suite (a stage's checkpoint) including the resources its checks guard.
    pub fn check_suite(&self, project: &str, id: &str) -> Result<Value> {
        validate_project(project)?;
        if !is_guid(id) {
            return Err(invalid_response());
        }
        Ok(self
            .get_object_response_version(
                &[project, "_apis", "pipelines", "checks", "runs", id],
                &[("$expand", "resources")],
                Some(CHECKS_API_VERSION),
            )?
            .0)
    }

    /// Reads a check configuration; its `timeout` is in minutes.
    pub fn check_configuration(&self, project: &str, id: i64) -> Result<Value> {
        validate_project(project)?;
        if id <= 0 {
            return Err(invalid_response());
        }
        Ok(self
            .get_object_response_version(
                &[
                    project,
                    "_apis",
                    "pipelines",
                    "checks",
                    "configurations",
                    &id.to_string(),
                ],
                &[],
                Some(CHECKS_API_VERSION),
            )?
            .0)
    }
}

fn values(object: Value) -> Result<Vec<Value>> {
    match object {
        Value::Object(mut map) => match map.remove("value") {
            Some(Value::Array(values)) => Ok(values),
            _ => Err(invalid_response()),
        },
        _ => Err(invalid_response()),
    }
}

fn validate_project(project: &str) -> Result<()> {
    if project.trim().is_empty() {
        Err(Error("Project must not be empty.".into()))
    } else {
        Ok(())
    }
}
