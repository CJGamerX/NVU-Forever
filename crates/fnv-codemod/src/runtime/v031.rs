//! API 0.3.1 host bindings: the `code-mod-host-v031` world, `input-camera-ext`,
//! `world-builder-ext`, `assets`, and `events-v031`.
//!
//! All 0.1, 0.2, and 0.3 interfaces are mapped onto the existing generated
//! modules so a 0.3.1 store reuses every 0.1/0.2/0.3 host implementation unchanged.

use super::ownership::ScopeError;
use super::{gameplay, types, v02, v03, Data, ErrorCode};
use crate::owned_handles::{HandleError, HandleKind, HandleToken};
use crate::phase2b::{self, BodyVisibility, Phase2bCommand};
use crate::phase3_1_world::{
    validate_asset_request, validate_travel_request, Arrival, AssetBudgetSnapshot, AssetKind,
    AssetRequest, AssetState, EnvironmentKind, EnvironmentSpec, ExtensionEvent, ExtensionEventKind,
    FailureReason, TravelState,
};

#[allow(
    ambiguous_associated_items,
    reason = "WIT terrain-brush-kind::lower matches wasmtime::component::Lower"
)]
mod wit_v031 {
    wasmtime::component::bindgen!({
        path: "../../schemas/codemod/wit-v031",
        world: "code-mod-host-v031",
        exports: { default: async },
        with: {
            "nvforever:api/types@0.1.0": crate::runtime::nvforever::api::types,
            "nvforever:api/log@0.1.0": crate::runtime::nvforever::api::log,
            "nvforever:api/game-time@0.1.0": crate::runtime::nvforever::api::game_time,
            "nvforever:api/random@0.1.0": crate::runtime::nvforever::api::random,
            "nvforever:api/codemod@0.1.0": crate::runtime::nvforever::api::codemod,
            "nvforever:api/forms@0.1.0": crate::runtime::nvforever::api::forms,
            "nvforever:api/refs@0.1.0": crate::runtime::nvforever::api::refs,
            "nvforever:api/actors@0.1.0": crate::runtime::nvforever::api::actors,
            "nvforever:api/inventory@0.1.0": crate::runtime::nvforever::api::inventory,
            "nvforever:api/quests@0.1.0": crate::runtime::nvforever::api::quests,
            "nvforever:api/globals@0.1.0": crate::runtime::nvforever::api::globals,
            "nvforever:api/script@0.1.0": crate::runtime::nvforever::api::script,
            "nvforever:api/storage@0.1.0": crate::runtime::nvforever::api::storage,
            "nvforever:api/events@0.1.0": crate::runtime::nvforever::api::events,
            "nvforever:api/hooks@0.1.0": crate::runtime::nvforever::api::hooks,
            "nvforever:api/config@0.1.0": crate::runtime::nvforever::api::config,
            "nvforever:api/ui@0.1.0": crate::runtime::nvforever::api::ui,
            "nvforever:api/visual-bones@0.1.0": crate::runtime::nvforever::api::visual_bones,
            "nvforever:api/nif-data@0.1.0": crate::runtime::nvforever::api::nif_data,
            "nvforever:api/world-query@0.1.0": crate::runtime::nvforever::api::world_query,
            "nvforever:api/modifier-types@0.2.0": crate::runtime::v02::nvforever::api0_2_0::modifier_types,
            "nvforever:api/mod-scope@0.2.0": crate::runtime::v02::nvforever::api0_2_0::mod_scope,
            "nvforever:api/weather-sky@0.2.0": crate::runtime::v02::nvforever::api0_2_0::weather_sky,
            "nvforever:api/vfx-render@0.2.0": crate::runtime::v02::nvforever::api0_2_0::vfx_render,
            "nvforever:api/audio-3d@0.2.0": crate::runtime::v02::nvforever::api0_2_0::audio_3d,
            "nvforever:api/physics-movement@0.2.0": crate::runtime::v02::nvforever::api0_2_0::physics_movement,
            "nvforever:api/input-camera@0.2.0": crate::runtime::v02::nvforever::api0_2_0::input_camera,
            "nvforever:api/animations@0.2.0": crate::runtime::v02::nvforever::api0_2_0::animations,
            "nvforever:api/spatial-query@0.2.0": crate::runtime::v02::nvforever::api0_2_0::spatial_query,
            "nvforever:api/events-v02@0.2.0": crate::runtime::v02::nvforever::api0_2_0::events_v02,
            "nvforever:api/hud-overlay@0.2.0": crate::runtime::v02::nvforever::api0_2_0::hud_overlay,
            "nvforever:api/combat-pipeline@0.2.0": crate::runtime::v02::nvforever::api0_2_0::combat_pipeline,
            "nvforever:api/content@0.2.0": crate::runtime::v02::nvforever::api0_2_0::content,
            "nvforever:api/ai-patrols@0.2.0": crate::runtime::v02::nvforever::api0_2_0::ai_patrols,
            "nvforever:api/dialogue-audio@0.2.0": crate::runtime::v02::nvforever::api0_2_0::dialogue_audio,
            "nvforever:api/quests-world@0.2.0": crate::runtime::v02::nvforever::api0_2_0::quests_world,
            "nvforever:api/rpg-economy@0.2.0": crate::runtime::v02::nvforever::api0_2_0::rpg_economy,
            "nvforever:api/status-effects@0.2.0": crate::runtime::v02::nvforever::api0_2_0::status_effects,
            "nvforever:api/vehicles@0.2.0": crate::runtime::v02::nvforever::api0_2_0::vehicles,
            "nvforever:api/coop-net@0.3.0": crate::runtime::v03::coop_net,
            "nvforever:api/world-builder@0.3.0": crate::runtime::v03::world_builder,
            "nvforever:api/render-fx@0.3.0": crate::runtime::v03::render_fx,
            "nvforever:api/mod-interop@0.3.0": crate::runtime::v03::mod_interop,
            "nvforever:api/anim-ik@0.3.0": crate::runtime::v03::anim_ik,
            "nvforever:api/ui-menus@0.3.0": crate::runtime::v03::ui_menus,
            "nvforever:api/world-sim@0.3.0": crate::runtime::v03::world_sim,
            "nvforever:api/events-v03@0.3.0": crate::runtime::v03::events_v03,
            "nvforever:api/pad-input@0.3.0": crate::runtime::v03::pad_input,
        },
    });
}

