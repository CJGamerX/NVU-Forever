-- SPDX-License-Identifier: MIT OR Apache-2.0
-- NVU-F Core: the check that NVU-F's code mods load and run.
--   After a game loads, the log has:  codemod[nvuf-core]: NVU-F code mods running (build 1)
--   In the console:                   NVUF_Build   answers 1
-- Raise BUILD when the set of NVU-F code mods changes.
local BUILD = 1
local build_id

function on_init()
    events.subscribe("game-loaded")
    build_id = script.register_function("NVUF_Build", {}, "int")
end

function on_event(kind, data)
    if kind == "game-loaded" then
        log.info("NVU-F code mods running (build " .. BUILD .. ")")
    end
end

function on_call(id, args, context)
    if id ~= build_id then
        error("unknown function ID")
    end
    return BUILD
end
