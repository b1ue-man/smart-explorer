//! The rmcp server behind `se mcp`: one stdio connection per agent session.
//! rmcp negotiates either lifecycle (Codex `initialize`, Claude Code
//! `server/discover`) and runs every request on its own task; blocking file,
//! network and IPC work runs on tokio's blocking pool or on job threads.
//!
//! Every call passes the mask layer (plan 2026-11-28, contract 4): its
//! arguments are restored from placeholders before the tool runs, and its
//! result is masked with every active mask list before it leaves.
//!
//! Every call carries its own Project Sync guard (`project_guard.rs`, plan
//! 2026-12-08-project-sync C4, C6 (c)): the write tools check their targets
//! with it, and its hints go before the masked answer. It holds Claude
//! Code's ID of the call for the stop hook's note; tools run in parallel,
//! so the ID travels with the call, never through shared state.
use super::args::Args;
use super::jobs::{Job, JobKind};
use super::project_guard::ProjectGuard;
use super::session::Session;
use super::update_stop::UpdateStop;
use super::{
    call_mark, catalog, cli_tool, exec_tool, file_tools, file_write, grep_tool, job_view,
    mask_layer, masks_tool, patch_tool, project_tool, replace_tool, response, root_tool,
    screen_tool, search_tool, sessions_tool, shell_tool, status_tools, task_view, transfer_tools,
};
use crate::mcp_launcher::{ghost_session_allowed, literal_ghost};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, CancelTaskParams, GetTaskParams,
    GetTaskResult, Implementation, ListToolsResult, PaginatedRequestParams, ServerCapabilities,
    ServerConfig, SubscriptionFilter, Tool,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData as McpError, RoleServer, ServerHandler, ServiceExt};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// How long the end of a session waits for cancelled jobs: one SSH TERM grace
/// period, inside the updater helper's 30-second wait for exiting processes.
const CLOSE_GRACE: Duration = Duration::from_secs(10);

#[derive(Clone)]
struct SeServer {
    session: Arc<Session>,
    tools: Arc<Vec<Tool>>,
}

impl ServerHandler for SeServer {
    fn get_info(&self) -> ServerConfig {
        let instructions = match crate::mcp_launcher::current_runtime() {
            Some(runtime) => format!(
                "{}\nThis process uses immutable runtime {} of installation {} (generation {}). {}",
                catalog::INSTRUCTIONS,
                runtime.contract.runtime_sha256,
                runtime.installation.manifest.installation_id,
                runtime.installation.manifest.generation,
                if crate::mcp_launcher::relayed() {
                    "After a Smart Explorer update the launcher keeps this connection, starts the updated runtime and announces a changed tool list; a call that was running at that moment returns an error and is not repeated. Exception: after project view_ghost a runtime exit ends the connection. Reconnect and resume explicitly with view_id before accessing files."
                } else {
                    "Its tool catalog stays fixed until this MCP process ends. New capabilities require the host to start a new MCP process."
                }
            ),
            None => catalog::INSTRUCTIONS.to_string(),
        };
        let instructions = if crate::mcp_launcher::migration_entry() {
            format!("{instructions}\nThis one-time migration was started through installed se. It uses the normal update-stop contract and will close for an update. Reconnect through the registered launcher after the profile refresh; this connection has no update retention exception.")
        } else {
            instructions
        };
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_tool_list_changed()
                // `shell` and `exec` run in the background as tasks
                // (`task_view.rs`).
                .enable_tasks()
                .build(),
        )
        .with_server_info(
            Implementation::new("smart-explorer", env!("CARGO_PKG_VERSION"))
                .with_title("Smart Explorer"),
        )
        .with_instructions(instructions)
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, McpError> {
        Ok(ListToolsResult::with_all_items(self.tools.as_ref().clone()))
    }

