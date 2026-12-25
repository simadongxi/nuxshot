#![allow(dead_code)] // host composition grows as each legacy service is migrated.

//! Host-owned provider composition and backend selection.

use super::{
    core::{
        Capability, CaptureRequest, CaptureTarget, CapturedFrame, DisplayInfo, PlatformError,
        SessionKind,
    },
    linux_legacy::LegacyLinuxCapture,
    linux_portal::PortalCapture,
    plugins::CapabilityGrant,
    sdk::{CaptureProvider, ClipboardProvider, DesktopServices, ShortcutProvider},
};

pub struct PlatformServices {
    pub capture: Box<dyn CaptureProvider>,
    pub clipboard: Box<dyn ClipboardProvider>,
    pub shortcuts: Box<dyn ShortcutProvider>,
    pub desktop: Box<dyn DesktopServices>,
}

/// The host-owned capture seam. The editor talks to this wrapper rather than
/// selecting X11, KWin or portal code itself.
pub struct CaptureService {
    provider: Box<dyn CaptureProvider>,
    grant: CapabilityGrant,
    pub selection: BackendSelection,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CaptureAction {
    Desktop,
    Display(String),
    Window(String),
    Area(super::core::Rect),
}

impl CaptureService {
    pub fn linux() -> Self {
        if std::env::var_os("WAYLAND_DISPLAY").is_some()
            && let Ok(provider) = PortalCapture::connect()
        {
            return Self {
                provider: Box::new(provider),
                grant: CapabilityGrant::allow([Capability::ScreenCapture]),
                selection: BackendSelection {
                    id: "linux-portal",
                    reason: "Wayland portal is available",
                },
            };
        }
        Self::legacy_linux()
    }

    pub fn legacy_linux() -> Self {
        Self {
            provider: Box::new(LegacyLinuxCapture),
            grant: CapabilityGrant::allow([Capability::ScreenCapture, Capability::WindowCapture]),
            selection: BackendSelection {
                id: "linux-legacy",
                reason: "compatibility backend",
            },
        }
    }

    pub fn displays(&self) -> Result<Vec<DisplayInfo>, PlatformError> {
        self.provider.displays()
    }

    pub fn capture(&self, request: CaptureRequest) -> Result<CapturedFrame, PlatformError> {
        let capability = match &request.target {
            CaptureTarget::Window(_) => Capability::WindowCapture,
            CaptureTarget::Desktop | CaptureTarget::Display(_) | CaptureTarget::Area(_) => {
                Capability::ScreenCapture
            }
        };
        if !self.grant.allows(capability) {
            return Err(PlatformError::PermissionDenied(capability));
        }
        self.provider.capture(request)
    }

    pub fn execute(&self, action: CaptureAction) -> Result<CapturedFrame, PlatformError> {
        let target = match action {
            CaptureAction::Desktop => CaptureTarget::Desktop,
            CaptureAction::Display(id) => CaptureTarget::Display(id),
            CaptureAction::Window(id) => CaptureTarget::Window(id),
            CaptureAction::Area(rect) => CaptureTarget::Area(rect),
        };
        self.capture(CaptureRequest {
            target,
            include_cursor: false,
            include_decoration: true,
        })
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackendDescriptor {
    pub id: &'static str,
    pub platform: &'static str,
    pub priority: u8,
    pub capabilities: &'static [Capability],
}
impl BackendDescriptor {
    pub fn supports(&self, capability: Capability) -> bool {
        self.capabilities.iter().any(|item| *item == capability)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackendSelection {
    pub id: &'static str,
    pub reason: &'static str,
}
pub fn select_capture_backend(session: SessionKind, portal_available: bool) -> BackendSelection {
    if portal_available && matches!(session, SessionKind::Wayland) {
        BackendSelection {
            id: "linux-portal",
            reason: "Wayland portal is available",
        }
    } else {
        BackendSelection {
            id: "linux-legacy",
            reason: "portal unavailable; using compatibility backend",
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wayland_prefers_portal() {
        assert_eq!(
            select_capture_backend(SessionKind::Wayland, true).id,
            "linux-portal"
        );
    }
    #[test]
    fn portal_is_not_selected_without_wayland() {
        assert_eq!(
            select_capture_backend(SessionKind::X11, true).id,
            "linux-legacy"
        );
    }
}
