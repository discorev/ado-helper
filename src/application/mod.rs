mod auth;
mod output;
mod pipelines;
mod pull_requests;
mod work_items;

use crate::HELP;
use ado_core::{Result, cli::CliCommand, keychain::KeychainStore, profiles::ProfileStore};

pub(crate) struct Application {
    store: ProfileStore,
    keychain: KeychainStore,
}

impl Application {
    pub(crate) fn new() -> Result<Self> {
        Ok(Self {
            store: ProfileStore::new(None)?,
            keychain: KeychainStore,
        })
    }

    pub(crate) fn run(&self, c: CliCommand) -> Result<i32> {
        match c {
            CliCommand::Help => println!("{HELP}"),
            CliCommand::PipelineList {
                name,
                profile,
                project,
            } => self.pipeline_list(name.as_deref(), profile.as_deref(), project.as_deref())?,
            CliCommand::PipelineRuns {
                pipeline,
                branch,
                status,
                result,
                top,
                profile,
                project,
            } => self.pipeline_runs(
                pipeline.as_deref(),
                branch.as_deref(),
                status.as_deref(),
                result.as_deref(),
                top,
                profile.as_deref(),
                project.as_deref(),
            )?,
            CliCommand::PipelineShow {
                target,
                profile,
                project,
            } => self.pipeline_show(target, profile.as_deref(), project.as_deref())?,
            CliCommand::PipelineLog {
                target,
                log_id,
                failed,
                tail,
                profile,
                project,
            } => self.pipeline_log(
                target,
                log_id,
                failed,
                tail,
                profile.as_deref(),
                project.as_deref(),
            )?,
            CliCommand::PipelineTests {
                target,
                all,
                profile,
                project,
            } => self.pipeline_tests(target, all, profile.as_deref(), project.as_deref())?,
            CliCommand::PipelineApprovals {
                pipeline,
                run,
                profile,
                project,
            } => self.pipeline_approvals(
                pipeline.as_deref(),
                run,
                profile.as_deref(),
                project.as_deref(),
            )?,
            CliCommand::PipelineApproval {
                id,
                approve,
                comment,
                profile,
                project,
            } => self.pipeline_approval(
                &id,
                approve,
                &comment,
                profile.as_deref(),
                project.as_deref(),
            )?,
            CliCommand::PipelineOpen {
                target,
                profile,
                project,
            } => self.pipeline_open(target, profile.as_deref(), project.as_deref())?,
            CliCommand::AuthAdd {
                name,
                organization,
                open_browser,
            } => self.auth_add(&name, &organization, open_browser)?,
            CliCommand::AuthUpdate { name, open_browser } => {
                self.auth_update(&name, open_browser)?
            }
            CliCommand::AuthStatus { check } => self.auth_status(check)?,
            CliCommand::AuthRemove { name } => self.auth_remove(&name)?,
            CliCommand::PrQuery {
                status,
                creator,
                reviewer,
                source,
                target,
                top,
                profile,
            } => self.pr_query(
                &status,
                creator.as_deref(),
                reviewer.as_deref(),
                source.as_deref(),
                target.as_deref(),
                top,
                profile.as_deref(),
            )?,
            CliCommand::PrCreate {
                source,
                target,
                title,
                description_file,
                draft,
                reviewers,
                force,
                work_items,
                tags,
                auto_complete,
                profile,
            } => self.pr_create(
                source.as_deref(),
                target.as_deref(),
                &title,
                description_file.as_deref(),
                draft,
                &reviewers,
                force,
                &work_items,
                tags.as_deref(),
                auto_complete.as_ref(),
                profile.as_deref(),
            )?,
            CliCommand::PrUpdate {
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
                profile,
            } => self.pr_update(
                target,
                title.as_deref(),
                description_file.as_deref(),
                status.as_deref(),
                draft,
                &add_reviewers,
                &add_required_reviewers,
                force,
                tags.as_deref(),
                target_branch.as_deref(),
                &add_work_items,
                profile.as_deref(),
            )?,
            CliCommand::PrComplete {
                target,
                merge_strategy,
                delete_source_branch,
                profile,
            } => self.pr_complete(
                target,
                &merge_strategy,
                delete_source_branch,
                profile.as_deref(),
            )?,
            CliCommand::PrAutoComplete {
                target,
                options,
                profile,
            } => self.pr_auto_complete(target, options.as_ref(), profile.as_deref())?,
            CliCommand::PrChecks {
                target,
                wait,
                timeout,
                interval,
                profile,
            } => {
                return self.pr_checks(target, wait, timeout, interval, profile.as_deref());
            }
            CliCommand::PrShow { target, profile } => self.pr_show(target, profile.as_deref())?,
            CliCommand::PrOpen { target, profile } => self.pr_open(target, profile.as_deref())?,
            CliCommand::PrThreads { target, profile } => {
                self.pr_threads(target, profile.as_deref())?
            }
            CliCommand::PrVote {
                target,
                vote,
                profile,
            } => self.pr_vote(target, &vote, profile.as_deref())?,
            CliCommand::PrThreadStatus {
                target,
                thread_id,
                status,
                profile,
            } => self.pr_thread_status(target, thread_id, &status, profile.as_deref())?,
            CliCommand::PrChanges {
                target,
                profile,
                iteration,
            } => self.pr_changes(target, profile.as_deref(), iteration)?,
            CliCommand::PrAttachments { target, profile } => {
                self.pr_attachments(target, profile.as_deref())?
            }
            CliCommand::PrDownloadAttachments {
                target,
                profile,
                name,
                destination,
            } => self.pr_download_attachments(
                target,
                profile.as_deref(),
                name.as_deref(),
                destination,
            )?,
            CliCommand::PrClone {
                target,
                profile,
                directory,
            } => self.pr_clone(target, profile.as_deref(), directory)?,
            CliCommand::PrDiff {
                target,
                profile,
                directory,
            } => self.pr_diff(target, profile.as_deref(), directory)?,
            CliCommand::PrEditComment {
                target,
                profile,
                thread_id,
                comment_id,
                body_file,
                expected_body_file,
            } => self.edit_comment(
                target,
                profile.as_deref(),
                thread_id,
                comment_id,
                &body_file,
                &expected_body_file,
            )?,
            CliCommand::PrDeleteComment {
                target,
                profile,
                thread_id,
                comment_id,
                expected_body_file,
            } => self.delete_comment(
                target,
                profile.as_deref(),
                thread_id,
                comment_id,
                &expected_body_file,
            )?,
            CliCommand::PrReplyComment {
                target,
                profile,
                thread_id,
                parent_comment_id,
                body_file,
            } => self.reply_comment(
                target,
                profile.as_deref(),
                thread_id,
                parent_comment_id,
                &body_file,
            )?,
            CliCommand::PrTopLevelComment {
                target,
                profile,
                body_file,
                commit,
            } => self.top_level_comment(target, profile.as_deref(), &body_file, &commit)?,
            CliCommand::PrComment {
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
            } => self.comment(
                target,
                profile.as_deref(),
                &file,
                line,
                end_line,
                &side,
                &body_file,
                &commit,
                iteration,
                change_id,
            )?,
            CliCommand::WiQuery {
                query,
                top,
                profile,
                project,
            } => self.wi_query(query, top, profile.as_deref(), project.as_deref())?,
            CliCommand::WiShow {
                id,
                profile,
                project,
            } => self.wi_show(id, profile.as_deref(), project.as_deref())?,
            CliCommand::WiComments {
                id,
                profile,
                project,
            } => self.wi_comments(id, profile.as_deref(), project.as_deref())?,
            CliCommand::WiComment {
                id,
                body_file,
                profile,
                project,
            } => self.wi_comment(id, &body_file, profile.as_deref(), project.as_deref())?,
            CliCommand::WiCreate {
                work_item_type,
                title,
                description_file,
                assign_to,
                tags,
                priority,
                area,
                iteration,
                fields,
                links,
                profile,
                project,
            } => self.wi_create(
                &work_item_type,
                &title,
                description_file.as_deref(),
                assign_to.as_deref(),
                tags.as_deref(),
                priority,
                area.as_deref(),
                iteration.as_deref(),
                &fields,
                &links,
                profile.as_deref(),
                project.as_deref(),
            )?,
            CliCommand::WiUpdate {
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
                profile,
                project,
            } => self.wi_update(
                id,
                state.as_deref(),
                title.as_deref(),
                assign_to.as_deref(),
                tags.as_deref(),
                description_file.as_deref(),
                area.as_deref(),
                iteration.as_deref(),
                &fields,
                &links,
                &remove_links,
                profile.as_deref(),
                project.as_deref(),
            )?,
            CliCommand::WiOpen {
                id,
                profile,
                project,
            } => self.wi_open(id, profile.as_deref(), project.as_deref())?,
            CliCommand::WiFields {
                work_item_type,
                profile,
                project,
            } => self.wi_fields(&work_item_type, profile.as_deref(), project.as_deref())?,
        }
        Ok(0)
    }
}