    async fn call_tool(
        &self,
        mut request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        let entered = self.session.targets.view.generation();
        // Page sizes follow what this client keeps inline (`response.rs`).
        response::set_client(context.client_info().as_ref().map(|c| c.name.as_str()));
        if !self.tools.iter().any(|tool| tool.name == request.name) {
            return Err(McpError::invalid_params(
                format!("unknown tool `{}`", request.name),
                None,
            ));
        }
        // After a local command changed the mask store from outside (P5,
        // `shell_tool_guard`), this session serves nothing but the end of its
        // jobs: the agent may have weakened its own masking.
        if let Some(reason) = super::shell_tool_guard::session_lock() {
            if !matches!(request.name.as_ref(), "job_status" | "job_cancel") {
                return Ok(mask_layer::refusal(reason).into());
            }
        }
        // The relay sees only the literal action, before mask restoration.
        let ghost = literal_ghost(&request.name, request.arguments.as_ref());
        // Read masks and restore arguments off the async threads. Fail closed.
        let layer = self.session.masks.clone();
        let name = request.name.to_string();
        let arguments = request.arguments.take();
        let prepared = tokio::task::spawn_blocking(move || layer.prepare(&name, arguments)).await;
        let masks = match prepared {
            Ok(Ok((masks, arguments))) => {
                request.arguments = arguments;
                masks
            }
            Ok(Err(message)) => return Ok(mask_layer::refusal(message).into()),
            Err(error) => {
                return Ok(mask_layer::refusal(format!("mask list worker failed: {error}")).into())
            }
        };
        if request.name == "project" {
            let restored = literal_ghost(&request.name, request.arguments.as_ref());
            let effective = Args::new(request.arguments.as_ref())
                .string("action")
                .is_ok_and(|s| s == "view_ghost");
            let refuse = |reason: &str| -> CallToolResponse {
                mask_layer::finish(&masks, response::error(reason.to_owned())).into()
            };
            if ghost != restored || effective != restored {
                return Ok(refuse("project view_ghost requires a literal, unmasked action"));
            }
            if ghost && !ghost_session_allowed() {
                return Ok(refuse("project view_ghost requires a newer relay. Reconnect."));
            }
        }
        if let Some(refusal) = mask_layer::image_refusal(&masks, &request) {
            return Ok(mask_layer::finish(&masks, response::error(refusal)).into());
        }
        let project = Arc::new(ProjectGuard::new(call_mark::tool_use_id(&context)));
        let result = match dispatch(&self.session, entered, &request, &context, &project).await {
            Ok(CallToolResponse::Complete(result)) => result,
            // A task handle carries no output; its result is masked when
            // `tasks/get` returns it.
            Ok(other) => return Ok(other),
            Err(message) => response::error(message),
        };
        // The hints of the project rules go before the masked answer.
        Ok(project
            .finish(mask_layer::finish(&masks, result), &masks)
            .into())
    }