pub(crate) use wit_v031::{CodeModHostV031, CodeModHostV031Pre};
pub(crate) use wit_v031::nvforever::api0_3_1::{
    assets, events_v031, input_camera_ext, world_builder_ext,
};

fn invalid_arg(message: impl Into<String>) -> types::Error {
    gameplay::error(ErrorCode::InvalidArg, message.into())
}

fn denied(message: impl Into<String>) -> types::Error {
    gameplay::error(ErrorCode::Denied, message.into())
}

fn failed(message: impl Into<String>) -> types::Error {
    gameplay::error(ErrorCode::Failed, message.into())
}

fn not_found(message: impl Into<String>) -> types::Error {
    gameplay::error(ErrorCode::NotFound, message.into())
}

fn scope_error(err: ScopeError) -> types::Error {
    match err {
        ScopeError::Retired => gameplay::error(ErrorCode::WrongStage, err.to_string()),
        ScopeError::Layer(_) => invalid_arg(err.to_string()),
        ScopeError::Handle(HandleError::NotFound) => not_found(err.to_string()),
        ScopeError::Handle(
            HandleError::InvalidDependency
            | HandleError::Cycle
            | HandleError::TooManyDependencies,
        ) => invalid_arg(err.to_string()),
        ScopeError::Handle(
            HandleError::OwnerQuota | HandleError::GlobalQuota | HandleError::Exhausted,
        ) => failed(err.to_string()),
    }
}

fn from_wit_body_visibility(v: input_camera_ext::BodyVisibility) -> BodyVisibility {
    match v {
        input_camera_ext::BodyVisibility::Inherit => BodyVisibility::Inherit,
        input_camera_ext::BodyVisibility::HideThirdPerson => BodyVisibility::HideThirdPerson,
        input_camera_ext::BodyVisibility::HideAll => BodyVisibility::HideAll,
    }
}

fn from_wit_asset_kind(k: assets::AssetKind) -> AssetKind {
    match k {
        assets::AssetKind::StaticGltf => AssetKind::StaticGltf,
        assets::AssetKind::SkinnedGltf => AssetKind::SkinnedGltf,
        assets::AssetKind::PcmVoice => AssetKind::PcmVoice,
        assets::AssetKind::Lip => AssetKind::Lip,
    }
}

fn to_wit_failure_reason(r: FailureReason) -> assets::FailureReason {
    match r {
        FailureReason::InvalidAsset => assets::FailureReason::InvalidAsset,
        FailureReason::UnsupportedFormat => assets::FailureReason::UnsupportedFormat,
        FailureReason::Budget => assets::FailureReason::Budget,
        FailureReason::Timeout => assets::FailureReason::Timeout,
        FailureReason::NoSupport => assets::FailureReason::NoSupport,
        FailureReason::NoPath => assets::FailureReason::NoPath,
        FailureReason::Retired => assets::FailureReason::Retired,
        FailureReason::Internal => assets::FailureReason::Internal,
    }
}

