use clap::{Args, Subcommand};
use std::io::Write;
use std::path::{Path, PathBuf};

#[path = "share/devices.rs"]
mod devices;
#[path = "share/discover.rs"]
mod discover;
#[path = "share/discover_input.rs"]
mod discover_input;
#[path = "share/discover_output.rs"]
mod discover_output;
#[path = "share/discoverable.rs"]
mod discoverable;
#[path = "share/discoverable_input.rs"]
mod discoverable_input;
#[path = "share/discoverable_output.rs"]
mod discoverable_output;
#[path = "share/exec_accounts.rs"]
mod exec_accounts;
#[path = "share/exec_approvals.rs"]
pub(super) mod exec_approvals;
#[path = "share/exec_status.rs"]
mod exec_status;
mod exports;
#[path = "share/grants.rs"]
mod grants;
#[path = "share/host_trash.rs"]
mod host_trash;
#[path = "share/identity_command.rs"]
mod identity_command;
#[path = "share/lan.rs"]
mod lan;
#[path = "share/lifecycle_output.rs"]
pub(super) mod lifecycle_output;
#[path = "share/request_selection.rs"]
pub(super) mod request_selection;
#[path = "share/requests.rs"]
mod requests;
#[path = "share/requests_inbox.rs"]
mod requests_inbox;
#[path = "share/requests_legacy.rs"]
mod requests_legacy;
#[path = "share/requests_policy.rs"]
mod requests_policy;
#[path = "share/requests_support.rs"]
mod requests_support;
#[path = "share/rights_args.rs"]
mod rights_args;
#[path = "share/rooms.rs"]
mod rooms;
#[path = "share/status.rs"]
mod status;

pub(super) use status::status_value;

const MAX_SERVER_BYTES: usize = 16 * 1024;

#[derive(Args)]
pub(super) struct ShareArgs {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "Configure and start the headless Share worker")]
    Configure(ConfigureArgs),
    #[command(about = "Show or change the Share server address and its transport security")]
    Server(ServerArgs),
    #[command(about = "Show this device's Share identity and direct invite code")]
    Identity(identity_command::IdentityArgs),
    #[command(about = "Show worker, connectivity, request, and authorization status")]
    Status(status::StatusArgs),
    #[command(about = "Inspect and decide durable direct access requests")]
    Request(requests::RequestArgs),
    #[command(
        about = "Inspect and revoke direct authorization grants",
        visible_alias = "contacts"
    )]
    Grants(grants::GrantsArgs),
    #[command(about = "Inspect and cancel active or recent remote executions")]
    Exec(exec_status::ExecStatusArgs),
    #[command(
        about = "Manage local folders exported to peers",
        visible_alias = "exports"
    )]
    Export(exports::ExportArgs),
    #[command(
        about = "Create, list, join, leave, rename and remove rooms; admit or block members"
    )]
    Room(rooms::RoomArgs),
    #[command(
        about = "List saved devices and change their settings (connect/open automatically, share back, reset trust)"
    )]
    Device(devices::DeviceArgs),
    #[command(about = "Make this device or a room discoverable by name and PIN for a few minutes")]
    Discoverable(discoverable::DiscoverableArgs),
    #[command(about = "Find discoverable devices or rooms and pair using a PIN")]
    Discover(discover::DiscoverArgs),
    #[command(about = "Refresh or stop the headless Share worker")]
    Worker(WorkerArgs),
    #[command(about = "Local-network presence of paired devices and automatic internet sharing")]
    Lan(lan::LanArgs),
    #[command(about = "List and restore the host trash of devices with write access (Windows)")]
    Trash(host_trash::TrashArgs),
}

const SERVER_HELP: &str = "Server address: host[:port] or wss://host[:port]/path use TLS; \
tcp:// and ws:// need --allow-plaintext; append #sha256=<fingerprint> to pin a self-signed server";

#[derive(Args)]
struct ConfigureArgs {
    #[arg(long, help = SERVER_HELP)]
    server: String,
    #[arg(
        long,
        help = "Allow an unencrypted server (tcp://, ws://): its operator and the network see device names and addresses"
    )]
    allow_plaintext: bool,
    #[arg(long, help = "Persist a device name with the Share identity")]
    device_name: Option<String>,
}

