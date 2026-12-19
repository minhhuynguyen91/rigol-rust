use crate::types::PortOption;
use std::collections::HashMap;
use std::ptr;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    DIGCF_PRESENT, GUID_DEVCLASS_PORTS, SPDRP_FRIENDLYNAME, SP_DEVINFO_DATA,
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
    SetupDiGetDeviceRegistryPropertyW,
};
use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;

fn friendly_names() -> HashMap<String, String> {
    let mut map = HashMap::new();

    unsafe {
        let dev_info = SetupDiGetClassDevsW(
            &GUID_DEVCLASS_PORTS,
            ptr::null(),
            ptr::null_mut(),
            DIGCF_PRESENT,
        );
        if dev_info == INVALID_HANDLE_VALUE as isize {
            return map;
        }

        let mut index = 0;
        let mut dev_data: SP_DEVINFO_DATA = std::mem::zeroed();
        dev_data.cbSize = std::mem::size_of::<SP_DEVINFO_DATA>() as u32;

        while SetupDiEnumDeviceInfo(dev_info, index, &mut dev_data) != 0 {
            index += 1;
            let mut buf = [0u16; 256];
            let mut required_size = 0u32;

            let ok = SetupDiGetDeviceRegistryPropertyW(
                dev_info,
                &dev_data,
                SPDRP_FRIENDLYNAME,
                ptr::null_mut(),
                buf.as_mut_ptr() as *mut u8,
                (buf.len() * 2) as u32,
                &mut required_size,
            );

            if ok != 0 {
                let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                let friendly = String::from_utf16_lossy(&buf[..len]);

                if let (Some(start), Some(end)) = (friendly.rfind('('), friendly.rfind(')')) {
                    if start < end {
                        let com_name = friendly[start + 1..end].trim().to_string();
                        map.insert(com_name, friendly);
                    }
                }
            }
        }

        SetupDiDestroyDeviceInfoList(dev_info);
    }

    map
}

pub fn scan_ports() -> Vec<PortOption> {
    let names = friendly_names();

    serialport::available_ports()
        .unwrap_or_default()
        .into_iter()
        .map(|p| {
            let label = names
                .get(&p.port_name)
                .cloned()
                .unwrap_or_else(|| p.port_name.clone());

            PortOption {
                port_name: p.port_name,
                label,
            }
        })
        .collect()
}