fn to_wit_asset_state(s: AssetState) -> assets::AssetState {
    match s {
        AssetState::Queued => assets::AssetState::Queued,
        AssetState::Preparing => assets::AssetState::Preparing,
        AssetState::Uploading => assets::AssetState::Uploading,
        AssetState::Ready => assets::AssetState::Ready,
        AssetState::Cancelled => assets::AssetState::Cancelled,
        AssetState::Failed(r) => assets::AssetState::Failed(to_wit_failure_reason(r)),
    }
}

fn to_wit_budget_snapshot(s: AssetBudgetSnapshot) -> assets::AssetBudgetSnapshot {
    assets::AssetBudgetSnapshot {
        cpu_staging_bytes: s.cpu_staging_bytes,
        gpu_resident_bytes: s.gpu_resident_bytes,
        cpu_staging_cap_bytes: s.cpu_staging_cap_bytes,
        gpu_resident_cap_bytes: s.gpu_resident_cap_bytes,
        pending_jobs: s.pending_jobs,
        pending_job_cap: s.pending_job_cap,
        cache_hits: s.cache_hits,
        budget_denials: s.budget_denials,
    }
}

fn from_wit_env_kind(k: world_builder_ext::EnvironmentKind) -> EnvironmentKind {
    match k {
        world_builder_ext::EnvironmentKind::Interior => EnvironmentKind::Interior,
        world_builder_ext::EnvironmentKind::Exterior => EnvironmentKind::Exterior,
        world_builder_ext::EnvironmentKind::ShelteredExterior => EnvironmentKind::ShelteredExterior,
    }
}

fn to_wit_cell_handle(token: HandleToken) -> v03::world_builder::OwnedHandle {
    v03::world_builder::OwnedHandle {
        token: token.get(),
        kind: v03::world_builder::WorldHandleKind::InteriorCell,
    }
}

fn to_wit_travel_state(s: TravelState) -> world_builder_ext::TravelState {
    match s {
        TravelState::Pending => world_builder_ext::TravelState::Pending,
        TravelState::Committed(Arrival {
            cell,
            feet,
            heading_deg,
        }) => world_builder_ext::TravelState::Committed(world_builder_ext::Arrival {
            cell: to_wit_cell_handle(cell),
            feet: types::Vec3 {
                x: feet[0],
                y: feet[1],
                z: feet[2],
            },
            heading_deg,
        }),
        TravelState::Cancelled => world_builder_ext::TravelState::Cancelled,
        TravelState::Superseded => world_builder_ext::TravelState::Superseded,
        TravelState::Failed(r) => world_builder_ext::TravelState::Failed(to_wit_failure_reason(r)),
    }
}

fn from_wit_event_kind_v031(k: events_v031::ExtensionEventKind) -> ExtensionEventKind {
    match k {
        events_v031::ExtensionEventKind::TravelFinished => ExtensionEventKind::TravelFinished,
        events_v031::ExtensionEventKind::AssetFinished => ExtensionEventKind::AssetFinished,
    }
}

pub(super) fn to_wit_event_v031(ev: &ExtensionEvent) -> events_v031::ExtensionEvent {
    match ev {
        ExtensionEvent::TravelFinished { ticket, state, .. } => {
            events_v031::ExtensionEvent::TravelFinished((
                world_builder_ext::TravelTicket { token: *ticket },
                to_wit_travel_state(*state),
            ))
        }
        ExtensionEvent::AssetFinished { ticket, state, .. } => {
            events_v031::ExtensionEvent::AssetFinished((
                assets::AssetTicket { token: *ticket },
                to_wit_asset_state(*state),
            ))
        }
    }
}

fn parse_cell_handle(handle: v03::world_builder::OwnedHandle) -> Result<HandleToken, types::Error> {
    if handle.kind != v03::world_builder::WorldHandleKind::InteriorCell {
        return Err(invalid_arg("handle is not a world-builder interior-cell handle"));
    }
    HandleToken::new(handle.token).ok_or_else(|| invalid_arg("handle token cannot be 0"))
}

