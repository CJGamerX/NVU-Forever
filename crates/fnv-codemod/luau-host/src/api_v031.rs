// SPDX-License-Identifier: MIT OR Apache-2.0
//! Luau API 0.3.1 extensions (`camera.set_layer_with_body`, `assets`,
//! `world_builder` environment + travel tickets, `events_v031`), installed
//! strictly when `codemod.api-version() == "0.3.1"`.

use crate::api_v02::{multi_err, multi_ok_unit, parse_camera_patch, parse_layer_spec};
use crate::api_v03::{
    checked_f32, checked_u32, extract_world_handle, parse_vec3, vec3_table, wrap_world_handle,
};
use mlua::{
    AnyUserData, Error, Lua, MetaMethod, MultiValue, RegistryKey, Result, Table, UserData,
    UserDataMethods, Value,
};
use nvforever_codemod::v031::{
    assets, events_v031, input_camera_ext, world_builder_ext, Arrival, AssetBudgetSnapshot,
    AssetKind, AssetRequest, AssetState, AssetTicket, BodyVisibility, EnvironmentKind,
    EnvironmentSpec, ExtensionEvent, ExtensionEventKind, FailureReason, TravelState, TravelTicket,
};
use std::cell::RefCell;
use std::collections::BTreeMap;

const MAX_CACHED_TICKETS: usize = 4096;

#[derive(Clone, Copy)]
struct AssetTicketHandle(AssetTicket);

impl UserData for AssetTicketHandle {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::Eq, |_, this, other: AnyUserData| {
            Ok(other
                .borrow::<Self>()
                .is_ok_and(|rhs| this.0.token == rhs.0.token))
        });
    }
}

#[derive(Clone, Copy)]
struct TravelTicketHandle(TravelTicket);

impl UserData for TravelTicketHandle {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::Eq, |_, this, other: AnyUserData| {
            Ok(other
                .borrow::<Self>()
                .is_ok_and(|rhs| this.0.token == rhs.0.token))
        });
    }
}

thread_local! {
    static ASSET_TICKET_CACHE: RefCell<BTreeMap<u64, RegistryKey>> = const { RefCell::new(BTreeMap::new()) };
    static TRAVEL_TICKET_CACHE: RefCell<BTreeMap<u64, RegistryKey>> = const { RefCell::new(BTreeMap::new()) };
}

pub fn clear_ticket_caches(lua: Option<&Lua>) {
    ASSET_TICKET_CACHE.with_borrow_mut(|cache| {
        if let Some(lua) = lua {
            for (_, key) in std::mem::take(cache) {
                let _ = lua.remove_registry_value(key);
            }
        } else {
            cache.clear();
        }
    });
    TRAVEL_TICKET_CACHE.with_borrow_mut(|cache| {
        if let Some(lua) = lua {
            for (_, key) in std::mem::take(cache) {
                let _ = lua.remove_registry_value(key);
            }
        } else {
            cache.clear();
        }
    });
}

fn cache_asset_ticket_value(lua: &Lua, ticket: AssetTicket) -> Result<Value> {
    if let Some(val) = ASSET_TICKET_CACHE.with_borrow(|cache| {
        cache
            .get(&ticket.token)
            .and_then(|key| lua.registry_value::<AnyUserData>(key).ok())
            .map(Value::UserData)
    }) {
        return Ok(val);
    }
    let ud = lua.create_userdata(AssetTicketHandle(ticket))?;
    let key = lua.create_registry_value(ud.clone())?;
    ASSET_TICKET_CACHE.with_borrow_mut(|cache| {
        if cache.len() >= MAX_CACHED_TICKETS {
            if let Some(oldest) = cache.keys().next().copied() {
                if let Some(old_key) = cache.remove(&oldest) {
                    let _ = lua.remove_registry_value(old_key);
                }
            }
        }
        cache.insert(ticket.token, key);
    });
    Ok(Value::UserData(ud))
}

