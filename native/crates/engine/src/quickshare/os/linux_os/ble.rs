//! Linux BLE Fast Initiation (`0xFE2C`) advertiser via async `zbus` BlueZ D-Bus.
//!
//! Strictly avoids `zbus::blocking` inside Tokio (`docs/TODO.md:119`), tries
//! `Type = "broadcast"` with automatic fallback to `Type = "peripheral"`, and
//! unregisters cleanly via explicit async `stop().await` (`B5`).

use std::collections::HashMap;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::{interface, Connection, Proxy};

use crate::quickshare::core::endpoint_info::{ble_service_data, BLE_FAST_INIT_UUID};
use crate::quickshare::core::types::QsBleMode;

const BLUEZ_SERVICE: &str = "org.bluez";
const ADAPTER_IFACE: &str = "org.bluez.Adapter1";
const LE_ADV_MGR_IFACE: &str = "org.bluez.LEAdvertisingManager1";

struct FastInitAdvertisement {
    adv_type: String,
    service_data: Vec<u8>,
}

#[interface(name = "org.bluez.LEAdvertisement1")]
impl FastInitAdvertisement {
    #[zbus(property)]
    fn r#type(&self) -> &str {
        &self.adv_type
    }

    #[zbus(property)]
    fn service_uuids(&self) -> Vec<String> {
        vec![BLE_FAST_INIT_UUID.to_string()]
    }

    #[zbus(property)]
    fn service_data(&self) -> HashMap<String, OwnedValue> {
        let mut map = HashMap::new();
        if let Ok(val) = OwnedValue::try_from(Value::from(self.service_data.clone())) {
            map.insert(BLE_FAST_INIT_UUID.to_string(), val);
        }
        map
    }

    fn release(&self) {}
}

pub struct PlatformBleHandle {
    conn: Connection,
    adapter_path: OwnedObjectPath,
    adv_path: OwnedObjectPath,
}

impl PlatformBleHandle {
    pub async fn start(mode: QsBleMode) -> Result<Self, String> {
        let conn = Connection::system()
            .await
            .map_err(|e| format!("System-D-Bus nicht erreichbar: {e}"))?;
        let adapter_path = find_powered_ble_adapter(&conn).await?;
        let data = ble_service_data(mode).to_vec();

        // Try "broadcast" first, then fall back to "peripheral" (B5).
        match try_register(&conn, &adapter_path, "broadcast", &data).await {
            Ok(adv_path) => Ok(Self {
                conn,
                adapter_path,
                adv_path,
            }),
            Err(first_err) => match try_register(&conn, &adapter_path, "peripheral", &data).await {
                Ok(adv_path) => Ok(Self {
                    conn,
                    adapter_path,
                    adv_path,
                }),
                Err(second_err) => Err(format!(
                    "BlueZ LE-Werbung fehlgeschlagen (broadcast: {first_err}; peripheral: {second_err})"
                )),
            },
        }
    }

    pub async fn stop(self) {
        if let Ok(proxy) = Proxy::new(
            &self.conn,
            BLUEZ_SERVICE,
            self.adapter_path.as_str(),
            LE_ADV_MGR_IFACE,
        )
        .await
        {
            let _: Result<(), _> = proxy
                .call("UnregisterAdvertisement", &(&self.adv_path,))
                .await;
        }
        let _ = self
            .conn
            .object_server()
            .remove::<FastInitAdvertisement, _>(self.adv_path.as_str())
            .await;
    }
}

async fn find_powered_ble_adapter(conn: &Connection) -> Result<OwnedObjectPath, String> {
    let proxy = Proxy::new(
        conn,
        BLUEZ_SERVICE,
        "/",
        "org.freedesktop.DBus.ObjectManager",
    )
    .await
    .map_err(|e| format!("BlueZ ObjectManager-Proxy: {e}"))?;

    type ManagedObjects = HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>>;
    let objects: ManagedObjects = proxy
        .call("GetManagedObjects", &())
        .await
        .map_err(|e| format!("BlueZ GetManagedObjects fehlgeschlagen: {e}"))?;

    for (path, ifaces) in objects {
        if !ifaces.contains_key(LE_ADV_MGR_IFACE) {
            continue;
        }
        let powered = ifaces
            .get(ADAPTER_IFACE)
            .and_then(|props| props.get("Powered"))
            .and_then(|val| bool::try_from(val.clone()).ok())
            .unwrap_or(false);
        if powered {
            return Ok(path);
        }
    }
    Err("Kein eingeschalteter Bluetooth-Adapter mit BLE-Werbung gefunden".into())
}

async fn try_register(
    conn: &Connection,
    adapter_path: &OwnedObjectPath,
    adv_type: &str,
    data: &[u8],
) -> Result<OwnedObjectPath, String> {
    let mut nonce = [0u8; 4];
    let _ = getrandom::getrandom(&mut nonce);
    let path_str = format!(
        "/org/smartexplorer/quickshare/adv/{}_{:08x}",
        adv_type,
        u32::from_be_bytes(nonce)
    );
    let adv_path = OwnedObjectPath::try_from(path_str.as_str())
        .map_err(|e| format!("D-Bus-Pfad ungültig: {e}"))?;

    let adv = FastInitAdvertisement {
        adv_type: adv_type.to_string(),
        service_data: data.to_vec(),
    };
    conn.object_server()
        .at(adv_path.as_str(), adv)
        .await
        .map_err(|e| format!("D-Bus-Objekt registrieren: {e}"))?;

    let proxy = Proxy::new(conn, BLUEZ_SERVICE, adapter_path.as_str(), LE_ADV_MGR_IFACE)
        .await
        .map_err(|e| format!("BlueZ LEAdvertisingManager1-Proxy: {e}"))?;

    let options: HashMap<&str, Value<'_>> = HashMap::new();
    if let Err(err) = proxy
        .call::<_, _, ()>("RegisterAdvertisement", &(&adv_path, options))
        .await
    {
        let _ = conn
            .object_server()
            .remove::<FastInitAdvertisement, _>(adv_path.as_str())
            .await;
        return Err(err.to_string());
    }
    Ok(adv_path)
}
