//! Windows BLE Fast Initiation (`0xFE2C`) advertiser via WinRT
//! `BluetoothLEAdvertisementPublisher`.

use windows::Devices::Bluetooth::Advertisement::{
    BluetoothLEAdvertisement, BluetoothLEAdvertisementDataSection,
    BluetoothLEAdvertisementPublisher, BluetoothLEAdvertisementPublisherStatus as Status,
};
use windows::Storage::Streams::DataWriter;

use crate::quickshare::core::endpoint_info::{
    ble_windows_ad_section, BLE_AD_TYPE_SERVICE_DATA_16,
};
use crate::quickshare::core::types::QsBleMode;

pub struct PlatformBleHandle {
    publisher: BluetoothLEAdvertisementPublisher,
}

impl PlatformBleHandle {
    pub async fn start(mode: QsBleMode) -> Result<Self, String> {
        let payload = ble_windows_ad_section(mode);
        tokio::task::spawn_blocking(move || start_sync(&payload))
            .await
            .map_err(|e| format!("Windows BLE-Task fehlgeschlagen: {e}"))?
    }

    pub(crate) fn released(&self) -> bool {
        self.publisher.Status().is_ok_and(|s| s == Status::Stopped || s == Status::Aborted)
    }

    pub async fn stop(self) {
        if let Err(error) = self.stop_checked().await {
            eprintln!("{error}");
        }
    }

    pub(crate) async fn stop_checked(self) -> Result<(), String> {
        let publisher = self.publisher;
        tokio::task::spawn_blocking(move || publisher.Stop())
            .await
            .map_err(|e| format!("Windows BLE-Stop-Task: {e}"))?
            .map_err(|e| format!("Windows BLE-Werbung beenden: {e}"))
    }
}

fn start_sync(payload: &[u8; 7]) -> Result<PlatformBleHandle, String> {
    let writer = DataWriter::new().map_err(|e| format!("WinRT DataWriter: {e}"))?;
    writer
        .WriteBytes(payload)
        .map_err(|e| format!("WinRT WriteBytes: {e}"))?;
    let buffer = writer
        .DetachBuffer()
        .map_err(|e| format!("WinRT DetachBuffer: {e}"))?;
    let section =
        BluetoothLEAdvertisementDataSection::Create(BLE_AD_TYPE_SERVICE_DATA_16, &buffer)
            .map_err(|e| format!("WinRT BLE-DataSection: {e}"))?;
    let adv = BluetoothLEAdvertisement::new().map_err(|e| format!("WinRT BLE-Adv: {e}"))?;
    adv.DataSections()
        .map_err(|e| format!("WinRT DataSections: {e}"))?
        .Append(&section)
        .map_err(|e| format!("WinRT DataSections.Append: {e}"))?;
    let publisher = BluetoothLEAdvertisementPublisher::Create(&adv)
        .map_err(|e| format!("WinRT BLE-Publisher: {e}"))?;
    // Best-effort legacy advertising; ignore E_NOINTERFACE / errors on Windows 10 < 2004 (B5).
    let _ = publisher.SetUseExtendedAdvertisement(false);
    publisher
        .Start()
        .map_err(|e| format!("WinRT BLE-Publisher Start: {e}"))?;
    Ok(PlatformBleHandle { publisher })
}
