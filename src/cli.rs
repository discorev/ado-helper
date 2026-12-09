use crate::{Error, Result, git::is_commit_sha};
use std::collections::{BTreeMap, BTreeSet};

mod pipelines;
pub use pipelines::PipelineTarget;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PullRequestTarget {
    CurrentBranch,
    Number(i64),
    Url(String),
}
/// Where `pr download-attachments` writes: into a directory (file names kept) or one exact path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttachmentDestination {
    Directory(String),
    File(String),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkItemQuery {
    Wiql(String),
    WiqlFile(String),
    Search(String),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoCompleteOptions {
    pub merge_strategy: String,
    pub delete_source_branch: bool,
}

/// A work-item-to-work-item link direction, as named on the CLI. Maps to the Azure DevOps
/// link reference name `AdoClient` and the output layer both need.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkType {
    Parent,
    Child,
    Related,
    /// The item this one depends on.
    Predecessor,
    Successor,
}

const LINK_TYPES: [(&str, LinkType); 5] = [
    ("parent", LinkType::Parent),
    ("child", LinkType::Child),
    ("related", LinkType::Related),
    ("predecessor", LinkType::Predecessor),
    ("successor", LinkType::Successor),
];

impl LinkType {
    fn parse(value: &str) -> Result<Self> {
        LINK_TYPES
            .iter()
            .find(|(name, _)| *name == value)
            .map(|(_, link_type)| *link_type)
            .ok_or_else(|| {
                Error(format!(
                    "Unknown link type '{value}'. Valid types: parent, child, related, predecessor, successor."
                ))
            })
    }

    /// The CLI's friendly name for the link type, e.g. "predecessor".
    pub fn name(self) -> &'static str {
        LINK_TYPES
            .iter()
            .find(|(_, link_type)| *link_type == self)
            .map(|(name, _)| *name)
            .expect("every LinkType has a name")
    }

    /// The Azure DevOps link reference name, e.g. `System.LinkTypes.Dependency-Reverse`.
    pub fn reference_name(self) -> &'static str {
        match self {
            Self::Parent => "System.LinkTypes.Hierarchy-Reverse",
            Self::Child => "System.LinkTypes.Hierarchy-Forward",
            Self::Related => "System.LinkTypes.Related",
            Self::Predecessor => "System.LinkTypes.Dependency-Reverse",
            Self::Successor => "System.LinkTypes.Dependency-Forward",
        }
    }

    /// Matches a relation's raw `rel` value, as Azure DevOps returns it, case-insensitively.
    pub fn from_reference_name(rel: &str) -> Option<Self> {
        LINK_TYPES
            .iter()
            .find(|(_, link_type)| link_type.reference_name().eq_ignore_ascii_case(rel))
            .map(|(_, link_type)| *link_type)
    }
}