fn cache_travel_ticket_value(lua: &Lua, ticket: TravelTicket) -> Result<Value> {
    if let Some(val) = TRAVEL_TICKET_CACHE.with_borrow(|cache| {
        cache
            .get(&ticket.token)
            .and_then(|key| lua.registry_value::<AnyUserData>(key).ok())
            .map(Value::UserData)
    }) {
        return Ok(val);
    }
    let ud = lua.create_userdata(TravelTicketHandle(ticket))?;
    let key = lua.create_registry_value(ud.clone())?;
    TRAVEL_TICKET_CACHE.with_borrow_mut(|cache| {
        if cache.len() >= MAX_CACHED_TICKETS {
            if let Some(oldest) = cache.keys().next().copied() {
                if let Some(old_key) = cache.remove(&oldest) {
                    let _ = lua.remove_registry_value(old_key);
                }
            }
        }
        cache.insert(ticket.token, key);
    });
    Ok(Value::UserData(ud))
}

fn extract_asset_ticket(value: &Value) -> Result<AssetTicket> {
    match value {
        Value::UserData(ud) => ud
            .borrow::<AssetTicketHandle>()
            .map(|h| h.0)
            .map_err(|_| Error::runtime("expected an assets ticket handle")),
        _ => Err(Error::runtime("expected an assets ticket handle")),
    }
}

fn extract_travel_ticket(value: &Value) -> Result<TravelTicket> {
    match value {
        Value::UserData(ud) => ud
            .borrow::<TravelTicketHandle>()
            .map(|h| h.0)
            .map_err(|_| Error::runtime("expected a world_builder travel ticket handle")),
        _ => Err(Error::runtime("expected a world_builder travel ticket handle")),
    }
}

fn parse_body_visibility(name: &str) -> Result<BodyVisibility> {
    match name {
        "inherit" => Ok(BodyVisibility::Inherit),
        "hide-third-person" => Ok(BodyVisibility::HideThirdPerson),
        "hide-all" => Ok(BodyVisibility::HideAll),
        _ => Err(Error::runtime(format!("unknown body visibility {name:?}"))),
    }
}

fn parse_asset_kind(name: &str) -> Result<AssetKind> {
    match name {
        "static-gltf" => Ok(AssetKind::StaticGltf),
        "skinned-gltf" => Ok(AssetKind::SkinnedGltf),
        "pcm-voice" => Ok(AssetKind::PcmVoice),
        "lip" => Ok(AssetKind::Lip),
        _ => Err(Error::runtime(format!("unknown asset kind {name:?}"))),
    }
}

fn parse_environment_kind(name: &str) -> Result<EnvironmentKind> {
    match name {
        "interior" => Ok(EnvironmentKind::Interior),
        "exterior" => Ok(EnvironmentKind::Exterior),
        "sheltered-exterior" => Ok(EnvironmentKind::ShelteredExterior),
        _ => Err(Error::runtime(format!("unknown environment kind {name:?}"))),
    }
}

fn parse_event_kind_v031(name: &str) -> Result<ExtensionEventKind> {
    match name {
        "travel-finished" => Ok(ExtensionEventKind::TravelFinished),
        "asset-finished" => Ok(ExtensionEventKind::AssetFinished),
        _ => Err(Error::runtime(format!("unknown 0.3.1 event kind {name:?}"))),
    }
}

fn failure_reason_str(reason: FailureReason) -> &'static str {
    match reason {
        FailureReason::InvalidAsset => "invalid-asset",
        FailureReason::UnsupportedFormat => "unsupported-format",
        FailureReason::Budget => "budget",
        FailureReason::Timeout => "timeout",
        FailureReason::NoSupport => "no-support",
        FailureReason::NoPath => "no-path",
        FailureReason::Retired => "retired",
        FailureReason::Internal => "internal",
    }
}

fn asset_state_table(lua: &Lua, state: AssetState) -> Result<Table> {
    let t = lua.create_table()?;
    match state {
        AssetState::Queued => t.set("state", "queued")?,
        AssetState::Preparing => t.set("state", "preparing")?,
        AssetState::Uploading => t.set("state", "uploading")?,
        AssetState::Ready => t.set("state", "ready")?,
        AssetState::Cancelled => t.set("state", "cancelled")?,
        AssetState::Failed(reason) => {
            t.set("state", "failed")?;
            t.set("reason", failure_reason_str(reason))?;
        }
    }
    Ok(t)
}

fn arrival_table(lua: &Lua, arrival: Arrival) -> Result<Table> {
    let t = lua.create_table()?;
    let cell_mv = wrap_world_handle(lua, arrival.cell)?;
    let cell_val = cell_mv.into_iter().next().unwrap_or(Value::Nil);
    t.set("cell", cell_val)?;
    t.set("feet", vec3_table(lua, arrival.feet)?)?;
    t.set("heading_deg", f64::from(arrival.heading_deg))?;
    Ok(t)
}

