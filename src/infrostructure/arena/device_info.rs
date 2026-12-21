/// Discovered camera device info, filled during discovery and passed to the selected device
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DeviceInfo {
    /// Device MAC address as reported by Arena SDK, e.g. `1C:0F:AF:90:A1:71`
    pub mac: String,
    /// Device IP address as reported by Arena SDK, e.g. `169.254.114.161`
    pub ip: String,
    /// Device index in the discovery list
    pub index: usize,
    /// Device model name
    pub model: String,
    /// Selection parameter, MAC or IP or index, which was used to identify the device
    pub selected_by: SelectedBy,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SelectedBy {
    Mac,
    Ip,
    Index,
    None,
}
impl Default for SelectedBy {
    fn default() -> Self {
        Self::None
    }
}
impl std::fmt::Display for SelectedBy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SelectedBy::Mac => write!(f, "MAC-address"),
            SelectedBy::Ip => write!(f, "IP-address"),
            SelectedBy::Index => write!(f, "Index"),
            SelectedBy::None => write!(f, "None"),
        }
    }
}
impl std::fmt::Debug for SelectedBy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self}")
    }
}

impl From<&DeviceInfo> for DeviceInfo {
    fn from(device: &DeviceInfo) -> Self {
        DeviceInfo {
            mac: device.mac.clone(),
            ip: device.ip.clone(),
            index: device.index,
            model: device.model.clone(),
            selected_by: device.selected_by,
        }
    }
}