impl Data {
    fn v031_stage(
        &self,
        interface: &str,
        permission: &str,
        is_mutation: bool,
    ) -> Result<(), types::Error> {
        if self.api < crate::ApiVersion::V031 {
            return Err(denied(format!(
                "{interface} requires api = \"0.3.1\" (manifest declares api = \"{}\")",
                self.api.as_str()
            )));
        }
        if self.visual_state.is_some() {
            return Err(gameplay::error(
                ErrorCode::WrongStage,
                format!("{interface} is only available on the gameplay tier"),
            ));
        }
        self.permit(permission)?;
        if is_mutation {
            if self.in_hook {
                return Err(gameplay::error(
                    ErrorCode::WrongStage,
                    format!("{interface} mutation cannot run inside a hook"),
                ));
            }
            if self.in_shutdown {
                return Err(gameplay::error(
                    ErrorCode::WrongStage,
                    format!("{interface} mutation cannot run during shutdown"),
                ));
            }
        }
        Ok(())
    }
}

impl input_camera_ext::Host for Data {
    fn set_camera_layer_with_body(
        &mut self,
        spec: v02::modifier_types::LayerSpec,
        patch: v02::input_camera::CameraLayerPatch,
        visibility: input_camera_ext::BodyVisibility,
    ) -> Result<(), types::Error> {
        self.v031_stage("input-camera-ext", "input.bind", true)?;
        let meta = v02::from_wit_layer_spec(spec)?;
        let mut patch = v02::from_wit_camera_patch(patch);
        patch.body_visibility = from_wit_body_visibility(visibility);
        phase2b::validate_camera_patch(&patch).map_err(invalid_arg)?;
        self.upsert_layer_sentinel(phase2b::TARGET_CAMERA_LAYER, &meta)?;
        let owner = self.scope.owner.clone();
        let load_ordinal = self.load_ordinal();
        self.scope.state().record_phase2b_command(
            &owner,
            Phase2bCommand::SetCameraLayer {
                owner: owner.clone(),
                load_ordinal,
                spec: meta,
                patch: Box::new(patch),
            },
        );
        Ok(())
    }
}

impl assets::Host for Data {
    fn preload(&mut self, request: assets::AssetRequest) -> Result<assets::AssetTicket, types::Error> {
        self.v031_stage("assets", "assets.preload", true)?;
        let req = AssetRequest {
            path: request.path,
            kind: from_wit_asset_kind(request.kind),
        };
        validate_asset_request(&req).map_err(invalid_arg)?;
        let owner = self.scope.owner.clone();
        let host = self
            .scope
            .state()
            .phase3_1_assets()
            .ok_or_else(|| failed("background asset preparation host is unavailable"))?;
        let token = host.preload(&owner, req).map_err(failed)?;
        Ok(assets::AssetTicket { token })
    }

    fn get_status(&mut self, ticket: assets::AssetTicket) -> Result<assets::AssetState, types::Error> {
        self.v031_stage("assets", "assets.preload", false)?;
        if ticket.token == 0 {
            return Err(invalid_arg("asset ticket token cannot be 0"));
        }
        let owner = self.scope.owner.clone();
        let host = self
            .scope
            .state()
            .phase3_1_assets()
            .ok_or_else(|| failed("background asset preparation host is unavailable"))?;
        let state = host.get_status(&owner, ticket.token).map_err(not_found)?;
        Ok(to_wit_asset_state(state))
    }

    fn cancel(&mut self, ticket: assets::AssetTicket) -> Result<bool, types::Error> {
        self.v031_stage("assets", "assets.preload", true)?;
        if ticket.token == 0 {
            return Err(invalid_arg("asset ticket token cannot be 0"));
        }
        let owner = self.scope.owner.clone();
        let host = self
            .scope
            .state()
            .phase3_1_assets()
            .ok_or_else(|| failed("background asset preparation host is unavailable"))?;
        host.cancel(&owner, ticket.token).map_err(not_found)
    }

    fn release(&mut self, ticket: assets::AssetTicket) -> Result<(), types::Error> {
        self.v031_stage("assets", "assets.preload", true)?;
        if ticket.token == 0 {
            return Err(invalid_arg("asset ticket token cannot be 0"));
        }
        let owner = self.scope.owner.clone();
        let host = self
            .scope
            .state()
            .phase3_1_assets()
            .ok_or_else(|| failed("background asset preparation host is unavailable"))?;
        host.release(&owner, ticket.token).map_err(not_found)
    }

    fn budget_snapshot(&mut self) -> Result<assets::AssetBudgetSnapshot, types::Error> {
        self.v031_stage("assets", "assets.preload", false)?;
        let owner = self.scope.owner.clone();
        let host = self
            .scope
            .state()
            .phase3_1_assets()
            .ok_or_else(|| failed("background asset preparation host is unavailable"))?;
        Ok(to_wit_budget_snapshot(host.budget_snapshot(&owner)))
    }
}