/// A parsed `--link`/`--remove-link TYPE:ID` option.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkItemLink {
    pub link_type: LinkType,
    pub id: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    Help,
    PipelineList {
        name: Option<String>,
        profile: Option<String>,
        project: Option<String>,
    },
    PipelineRuns {
        pipeline: Option<String>,
        branch: Option<String>,
        status: Option<String>,
        result: Option<String>,
        top: i64,
        profile: Option<String>,
        project: Option<String>,
    },
    PipelineShow {
        target: PipelineTarget,
        profile: Option<String>,
        project: Option<String>,
    },
    PipelineLog {
        target: PipelineTarget,
        log_id: Option<i64>,
        failed: bool,
        tail: Option<usize>,
        profile: Option<String>,
        project: Option<String>,
    },
    PipelineTests {
        target: PipelineTarget,
        all: bool,
        profile: Option<String>,
        project: Option<String>,
    },
    PipelineOpen {
        target: PipelineTarget,
        profile: Option<String>,
        project: Option<String>,
    },
    PipelineApprovals {
        pipeline: Option<String>,
        run: Option<PipelineTarget>,
        profile: Option<String>,
        project: Option<String>,
    },
    PipelineApproval {
        id: String,
        approve: bool,
        comment: String,
        profile: Option<String>,
        project: Option<String>,
    },
    AuthAdd {
        name: String,
        organization: String,
        open_browser: bool,
    },
    AuthUpdate {
        name: String,
        open_browser: bool,
    },
    AuthStatus {
        check: bool,
    },
    AuthRemove {
        name: String,
    },
    PrQuery {
        status: String,
        creator: Option<String>,
        reviewer: Option<String>,
        source: Option<String>,
        target: Option<String>,
        top: i64,
        profile: Option<String>,
    },
    PrCreate {
        source: Option<String>,
        target: Option<String>,
        title: String,
        description_file: Option<String>,
        draft: bool,
        reviewers: Vec<String>,
        force: bool,
        work_items: Vec<i64>,
        tags: Option<String>,
        auto_complete: Option<AutoCompleteOptions>,
        profile: Option<String>,
    },
    PrUpdate {
        target: PullRequestTarget,
        title: Option<String>,
        description_file: Option<String>,
        status: Option<String>,
        draft: Option<bool>,
        add_reviewers: Vec<String>,
        add_required_reviewers: Vec<String>,
        force: bool,
        tags: Option<String>,
        target_branch: Option<String>,
        add_work_items: Vec<i64>,
        profile: Option<String>,
    },
    PrComplete {
        target: PullRequestTarget,
        merge_strategy: String,
        delete_source_branch: bool,
        profile: Option<String>,
    },
    PrAutoComplete {
        target: PullRequestTarget,
        options: Option<AutoCompleteOptions>,
        profile: Option<String>,
    },
    PrChecks {
        target: PullRequestTarget,
        wait: bool,
        timeout: u64,
        interval: u64,
        profile: Option<String>,
    },
    PrShow {
        target: PullRequestTarget,
        profile: Option<String>,
    },
    PrOpen {
        target: PullRequestTarget,
        profile: Option<String>,
    },
    PrThreads {
        target: PullRequestTarget,
        profile: Option<String>,
    },
    PrVote {
        target: PullRequestTarget,
        vote: String,
        profile: Option<String>,
    },
    PrThreadStatus {
        target: PullRequestTarget,
        thread_id: i64,
        status: String,
        profile: Option<String>,
    },
    PrChanges {
        target: PullRequestTarget,
        profile: Option<String>,
        iteration: Option<i64>,
    },
    PrAttachments {
        target: PullRequestTarget,
        profile: Option<String>,
    },
    PrDownloadAttachments {
        target: PullRequestTarget,
        profile: Option<String>,
        name: Option<String>,
        destination: AttachmentDestination,
    },
    PrClone {
        target: PullRequestTarget,
        profile: Option<String>,
        directory: Option<String>,
    },
    PrDiff {
        target: PullRequestTarget,
        profile: Option<String>,
        directory: Option<String>,
    },
    PrEditComment {
        target: PullRequestTarget,
        profile: Option<String>,
        thread_id: i64,
        comment_id: i64,
        body_file: String,
        expected_body_file: String,
    },
    PrDeleteComment {
        target: PullRequestTarget,
        profile: Option<String>,
        thread_id: i64,
        comment_id: i64,
        expected_body_file: String,
    },
    PrReplyComment {
        target: PullRequestTarget,
        profile: Option<String>,
        thread_id: i64,
        parent_comment_id: Option<i64>,
        body_file: String,
    },
    PrTopLevelComment {
        target: PullRequestTarget,
        profile: Option<String>,
        body_file: String,
        commit: String,
    },
    PrComment {
        target: PullRequestTarget,
        profile: Option<String>,
        file: String,
        line: i64,
        end_line: i64,
        side: String,
        body_file: String,
        commit: String,
        iteration: i64,
        change_id: i64,
    },
    WiQuery {
        query: WorkItemQuery,
        top: i64,
        profile: Option<String>,
        project: Option<String>,
    },
    WiShow {
        id: i64,
        profile: Option<String>,
        project: Option<String>,
    },
    WiComments {
        id: i64,
        profile: Option<String>,
        project: Option<String>,
    },
    WiComment {
        id: i64,
        body_file: String,
        profile: Option<String>,
        project: Option<String>,
    },
    WiCreate {
        work_item_type: String,
        title: String,
        description_file: Option<String>,
        assign_to: Option<String>,
        tags: Option<String>,
        priority: Option<u8>,
        area: Option<String>,
        iteration: Option<String>,
        fields: Vec<(String, String)>,
        links: Vec<WorkItemLink>,
        profile: Option<String>,
        project: Option<String>,
    },
    WiUpdate {
        id: i64,
        state: Option<String>,
        title: Option<String>,
        assign_to: Option<String>,
        tags: Option<String>,
        description_file: Option<String>,
        area: Option<String>,
        iteration: Option<String>,
        fields: Vec<(String, String)>,
        links: Vec<WorkItemLink>,
        remove_links: Vec<WorkItemLink>,
        profile: Option<String>,
        project: Option<String>,
    },
    WiOpen {
        id: i64,
        profile: Option<String>,
        project: Option<String>,
    },
    WiFields {
        work_item_type: String,
        profile: Option<String>,
        project: Option<String>,
    },
}

