//! Volume : suit la sortie audio par défaut et prévient la fenêtre à chaque changement.

use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::{
    AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE, EDataFlow, ERole, IMMDeviceEnumerator, IMMNotificationClient,
    IMMNotificationClient_Impl, MMDeviceEnumerator, eConsole, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::{GUID, PCWSTR, Result, implement};

use crate::log;
use crate::util::{Hwnd, WM_APP_AUDIO_DEVICE, WM_APP_VOLUME};

#[implement(IAudioEndpointVolumeCallback)]
struct VolumeEvents {
    hwnd: Hwnd,
}

impl IAudioEndpointVolumeCallback_Impl for VolumeEvents_Impl {
    fn OnNotify(&self, data: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        if let Some(d) = unsafe { data.as_ref() } {
            let level = (d.fMasterVolume.clamp(0.0, 1.0) * 1000.0).round() as usize;
            self.hwnd.post(WM_APP_VOLUME, level, d.bMuted.as_bool() as isize);
        }
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct DeviceEvents {
    hwnd: Hwnd,
}

impl IMMNotificationClient_Impl for DeviceEvents_Impl {
    fn OnDeviceStateChanged(&self, _id: &PCWSTR, _state: DEVICE_STATE) -> Result<()> {
        Ok(())
    }

    fn OnDeviceAdded(&self, _id: &PCWSTR) -> Result<()> {
        Ok(())
    }

    fn OnDeviceRemoved(&self, _id: &PCWSTR) -> Result<()> {
        Ok(())
    }

    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _id: &PCWSTR) -> Result<()> {
        if flow == eRender && role == eConsole {
            self.hwnd.post(WM_APP_AUDIO_DEVICE, 0, 0);
        }
        Ok(())
    }

    fn OnPropertyValueChanged(&self, _id: &PCWSTR, _key: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

pub struct Audio {
    devices: IMMDeviceEnumerator,
    device_events: IMMNotificationClient,
    volume_events: IAudioEndpointVolumeCallback,
    endpoint: Option<IAudioEndpointVolume>,
}

impl Audio {
    pub fn new(hwnd: Hwnd) -> Result<Self> {
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device_events: IMMNotificationClient = DeviceEvents { hwnd }.into();
            devices.RegisterEndpointNotificationCallback(&device_events)?;
            let mut audio = Self {
                devices,
                device_events,
                volume_events: VolumeEvents { hwnd }.into(),
                endpoint: None,
            };
            audio.rebind();
            Ok(audio)
        }
    }

    /// Se rebranche sur la sortie par défaut (appelé quand elle change).
    pub fn rebind(&mut self) {
        self.unbind();
        let r = unsafe {
            self.devices.GetDefaultAudioEndpoint(eRender, eConsole).and_then(|d| {
                let ep: IAudioEndpointVolume = d.Activate(CLSCTX_ALL, None)?;
                ep.RegisterControlChangeNotify(&self.volume_events)?;
                Ok(ep)
            })
        };
        match r {
            Ok(ep) => self.endpoint = Some(ep),
            Err(e) => log!("volume : pas de sortie audio ({e:?})"),
        }
    }

    fn unbind(&mut self) {
        if let Some(ep) = self.endpoint.take() {
            unsafe {
                let _ = ep.UnregisterControlChangeNotify(&self.volume_events);
            }
        }
    }

    /// Niveau (0 à 1) et sourdine.
    pub fn get(&self) -> Option<(f32, bool)> {
        let ep = self.endpoint.as_ref()?;
        unsafe { Some((ep.GetMasterVolumeLevelScalar().ok()?, ep.GetMute().ok()?.as_bool())) }
    }

    pub fn set(&self, level: f32) {
        if let Some(ep) = &self.endpoint {
            unsafe {
                let _ = ep.SetMasterVolumeLevelScalar(level.clamp(0.0, 1.0), &GUID::zeroed());
                if level > 0.0 {
                    let _ = ep.SetMute(false, &GUID::zeroed());
                }
            }
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.unbind();
        unsafe {
            let _ = self.devices.UnregisterEndpointNotificationCallback(&self.device_events);
        }
    }
}
