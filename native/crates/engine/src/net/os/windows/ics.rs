//! Windows Internet Connection Sharing through the `HNetCfg.HNetShare` COM
//! automation object, driven by PowerShell exactly like the existing
//! elevated firewall helper. Enabling/disabling needs administrator rights
//! and therefore runs inside the scheduled-task helper (`uplink_helper.rs`);
//! probing works unelevated.
use std::io;

const ICS_PUBLIC: u8 = 0;
const ICS_PRIVATE: u8 = 1;

fn run_powershell(script: &str) -> io::Result<String> {
    let output = super::uplink_install::powershell(script)?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if output.status.success() {
        Ok(stdout)
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(io::Error::other(if stderr.is_empty() {
            format!("PowerShell beendete mit {}", output.status)
        } else {
            stderr
        }))
    }
}

fn require_guid(id: &str) -> io::Result<String> {
    let id = id.trim();
    if !crate::net::valid_adapter_id(id) || !id.starts_with('{') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Adapter-GUID ist ungueltig",
        ));
    }
    Ok(id.to_uppercase())
}

/// `HNetCfg.HNetShare` reports whether ICS is installed on this edition.
pub fn sharing_installed() -> io::Result<bool> {
    let out = run_powershell(
        "$m = New-Object -ComObject HNetCfg.HNetShare; if ($m.SharingInstalled) { 'yes' } else { 'no' }",
    )?;
    Ok(out.trim() == "yes")
}

/// `Disabled`, `Manual`, `Automatic`, or an error when the ICS service is
/// missing. Reads the Windows Service Control Manager registry key directly
/// without spawning PowerShell.
pub fn shared_access_startup() -> io::Result<String> {
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};
    use winreg::RegKey;
    let key = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(
        r"SYSTEM\CurrentControlSet\Services\SharedAccess",
        KEY_READ,
    )?;
    let start: u32 = key.get_value("Start")?;
    let label = match start {
        0 => "Boot",
        1 => "System",
        2 => "Automatic",
        3 => "Manual",
        4 => "Disabled",
        other => return Err(io::Error::other(format!("Unbekannter SharedAccess-Starttyp {other}"))),
    };
    Ok(label.to_string())
}

fn connection_script(guid: &str, variable: &str) -> String {
    format!(
        "${variable} = $null; foreach ($c in $m.EnumEveryConnection) {{ if ($m.NetConnectionProps.Invoke($c).Guid -eq '{guid}') {{ ${variable} = $c }} }}; \
         if ($null -eq ${variable}) {{ throw 'Netzwerkverbindung {guid} nicht gefunden' }}; \
         ${variable}cfg = $m.INetSharingConfigurationForINetConnection.Invoke(${variable}); "
    )
}

fn enable_script(public_guid: &str, private_guid: &str) -> String {
    format!(
        r#"$ErrorActionPreference = 'Stop'
$m = New-Object -ComObject HNetCfg.HNetShare
if (-not $m.SharingInstalled) {{ throw 'Internetverbindungsfreigabe ist nicht installiert' }}
{}{}
$before = @()
foreach ($c in $m.EnumEveryConnection) {{
    $cfg = $m.INetSharingConfigurationForINetConnection.Invoke($c)
    if ($cfg.SharingEnabled) {{
        $before += [pscustomobject]@{{Guid=$m.NetConnectionProps.Invoke($c).Guid;
            Config=$cfg; Role=[int]$cfg.SharingConnectionType}}
    }}
}}
try {{
    foreach ($old in $before) {{
        if (($old.Guid -eq '{public_guid}' -and $old.Role -eq {ICS_PUBLIC}) -or
            ($old.Guid -eq '{private_guid}' -and $old.Role -eq {ICS_PRIVATE})) {{ continue }}
        if ($old.Config.SharingEnabled) {{ $old.Config.DisableSharing() }}
    }}
    if (-not $pubcfg.SharingEnabled) {{ $pubcfg.EnableSharing({ICS_PUBLIC}) }}
    if (-not $privcfg.SharingEnabled) {{ $privcfg.EnableSharing({ICS_PRIVATE}) }}
    if (-not $pubcfg.SharingEnabled -or $pubcfg.SharingConnectionType -ne {ICS_PUBLIC} -or
        -not $privcfg.SharingEnabled -or $privcfg.SharingConnectionType -ne {ICS_PRIVATE}) {{
        throw 'ICS-Rollen nicht aktiviert'
    }}
    'ok'
}} catch {{
    $failure = $_.Exception.Message
    foreach ($cfg in @($privcfg, $pubcfg)) {{
        try {{ if ($cfg.SharingEnabled) {{ $cfg.DisableSharing() }} }}
        catch {{ $failure += '; ICS-Rollback (deaktivieren): ' + $_.Exception.Message }}
    }}
    # ICS requires the upstream public connection before downstream private roles.
    foreach ($old in ($before | Sort-Object Role)) {{
        try {{
            if (-not $old.Config.SharingEnabled) {{ $old.Config.EnableSharing($old.Role) }}
            if (-not $old.Config.SharingEnabled -or $old.Config.SharingConnectionType -ne $old.Role) {{
                throw 'Vorherige ICS-Rolle nicht aktiv'
            }}
        }} catch {{ $failure += '; ICS-Rollback ' + $old.Guid + ': ' + $_.Exception.Message }}
    }}
    throw $failure
}}"#,
        connection_script(public_guid, "pub"),
        connection_script(private_guid, "priv"),
    )
}

