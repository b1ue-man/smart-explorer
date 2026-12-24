//! NetworkManager over the system D-Bus (zbus): device lookup, connectivity
//! and DHCP facts, and a dedicated `ipv4.method=shared` profile that turns a
//! router-less link into a NAT+DHCP network for the peers on it.
use std::collections::HashMap;
use std::io;

use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

const DESTINATION: &str = "org.freedesktop.NetworkManager";
const MANAGER_PATH: &str = "/org/freedesktop/NetworkManager";
const MANAGER_IFACE: &str = "org.freedesktop.NetworkManager";
const SETTINGS_PATH: &str = "/org/freedesktop/NetworkManager/Settings";
const SETTINGS_IFACE: &str = "org.freedesktop.NetworkManager.Settings";
const CONNECTION_IFACE: &str = "org.freedesktop.NetworkManager.Settings.Connection";
const DEVICE_IFACE: &str = "org.freedesktop.NetworkManager.Device";
const IP4_CONFIG_IFACE: &str = "org.freedesktop.NetworkManager.IP4Config";
const PROFILE_PREFIX: &str = "Smart Explorer LAN-Uplink (";
const NM_CONNECTIVITY_FULL: u32 = 4;

fn eio(error: impl std::fmt::Display) -> io::Error {
    io::Error::other(error.to_string())
}

pub fn connect() -> io::Result<Connection> {
    Connection::system().map_err(|error| eio(format!("System-D-Bus: {error}")))
}

/// Whether NetworkManager owns its bus name right now.
pub fn available(connection: &Connection) -> io::Result<bool> {
    let dbus = zbus::blocking::fdo::DBusProxy::new(connection).map_err(eio)?;
    dbus.name_has_owner(DESTINATION.try_into().map_err(eio)?)
        .map_err(eio)
}

fn manager(connection: &Connection) -> io::Result<Proxy<'static>> {
    Proxy::new(connection, DESTINATION, MANAGER_PATH, MANAGER_IFACE).map_err(eio)
}

fn proxy<'a>(connection: &Connection, path: &'a str, iface: &'a str) -> io::Result<Proxy<'a>> {
    Proxy::new(connection, DESTINATION, path, iface).map_err(eio)
}

pub fn connectivity_full(connection: &Connection) -> io::Result<bool> {
    let level: u32 = manager(connection)?
        .get_property("Connectivity")
        .map_err(eio)?;
    Ok(level == NM_CONNECTIVITY_FULL)
}

pub fn device_path(connection: &Connection, iface: &str) -> io::Result<Option<OwnedObjectPath>> {
    match manager(connection)?.call::<_, _, OwnedObjectPath>("GetDeviceByIpIface", &(iface,)) {
        Ok(path) => Ok(Some(path)),
        Err(error) => {
            let text = error.to_string();
            if text.contains("UnknownDevice") || text.contains("No device found") {
                Ok(None)
            } else {
                Err(eio(text))
            }
        }
    }
}

/// `Some(true)` when the device holds a DHCPv4 lease, `Some(false)` when NM
/// manages it without one, `None` when NM does not know the device.
pub fn dhcp_lease(connection: &Connection, iface: &str) -> io::Result<Option<bool>> {
    let Some(path) = device_path(connection, iface)? else {
        return Ok(None);
    };
    let device = proxy(connection, path.as_str(), DEVICE_IFACE)?;
    let dhcp: OwnedObjectPath = device.get_property("Dhcp4Config").map_err(eio)?;
    Ok(Some(dhcp.as_str() != "/"))
}

/// The active connection profile id on `iface`, if any.
pub fn active_profile_id(connection: &Connection, iface: &str) -> io::Result<Option<String>> {
    let Some(path) = device_path(connection, iface)? else {
        return Ok(None);
    };
    let device = proxy(connection, path.as_str(), DEVICE_IFACE)?;
    let active: OwnedObjectPath = device.get_property("ActiveConnection").map_err(eio)?;
    if active.as_str() == "/" {
        return Ok(None);
    }
    let active_proxy = proxy(
        connection,
        active.as_str(),
        "org.freedesktop.NetworkManager.Connection.Active",
    )?;
    let id: String = active_proxy.get_property("Id").map_err(eio)?;
    Ok(Some(id))
}

/// IPv4 gateway of the device as NetworkManager sees it (empty = none).
pub fn ip4_gateway(connection: &Connection, iface: &str) -> io::Result<Option<String>> {
    let Some(path) = device_path(connection, iface)? else {
        return Ok(None);
    };
    let device = proxy(connection, path.as_str(), DEVICE_IFACE)?;
    let ip4: OwnedObjectPath = device.get_property("Ip4Config").map_err(eio)?;
    if ip4.as_str() == "/" {
        return Ok(Some(String::new()));
    }
    let config = proxy(connection, ip4.as_str(), IP4_CONFIG_IFACE)?;
    let gateway: String = config.get_property("Gateway").map_err(eio)?;
    Ok(Some(gateway))
}