#[derive(Args)]
struct ServerArgs {
    #[command(subcommand)]
    command: Option<ServerCommand>,
}

#[derive(Subcommand)]
enum ServerCommand {
    #[command(about = "Show the configured server and whether it is encrypted")]
    Show,
    #[command(about = "Store a new server address and refresh the worker")]
    Set {
        #[arg(help = SERVER_HELP)]
        server: String,
        #[arg(long, help = "Allow an unencrypted server (tcp://, ws://)")]
        allow_plaintext: bool,
    },
    #[command(about = "Remove the server; paired devices stay reachable on the local network")]
    Clear,
}

#[derive(Args)]
struct WorkerArgs {
    #[command(subcommand)]
    command: WorkerCommand,
}

#[derive(Subcommand)]
enum WorkerCommand {
    #[command(about = "Reload the Share settings in the background worker")]
    Refresh,
    #[command(
        about = "Connect: turn automatic connecting on and start the Share service (\"Verbinden\" in the app)"
    )]
    Start,
    #[command(
        about = "Disconnect: turn automatic connecting off and stop the Share service (\"Trennen\" in the app)"
    )]
    Stop,
}

pub(super) fn run(args: ShareArgs) -> Result<i32, String> {
    match args.command {
        None => status::run(status::StatusArgs::default())?,
        Some(Command::Configure(args)) => configure(args)?,
        Some(Command::Server(args)) => server(args.command.unwrap_or(ServerCommand::Show))?,
        Some(Command::Identity(args)) => identity_command::run(args)?,
        Some(Command::Status(args)) => status::run(args)?,
        Some(Command::Request(args)) => requests::run(args)?,
        Some(Command::Grants(args)) => grants::run(args)?,
        Some(Command::Exec(args)) => exec_status::run(args)?,
        Some(Command::Export(args)) => exports::run(args)?,
        Some(Command::Room(args)) => rooms::run(args)?,
        Some(Command::Device(args)) => devices::run(args)?,
        Some(Command::Trash(args)) => host_trash::run(args)?,
        Some(Command::Discoverable(args)) => discoverable::run(args)?,
        Some(Command::Discover(args)) => return discover::run(args),
        Some(Command::Worker(args)) => worker(args.command)?,
        Some(Command::Lan(args)) => lan::run(args)?,
    }
    Ok(0)
}

fn configure(args: ConfigureArgs) -> Result<(), String> {
    let config = server_input(&args.server, args.allow_plaintext)?;
    let server = config.canonical();
    let mut identity = identity_command::load_with_repair_hint()?;
    if let Some(name) = args.device_name {
        identity.set_device_name(name)?;
    }
    let profiles = checked_profiles()?;
    if !profiles.auto_connect {
        crate::share::ShareProfiles::mutate_persisted(Some(default_home()), |candidate| {
            candidate.auto_connect = true;
            Ok(())
        })?;
    }
    write_atomic(&server_file(), &server)?;
    refresh_required()?;
    println!(
        "Share worker configured for {server} ({})",
        config.security().label()
    );
    Ok(())
}

fn server_file() -> PathBuf {
    crate::support_dirs::app_data_file("share_server.txt")
}

/// An entered address: TLS without scheme, plaintext only when allowed.
fn server_input(
    server: &str,
    allow_plaintext: bool,
) -> Result<crate::share::server_address::SignalServerConfig, String> {
    let config =
        crate::share::server_address::SignalServerConfig::parse_input(server, allow_plaintext)?;
    if config.is_empty() {
        return Err("share server must include at least one endpoint".to_string());
    }
    Ok(config)
}