fn travel_state_table(lua: &Lua, state: TravelState) -> Result<Table> {
    let t = lua.create_table()?;
    match state {
        TravelState::Pending => t.set("state", "pending")?,
        TravelState::Committed(arrival) => {
            t.set("state", "committed")?;
            t.set("arrival", arrival_table(lua, arrival)?)?;
        }
        TravelState::Cancelled => t.set("state", "cancelled")?,
        TravelState::Superseded => t.set("state", "superseded")?,
        TravelState::Failed(reason) => {
            t.set("state", "failed")?;
            t.set("reason", failure_reason_str(reason))?;
        }
    }
    Ok(t)
}

fn budget_snapshot_table(lua: &Lua, snap: AssetBudgetSnapshot) -> Result<Table> {
    let t = lua.create_table()?;
    t.set("cpu_staging_bytes", snap.cpu_staging_bytes as f64)?;
    t.set("gpu_resident_bytes", snap.gpu_resident_bytes as f64)?;
    t.set("cpu_staging_cap_bytes", snap.cpu_staging_cap_bytes as f64)?;
    t.set("gpu_resident_cap_bytes", snap.gpu_resident_cap_bytes as f64)?;
    t.set("pending_jobs", snap.pending_jobs)?;
    t.set("pending_job_cap", snap.pending_job_cap)?;
    t.set("cache_hits", snap.cache_hits as f64)?;
    t.set("budget_denials", snap.budget_denials as f64)?;
    Ok(t)
}

pub fn event_v031_args(lua: &Lua, event: ExtensionEvent) -> Result<MultiValue> {
    match event {
        ExtensionEvent::TravelFinished((ticket, state)) => {
            let data = travel_state_table(lua, state)?;
            data.set("ticket", cache_travel_ticket_value(lua, ticket)?)?;
            Ok(MultiValue::from_iter([
                Value::String(lua.create_string("travel-finished")?),
                Value::Table(data),
            ]))
        }
        ExtensionEvent::AssetFinished((ticket, state)) => {
            let data = asset_state_table(lua, state)?;
            data.set("ticket", cache_asset_ticket_value(lua, ticket)?)?;
            Ok(MultiValue::from_iter([
                Value::String(lua.create_string("asset-finished")?),
                Value::Table(data),
            ]))
        }
    }
}