pub fn parse(arguments: &[String]) -> Result<CliCommand> {
    let Some(group) = arguments.first() else {
        return Ok(CliCommand::Help);
    };
    if ["help", "--help", "-h"].contains(&group.as_str()) {
        return Ok(CliCommand::Help);
    }
    if arguments.len() < 2 {
        return Err(Error("Missing command. Run 'ado help' for usage.".into()));
    }
    let args = &arguments[2..];
    match (group.as_str(), arguments[1].as_str()) {
        ("auth", "add") => parse_auth_add(args),
        ("auth", "update") => parse_auth_update(args),
        ("auth", "status") => parse_auth_status(args),
        ("auth", "remove") => parse_auth_remove(args),
        ("pr", "query") => parse_pr_query(args),
        ("pr", "create") => parse_pr_create(args),
        ("pr", "update") => parse_pr_update(args),
        ("pr", "complete") => parse_pr_complete(args),
        ("pr", "auto-complete") => parse_pr_auto_complete(args),
        ("pr", "checks") => parse_pr_checks(args),
        ("pr", "show") => parse_simple(args, true),
        ("pr", "open") => parse_pr_open(args),
        ("pr", "threads") => parse_simple(args, false),
        ("pr", "vote") => parse_pr_vote(args),
        ("pr", "thread-status") => parse_pr_thread_status(args),
        ("pr", "changes") => parse_changes(args),
        ("pr", "attachments") => parse_pr_attachments(args),
        ("pr", "download-attachments") => parse_pr_download_attachments(args),
        ("pr", "clone") => parse_checkout(args, true),
        ("pr", "diff") => parse_checkout(args, false),
        ("pr", "comment") => parse_comment(args),
        ("pr", "edit-comment") => parse_edit_comment(args),
        ("pr", "delete-comment") => parse_delete_comment(args),
        ("pipeline", command) => pipelines::parse(args, command),
        ("wi", "query") => parse_wi_query(args),
        ("wi", "show") => parse_wi_id(args, "show"),
        ("wi", "comments") => parse_wi_id(args, "comments"),
        ("wi", "comment") => parse_wi_comment(args),
        ("wi", "create") => parse_wi_create(args),
        ("wi", "update") => parse_wi_update(args),
        ("wi", "open") => parse_wi_id(args, "open"),
        ("wi", "fields") => parse_wi_fields(args),
        _ => Err(Error(format!(
            "Unknown command '{} {}'. Run 'ado help' for usage.",
            group, arguments[1]
        ))),
    }
}
fn positional<'a>(args: &'a [String], label: &str) -> Result<(&'a str, usize)> {
    match args.first() {
        Some(v) if !v.starts_with('-') => Ok((v, 1)),
        _ => Err(Error(format!("Missing {label}."))),
    }
}
fn parse_auth_add(args: &[String]) -> Result<CliCommand> {
    let (name, mut i) = positional(args, "profile name")?;
    let mut org = None;
    let mut browser = true;
    let mut no_browser = false;
    while i < args.len() {
        match args[i].as_str() {
            "--org" => {
                if org.is_some() {
                    return Err(Error("Option '--org' may only be specified once.".into()));
                }
                let Some(v) = args.get(i + 1).filter(|v: &&String| !v.starts_with("--")) else {
                    return Err(Error("Option '--org' requires a value.".into()));
                };
                org = Some(v.clone());
                i += 2;
            }
            "--no-browser" => {
                if no_browser {
                    return Err(Error(
                        "Option '--no-browser' may only be specified once.".into(),
                    ));
                }
                no_browser = true;
                browser = false;
                i += 1;
            }
            v => return Err(Error(format!("Unexpected argument '{v}'."))),
        }
    }
    Ok(CliCommand::AuthAdd {
        name: name.into(),
        organization: org.ok_or_else(|| Error("auth add requires --org URL.".into()))?,
        open_browser: browser,
    })
}
fn parse_auth_update(args: &[String]) -> Result<CliCommand> {
    let (name, mut i) = positional(args, "profile name")?;
    let mut browser = true;
    let mut seen = false;
    while i < args.len() {
        if args[i] != "--no-browser" {
            return Err(Error(format!("Unexpected argument '{}'.", args[i])));
        }
        if seen {
            return Err(Error(
                "Option '--no-browser' may only be specified once.".into(),
            ));
        }
        seen = true;
        browser = false;
        i += 1;
    }
    Ok(CliCommand::AuthUpdate {
        name: name.into(),
        open_browser: browser,
    })
}
fn parse_auth_status(args: &[String]) -> Result<CliCommand> {
    if args.len() > 1 || args.first().is_some_and(|v| v != "--check") {
        return Err(Error("Usage: ado auth status [--check]".into()));
    }
    Ok(CliCommand::AuthStatus {
        check: !args.is_empty(),
    })
}
fn parse_auth_remove(args: &[String]) -> Result<CliCommand> {
    if args.len() != 1 || args[0].starts_with('-') {
        return Err(Error("Usage: ado auth remove NAME".into()));
    }
    Ok(CliCommand::AuthRemove {
        name: args[0].clone(),
    })
}
struct Values {
    positional: Option<String>,
    options: BTreeMap<String, String>,
}
fn common(args: &[String], allowed: &[&str]) -> Result<Values> {
    let allowed: BTreeSet<&str> = allowed.iter().copied().collect();
    let mut r = Values {
        positional: None,
        options: BTreeMap::new(),
    };
    let mut i = 0;
    while i < args.len() {
        let v = &args[i];
        if v.starts_with('-') {
            if !allowed.contains(v.as_str()) {
                return Err(Error(format!("Unexpected option '{v}'.")));
            }
            if r.options.contains_key(v) {
                return Err(Error(format!("Option '{v}' may only be specified once.")));
            }
            let Some(next) = args.get(i + 1).filter(|n| !n.starts_with("--")) else {
                return Err(Error(format!("Option '{v}' requires a value.")));
            };
            r.options.insert(v.clone(), next.clone());
            i += 2;
        } else {
            if r.positional.is_some() {
                return Err(Error(
                    "Only one positional argument may be specified.".into(),
                ));
            }
            r.positional = Some(v.clone());
            i += 1;
        }
    }
    Ok(r)
}
impl Values {
    fn target(&mut self) -> Result<PullRequestTarget> {
        match self.positional.take() {
            None => Ok(PullRequestTarget::CurrentBranch),
            Some(v) if v.to_ascii_lowercase().starts_with("https://") => {
                Ok(PullRequestTarget::Url(v))
            }
            Some(v) => {
                let id=v.parse::<i64>().map_err(|_|Error("TARGET must be an Azure DevOps pull request URL or a positive pull request number.".into()))?;
                if id <= 0 {
                    Err(Error("TARGET must be an Azure DevOps pull request URL or a positive pull request number.".into()))
                } else {
                    Ok(PullRequestTarget::Number(id))
                }
            }
        }
    }
    fn take(&mut self, n: &str) -> Option<String> {
        self.options.remove(n)
    }
    fn required(&mut self, n: &str) -> Result<String> {
        self.take(n)
            .filter(|v| !v.is_empty())
            .ok_or_else(|| Error(format!("Option '{n}' is required and must have a value.")))
    }
    fn positive(&mut self, n: &str) -> Result<Option<i64>> {
        let Some(v) = self.take(n) else {
            return Ok(None);
        };
        let x = v
            .parse::<i64>()
            .map_err(|_| Error(format!("{n} must be a positive integer.")))?;
        if x <= 0 {
            Err(Error(format!("{n} must be a positive integer.")))
        } else {
            Ok(Some(x))
        }
    }
    fn required_positive(&mut self, n: &str) -> Result<i64> {
        self.positive(n)?
            .ok_or_else(|| Error(format!("Option '{n}' is required.")))
    }
}

struct MultiValues {
    positional: Option<String>,
    options: BTreeMap<String, String>,
    repeated: BTreeMap<String, Vec<String>>,
    flags: BTreeSet<String>,
}