pub fn enable_sharing(public_guid: &str, private_guid: &str) -> io::Result<()> {
    let public_guid = require_guid(public_guid)?;
    let private_guid = require_guid(private_guid)?;
    let script = enable_script(&public_guid, &private_guid);
    let out = run_powershell(&script)?;
    if out.trim().ends_with("ok") {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "ICS-Aktivierung ohne Bestaetigung: {out}"
        )))
    }
}

pub fn disable_sharing(public_guid: &str, private_guid: &str) -> io::Result<()> {
    let public_guid = require_guid(public_guid)?;
    let private_guid = require_guid(private_guid)?;
    let script = format!(
        "$ErrorActionPreference = 'Stop'; $m = New-Object -ComObject HNetCfg.HNetShare; \
         foreach ($c in $m.EnumEveryConnection) {{ $g = $m.NetConnectionProps.Invoke($c).Guid; if ($g -eq '{public_guid}' -or $g -eq '{private_guid}') {{ $cfg = $m.INetSharingConfigurationForINetConnection.Invoke($c); if ($cfg.SharingEnabled) {{ $cfg.DisableSharing() }} }} }}; 'ok'"
    );
    let out = run_powershell(&script)?;
    if out.trim().ends_with("ok") {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "ICS-Deaktivierung ohne Bestaetigung: {out}"
        )))
    }
}

/// Whether the private connection currently has ICS enabled as the private
/// (shared-to) side.
pub fn private_sharing_active(private_guid: &str) -> io::Result<bool> {
    let private_guid = require_guid(private_guid)?;
    let script = format!(
        "$ErrorActionPreference = 'Stop'; $m = New-Object -ComObject HNetCfg.HNetShare; $r = 'no'; \
         foreach ($c in $m.EnumEveryConnection) {{ if ($m.NetConnectionProps.Invoke($c).Guid -eq '{private_guid}') {{ $cfg = $m.INetSharingConfigurationForINetConnection.Invoke($c); if ($cfg.SharingEnabled -and $cfg.SharingConnectionType -eq {ICS_PRIVATE}) {{ $r = 'yes' }} }} }}; $r"
    );
    Ok(run_powershell(&script)?.trim() == "yes")
}

#[cfg(test)]
mod tests {
    #[test]
    fn lan_uplink_ics_snapshots_before_mutation_and_rolls_back_both_roles() {
        let script = super::enable_script("upstream", "private");
        let snapshot = script.find("$before +=").unwrap();
        let mutation = script.find(".DisableSharing()").unwrap();
        let activation = script.find("$privcfg.EnableSharing(1)").unwrap();
        let cleanup = script.find("@($privcfg, $pubcfg)").unwrap();
        let restore = script.find("$old.Config.EnableSharing($old.Role)").unwrap();
        assert!(snapshot < mutation && mutation < activation);
        assert!(activation < cleanup && cleanup < restore);
        assert!(script[restore..].contains("throw $failure"));
    }
}