fn profile_name(iface: &str) -> String {
    format!("{PROFILE_PREFIX}{iface})")
}

fn random_uuid() -> io::Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(eio)?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    ))
}

type Settings = HashMap<String, HashMap<String, OwnedValue>>;

// Private ownership journal, separate from the daemon's start intent (written
// before enable). Keep the UUID across stops, including a crash during AddConnection.
fn owner_path(iface: &str) -> std::path::PathBuf {
    let name: String = iface.bytes().map(|b| format!("{b:02x}")).collect();
    crate::support_dirs::app_data_dir().join(format!("lan_uplink_nm_{name}.uuid"))
}

fn uuid_v4(value: &str) -> bool {
    value.len() == 36 && value.bytes().enumerate().all(|(i, b)| match i {
        8 | 13 | 18 | 23 => b == b'-',
        14 => b == b'4',
        19 => matches!(b, b'8' | b'9' | b'a' | b'b'),
        _ => b.is_ascii_hexdigit(),
    })
}

fn owner(iface: &str) -> io::Result<Option<String>> {
    let path = owner_path(iface);
    match std::fs::symlink_metadata(&path) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(err),
        Ok(meta) if !meta.is_file() || meta.len() != 36 => return Err(eio("Profil-ID ungültig")),
        Ok(_) => {}
    }
    let id = crate::support_dirs::read_private_text(&path, 36).map_err(eio)?;
    if !uuid_v4(&id) {
        return Err(eio("Profil-UUID ungültig"));
    }
    Ok(Some(id))
}

fn matching_uuid(all: &Settings, iface: &str, expected: Option<&str>) -> Option<String> {
    let field = |section: &str, key: &str| {
        String::try_from(all.get(section)?.get(key)?.clone()).ok()
    };
    let uuid = field("connection", "uuid")?;
    (uuid_v4(&uuid)
        && expected.is_none_or(|id| id == uuid.as_str())
        && field("connection", "id")? == profile_name(iface)
        && field("connection", "type")? == "802-3-ethernet"
        && field("connection", "interface-name")? == iface
        && !bool::try_from(all.get("connection")?.get("autoconnect")?.clone()).ok()?
        && field("ipv4", "method")? == "shared"
        && field("ipv6", "method")? == "ignore")
        .then_some(uuid)
}

fn find_profile(
    connection: &Connection,
    iface: &str,
    expected: Option<&str>,
) -> io::Result<Option<(OwnedObjectPath, String)>> {
    let settings = proxy(connection, SETTINGS_PATH, SETTINGS_IFACE)?;
    let paths: Vec<OwnedObjectPath> = settings.call("ListConnections", &()).map_err(eio)?;
    let mut found = None;
    for path in paths {
        let all: Settings = {
            let profile = proxy(connection, path.as_str(), CONNECTION_IFACE)?;
            match profile.call("GetSettings", &()) {
                Ok(all) => all,
                Err(_) => continue,
            }
        };
        if let Some(uuid) = matching_uuid(&all, iface, expected) {
            if found.is_some() {
                return Err(eio("Mehrdeutige LAN-Uplink-Profile; keine Änderung"));
            }
            found = Some((path, uuid));
        }
    }
    Ok(found)
}

/// Create (or reuse) the shared profile for `iface` and activate it.
pub fn enable_shared(connection: &Connection, iface: &str) -> io::Result<()> {
    if !crate::net::valid_adapter_id(iface) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Schnittstellenname ungueltig",
        ));
    }
    let device = device_path(connection, iface)?
        .ok_or_else(|| eio(format!("NetworkManager kennt {iface} nicht")))?;
    let expected = owner(iface)?;
    let existing = find_profile(connection, iface, expected.as_deref())?;
    let uuid = match (&existing, expected) {
        (Some((_, id)), _) => id.clone(),
        (None, Some(id)) => id,
        (None, None) => random_uuid()?,
    };
    crate::support_dirs::write_private_atomic(&owner_path(iface), uuid.as_bytes()).map_err(eio)?;
    let profile = match existing {
        Some((path, _)) => path,
        None => {
            let mut connection_section: HashMap<&str, Value<'_>> = HashMap::new();
            connection_section.insert("id", Value::from(profile_name(iface)));
            connection_section.insert("uuid", Value::from(uuid.clone()));
            connection_section.insert("type", Value::from("802-3-ethernet"));
            connection_section.insert("interface-name", Value::from(iface.to_string()));
            connection_section.insert("autoconnect", Value::from(false));
            let mut ipv4: HashMap<&str, Value<'_>> = HashMap::new();
            ipv4.insert("method", Value::from("shared"));
            let mut ipv6: HashMap<&str, Value<'_>> = HashMap::new();
            ipv6.insert("method", Value::from("ignore"));
            let mut settings: HashMap<&str, HashMap<&str, Value<'_>>> = HashMap::new();
            settings.insert("connection", connection_section);
            settings.insert("ipv4", ipv4);
            settings.insert("ipv6", ipv6);
            let settings_proxy = proxy(connection, SETTINGS_PATH, SETTINGS_IFACE)?;
            settings_proxy
                .call::<_, _, OwnedObjectPath>("AddConnection", &(settings,))
                .map_err(|error| access_error("Profil anlegen", error))?
        }
    };
    let current: Settings = proxy(connection, profile.as_str(), CONNECTION_IFACE)?
        .call("GetSettings", &()).map_err(eio)?;
    if matching_uuid(&current, iface, Some(&uuid)).is_none() {
        return Err(eio("Geändertes Uplink-Profil nicht aktiviert"));
    }
    let specific: OwnedObjectPath = OwnedObjectPath::try_from("/").map_err(eio)?;
    manager(connection)?
        .call::<_, _, OwnedObjectPath>("ActivateConnection", &(profile, device, specific))
        .map_err(|error| access_error("Profil aktivieren", error))?;
    Ok(())
}