    async fn get_task(
        &self,
        request: GetTaskParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<GetTaskResult, McpError> {
        let session = self.session.clone();
        tokio::task::spawn_blocking(move || task_view::get(&session, &request.task_id))
            .await
            .map_err(|error| McpError::internal_error(error.to_string(), None))?
            .map_err(|message| McpError::invalid_params(message, None))
    }

    async fn cancel_task(
        &self,
        request: CancelTaskParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<(), McpError> {
        task_view::cancel(&self.session, &request.task_id)
            .map_err(|message| McpError::invalid_params(message, None))
    }

    /// Protocol 2026-07-28 delivers `notifications/tools/list_changed` only on
    /// a `subscriptions/listen` stream (D23). The catalog of a runtime stays
    /// fixed; after an update the launcher relay ends the stream with the old
    /// runtime, the host opens it again on the new one and reads the tool list
    /// anew. Without this the host's listen failed and it kept retrying.
    fn accepted_subscription_filter(
        &self,
        _requested: &SubscriptionFilter,
    ) -> Option<SubscriptionFilter> {
        Some(SubscriptionFilter::builder().tools_list_changed().build())
    }
}

async fn dispatch(
    session: &Arc<Session>,
    entered: super::agent_route::Generation,
    request: &CallToolRequestParams,
    context: &RequestContext<RoleServer>,
    project: &Arc<ProjectGuard>,
) -> Result<CallToolResponse, String> {
    let observation = matches!(
        request.name.as_ref(),
        "job_status" | "job_cancel" | "status"
    ) || (request.name == "sessions"
        && request
            .arguments
            .as_ref()
            .and_then(|a| a.get("action"))
            .and_then(|a| a.as_str())
            == Some("close"));
    let mut operation = if observation {
        None
    } else {
        let guard = crate::mcp_launcher::operation()?;
        let negotiation = session.clone();
        tokio::task::spawn_blocking(move || negotiation.negotiate_runtime())
            .await
            .map_err(|error| format!("runtime negotiation worker failed: {error}"))??;
        guard
    };
    let args = Args::new(request.arguments.as_ref());
    let owned = request.arguments.clone();
    let session_for_work = super::agent_route::admit(session, entered, &request.name, &args)?;
    if matches!(request.name.as_ref(), "shell" | "exec") {
        let shell = request.name == "shell";
        // Claude Code's id of this call: its `PostToolUse` hook waits for the
        // end of a job the answer leaves running (`call_mark.rs`).
        let mark = call_mark::tool_use_id(context);
        let job = start(move || {
            let args = Args::new(owned.as_ref());
            let job = if shell {
                shell_tool::start(&session_for_work, &args)
            } else {
                exec_tool::start(&session_for_work, &args)
            }?;
            if let Some(id) = mark {
                call_mark::attach(&session_for_work.directory, &id, &job);
            }
            Ok(job)
        })
        .await?;
        operation.take();
        return task_view::started_job_response(session, &job, &args, context).await;
    }
    // The write tools check their targets with the call's guard.
    let guard = project.clone();
    let answer = match request.name.as_ref() {
        "status" => blocking_observe(move || status_tools::status(&session_for_work)).await,
        "connections" => blocking(status_tools::connections).await,
        "root" => {
            blocking(move || root_tool::root(&session_for_work, &Args::new(owned.as_ref()))).await
        }
        "list" => {
            blocking(move || file_tools::list(&session_for_work, &Args::new(owned.as_ref()))).await
        }
        "stat" => {
            blocking(move || file_tools::stat(&session_for_work, &Args::new(owned.as_ref()))).await
        }
        "read" => {
            blocking(move || file_tools::read(&session_for_work, &Args::new(owned.as_ref()))).await
        }
        "mkdir" => {
            blocking(move || {
                file_tools::mkdir(&session_for_work, &Args::new(owned.as_ref()), &guard)
            })
            .await
        }
        "remove" => {
            blocking(move || {
                file_tools::remove(&session_for_work, &Args::new(owned.as_ref()), &guard)
            })
            .await
        }
        "write" => {
            blocking(move || {
                file_write::write(&session_for_work, &Args::new(owned.as_ref()), &guard)
            })
            .await
        }
        "edit" => {
            blocking(move || {
                file_write::edit(&session_for_work, &Args::new(owned.as_ref()), &guard)
            })
            .await
        }
        "copy" | "move" => {
            let kind = if request.name == "copy" {
                JobKind::Copy
            } else {
                JobKind::Move
            };
            let job = start(move || {
                transfer_tools::start(&session_for_work, kind, &Args::new(owned.as_ref()), &guard)
            })
            .await?;
            operation.take();
            job_view::started_job_answer(&job, &args, context).await
        }
        "search" => {
            let job =
                start(move || search_tool::start(&session_for_work, &Args::new(owned.as_ref())))
                    .await?;
            operation.take();
            job_view::started_job_answer(&job, &args, context).await
        }
        "grep" => {
            let job =
                start(move || grep_tool::start(&session_for_work, &Args::new(owned.as_ref())))
                    .await?;
            operation.take();
            job_view::started_job_answer(&job, &args, context).await
        }
        "replace" => {
            let job = start(move || {
                replace_tool::start(&session_for_work, &Args::new(owned.as_ref()), &guard)
            })
            .await?;
            operation.take();
            job_view::started_job_answer(&job, &args, context).await
        }
        "apply_patch" => {
            blocking(move || {
                patch_tool::apply_patch(&session_for_work, &Args::new(owned.as_ref()), &guard)
            })
            .await
        }
        "project" => {
            // `start`, `submit` and `resolve` wait (plan C4, C5); the
            // client's cancellation of the call ends their wait.
            let cancel = Arc::new(AtomicBool::new(false));
            let flag = cancel.clone();
            let cancelled = context.ct.clone();
            let watch = tokio::spawn(async move {
                cancelled.cancelled().await;
                flag.store(true, Ordering::SeqCst);
            });
            let work = move || {
                let args = Args::new(owned.as_ref());
                if super::agent_route::view_call(&args) {
                    super::agent_tool::run(&session_for_work, &args, &guard, &cancel)
                } else {
                    project_tool::project(&args, &cancel)
                }
            };
            let answer = blocking(work).await;
            watch.abort();
            answer
        }
        "masks" => {
            blocking(move || masks_tool::masks(&session_for_work, &Args::new(owned.as_ref()))).await
        }
        "screen" => blocking(move || screen_tool::screen(&Args::new(owned.as_ref()))).await,
        "screen_window" => {
            blocking(move || super::screen_window_tool::open(&Args::new(owned.as_ref()))).await
        }
        "tcp_forward" => {
            blocking(move || super::tcp_tool::tcp_forward(&Args::new(owned.as_ref()))).await
        }
        "apps" => blocking(move || super::apps_tool::apps(&Args::new(owned.as_ref()))).await,
        "login" => blocking(move || super::login_tool::login(&Args::new(owned.as_ref()))).await,
        "rdp" => {
            blocking(move || {
                super::rdp_tool::rdp(&Args::new(owned.as_ref()), |target| {
                    crate::daemon::apps_rdp_probe(target, None, || {})
                })
            })
            .await
        }
        "screen_input" => {
            blocking(move || screen_tool::screen_input(&Args::new(owned.as_ref()))).await
        }
        "se" => {
            let job = start(move || cli_tool::start(&session_for_work, &Args::new(owned.as_ref())))
                .await?;
            operation.take();
            job_view::started_job_answer(&job, &args, context).await
        }
        "job_status" => job_view::status_tool(session, &args, context).await,
        "job_input" => job_view::input_tool(session, &args),
        "job_cancel" => job_view::cancel_tool(session, &args, context).await,
        "sessions" => {
            if observation {
                blocking_observe(move || {
                    sessions_tool::sessions(&session_for_work, &Args::new(owned.as_ref()))
                })
                .await
            } else {
                blocking(move || {
                    sessions_tool::sessions(&session_for_work, &Args::new(owned.as_ref()))
                })
                .await
            }
        }
        other => Err(format!("unknown tool `{other}`")),
    };
    answer.map(CallToolResponse::Complete)
}

async fn blocking(
    work: impl FnOnce() -> Result<CallToolResult, String> + Send + 'static,
) -> Result<CallToolResult, String> {
    tokio::task::spawn_blocking(move || {
        let _operation = crate::mcp_launcher::operation()?;
        work()
    })
    .await
    .map_err(|error| format!("tool worker failed: {error}"))?
}

async fn blocking_observe(
    work: impl FnOnce() -> Result<CallToolResult, String> + Send + 'static,
) -> Result<CallToolResult, String> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| format!("status worker failed: {error}"))?
}

