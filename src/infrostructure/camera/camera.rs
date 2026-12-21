use std::{sync::{atomic::{AtomicBool, Ordering}, Arc}, thread::JoinHandle, time::Duration};
use opencv::videoio::VideoCaptureTrait;
use sal_core::{dbg::Dbg, error::Error};
use sal_sync::{kernel::state::ChangeNotify, services::entity::{Name, Object}, sync::AtomicUsizeOption};
use crate::{arena::{DeviceInfo, SelectedBy}, domain::{Image, Receiver, Sender, channel_unbounded}, infrostructure::arena::{AcDevice, AcSystem}};
use super::camera_conf::CameraConf;
///
/// # Description to the [Camera] class
/// - Connecting to the GigE Vision camera
/// - Receive frames from the `Camera`
pub struct Camera {
    dbg: Dbg,
    name: Name,
    conf: CameraConf,
    send: Sender<Image>,
    recv: Option<Receiver<Image>>,
    suspend: Arc<AtomicBool>,
    meta: Arc<AtomicUsizeOption>,
    exit: Arc<AtomicBool>,
}
//
//
impl Camera {
    ///
    /// Returns [Camera] new instance
    /// - `meta` - Shared frame meta (frame number), copied into every received [Image]
    /// - `conf` - configuration parameters
    pub fn new(meta: Arc<AtomicUsizeOption>, conf: CameraConf) -> Self {
        let dbg = Dbg::new(conf.name.parent(), conf.name.me());
        let (send, recv) = channel_unbounded();
        Self {
            dbg,
            name: conf.name.clone(),
            meta,
            conf,
            send,
            recv: Some(recv),
            suspend: Arc::new(AtomicBool::new(false)),
            exit: Arc::new(AtomicBool::new(false)),
        }
    }
    ///
    /// Returns channel receiver to access frames from the camera
    /// - call `read` to start reading frames from camera
    /// - call `exit` to stop reading and clean up
    pub fn stream(&mut self) -> Receiver<Image> {
        match self.recv.take() {
            Some(recv) => recv,
            None => {
                panic!("{}.stream | Receiver can be returned only once", self.name);
            },
        }
    }
    ///
    /// Returns [DeviceInfo] of the camera selected by [CameraConf] using the following priority:
    /// 1. `conf.mac` - MAC address (case-insensitive, `:` and `-` separators are ignored)
    /// 2. `conf.address` - IP address
    /// 3. `conf.index` - device index in the discovery list
    /// 
    /// Only the first specified selector is used: if it matches no device,
    /// lower priority selectors are not tried.
    fn select_device(
        error: &Error,
        conf: &CameraConf,
        devices: &[DeviceInfo],
    ) -> Result<DeviceInfo, Error> {
        fn with_selected_by(dev: &DeviceInfo, by: SelectedBy) -> DeviceInfo {
            let mut dev = dev.clone();
            dev.selected_by = by;
            dev
        }
        match &conf.mac {
            Some(mac) => devices.iter().find(|dev| normalize_mac(&dev.mac) == normalize_mac(mac))
                .map(|dev| with_selected_by(dev, SelectedBy::Mac))
                .ok_or_else(|| error.err(format!("Can't find device with specified MAC-address '{mac}'"))),
            None => match &conf.address {
                Some(ip) => devices.iter().find(|dev| dev.ip == *ip)
                    .map(|dev| with_selected_by(dev, SelectedBy::Ip))
                    .ok_or_else(|| error.err(format!("Can't find device with specified IP-address '{ip}'"))),
                None => match &conf.index {
                    Some(index) => devices.iter().find(|dev| dev.index == *index)
                        .map(|dev| with_selected_by(dev, SelectedBy::Index))
                        .ok_or_else(|| error.err(format!(
                            "Can't find device with specified index '{index}', possible device indexes: {:?}",
                            devices.iter().map(|d| d.index).collect::<Vec<usize>>()
                        ))),
                    None => Err(error.err("Device mac/ip address or index - is not specified in the camera conf"))
                }
            }
        }
    }
    ///
    /// Receive frames from camera
    /// 
    /// Starts a background thread that discovers devices, selects the camera
    /// according to [CameraConf] (`mac` -> `address` -> `index`) and receives frames.
    /// 
    /// On error or disconnect, discovery and selection are repeated every second
    /// until `exit` is called.
    pub fn read(&self) -> Result<JoinHandle<()>, Error> {
        let dbg = self.dbg.clone();
        let error = Error::new(&dbg, "read");
        let conf = self.conf.clone();
        let send = self.send.clone();
        let suspend = self.suspend.clone();
        let meta = self.meta.clone();
        let exit = self.exit.clone();
        let handle = std::thread::spawn(move || {
            log::info!("{dbg}.read | Start");
            let notify = ChangeNotify::builder(&dbg, NotifyState::None)
                .on(NotifyState::None, |_| {})
                .on(NotifyState::AcSystemNotInitialized, |msg| log::warn!("{dbg}.read | {msg}"))
                .on(NotifyState::AcSystemFailed, |msg| log::warn!("{dbg}.read | {msg}"))
                .on(NotifyState::NoDevicesDetected, |msg| log::warn!("{dbg}.read | {msg}"))
                .on(NotifyState::SelectionError, |msg| log::warn!("{msg}"))
                .on(NotifyState::Disconnected, |msg| log::warn!("{dbg}.read | {msg}"))
                .build();
            let mut ac_system = AcSystem::new(&dbg);
            log::info!("{dbg}.read | Arena SDK: {:?}", ac_system.version().unwrap_or("Unknown version".into()));
            loop {
                match ac_system.run() {
                    Ok(_) => {
                        match ac_system.devices() {
                            Some(devices) => {
                                if devices > 0 {
                                    log::debug!("{}.read | Devices found: {}", dbg, devices);
                                    let mut devices_info = Vec::with_capacity(devices);
                                    for dev in 0..devices {
                                        let device_vendor = ac_system.device_vendor(dev).unwrap_or_else(|err| {
                                            log::warn!("{dbg}.read | Device {dev} | Can't read Vendor, error: {:?}", err);
                                            "Vendor ?".to_string()
                                        });
                                        let device_model = ac_system.device_model(dev).unwrap_or_else(|err| {
                                            log::warn!("{dbg}.read | Device {dev} | Can't read Model, error: {:?}", err);
                                            "Model ?".to_string()
                                        });
                                        let device_serial = ac_system.device_serial(dev).unwrap_or_else(|err| {
                                            log::warn!("{dbg}.read | Device {dev} | Can't read Serial, error: {:?}", err);
                                            "Serial ?".to_string()
                                        });
                                        let device_mac = ac_system.device_mac(dev).unwrap_or_else(|err| {
                                            log::warn!("{dbg}.read | Device {dev} | Can't read MAC, error: {:?}", err);
                                            "MAC ?".to_string()
                                        });
                                        let device_ip = ac_system.device_ip(dev).unwrap_or_else(|err| {
                                            log::warn!("{dbg}.read | Device {dev} | Can't read IP, error: {:?}", err);
                                            "IP ?".to_string()
                                        });
                                        let device_firmware = ac_system.device_firmware(dev).unwrap_or_else(|err| {
                                            log::warn!("{dbg}.read | Device {dev} | Can't read Firmware, error: {:?}", err);
                                            "Firmware ?".to_string()
                                        });
                                        log::debug!(
                                            "{}.read | Device {}: {:?} | {:?} | {:?} | {:?} | {:?} | {:?}",
                                            dbg, dev, device_vendor, device_model, device_serial, device_mac, device_ip, device_firmware,
                                        );
                                        devices_info.push(DeviceInfo { mac: device_mac, ip: device_ip, index: dev, model: device_model, selected_by: Default::default() });
                                    }
                                    match Self::select_device(&error, &conf, &devices_info) {
                                        Ok(info) => {
                                            let meta_ = meta.clone();
                                            let mut device = AcDevice::new(
                                                &dbg,
                                                ac_system.system,
                                                info.index,
                                                &info,
                                                conf.clone(),
                                                Some(suspend.clone()),
                                                meta_,
                                                Some(exit.clone()),
                                            );
                                            let result = device.listen(|frame| {
                                                if let Err(err) = send.send(frame) {
                                                    log::warn!("{}.read | Send Error: {}", dbg, err);
                                                }
                                            });
                                            match result {
                                                Ok(_) => notify.add(NotifyState::None, "".to_string()),
                                                Err(err) => notify.add(NotifyState::Disconnected, err.to_string()),
                                            }
                                        }
                                        Err(err) => notify.add(NotifyState::SelectionError, err.to_string()),
                                    }
                                } else {
                                    notify.add(NotifyState::NoDevicesDetected, "No devices detected on the current network".into());
                                }
                            }
                            None => notify.add(NotifyState::AcSystemNotInitialized, "AcSystem is not initialized".into()),
                        }
                    }
                    Err(err) => notify.add(NotifyState::AcSystemFailed, err.to_string()),
                }
                std::thread::sleep(Duration::from_secs(1));
                if exit.load(Ordering::SeqCst) {
                    break;
                }
                ac_system = AcSystem::new(&dbg);
            }
            log::info!("{}.read | Exit", dbg);
        });
        Ok(handle)
    }
    ///
    /// Receive frames from video file
    #[allow(unused)]
    pub fn from_video(&self, path: impl Into<String>) -> Result<CameraIntoIterator, Error> {
        match opencv::videoio::VideoCapture::from_file(&path.into(), opencv::videoio::CAP_ANY) {
            Ok(mut video) => {
                let mut frames = vec![];
                let mut frame = opencv::core::Mat::default();
                let mut meta = 0;
                while let Ok(result) = video.read(&mut frame) {
                    if result {
                        frames.push(Image::from(frame.clone(), Some(meta)));
                        meta += 1;
                    } else {
                        break;
                    }
                }
                Ok(CameraIntoIterator { frames })
            }
            Err(err) => Err(Error::new(&self.dbg, "from_video").err(err.to_string())),
        }
    }
    ///
    /// Receive frames from path containing image files
    #[allow(unused)]
    pub fn from_images(&self, path: impl Into<String>) -> Result<CameraIntoIterator, Error> {
        let mut frames = vec![];
        let mut meta = 0;
        match std::fs::read_dir(path.into()) {
            Ok(paths) => {
                for path in paths {
                    match path {
                        Ok(path) => {
                            if path.path().is_file() {
                                let path = path.path();
                                let path = path.to_str().ok_or(Error::new(&self.dbg, "from_images").err(format!("Error in path {}", path.display())))?;
                                match Image::load(path, Some(meta)) {
                                    Ok(img) => {
                                        // log::debug!("{}.from_images | Read: {}", self.dbg, path);
                                        frames.push(img);
                                    }
                                    Err(err) => return Err(Error::new(&self.dbg, "from_images").pass(err.to_string())),
                                }
                                meta += 1;
                            }
                        }
                        Err(err) => return Err(Error::new(&self.dbg, "from_images").pass(err.to_string())),
                    }
                }
            }
            Err(err) => return Err(Error::new(&self.dbg, "from_images").pass(err.to_string())),
        }
        Ok(CameraIntoIterator { frames })
    }
    ///
    /// Suspending receiving frames from camera
    pub fn suspend(&self) {
        self.suspend.store(true, Ordering::Release);
        log::debug!("{}.suspend | Suspension mode: ON", self.dbg);
    }
    ///
    /// Resuming receiving frames from camera
    pub fn resume(&self) {
        self.suspend.store(false, Ordering::Release);
        log::debug!("{}.resume | Suspension mode: OFF", self.dbg);
    }
    ///
    /// Sends `Exit` signal to stop reading.
    #[allow(unused)]
    pub fn exit(&self) {
        self.exit.store(true, Ordering::SeqCst);
    }
}
//
//
impl Object for Camera {
    fn name(&self) -> Name {
        self.name.clone()
    }
}
///
/// Camera Iterator
pub struct CameraIntoIterator {
    // camera: Camera,
    frames: Vec<Image>,
}
//
//
impl CameraIntoIterator {
    #[allow(unused)]
    pub fn push_frame(&mut self, frame: Image) {
        self.frames.push(frame);
    }
    fn pop_first(&mut self) -> Option<Image> {
        if self.frames.is_empty() {
            None
        } else {
            Some(self.frames.remove(0))
        }
    }
}
//
//
impl IntoIterator for Camera {
    type Item = Image;
    type IntoIter = CameraIntoIterator;
    fn into_iter(self) -> Self::IntoIter {
        CameraIntoIterator {
            // camera: self,
            frames: vec![] //cv::read_frames_from_file
        }
    }
}
//
//
impl Iterator for CameraIntoIterator {
    type Item = Image;
    fn next(&mut self) -> Option<Self::Item> {
        self.pop_first()
    }
}
///
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Clone, Copy)]
enum NotifyState {
    None,
    AcSystemNotInitialized,
    AcSystemFailed,
    NoDevicesDetected,
    SelectionError,
    Disconnected,
}