fn multi_values(
    args: &[String],
    options: &[&str],
    repeated: &[&str],
    flags: &[&str],
) -> Result<MultiValues> {
    let options: BTreeSet<&str> = options.iter().copied().collect();
    let repeated: BTreeSet<&str> = repeated.iter().copied().collect();
    let flags: BTreeSet<&str> = flags.iter().copied().collect();
    let mut values = MultiValues {
        positional: None,
        options: BTreeMap::new(),
        repeated: BTreeMap::new(),
        flags: BTreeSet::new(),
    };
    let mut i = 0;
    while i < args.len() {
        let argument = &args[i];
        if flags.contains(argument.as_str()) {
            if !values.flags.insert(argument.clone()) {
                return Err(Error(format!(
                    "Option '{argument}' may only be specified once."
                )));
            }
            i += 1;
        } else if options.contains(argument.as_str()) || repeated.contains(argument.as_str()) {
            let Some(value) = args.get(i + 1).filter(|value| !value.starts_with("--")) else {
                return Err(Error(format!("Option '{argument}' requires a value.")));
            };
            if options.contains(argument.as_str()) {
                if values
                    .options
                    .insert(argument.clone(), value.clone())
                    .is_some()
                {
                    return Err(Error(format!(
                        "Option '{argument}' may only be specified once."
                    )));
                }
            } else {
                values
                    .repeated
                    .entry(argument.clone())
                    .or_default()
                    .push(value.clone());
            }
            i += 2;
        } else if argument.starts_with('-') {
            return Err(Error(format!("Unexpected option '{argument}'.")));
        } else {
            if values.positional.replace(argument.clone()).is_some() {
                return Err(Error(
                    "Only one positional argument may be specified.".into(),
                ));
            }
            i += 1;
        }
    }
    Ok(values)
}

impl MultiValues {
    fn take(&mut self, name: &str) -> Option<String> {
        self.options.remove(name)
    }

    fn required(&mut self, name: &str) -> Result<String> {
        self.take(name)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| {
                Error(format!(
                    "Option '{name}' is required and must have a value."
                ))
            })
    }

    fn repeated(&mut self, name: &str) -> Vec<String> {
        self.repeated.remove(name).unwrap_or_default()
    }

    fn positive(&mut self, name: &str) -> Result<Option<i64>> {
        let Some(value) = self.take(name) else {
            return Ok(None);
        };
        let value = value
            .parse::<i64>()
            .map_err(|_| Error(format!("{name} must be a positive integer.")))?;
        if value <= 0 {
            Err(Error(format!("{name} must be a positive integer.")))
        } else {
            Ok(Some(value))
        }
    }

    fn target(&mut self) -> Result<PullRequestTarget> {
        let mut values = Values {
            positional: self.positional.take(),
            options: BTreeMap::new(),
        };
        values.target()
    }
}

fn parse_pr_query(args: &[String]) -> Result<CliCommand> {
    let mut values = multi_values(
        args,
        &[
            "--status",
            "--creator",
            "--reviewer",
            "--source",
            "--target",
            "--top",
            "--profile",
        ],
        &[],
        &[],
    )?;
    if values.positional.is_some() {
        return Err(Error(
            "pr query does not accept a positional argument.".into(),
        ));
    }
    let status = values.take("--status").unwrap_or_else(|| "active".into());
    if !["active", "completed", "abandoned", "all"].contains(&status.as_str()) {
        return Err(Error(
            "--status must be 'active', 'completed', 'abandoned', or 'all'.".into(),
        ));
    }
    let top = values.positive("--top")?.unwrap_or(100);
    Ok(CliCommand::PrQuery {
        status,
        creator: values.take("--creator"),
        reviewer: values.take("--reviewer"),
        source: values.take("--source"),
        target: values.take("--target"),
        top,
        profile: values.take("--profile"),
    })
}

fn parse_pr_create(args: &[String]) -> Result<CliCommand> {
    let mut values = multi_values(
        args,
        &[
            "--source",
            "--target",
            "--title",
            "--description-file",
            "--tags",
            "--merge-strategy",
            "--profile",
        ],
        &["--reviewer", "--work-item"],
        &[
            "--draft",
            "--force",
            "--auto-complete",
            "--delete-source-branch",
            "--keep-source-branch",
        ],
    )?;
    if values.positional.is_some() {
        return Err(Error(
            "pr create does not accept a positional argument.".into(),
        ));
    }
    let reviewers = values.repeated("--reviewer");
    if reviewers.iter().any(|reviewer| reviewer.trim().is_empty()) {
        return Err(Error("--reviewer must not be empty.".into()));
    }
    let force = values.flags.contains("--force");
    if force && reviewers.is_empty() {
        return Err(Error("--force requires --reviewer.".into()));
    }
    let work_items = values
        .repeated("--work-item")
        .into_iter()
        .map(|value| {
            value
                .parse::<i64>()
                .ok()
                .filter(|id| *id > 0)
                .ok_or_else(|| Error("--work-item must be a positive integer.".into()))
        })
        .collect::<Result<Vec<_>>>()?;
    let auto_complete = if values.flags.contains("--auto-complete") {
        Some(extract_auto_complete_options(&mut values)?)
    } else {
        if values.options.contains_key("--merge-strategy") {
            return Err(Error("--merge-strategy requires --auto-complete.".into()));
        }
        for flag in ["--delete-source-branch", "--keep-source-branch"] {
            if values.flags.contains(flag) {
                return Err(Error(format!("{flag} requires --auto-complete.")));
            }
        }
        None
    };
    Ok(CliCommand::PrCreate {
        source: values.take("--source"),
        target: values.take("--target"),
        title: values.required("--title")?,
        description_file: values.take("--description-file"),
        draft: values.flags.contains("--draft"),
        reviewers,
        force,
        work_items,
        tags: values.take("--tags"),
        auto_complete,
        profile: values.take("--profile"),
    })
}

