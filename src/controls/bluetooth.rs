use super::{Connection, Entry, Problem};
use std::collections::HashSet;
use windows::core::{Result, HSTRING};
use windows::Devices::{Bluetooth::*, Enumeration::*};

fn find(query: HSTRING) -> Result<Vec<DeviceInformation>> {
    let list = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(
        &query,
        None,
        DeviceInformationKind::AssociationEndpoint,
    )?
    .join()?;
    (0..list.Size()?).map(|i| list.GetAt(i)).collect()
}

fn devices(nearby: bool) -> Result<Vec<Entry>> {
    let mut ids = HashSet::new();
    if !nearby {
        for q in [
            BluetoothDevice::GetDeviceSelectorFromConnectionStatus(
                BluetoothConnectionStatus::Connected,
            )?,
            BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(
                BluetoothConnectionStatus::Connected,
            )?,
        ] {
            for d in find(q)? {
                ids.insert(d.Id()?);
            }
        }
    }
    let mut rows = Vec::new();
    for q in [
        BluetoothDevice::GetDeviceSelectorFromPairingState(!nearby)?,
        BluetoothLEDevice::GetDeviceSelectorFromPairingState(!nearby)?,
    ] {
        for d in find(q)? {
            let name = d.Name()?.to_string();
            if name.trim().is_empty() {
                continue;
            }
            let id = d.Id()?;
            let connected = ids.contains(&id);
            if nearby && !d.Pairing()?.CanPair()? {
                continue;
            }
            let action = if nearby {
                Connection::Pair(id.to_string())
            } else {
                Connection::Manage
            };
            rows.push(Entry {
                name,
                connected,
                action,
                profile: None,
                signal: None,
            })
        }
    }
    rows.sort_by_key(|e| (!e.connected, e.name.to_lowercase()));
    Ok(rows)
}

pub fn read(nearby: bool) -> std::result::Result<Vec<Entry>, Problem> {
    devices(nearby).map_err(|_| "Bluetooth-Geräte nicht verfügbar")
}

pub fn pair(id: &str) -> std::result::Result<(), Problem> {
    let attempt = || -> Result<bool> {
        let d = DeviceInformation::CreateFromIdAsyncWithKindAndAdditionalProperties(
            &HSTRING::from(id),
            None,
            DeviceInformationKind::AssociationEndpoint,
        )?
        .join()?;
        let p = d.Pairing()?;
        if p.IsPaired()? {
            return Ok(true);
        }
        if !p.CanPair()? {
            return Ok(false);
        }
        let status = p.PairAsync()?.join()?.Status()?;
        Ok(matches!(
            status,
            DevicePairingResultStatus::Paired | DevicePairingResultStatus::AlreadyPaired
        ))
    };
    if attempt().unwrap_or(false) {
        Ok(())
    } else {
        Err("Nicht gekoppelt · Gerät prüfen")
    }
}