/// Deactivate and delete the shared profile so the interface returns to its
/// normal (autoconnect) configuration.
pub fn disable_shared(connection: &Connection, iface: &str) -> io::Result<()> {
    if !crate::net::valid_adapter_id(iface) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Schnittstellenname ungueltig",
        ));
    }
    let expected = owner(iface)?;
    let Some((path, uuid)) = find_profile(connection, iface, expected.as_deref())? else {
        return Ok(());
    };
    if expected.is_none() {
        // Adopt only a unique legacy profile matching every setting we wrote.
        crate::support_dirs::write_private_atomic(&owner_path(iface), uuid.as_bytes()).map_err(eio)?;
    }
    let profile = proxy(connection, path.as_str(), CONNECTION_IFACE)?;
    let current: Settings = profile.call("GetSettings", &()).map_err(eio)?;
    if matching_uuid(&current, iface, Some(&uuid)).is_none() {
        return Err(eio("Geändertes Uplink-Profil nicht entfernt"));
    }
    profile.call("Delete", &()).map_err(|error| access_error("Profil entfernen", error))
}

/// Check the active connection's UUID, not just its non-unique display name.
pub fn shared_active(connection: &Connection, iface: &str) -> io::Result<bool> {
    if active_profile_id(connection, iface)?.as_deref() != Some(profile_name(iface).as_str()) {
        return Ok(false);
    }
    let expected = owner(iface)?;
    let Some((_, uuid)) = find_profile(connection, iface, expected.as_deref())? else {
        return Ok(false);
    };
    let Some(path) = device_path(connection, iface)? else { return Ok(false) };
    let active: OwnedObjectPath = proxy(connection, path.as_str(), DEVICE_IFACE)?
        .get_property("ActiveConnection").map_err(eio)?;
    if active.as_str() == "/" {
        return Ok(false);
    }
    let id: String = proxy(connection, active.as_str(),
        "org.freedesktop.NetworkManager.Connection.Active")?
        .get_property("Uuid").map_err(eio)?;
    Ok(id == uuid)
}

fn access_error(step: &str, error: zbus::Error) -> io::Error {
    let text = error.to_string();
    if text.contains("AccessDenied") || text.contains("not authorized") {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "{step}: polkit verweigert (org.freedesktop.NetworkManager.settings.modify.system / network-control); Einrichtung ausfuehren oder eine polkit-Regel fuer diesen Benutzer anlegen"
            ),
        )
    } else {
        io::Error::other(format!("{step}: {text}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lan_cleanup_task_uuids_are_version_4() {
        let uuid = random_uuid().unwrap();
        assert_eq!(uuid.len(), 36);
        let value = |text: &str| OwnedValue::try_from(Value::from(text.to_owned())).unwrap();
        let mut settings: Settings = HashMap::from([
            ("connection".into(), HashMap::from([
                ("uuid".into(), value(&uuid)),
                ("id".into(), value(&profile_name("eth0"))),
                ("type".into(), value("802-3-ethernet")),
                ("interface-name".into(), value("eth0")),
                ("autoconnect".into(), OwnedValue::from(false)),
            ])),
            ("ipv4".into(), HashMap::from([("method".into(), value("shared"))])),
            ("ipv6".into(), HashMap::from([("method".into(), value("ignore"))])),
        ]);
        assert_eq!(matching_uuid(&settings, "eth0", None), Some(uuid.clone()));
        assert!(matching_uuid(&settings, "eth0", Some(&uuid)).is_some());
        assert!(matching_uuid(&settings, "eth0", Some("foreign")).is_none());
        assert!(matching_uuid(&settings, "eth1", None).is_none());
        settings.get_mut("ipv4").unwrap().insert("method".into(), value("manual"));
        assert!(matching_uuid(&settings, "eth0", Some(&uuid)).is_none());
        assert!(matching_uuid(&settings, "eth0", None).is_none());
        assert_eq!(&uuid[14..15], "4");
        assert!(matches!(&uuid[19..20], "8" | "9" | "a" | "b"));
    }
}