fn parse_pr_update(args: &[String]) -> Result<CliCommand> {
    let mut values = multi_values(
        args,
        &[
            "--title",
            "--description-file",
            "--status",
            "--tags",
            "--target",
            "--profile",
        ],
        &[
            "--add-reviewer",
            "--add-required-reviewer",
            "--add-work-item",
        ],
        &["--draft", "--ready", "--force"],
    )?;
    if values.flags.contains("--draft") && values.flags.contains("--ready") {
        return Err(Error(
            "pr update accepts only one of --draft or --ready.".into(),
        ));
    }
    let target = values.target()?;
    let title = values.take("--title");
    let description_file = values.take("--description-file");
    let status = values.take("--status");
    if status
        .as_deref()
        .is_some_and(|status| !["active", "abandoned"].contains(&status))
    {
        return Err(Error("--status must be 'active' or 'abandoned'.".into()));
    }
    let draft = if values.flags.contains("--draft") {
        Some(true)
    } else if values.flags.contains("--ready") {
        Some(false)
    } else {
        None
    };
    let add_reviewers = values.repeated("--add-reviewer");
    if add_reviewers
        .iter()
        .any(|reviewer| reviewer.trim().is_empty())
    {
        return Err(Error("--add-reviewer must not be empty.".into()));
    }
    let force = values.flags.contains("--force");
    if force && add_reviewers.is_empty() {
        return Err(Error("--force requires --add-reviewer.".into()));
    }
    let add_required_reviewers = values.repeated("--add-required-reviewer");
    if add_required_reviewers
        .iter()
        .any(|reviewer| reviewer.trim().is_empty())
    {
        return Err(Error("--add-required-reviewer must not be empty.".into()));
    }
    if add_reviewers.iter().any(|reviewer| {
        add_required_reviewers
            .iter()
            .any(|required| required.trim().eq_ignore_ascii_case(reviewer.trim()))
    }) {
        return Err(Error(
            "A reviewer may not be passed to both --add-reviewer and --add-required-reviewer."
                .into(),
        ));
    }
    let tags = values.take("--tags");
    let target_branch = values.take("--target");
    if target_branch
        .as_deref()
        .is_some_and(|branch| branch.trim().is_empty())
    {
        return Err(Error("--target must not be empty.".into()));
    }
    // Repeated IDs are collapsed so a duplicate never triggers Azure's 400 for a second identical relation.
    let mut add_work_items: Vec<i64> = Vec::new();
    for value in values.repeated("--add-work-item") {
        let id = value
            .parse::<i64>()
            .ok()
            .filter(|id| *id > 0)
            .ok_or_else(|| Error("--add-work-item must be a positive integer.".into()))?;
        if !add_work_items.contains(&id) {
            add_work_items.push(id);
        }
    }
    if title.is_none()
        && description_file.is_none()
        && status.is_none()
        && draft.is_none()
        && add_reviewers.is_empty()
        && add_required_reviewers.is_empty()
        && tags.is_none()
        && target_branch.is_none()
        && add_work_items.is_empty()
    {
        return Err(Error(
            "pr update requires at least one field option.".into(),
        ));
    }
    Ok(CliCommand::PrUpdate {
        target,
        title,
        description_file,
        status,
        draft,
        add_reviewers,
        add_required_reviewers,
        force,
        tags,
        target_branch,
        add_work_items,
        profile: values.take("--profile"),
    })
}

const MERGE_STRATEGIES: [&str; 4] = ["no-fast-forward", "squash", "rebase", "rebase-merge"];

fn parse_pr_complete(args: &[String]) -> Result<CliCommand> {
    let mut values = multi_values(
        args,
        &["--merge-strategy", "--profile"],
        &[],
        &["--delete-source-branch"],
    )?;
    let target = values.target()?;
    let merge_strategy = values
        .take("--merge-strategy")
        .unwrap_or_else(|| "no-fast-forward".into());
    if !MERGE_STRATEGIES.contains(&merge_strategy.as_str()) {
        return Err(Error(
            "--merge-strategy must be 'no-fast-forward', 'squash', 'rebase', or 'rebase-merge'."
                .into(),
        ));
    }
    Ok(CliCommand::PrComplete {
        target,
        merge_strategy,
        delete_source_branch: values.flags.contains("--delete-source-branch"),
        profile: values.take("--profile"),
    })
}

/// Normalises a case-insensitive merge-strategy value (accepting the hyphenated forms used by
/// `pr complete`, for consistency) into the Azure DevOps API's `mergeStrategy` value.
fn normalize_merge_strategy(value: &str) -> Result<String> {
    match value.to_ascii_lowercase().as_str() {
        "nofastforward" | "no-fast-forward" => Ok("noFastForward".into()),
        "squash" => Ok("squash".into()),
        "rebase" => Ok("rebase".into()),
        "rebasemerge" | "rebase-merge" => Ok("rebaseMerge".into()),
        _ => Err(Error(
            "--merge-strategy must be 'noFastForward', 'squash', 'rebase', or 'rebaseMerge'."
                .into(),
        )),
    }
}

/// Shared by `pr create --auto-complete` and `pr auto-complete` to extract and validate the
/// merge-strategy and delete/keep-source-branch options from an already-parsed `MultiValues`.
fn extract_auto_complete_options(values: &mut MultiValues) -> Result<AutoCompleteOptions> {
    let merge_strategy = match values.take("--merge-strategy") {
        Some(value) => normalize_merge_strategy(&value)?,
        None => "noFastForward".into(),
    };
    let delete = values.flags.contains("--delete-source-branch");
    let keep = values.flags.contains("--keep-source-branch");
    if delete && keep {
        return Err(Error(
            "--delete-source-branch and --keep-source-branch may not both be specified.".into(),
        ));
    }
    Ok(AutoCompleteOptions {
        merge_strategy,
        delete_source_branch: !keep,
    })
}

fn parse_pr_auto_complete(args: &[String]) -> Result<CliCommand> {
    let mut values = multi_values(
        args,
        &["--merge-strategy", "--profile"],
        &[],
        &["--delete-source-branch", "--keep-source-branch", "--clear"],
    )?;
    let target = values.target()?;
    let profile = values.take("--profile");
    if values.flags.contains("--clear") {
        if values.options.contains_key("--merge-strategy")
            || values.flags.contains("--delete-source-branch")
            || values.flags.contains("--keep-source-branch")
        {
            return Err(Error(
                "--clear cannot be combined with --merge-strategy, --delete-source-branch, or --keep-source-branch."
                    .into(),
            ));
        }
        return Ok(CliCommand::PrAutoComplete {
            target,
            options: None,
            profile,
        });
    }
    let options = extract_auto_complete_options(&mut values)?;
    Ok(CliCommand::PrAutoComplete {
        target,
        options: Some(options),
        profile,
    })
}

