use pane_core::BtDevice;
use windows::core::GUID;
use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice};
use windows::Devices::Enumeration::DeviceInformation;
use windows::Win32::Devices::Bluetooth::{
    BluetoothSetServiceState, BLUETOOTH_DEVICE_INFO, BLUETOOTH_SERVICE_DISABLE,
    BLUETOOTH_SERVICE_ENABLE,
};
use windows::Win32::Foundation::HANDLE;

/// Paired Bluetooth devices (TWS, mouse, keyboard...) with their live connection state.
pub fn list_paired() -> Vec<BtDevice> {
    let mut out = Vec::new();
    let Ok(selector) = BluetoothDevice::GetDeviceSelectorFromPairingState(true) else {
        return out;
    };
    let Some(devices) = DeviceInformation::FindAllAsyncAqsFilter(&selector)
        .ok()
        .and_then(|op| op.get().ok())
    else {
        return out;
    };
    let count = devices.Size().unwrap_or(0);
    for i in 0..count {
        let Ok(info) = devices.GetAt(i) else { continue };
        let id_h = info.Id().unwrap_or_default();
        let name = info.Name().map(|s| s.to_string()).unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let (connected, address) = match BluetoothDevice::FromIdAsync(&id_h)
            .ok()
            .and_then(|op| op.get().ok())
        {
            Some(bd) => (
                bd.ConnectionStatus()
                    .map(|s| s == BluetoothConnectionStatus::Connected)
                    .unwrap_or(false),
                bd.BluetoothAddress().unwrap_or(0),
            ),
            None => (false, 0),
        };
        out.push(BtDevice {
            id: id_h.to_string(),
            name,
            connected,
            address,
        });
    }
    out.sort_by(|a, b| b.connected.cmp(&a.connected).then(a.name.cmp(&b.name)));
    out
}

/// Best-effort connect/disconnect. Windows has no public "disconnect device" API, so this toggles
/// the device's A2DP sink, Hands-Free and HID services through `BluetoothSetServiceState`, which
/// is what third-party tools do. Behaviour depends on the device and its driver.
pub fn set_device_connection(address: u64, connect: bool) -> bool {
    if address == 0 {
        return false;
    }
    let services = [
        GUID::from_u128(0x0000110b_0000_1000_8000_00805f9b34fb), // A2DP sink
        GUID::from_u128(0x0000111e_0000_1000_8000_00805f9b34fb), // Hands-Free
        GUID::from_u128(0x00001124_0000_1000_8000_00805f9b34fb), // HID
    ];
    unsafe {
        let mut info: BLUETOOTH_DEVICE_INFO = std::mem::zeroed();
        info.dwSize = std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32;
        info.Address.Anonymous.ullLong = address;

        let mut ok = false;
        for guid in services.iter() {
            if connect {
                let _ = BluetoothSetServiceState(HANDLE::default(), &info, guid, BLUETOOTH_SERVICE_DISABLE);
                let r = BluetoothSetServiceState(HANDLE::default(), &info, guid, BLUETOOTH_SERVICE_ENABLE);
                ok |= r == 0;
            } else {
                let r = BluetoothSetServiceState(HANDLE::default(), &info, guid, BLUETOOTH_SERVICE_DISABLE);
                ok |= r == 0;
            }
        }
        ok
    }
}