async fn start(
    work: impl FnOnce() -> Result<Arc<Job>, String> + Send + 'static,
) -> Result<Arc<Job>, String> {
    tokio::task::spawn_blocking(move || {
        let _operation = crate::mcp_launcher::operation()?;
        work()
    })
    .await
    .map_err(|error| format!("job start failed: {error}"))?
}

/// Runs the server until the client closes standard input or a desktop update
/// asks every `se` process to exit.
pub(super) fn serve() -> Result<i32, String> {
    let protocol = super::os::protect_stdout()
        .map_err(|error| format!("cannot open the MCP protocol channel: {error}"))?;
    #[cfg(debug_assertions)]
    if std::env::var_os("SE_MCP_TEST_STRAY_PRINT").is_some() {
        // Suite probe: this line must reach standard error, not the protocol.
        println!("se mcp test: stray standard output");
    }
    let lifecycle = crate::mcp_launcher::LifecycleWatch::arm()?;
    let stop = UpdateStop::arm();
    let session = Arc::new(Session::open()?);
    crate::cli::plugin::refresh_generated_files();
    // Automatic updates (plan 2026-12-03, E1): at the start and while the
    // session lasts; the launcher relay keeps the host connected meanwhile.
    std::thread::Builder::new()
        .name("se-mcp-auto-update".into())
        .spawn(|| loop {
            crate::updater::auto::spawn_if_due(crate::updater::auto::AutoTrigger::Observer);
            std::thread::sleep(crate::updater::auto::RETRY_STAGED);
        })
        .ok();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_name("se-mcp")
        .build()
        .map_err(|error| format!("cannot start the MCP runtime: {error}"))?;
    let server = SeServer {
        session: session.clone(),
        tools: Arc::new(catalog::tools()),
    };
    let watch_session = session.clone();
    let outcome = runtime.block_on(async move {
        let writer = tokio::fs::File::from_std(protocol);
        let running = server
            .serve((tokio::io::stdin(), writer))
            .await
            .map_err(|error| format!("MCP session did not start: {error}"))?;
        let negotiate_idle=watch_session.clone();
        tokio::task::spawn_blocking(move || {
            if let Err(error)=negotiate_idle.negotiate_runtime() {eprintln!("se mcp: {error}");}
        });
        tokio::select! {
            ended = running.waiting() => ended
                .map(|_| ())
                .map_err(|error| format!("MCP session failed: {error}")),
            () = stop.wait(watch_session, lifecycle) => {
                eprintln!(
                    "{}",
                    if crate::mcp_launcher::relayed() {
                        "se mcp: Smart Explorer is being updated; the launcher continues with the updated runtime unless project view_ghost was requested."
                    } else {
                        "se mcp: Smart Explorer is being updated; this session ends now. Reconnect the MCP server after the update."
                    }
                );
                Ok(())
            }
            signal = super::os::termination()? => super::update_stop::signalled(signal),
        }
    });
    session.close(CLOSE_GRACE);
    super::rdp_shutdown::drain();
    super::login_shutdown::drain();
    runtime.shutdown_timeout(Duration::from_secs(1));
    outcome.map(|()| 0)
}