fn server(command: ServerCommand) -> Result<(), String> {
    match command {
        ServerCommand::Show => {
            let path = server_file();
            if let Some(canonical) = crate::share::migrate_server_file(&path)
                .map_err(|error| format!("rewrite {}: {error}", path.display()))?
            {
                println!("migrated\t{canonical}");
            }
            let stored = match std::fs::read_to_string(&path) {
                Ok(stored) => stored,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
                Err(error) => return Err(format!("read {}: {error}", path.display())),
            };
            let config = crate::share::server_address::SignalServerConfig::parse_stored(&stored)?;
            println!("server\t{}", config.canonical());
            println!("security\t{}", config.security().wire());
            println!("summary\t{}", config.summary());
            if let Some(encrypted) = config.encrypted_alternative() {
                println!("encrypted\t{encrypted}");
                println!(
                    "hint\tVerschlüsselt umstellen: se share server set {encrypted} (der Server braucht ein TLS-Zertifikat für diesen Namen: SE_SHARE_TLS_CERT/SE_SHARE_TLS_KEY; selbst signiert: #sha256=<Fingerabdruck> anhängen)"
                );
            }
        }
        ServerCommand::Set {
            server,
            allow_plaintext,
        } => {
            let config = server_input(&server, allow_plaintext)?;
            write_atomic(&server_file(), &config.canonical())?;
            println!(
                "server\t{}\t{}{}",
                config.canonical(),
                config.security().label(),
                refresh_note()
            );
        }
        ServerCommand::Clear => {
            write_atomic(&server_file(), "")?;
            println!("server\tnone{}", refresh_note());
        }
    }
    Ok(())
}

fn worker(command: WorkerCommand) -> Result<(), String> {
    match command {
        WorkerCommand::Refresh => {
            refresh_required()?;
            println!("Share worker refreshed");
        }
        WorkerCommand::Start => {
            if !checked_profiles()?.auto_connect {
                crate::share::ShareProfiles::mutate_persisted(Some(default_home()), |profiles| {
                    profiles.auto_connect = true;
                    Ok(())
                })?;
            }
            refresh_required()?;
            println!("Share worker started");
        }
        WorkerCommand::Stop => {
            if checked_profiles()?.auto_connect {
                crate::share::ShareProfiles::mutate_persisted(Some(default_home()), |profiles| {
                    profiles.auto_connect = false;
                    Ok(())
                })?;
            }
            crate::daemon::send_share_command(crate::share::ShareCmd::Stop)?;
            println!("Share worker stopped");
        }
    }
    Ok(())
}

pub(super) fn checked_profiles() -> Result<crate::share::ShareProfiles, String> {
    let mut profiles = crate::share::ShareProfiles::load_checked(Some(default_home()))
        .map_err(|error| format!("share profiles: {error}"))?;
    if !profiles.legacy_direct_requests.is_empty() {
        let identity = identity_command::load_with_repair_hint()?;
        profiles = crate::share::refresh_legacy_request_expiry(Some(default_home()), &identity)?;
    }
    Ok(profiles)
}

/// A stored address as the worker reads it (legacy values without scheme
/// are plaintext TCP); returns it with its transport security.
pub(super) fn validate_server(server: &str) -> Result<String, String> {
    let server = server.trim();
    if server.is_empty() {
        return Err("share server must not be empty".to_string());
    }
    if server.len() > MAX_SERVER_BYTES {
        return Err("share server contains invalid or excessive input".to_string());
    }
    let config = crate::share::server_address::SignalServerConfig::parse_stored(server)?;
    if config.is_empty() {
        return Err("share server must include at least one endpoint".to_string());
    }
    Ok(format!("{} ({})", config.canonical(), config.summary()))
}

fn write_atomic(path: &Path, value: &str) -> Result<(), String> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let mut temporary =
        tempfile::NamedTempFile::new_in(parent).map_err(|error| error.to_string())?;
    temporary
        .write_all(value.as_bytes())
        .and_then(|()| temporary.flush())
        .and_then(|()| temporary.as_file().sync_all())
        .map_err(|error| error.to_string())?;
    temporary
        .persist(path)
        .map(|_| ())
        .map_err(|error| error.error.to_string())
}

fn refresh_required() -> Result<(), String> {
    if crate::daemon::refresh_share_worker_checked()? {
        Ok(())
    } else {
        Err(crate::daemon::SHARE_OFF_EN.to_string())
    }
}

pub(super) fn refresh_note() -> String {
    match crate::daemon::refresh_share_worker_checked() {
        Ok(true) => "; share worker refreshed".to_string(),
        Ok(false) => "; share worker inactive".to_string(),
        Err(error) => format!("; share worker refresh unavailable: {error}"),
    }
}