pub fn install(lua: &Lua) -> Result<()> {
    clear_ticket_caches(Some(lua));
    let globals = lua.globals();

    let cam: Table = globals.get("camera")?;
    cam.set(
        "set_layer_with_body",
        lua.create_function(
            |lua, (spec_tbl, patch_tbl, vis_s): (Table, Table, String)| {
                let spec = parse_layer_spec(&spec_tbl)?;
                let patch = parse_camera_patch(&patch_tbl)?;
                let vis = parse_body_visibility(&vis_s)?;
                match input_camera_ext::set_camera_layer_with_body(&spec, patch, vis) {
                    Ok(()) => multi_ok_unit(),
                    Err(error) => multi_err(lua, error),
                }
            },
        )?,
    )?;

    let wb: Table = globals.get("world_builder")?;
    wb.set(
        "set_cell_environment",
        lua.create_function(|lua, (cell_val, spec_tbl): (Value, Table)| {
            let cell = extract_world_handle(&cell_val)?;
            let kind_str: String = spec_tbl.get("kind")?;
            let kind = parse_environment_kind(&kind_str)?;
            let climate = match spec_tbl.get::<Value>("climate")? {
                Value::Nil => None,
                v => Some(checked_u32(&v, "climate")?),
            };
            match world_builder_ext::set_cell_environment(cell, EnvironmentSpec { kind, climate })
            {
                Ok(()) => multi_ok_unit(),
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    wb.set(
        "request_travel",
        lua.create_function(
            |lua, (cell_val, feet_val, heading_val): (Value, Option<Value>, Option<Value>)| {
                let cell = extract_world_handle(&cell_val)?;
                let feet = match feet_val {
                    None | Some(Value::Nil) => None,
                    Some(v) => Some(parse_vec3(&v, "feet")?),
                };
                let heading_deg = match heading_val {
                    None | Some(Value::Nil) => None,
                    Some(v) => Some(checked_f32(&v, "heading_deg")?),
                };
                match world_builder_ext::request_travel(cell, feet, heading_deg) {
                    Ok(ticket) => Ok(MultiValue::from_iter([cache_travel_ticket_value(
                        lua, ticket,
                    )?])),
                    Err(error) => multi_err(lua, error),
                }
            },
        )?,
    )?;
    wb.set(
        "travel_status",
        lua.create_function(|lua, ticket_val: Value| {
            let ticket = extract_travel_ticket(&ticket_val)?;
            match world_builder_ext::travel_status(ticket) {
                Ok(state) => Ok(MultiValue::from_iter([Value::Table(travel_state_table(
                    lua, state,
                )?)])),
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    wb.set(
        "cancel_travel",
        lua.create_function(|lua, ticket_val: Value| {
            let ticket = extract_travel_ticket(&ticket_val)?;
            match world_builder_ext::cancel_travel(ticket) {
                Ok(cancelled) => Ok(MultiValue::from_iter([Value::Boolean(cancelled)])),
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    wb.set(
        "release_travel",
        lua.create_function(|lua, ticket_val: Value| {
            let ticket = extract_travel_ticket(&ticket_val)?;
            match world_builder_ext::release_travel(ticket) {
                Ok(()) => {
                    TRAVEL_TICKET_CACHE.with_borrow_mut(|cache| {
                        if let Some(key) = cache.remove(&ticket.token) {
                            let _ = lua.remove_registry_value(key);
                        }
                    });
                    multi_ok_unit()
                }
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;

    let assets_tbl = lua.create_table()?;
    assets_tbl.set(
        "preload",
        lua.create_function(|lua, req_tbl: Table| {
            let path: String = req_tbl.get("path")?;
            let kind_str: String = req_tbl.get("kind")?;
            let kind = parse_asset_kind(&kind_str)?;
            match assets::preload(&AssetRequest { path, kind }) {
                Ok(ticket) => {
                    Ok(MultiValue::from_iter([cache_asset_ticket_value(lua, ticket)?]))
                }
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    assets_tbl.set(
        "get_status",
        lua.create_function(|lua, ticket_val: Value| {
            let ticket = extract_asset_ticket(&ticket_val)?;
            match assets::get_status(ticket) {
                Ok(state) => Ok(MultiValue::from_iter([Value::Table(asset_state_table(
                    lua, state,
                )?)])),
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    assets_tbl.set(
        "cancel",
        lua.create_function(|lua, ticket_val: Value| {
            let ticket = extract_asset_ticket(&ticket_val)?;
            match assets::cancel(ticket) {
                Ok(cancelled) => Ok(MultiValue::from_iter([Value::Boolean(cancelled)])),
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    assets_tbl.set(
        "release",
        lua.create_function(|lua, ticket_val: Value| {
            let ticket = extract_asset_ticket(&ticket_val)?;
            match assets::release(ticket) {
                Ok(()) => {
                    ASSET_TICKET_CACHE.with_borrow_mut(|cache| {
                        if let Some(key) = cache.remove(&ticket.token) {
                            let _ = lua.remove_registry_value(key);
                        }
                    });
                    multi_ok_unit()
                }
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    assets_tbl.set(
        "budget_snapshot",
        lua.create_function(|lua, ()| match assets::budget_snapshot() {
            Ok(snap) => Ok(MultiValue::from_iter([Value::Table(budget_snapshot_table(
                lua, snap,
            )?)])),
            Err(error) => multi_err(lua, error),
        })?,
    )?;
    globals.set("assets", assets_tbl)?;

    let ev31 = lua.create_table()?;
    ev31.set(
        "subscribe_v031",
        lua.create_function(|_, kind_str: String| {
            let k = parse_event_kind_v031(&kind_str)?;
            events_v031::subscribe_v031(k);
            Ok(())
        })?,
    )?;
    ev31.set(
        "unsubscribe_v031",
        lua.create_function(|_, kind_str: String| {
            let k = parse_event_kind_v031(&kind_str)?;
            events_v031::unsubscribe_v031(k);
            Ok(())
        })?,
    )?;
    globals.set("events_v031", ev31)?;

    Ok(())
}