/// Returns normalized MAC address: lowercase, without `:` and `-` separators
fn normalize_mac(mac: &str) -> String {
    mac.to_lowercase().replace([':', '-'], "")
}

///
/// Unit tests for device selection
#[cfg(test)]
mod tests {
    use super::*;

    ///
    /// Builds [CameraConf] with the specified device selection lines
    fn camera_conf_from(selection: &str) -> CameraConf {
        let yaml = format!(r#"
    camera Camera1:
        fps: Min
        resolution:
            width: 1200
            height: 800
        {selection}
        pixel-format: BayerBG8
        exposure:
            auto: Off
            time: 5000
        auto-packet-size: true
        channel-packet-size: Min
        resend-packet: false
    "#);
        let value: serde_yaml::Value = serde_yaml::from_str(&yaml).unwrap();
        CameraConf::from_yaml("camera_test", &value)
    }
    fn selected(dev: &DeviceInfo, by: SelectedBy) -> DeviceInfo {
        DeviceInfo { selected_by: by, ..dev.clone() }
    }

    #[test]
    fn camera_select_device() {
        let dbg = Dbg::own("camera_select_device");
        let devices = vec![
            DeviceInfo { mac: "1C:0F:AF:90:A1:71".to_string(), ip: "169.254.114.161".to_string(), index: 0, model: "---".to_string(), selected_by: Default::default() },
            DeviceInfo { mac: "1C:0F:AF:90:A1:72".to_string(), ip: "169.254.114.162".to_string(), index: 1, model: "---".to_string(), selected_by: Default::default() },
        ];
        let test_data = [
            (1, "mac: 1c:0f:af:90:a1:71", Ok(selected(&devices[0], SelectedBy::Mac))),
            (2, "mac: 1C:0F:AF:90:A1:72", Ok(selected(&devices[1], SelectedBy::Mac))),
            (3, "mac: 1c0faf90a171", Ok(selected(&devices[0], SelectedBy::Mac))),
            (4, "address: 169.254.114.162", Ok(selected(&devices[1], SelectedBy::Ip))),
            (5, "index: 1", Ok(selected(&devices[1], SelectedBy::Index))),
            (6, "index: 2", Err(())),
            (7, "mac: 1c:0f:af:90:a1:99", Err(())),
        ];
        let err = Error::new("Camera-test", "camera_select_device");
        for (step, selection, target) in test_data {
            let conf = camera_conf_from(selection);
            let result = Camera::select_device(&err, &conf, &devices);
            log::debug!("{dbg} | step {step} | {selection} => {result:?}");
            match (&target, &result) {
                (Ok(target), Ok(result)) => assert_eq!(result, target, "step {step} | {selection}\nresult: {result:?}\ntarget: {target:?}"),
                (Err(_), Err(_)) => {},
                _ => panic!("step {step} | {selection}\nresult: {result:?}\ntarget: {target:?}"),
            };
        }
        // Если задан MAC, поиск по индексу не выполняется
        let mut conf = camera_conf_from("mac: 1c:0f:af:90:a1:99");
        conf.index = Some(0);
        assert!(Camera::select_device(&err, &conf, &devices).is_err());
        // Если не задан ни mac, ни address, ни index
        let conf = camera_conf_from("# no selection");
        assert!(Camera::select_device(&err, &conf, &devices).is_err());
    }
}