fn parse_pr_checks(args: &[String]) -> Result<CliCommand> {
    let mut values = multi_values(
        args,
        &["--timeout", "--interval", "--profile"],
        &[],
        &["--wait"],
    )?;
    let target = values.target()?;
    let wait = values.flags.contains("--wait");
    let timeout_raw = values.take("--timeout");
    let interval_raw = values.take("--interval");
    if !wait && (timeout_raw.is_some() || interval_raw.is_some()) {
        return Err(Error("--timeout and --interval require --wait.".into()));
    }
    let timeout = match timeout_raw {
        Some(value) => value
            .parse::<u64>()
            .ok()
            .filter(|value| *value > 0)
            .ok_or_else(|| Error("--timeout must be a positive integer of seconds.".into()))?,
        None => 1800,
    };
    let interval = match interval_raw {
        Some(value) => value
            .parse::<u64>()
            .ok()
            .filter(|value| *value >= 5)
            .ok_or_else(|| {
                Error("--interval must be an integer of seconds, 5 or greater.".into())
            })?,
        None => 15,
    };
    Ok(CliCommand::PrChecks {
        target,
        wait,
        timeout,
        interval,
        profile: values.take("--profile"),
    })
}
fn parse_simple(args: &[String], show: bool) -> Result<CliCommand> {
    let mut v = common(args, &["--profile"])?;
    let target = v.target()?;
    let profile = v.take("--profile");
    if show {
        Ok(CliCommand::PrShow { target, profile })
    } else {
        Ok(CliCommand::PrThreads { target, profile })
    }
}
fn parse_pr_vote(args: &[String]) -> Result<CliCommand> {
    let mut v = common(args, &["--vote", "--profile"])?;
    let target = v.target()?;
    let vote = v.required("--vote")?;
    if ![
        "approve",
        "approve-with-suggestions",
        "wait",
        "reject",
        "reset",
    ]
    .contains(&vote.as_str())
    {
        return Err(Error(
            "--vote must be 'approve', 'approve-with-suggestions', 'wait', 'reject', or 'reset'."
                .into(),
        ));
    }
    Ok(CliCommand::PrVote {
        target,
        vote,
        profile: v.take("--profile"),
    })
}
fn parse_pr_thread_status(args: &[String]) -> Result<CliCommand> {
    let mut v = common(args, &["--thread-id", "--status", "--profile"])?;
    let target = v.target()?;
    let thread_id = v.required_positive("--thread-id")?;
    let status = v.required("--status")?;
    if ![
        "active", "fixed", "wontfix", "closed", "bydesign", "pending",
    ]
    .contains(&status.as_str())
    {
        return Err(Error(
            "--status must be 'active', 'fixed', 'wontfix', 'closed', 'bydesign', or 'pending'."
                .into(),
        ));
    }
    Ok(CliCommand::PrThreadStatus {
        target,
        thread_id,
        status,
        profile: v.take("--profile"),
    })
}
fn parse_pr_open(args: &[String]) -> Result<CliCommand> {
    let mut v = common(args, &["--profile"])?;
    if v.positional.is_none() {
        return Err(Error("pr open requires a pull request ID or URL.".into()));
    }
    Ok(CliCommand::PrOpen {
        target: v.target()?,
        profile: v.take("--profile"),
    })
}

