use super::*;
use ado_core::{ado_client::validate_attachment_name, cli::AttachmentDestination};
use std::{fs, path::Path};

impl Application {
    pub(crate) fn pr_attachments(
        &self,
        target: PullRequestTarget,
        profile_name: Option<&str>,
    ) -> Result<()> {
        let resolved = self.resolve(target, profile_name)?;
        let repository = repository_identity(&resolved.pull_request)?;
        let attachments = resolved.client.pull_request_attachments(
            &repository.project,
            &repository.repository,
            resolved.locator.id,
        )?;
        let attachments = attachments
            .iter()
            .map(|attachment| {
                let name = attachment_name(attachment)?;
                let size = resolved.client.pull_request_attachment_size(
                    &repository.project,
                    &repository.repository,
                    resolved.locator.id,
                    &name,
                )?;
                Ok(attachment_summary(attachment, &name, size))
            })
            .collect::<Result<Vec<_>>>()?;
        write_json(&json!({"pullRequestId":resolved.locator.id,"attachments":attachments}))
    }

    pub(crate) fn pr_download_attachments(
        &self,
        target: PullRequestTarget,
        profile_name: Option<&str>,
        name: Option<&str>,
        destination: AttachmentDestination,
    ) -> Result<()> {
        let resolved = self.resolve(target, profile_name)?;
        let repository = repository_identity(&resolved.pull_request)?;
        let id = resolved.locator.id;
        let names = match name {
            Some(name) => vec![name.to_owned()],
            None => resolved
                .client
                .pull_request_attachments(&repository.project, &repository.repository, id)?
                .iter()
                .map(attachment_name)
                .collect::<Result<_>>()?,
        };
        let mut files = Vec::new();
        for name in names {
            validate_attachment_name(&name)?;
            let path = match &destination {
                AttachmentDestination::Directory(directory) => {
                    standardize_path(directory.clone())?.join(&name)
                }
                AttachmentDestination::File(output) => standardize_path(output.clone())?,
            };
            let bytes = resolved.client.pull_request_attachment(
                &repository.project,
                &repository.repository,
                id,
                &name,
            )?;
            write_file(&path, &bytes)?;
            files.push(json!({"name":name,"path":path,"size":bytes.len()}));
        }
        write_json(&json!({"pullRequestId":id,"files":files}))
    }
}

fn attachment_name(attachment: &Value) -> Result<String> {
    attachment
        .get("displayName")
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| Error("Azure DevOps returned an attachment without a file name.".into()))
}

fn attachment_summary(attachment: &Value, name: &str, size: u64) -> Value {
    json!({
        "name": name,
        "size": size,
        "url": attachment.get("url"),
        "id": attachment.get("id"),
        "createdDate": attachment.get("createdDate"),
        "author": attachment.pointer("/author/displayName"),
    })
}

/// Creates missing parent directories and overwrites any existing file.
fn write_file(path: &Path, bytes: &[u8]) -> Result<()> {
    let fail = |error: std::io::Error| {
        Error(format!(
            "Could not write attachment to {}: {error}",
            path.display()
        ))
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(fail)?;
    }
    fs::write(path, bytes).map_err(fail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attachment_summary_keeps_name_size_url_and_author() {
        let attachment = json!({
            "id": 7,
            "displayName": "screenshot.png",
            "url": "https://dev.azure.com/acme/p/_apis/git/repositories/r/pullRequests/5/attachments/screenshot.png",
            "createdDate": "2026-11-20T10:00:00Z",
            "author": {"displayName": "Ada Lovelace", "id": "abc"}
        });
        let name = attachment_name(&attachment).unwrap();
        let summary = attachment_summary(&attachment, &name, 2048);
        assert_eq!(summary["name"], "screenshot.png");
        assert_eq!(summary["size"], 2048);
        assert_eq!(summary["id"], 7);
        assert_eq!(summary["author"], "Ada Lovelace");
        assert!(
            summary["url"]
                .as_str()
                .unwrap()
                .ends_with("/attachments/screenshot.png")
        );
    }

    #[test]
    fn attachment_without_a_name_is_rejected() {
        assert!(attachment_name(&json!({"id": 1})).is_err());
        assert!(attachment_name(&json!({"displayName": ""})).is_err());
    }

    #[test]
    fn write_file_creates_parents_and_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/shot.png");
        write_file(&path, b"first").unwrap();
        write_file(&path, &[0, 159, 146, 150]).unwrap();
        assert_eq!(fs::read(&path).unwrap(), vec![0, 159, 146, 150]);
    }
}
