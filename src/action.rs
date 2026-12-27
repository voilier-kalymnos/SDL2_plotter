//! What the user can ask the application to do. Menus, keys and gestures
//! are all translated into one of these; `Session::execute_action` is the
//! single place that acts on them.

use crate::plugins::gps_speed::CogMode;
use crate::Mode;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AppAction {
    SetMode(Mode),
    CycleMode,
    ToggleFollow,
    /// Freeze the chart file shown against automatic switching, or release.
    ToggleLock,
    /// One step of chart, each photo source available here, chart again.
    NextPhoto,
    /// From a photo straight back to the chosen chart layer.
    /// Open the chart manager window (the shell's, not the session's).
    OpenChartManager,
    OpenSetup,
    Update,
    OpenWifi,
    OpenKeyboard,
    About,
    Help,
    /// Minimize the SDL window without stopping the application.
    MinimizeWindow,
    FollowOn,
    FollowOff,
    ToggleGoto,
    ClearRoute,
    PreviousWaypoint,
    NextWaypoint,
    Quit,
    ToggleNavigationPanel,
    TogglePypilotPanel,
    ClearTrack,
    ExportRouteGpx,
    ExportTrackGpx,
    ClearWaypoints,
    ExportWaypointsGpx,
    ImportRouteGpx,
    ImportTrackGpx,
    ImportWaypointsGpx,
    AddWaypointAtBoat,
    CreateWaypoint,
    Pan(i32, i32),
    ZoomIn,
    ZoomOut,
    ShowWaypoints,
    HideWaypoints,
    ShowRoute,
    HideRoute,
    ShowTrack,
    HideTrack,
    ShowAis,
    HideAis,
    ToggleAisAlarm,
    /// Course up (true) or north up (false); either ends heading up.
    SetCourseUp(bool),
    /// The chart turns to the boat's heading; north up while there is none.
    SetHeadingUp,
    CycleOrientation,
    /// Centre the chart on the boat (its last position when the fix is
    /// stale) and follow it. Nothing before the first fix.
    CentreOnBoat,
    /// Own-boat bearings in magnetic, or back to true.
    ToggleMagnetic,
    SetCogMode(CogMode),
}

impl AppAction {
    pub fn name(&self) -> &'static str {
        match self {
            Self::SetMode(_) => "SetMode",
            Self::CycleMode => "CycleMode",
            Self::ToggleFollow => "ToggleFollow",
            Self::ToggleLock => "ToggleLock",
            Self::NextPhoto => "NextPhoto",
            Self::OpenChartManager => "OpenChartManager",
            Self::OpenSetup => "OpenSetup",
            Self::Update => "Update",
            Self::OpenWifi => "OpenWifi",
            Self::OpenKeyboard => "OpenKeyboard",
            Self::About => "About",
            Self::Help => "Help",
            Self::MinimizeWindow => "MinimizeWindow",
            Self::FollowOn => "On",
            Self::FollowOff => "Off",
            Self::ToggleGoto => "ToggleGoto",
            Self::ClearRoute => "ClearRoute",
            Self::PreviousWaypoint => "PreviousWaypoint",
            Self::NextWaypoint => "NextWaypoint",
            Self::Quit => "Quit",
            Self::ToggleNavigationPanel => "ToggleNavigationPanel",
            Self::TogglePypilotPanel => "TogglePypilotPanel",
            Self::ClearTrack => "ClearTrack",
            Self::ExportRouteGpx => "ExportRouteGpx",
            Self::ExportTrackGpx => "ExportTrackGpx",
            Self::ClearWaypoints => "ClearWaypoints",
            Self::ExportWaypointsGpx => "ExportWaypointsGpx",
            Self::ImportRouteGpx => "ImportRouteGpx",
            Self::ImportTrackGpx => "ImportTrackGpx",
            Self::ImportWaypointsGpx => "ImportWaypointsGpx",
            Self::AddWaypointAtBoat => "AddWaypointAtBoat",
            Self::CreateWaypoint => "CreateWaypoint",
            Self::Pan(_, _) => "Pan",
            Self::ZoomIn => "ZoomIn",
            Self::ZoomOut => "ZoomOut",
            Self::ShowWaypoints => "ShowWaypoints",
            Self::HideWaypoints => "HideWaypoints",
            Self::ShowRoute => "ShowRoute",
            Self::HideRoute => "HideRoute",
            Self::ShowTrack => "ShowTrack",
            Self::HideTrack => "HideTrack",
            Self::ShowAis => "ShowAis",
            Self::HideAis => "HideAis",
            Self::ToggleAisAlarm => "ToggleAisAlarm",
            Self::SetCourseUp(_) => "SetCourseUp",
            Self::SetHeadingUp => "SetHeadingUp",
            Self::CycleOrientation => "CycleOrientation",
            Self::CentreOnBoat => "CentreOnBoat",
            Self::ToggleMagnetic => "ToggleMagnetic",
            Self::SetCogMode(_) => "SetCogMode",
        }
    }
}