impl world_builder_ext::Host for Data {
    fn set_cell_environment(
        &mut self,
        cell: v03::world_builder::OwnedHandle,
        spec: world_builder_ext::EnvironmentSpec,
    ) -> Result<(), types::Error> {
        self.v031_stage("world-builder-ext", "world.build", true)?;
        let token = parse_cell_handle(cell)?;
        let owner = self.scope.owner.clone();
        let host = {
            let state = self.scope.state();
            state
                .handles()
                .get(&owner, token, HandleKind::InteriorCell)
                .map_err(|e| scope_error(ScopeError::Handle(e)))?;
            state
                .phase3b()
                .ok_or_else(|| failed("world-builder host is unavailable"))?
        };
        let env_spec = EnvironmentSpec {
            kind: from_wit_env_kind(spec.kind),
            climate: spec.climate,
        };
        host.set_cell_environment(&owner, token, env_spec)
            .map_err(failed)
    }

    fn request_travel(
        &mut self,
        cell: v03::world_builder::OwnedHandle,
        feet: Option<types::Vec3>,
        heading_deg: Option<f32>,
    ) -> Result<world_builder_ext::TravelTicket, types::Error> {
        self.v031_stage("world-builder-ext", "world.build", true)?;
        let token = parse_cell_handle(cell)?;
        let feet_arr = feet.map(|v| [v.x, v.y, v.z]);
        validate_travel_request(feet_arr, heading_deg).map_err(invalid_arg)?;
        let owner = self.scope.owner.clone();
        let host = {
            let state = self.scope.state();
            state
                .handles()
                .get(&owner, token, HandleKind::InteriorCell)
                .map_err(|e| scope_error(ScopeError::Handle(e)))?;
            state
                .phase3b()
                .ok_or_else(|| failed("world-builder host is unavailable"))?
        };
        let ticket = host
            .request_travel(&owner, token, feet_arr, heading_deg)
            .map_err(failed)?;
        Ok(world_builder_ext::TravelTicket { token: ticket })
    }

    fn travel_status(
        &mut self,
        ticket: world_builder_ext::TravelTicket,
    ) -> Result<world_builder_ext::TravelState, types::Error> {
        self.v031_stage("world-builder-ext", "world.build", false)?;
        if ticket.token == 0 {
            return Err(invalid_arg("travel ticket token cannot be 0"));
        }
        let owner = self.scope.owner.clone();
        let host = self
            .scope
            .state()
            .phase3b()
            .ok_or_else(|| failed("world-builder host is unavailable"))?;
        let state = host.travel_status(&owner, ticket.token).map_err(not_found)?;
        Ok(to_wit_travel_state(state))
    }

    fn cancel_travel(&mut self, ticket: world_builder_ext::TravelTicket) -> Result<bool, types::Error> {
        self.v031_stage("world-builder-ext", "world.build", true)?;
        if ticket.token == 0 {
            return Err(invalid_arg("travel ticket token cannot be 0"));
        }
        let owner = self.scope.owner.clone();
        let host = self
            .scope
            .state()
            .phase3b()
            .ok_or_else(|| failed("world-builder host is unavailable"))?;
        host.cancel_travel(&owner, ticket.token).map_err(not_found)
    }

    fn release_travel(&mut self, ticket: world_builder_ext::TravelTicket) -> Result<(), types::Error> {
        self.v031_stage("world-builder-ext", "world.build", true)?;
        if ticket.token == 0 {
            return Err(invalid_arg("travel ticket token cannot be 0"));
        }
        let owner = self.scope.owner.clone();
        let host = self
            .scope
            .state()
            .phase3b()
            .ok_or_else(|| failed("world-builder host is unavailable"))?;
        host.release_travel(&owner, ticket.token).map_err(not_found)
    }
}

impl events_v031::Host for Data {
    fn subscribe_v031(&mut self, kind: events_v031::ExtensionEventKind) {
        if self.v031_stage("events-v031", "events", true).is_err() {
            return;
        }
        self.extensions.events_v031_mask |= from_wit_event_kind_v031(kind).bit();
    }

    fn unsubscribe_v031(&mut self, kind: events_v031::ExtensionEventKind) {
        if self.v031_stage("events-v031", "events", true).is_err() {
            return;
        }
        self.extensions.events_v031_mask &= !from_wit_event_kind_v031(kind).bit();
    }
}