fn parse_changes(args: &[String]) -> Result<CliCommand> {
    let mut v = common(args, &["--profile", "--iteration"])?;
    let target = v.target()?;
    let profile = v.take("--profile");
    let iteration = v.positive("--iteration")?;
    Ok(CliCommand::PrChanges {
        target,
        profile,
        iteration,
    })
}
fn parse_pr_attachments(args: &[String]) -> Result<CliCommand> {
    let mut v = common(args, &["--profile"])?;
    Ok(CliCommand::PrAttachments {
        target: v.target()?,
        profile: v.take("--profile"),
    })
}
fn parse_pr_download_attachments(args: &[String]) -> Result<CliCommand> {
    let mut v = common(args, &["--profile", "--name", "--directory", "--output"])?;
    let target = v.target()?;
    let profile = v.take("--profile");
    let name = v.take("--name");
    let destination = match (v.take("--directory"), v.take("--output")) {
        (Some(_), Some(_)) => {
            return Err(Error(
                "pr download-attachments accepts only one of --directory or --output.".into(),
            ));
        }
        (Some(directory), None) => AttachmentDestination::Directory(directory),
        (None, Some(_)) if name.is_none() => {
            return Err(Error(
                "pr download-attachments --output requires --name.".into(),
            ));
        }
        (None, Some(output)) => AttachmentDestination::File(output),
        (None, None) => {
            return Err(Error(
                "pr download-attachments requires --directory PATH or --name NAME --output PATH."
                    .into(),
            ));
        }
    };
    Ok(CliCommand::PrDownloadAttachments {
        target,
        profile,
        name,
        destination,
    })
}
fn parse_checkout(args: &[String], clone: bool) -> Result<CliCommand> {
    let mut v = common(args, &["--profile", "--directory"])?;
    let target = v.target()?;
    let profile = v.take("--profile");
    let directory = v.take("--directory");
    if clone {
        Ok(CliCommand::PrClone {
            target,
            profile,
            directory,
        })
    } else {
        Ok(CliCommand::PrDiff {
            target,
            profile,
            directory,
        })
    }
}
fn parse_comment(args: &[String]) -> Result<CliCommand> {
    let top_level = args
        .iter()
        .filter(|arg| arg.as_str() == "--top-level")
        .count();
    if top_level > 1 {
        return Err(Error(
            "Option '--top-level' may only be specified once.".into(),
        ));
    }
    let has_thread_id = args.iter().any(|arg| arg.as_str() == "--thread-id");
    if has_thread_id && top_level == 1 {
        return Err(Error(
            "pr comment accepts only one of --top-level or --thread-id.".into(),
        ));
    }
    if has_thread_id {
        let mut v = common(
            args,
            &[
                "--profile",
                "--thread-id",
                "--parent-comment-id",
                "--body-file",
            ],
        )?;
        return Ok(CliCommand::PrReplyComment {
            target: v.target()?,
            profile: v.take("--profile"),
            thread_id: v.required_positive("--thread-id")?,
            parent_comment_id: v.positive("--parent-comment-id")?,
            body_file: v.required("--body-file")?,
        });
    }
    if top_level == 1 {
        let args: Vec<String> = args
            .iter()
            .filter(|arg| arg.as_str() != "--top-level")
            .cloned()
            .collect();
        let mut v = common(&args, &["--profile", "--body-file", "--commit"])?;
        let target = v.target()?;
        let profile = v.take("--profile");
        let body_file = v.required("--body-file")?;
        let commit = v.required("--commit")?;
        if !is_commit_sha(&commit) {
            return Err(Error(
                "--commit must be a 40-character hexadecimal commit SHA.".into(),
            ));
        }
        return Ok(CliCommand::PrTopLevelComment {
            target,
            profile,
            body_file,
            commit,
        });
    }
    let mut v = common(
        args,
        &[
            "--profile",
            "--file",
            "--line",
            "--end-line",
            "--side",
            "--body-file",
            "--commit",
            "--iteration",
            "--change-id",
        ],
    )?;
    let target = v.target()?;
    let profile = v.take("--profile");
    let file = v.required("--file")?;
    let line = v.required_positive("--line")?;
    let end_line = v.positive("--end-line")?.unwrap_or(line);
    if end_line < line {
        return Err(Error(
            "--end-line must be greater than or equal to --line.".into(),
        ));
    }
    let side = v.required("--side")?;
    if side != "left" && side != "right" {
        return Err(Error("--side must be 'left' or 'right'.".into()));
    }
    let body_file = v.required("--body-file")?;
    let commit = v.required("--commit")?;
    if !is_commit_sha(&commit) {
        return Err(Error(
            "--commit must be a 40-character hexadecimal commit SHA.".into(),
        ));
    }
    let iteration = v.required_positive("--iteration")?;
    let change_id = v.required_positive("--change-id")?;
    Ok(CliCommand::PrComment {
        target,
        profile,
        file,
        line,
        end_line,
        side,
        body_file,
        commit,
        iteration,
        change_id,
    })
}

fn parse_edit_comment(args: &[String]) -> Result<CliCommand> {
    let mut v = common(
        args,
        &[
            "--profile",
            "--thread-id",
            "--comment-id",
            "--body-file",
            "--expected-body-file",
        ],
    )?;
    Ok(CliCommand::PrEditComment {
        target: v.target()?,
        profile: v.take("--profile"),
        thread_id: v.required_positive("--thread-id")?,
        comment_id: v.required_positive("--comment-id")?,
        body_file: v.required("--body-file")?,
        expected_body_file: v.required("--expected-body-file")?,
    })
}

fn parse_delete_comment(args: &[String]) -> Result<CliCommand> {
    let mut v = common(
        args,
        &[
            "--profile",
            "--thread-id",
            "--comment-id",
            "--expected-body-file",
        ],
    )?;
    Ok(CliCommand::PrDeleteComment {
        target: v.target()?,
        profile: v.take("--profile"),
        thread_id: v.required_positive("--thread-id")?,
        comment_id: v.required_positive("--comment-id")?,
        expected_body_file: v.required("--expected-body-file")?,
    })
}

fn parse_wi_query(args: &[String]) -> Result<CliCommand> {
    let mut v = common(
        args,
        &[
            "--wiql",
            "--wiql-file",
            "--search",
            "--top",
            "--profile",
            "--project",
        ],
    )?;
    if v.positional.is_some() {
        return Err(Error(
            "wi query does not accept a positional argument.".into(),
        ));
    }
    let sources = [
        v.take("--wiql").map(WorkItemQuery::Wiql),
        v.take("--wiql-file").map(WorkItemQuery::WiqlFile),
        v.take("--search").map(WorkItemQuery::Search),
    ];
    let mut sources = sources.into_iter().flatten();
    let query = sources.next().ok_or_else(|| {
        Error("wi query requires exactly one of --wiql, --wiql-file, or --search.".into())
    })?;
    if sources.next().is_some() {
        return Err(Error(
            "wi query requires exactly one of --wiql, --wiql-file, or --search.".into(),
        ));
    }
    let top = v.positive("--top")?.unwrap_or(100);
    Ok(CliCommand::WiQuery {
        query,
        top,
        profile: v.take("--profile"),
        project: v.take("--project"),
    })
}

fn parse_wi_id(args: &[String], command: &str) -> Result<CliCommand> {
    let mut v = common(args, &["--profile", "--project"])?;
    let id = work_item_id(v.positional.take(), command)?;
    let profile = v.take("--profile");
    let project = v.take("--project");
    Ok(match command {
        "show" => CliCommand::WiShow {
            id,
            profile,
            project,
        },
        "comments" => CliCommand::WiComments {
            id,
            profile,
            project,
        },
        "open" => CliCommand::WiOpen {
            id,
            profile,
            project,
        },
        _ => unreachable!(),
    })
}

fn parse_wi_comment(args: &[String]) -> Result<CliCommand> {
    let mut v = common(args, &["--body-file", "--profile", "--project"])?;
    let id = work_item_id(v.positional.take(), "comment")?;
    Ok(CliCommand::WiComment {
        id,
        body_file: v.required("--body-file")?,
        profile: v.take("--profile"),
        project: v.take("--project"),
    })
}