pub(super) fn default_home() -> String {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .to_string_lossy()
        .replace('\\', "/")
}

pub(super) fn default_device_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "Smart Explorer CLI".to_string())
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use crate::cli::Cli;

    const REQUEST_ID: &str = "01234567-89ab-4def-8123-456789abcdef";

    #[test]
    fn parses_durable_request_lifecycle_commands() {
        assert!(Cli::try_parse_from(["se", "share", "request"]).is_ok());
        assert!(Cli::try_parse_from(["se", "share", "request", "accept"]).is_ok());
        assert!(Cli::try_parse_from(["se", "share", "request", "list", "--json"]).is_ok());
        assert!(
            Cli::try_parse_from(["se", "share", "request", "show", REQUEST_ID, "--json"]).is_ok()
        );
        assert!(Cli::try_parse_from(["se", "share", "request", "show"]).is_ok());
        assert!(Cli::try_parse_from([
            "se",
            "share",
            "request",
            "accept",
            REQUEST_ID,
            "--fingerprint",
            "0011",
            "--message",
            "approved",
        ])
        .is_ok());
        assert!(Cli::try_parse_from(["se", "share", "request", "retry", REQUEST_ID]).is_ok());
        assert!(Cli::try_parse_from(["se", "share", "request", "retry"]).is_ok());
        assert!(Cli::try_parse_from(["se", "share", "request", "delete", REQUEST_ID]).is_ok());
        assert!(Cli::try_parse_from(["se", "share", "request", "delete"]).is_ok());
    }

    #[test]
    fn review_task_parses_server_address_commands() {
        for accepted in [
            vec!["se", "share", "server"],
            vec!["se", "share", "server", "show"],
            vec!["se", "share", "server", "set", "share.example"],
            vec![
                "se",
                "share",
                "server",
                "set",
                "tcp://h:1",
                "--allow-plaintext",
            ],
            vec!["se", "share", "server", "clear"],
            vec![
                "se",
                "share",
                "configure",
                "--server",
                "tcp://h:1",
                "--allow-plaintext",
            ],
        ] {
            assert!(
                Cli::try_parse_from(accepted.clone()).is_ok(),
                "failed to parse {accepted:?}"
            );
        }
    }

    #[test]
    fn review_task_plaintext_server_needs_the_flag() {
        assert!(super::server_input("tcp://h:1", false).is_err());
        assert_eq!(
            super::server_input("tcp://h:1", true).unwrap().canonical(),
            "tcp://h:1"
        );
        assert_eq!(
            super::server_input("share.example", false)
                .unwrap()
                .canonical(),
            "wss://share.example:51820"
        );
        // Stored legacy values keep their meaning for `se doctor`.
        assert!(super::validate_server("share.example:51820")
            .unwrap()
            .starts_with("tcp://share.example:51820"));
    }

    #[test]
    fn parses_grant_management_commands() {
        assert!(Cli::try_parse_from(["se", "share", "grants"]).is_ok());
        assert!(Cli::try_parse_from(["se", "share", "grants", "revoke"]).is_ok());
        assert!(Cli::try_parse_from(["se", "share", "grants", "list", "--json"]).is_ok());
        assert!(Cli::try_parse_from([
            "se",
            "share",
            "grants",
            "revoke",
            REQUEST_ID,
            "--fingerprint",
            "0011",
        ])
        .is_ok());
    }

    #[test]
    fn parses_context_free_exec_grant_and_job_commands() {
        for command in [
            vec!["se", "share", "grants", "exec"],
            vec!["se", "share", "grants", "exec", "enable", "--yes"],
            vec!["se", "share", "grants", "exec", "disable"],
            vec!["se", "share", "exec"],
            vec!["se", "share", "exec", "list", "--json"],
            vec!["se", "share", "exec", "history"],
            vec!["se", "share", "exec", "cancel"],
            vec!["se", "share", "exec", "cancel", "abcd"],
            vec!["se", "share", "exec", "show", REQUEST_ID],
        ] {
            assert!(
                Cli::try_parse_from(command.clone()).is_ok(),
                "failed to parse {command:?}"
            );
        }
    }
}