fn parse_wi_create(args: &[String]) -> Result<CliCommand> {
    let mut v = multi_values(
        args,
        &[
            "--type",
            "--title",
            "--description-file",
            "--assign-to",
            "--tags",
            "--priority",
            "--area",
            "--iteration",
            "--profile",
            "--project",
        ],
        &["--field", "--link"],
        &[],
    )?;
    if v.positional.is_some() {
        return Err(Error(
            "wi create does not accept a positional argument.".into(),
        ));
    }
    let priority = match v.take("--priority") {
        None => None,
        Some(value) => match value.parse::<u8>() {
            Ok(n) if (1..=4).contains(&n) => Some(n),
            _ => return Err(Error("--priority must be 1, 2, 3 or 4.".into())),
        },
    };
    let fields = v
        .repeated("--field")
        .iter()
        .map(|raw| parse_field_option(raw))
        .collect::<Result<Vec<_>>>()?;
    let links = parse_work_item_links(v.repeated("--link"), "--link")?;
    Ok(CliCommand::WiCreate {
        work_item_type: v.required("--type")?,
        title: v.required("--title")?,
        description_file: v.take("--description-file"),
        assign_to: v.take("--assign-to"),
        tags: v.take("--tags"),
        priority,
        area: v.take("--area"),
        iteration: v.take("--iteration"),
        fields,
        links,
        profile: v.take("--profile"),
        project: v.take("--project"),
    })
}

fn parse_wi_update(args: &[String]) -> Result<CliCommand> {
    let mut v = multi_values(
        args,
        &[
            "--state",
            "--title",
            "--assign-to",
            "--tags",
            "--description-file",
            "--area",
            "--iteration",
            "--profile",
            "--project",
        ],
        &["--field", "--link", "--remove-link"],
        &[],
    )?;
    let id = work_item_id(v.positional.take(), "update")?;
    let state = v.take("--state");
    let title = v.take("--title");
    let assign_to = v.take("--assign-to");
    let tags = v.take("--tags");
    let description_file = v.take("--description-file");
    let area = v.take("--area");
    let iteration = v.take("--iteration");
    let fields = v
        .repeated("--field")
        .iter()
        .map(|raw| parse_field_option(raw))
        .collect::<Result<Vec<_>>>()?;
    let links = parse_work_item_links(v.repeated("--link"), "--link")?;
    let remove_links = parse_work_item_links(v.repeated("--remove-link"), "--remove-link")?;
    if links.iter().any(|link| remove_links.contains(link)) {
        return Err(Error(
            "The same TYPE:ID may not be passed to both --link and --remove-link.".into(),
        ));
    }
    if state.is_none()
        && title.is_none()
        && assign_to.is_none()
        && tags.is_none()
        && description_file.is_none()
        && area.is_none()
        && iteration.is_none()
        && fields.is_empty()
        && links.is_empty()
        && remove_links.is_empty()
    {
        return Err(Error(
            "wi update requires at least one field option.".into(),
        ));
    }
    Ok(CliCommand::WiUpdate {
        id,
        state,
        title,
        assign_to,
        tags,
        description_file,
        area,
        iteration,
        fields,
        links,
        remove_links,
        profile: v.take("--profile"),
        project: v.take("--project"),
    })
}

fn parse_wi_fields(args: &[String]) -> Result<CliCommand> {
    let mut v = common(args, &["--type", "--profile", "--project"])?;
    if v.positional.is_some() {
        return Err(Error(
            "wi fields does not accept a positional argument.".into(),
        ));
    }
    Ok(CliCommand::WiFields {
        work_item_type: v.required("--type")?,
        profile: v.take("--profile"),
        project: v.take("--project"),
    })
}

fn work_item_id(positional: Option<String>, command: &str) -> Result<i64> {
    let raw = positional.ok_or_else(|| Error(format!("wi {command} requires a work item ID.")))?;
    let id = raw
        .parse::<i64>()
        .map_err(|_| Error("Work item ID must be a positive integer.".into()))?;
    if id <= 0 {
        Err(Error("Work item ID must be a positive integer.".into()))
    } else {
        Ok(id)
    }
}

/// Parses a repeatable `--field REF=VALUE` option, splitting on the first `=`.
fn parse_field_option(raw: &str) -> Result<(String, String)> {
    let Some((reference, value)) = raw.split_once('=') else {
        return Err(Error("--field must be in the form REF=VALUE.".into()));
    };
    if reference.is_empty() {
        return Err(Error("--field reference name must not be empty.".into()));
    }
    if reference.chars().any(|c| c.is_whitespace() || c == '/') {
        return Err(Error(
            "--field reference name must not contain whitespace or '/'.".into(),
        ));
    }
    Ok((reference.to_owned(), value.to_owned()))
}

/// Parses a single `--link`/`--remove-link TYPE:ID` option.
fn parse_work_item_link(raw: &str, flag: &str) -> Result<WorkItemLink> {
    let Some((type_name, id)) = raw.split_once(':') else {
        return Err(Error(format!("{flag} must be in the form TYPE:ID.")));
    };
    let link_type = LinkType::parse(type_name)?;
    let id = id
        .parse::<i64>()
        .ok()
        .filter(|id| *id > 0)
        .ok_or_else(|| Error(format!("{flag} ID must be a positive integer.")))?;
    Ok(WorkItemLink { link_type, id })
}

/// Parses a repeatable `TYPE:ID` option, collapsing duplicate values like `--add-work-item`.
fn parse_work_item_links(raw: Vec<String>, flag: &str) -> Result<Vec<WorkItemLink>> {
    let mut links = Vec::new();
    for value in raw {
        let link = parse_work_item_link(&value, flag)?;
        if !links.contains(&link) {
            links.push(link);
        }
    }
    Ok(links)
}
