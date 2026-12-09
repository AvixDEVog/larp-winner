-- open_access.luau v10: go anywhere in GTA VI 1.0.2.1 under VISE 0.3.1.
-- v10 (8 Dec late): 'Unlock all story places' skips the places the story itself gates a character
-- with (Leonida State Prison, Dept. Of Corrections, Jason's House, Watson Bay Safehouse). With all
-- 737 cleared every 20 s the player reported Lucia playable while the story has her in jail.
-- v9 (8 Dec): a teleport holds one forced interior at most. v8 kept every teleport target pinned
-- until you were 250 m from it, so a few teleports around one block could hold several rooms loaded
-- at once (what v7 did with 17 motel rooms). Now a teleport releases every interior an earlier one
-- pinned, except the one you stand in.
-- v8 (8 Dec): rooms are no longer forced to load. v3 to v7 pinned and switched on every listed
-- interior within 80 m; with v7's 17 Starlet Motel rooms the ground at the motel turned black and
-- flickered, and the rooms' own things filled the door scans, so the room doors were missed (in-game
-- test 16:17: 105 things within 5 m of a room door, 238 inside a room; the room doors are real
-- locked doors). The game loads the rooms near you by itself; now only a teleport pins its target.
-- Every other door scan is a small one just ahead of you (3.5 m, 2 m if full), so the door you walk
-- up to is always looked at; a door that something locks again is checked every second.
-- v7 (8 Dec): every copy of a repeated building is listed (388 spots: the 17 Starlet Motel rooms,
-- each 24/7 and gas station; 1745 in all); Ctrl+Shift+L lists the doors and interiors near you.
-- v6: doors of listed buildings near you are unlocked before you get there. v5 (withdrawn in v8):
-- interiors a mission switched off were switched back on. v4: everything is on from the first
-- start. Tested 8 Dec on Jack of Hearts (opens in chapter 3): its interior loads, only its doors
-- were locked, and the door-flags request opened all 9 of them.
--
-- VISE menu (F4 or Insert, pad RB + D-pad left) > Extensions & Custom Menus > Open Access.
-- Keys: Ctrl+Shift+O  open everything on/off      Ctrl+Shift+W  weapons everywhere
--       Ctrl+Shift+D  auto-unlock doors around me  Ctrl+Shift+N  teleport into the next interior
--       Ctrl+Shift+B  teleport back                Ctrl+Shift+L  write what is around you to vise.log
-- Your choices are remembered between starts (scripts\.data\open_access.json).
--
-- What it does (natives from rage.tools; results go to vise.log on "open_access:" lines):
--  * Story places: clears the story "unavailable" flag on 737 places with interiors (Delights
--    included) every 20 s (MISC::_SET_UNAVAILABLE_CONTENT_LOCATION). Tested 8 Dec: 737 of 737, and
--    Delights' doors opened with it.
--  * Auto doors: several times a second it lists the things in one of three places in turn: just
--    ahead of you (3.5 m, 2 m if that comes back full), around the entrance of one of the 6 nearest
--    listed buildings within 80 m (12, 6 or 3.5 m), or around you (30, 15 or 7 m). It asks each
--    object "are you a door?" (OBJECT::_IS_PROP_A_DOOR) and clears the lock of each locked door: a
--    door-flags request at script level, then lock state 0, then the "unlocked" access type,
--    checking after each. A door that stays locked is swung open and held. Checked again every
--    10 s, or every second if something locked it again.
--  * Interiors: the game loads the rooms near you by itself. Only a teleport pins its target, and
--    releases it when you are 250 m away (releasing the one you stand in puts you outside).
--  * Weapons everywhere: clears the "no weapons" bit that clubs and safe places set, every frame.
--  * Teleports put you at an interior's entrance, inside its area (tested: Delights, Freedom Tattoo,
--    24/7, June Import & Export).
--  * Safety: a native that crashes inside the game can hang it even though VISE catches the crash, so
--    after one the mod makes no more game calls until the game restarts ("STOPPED" in vise.log).
--  * Self-test (menu): runs every part near Delights and writes PASS / FAIL lines to vise.log.
-- Remove: delete this file and lib\open_access_*.luau, or switch it off in VISE's Luau Scripts page.

local MenuBridge = require("menu_bridge")

local TAG = "open_access: "
local function log(msg: string)
    vise.log(string.sub(TAG .. msg, 1, 250))
end

if not vise.native.available() then
    log("natives unavailable; the mod stays idle")
    return
end

-- Data modules in scripts/lib (VISE caps each Luau file at 64 KB).
local ALL_PLACES: { { any } } = require("open_access_places")
-- v10: never touched (see the top of the file). By hash, so a renamed list entry still counts.
local STORY_PLACES: { [number]: boolean } = {
    [0x9F3676B4] = true, -- Leonida State Prison
    [0x615D6676] = true, -- Dept. Of Corrections
    [0x4487475F] = true, -- Jason's House
    [0x1809C4B8] = true, -- Watson Bay Safehouse
}
local PLACES: { { any } } = {}
for _, p in ipairs(ALL_PLACES) do
    if not STORY_PLACES[p[1]] then
        table.insert(PLACES, p)
    end
end
local INTERIORS: { { any } } = table.clone(require("open_access_interiors"))
for _, it in ipairs(require("open_access_interiors2")) do -- v6: the 261 the first list left out
    table.insert(INTERIORS, it)
end
for _, it in ipairs(require("open_access_interiors3")) do -- v7: every copy of repeated buildings (motel rooms)
    table.insert(INTERIORS, it)
end

local DELIGHTS_HASH = 0xCF7E7A01
local DELIGHTS = { -6361.24, 3588.36, 7.80 }
local ACCESS_UNLOCKED = 0xB2B8414B -- door access type the game's scripts use for "unlocked"
-- v6: the game hands back at most 256 things a scan, and not nearest first, so in busy places a door
-- could be left out of every scan around you (8 Dec 15:28, a play session: 256 objects a scan, 1 door
-- found all session; it opened only once you stood at it). Scans step down while they come back full.
-- v8: every other scan is a small one just ahead of you (Starlet Motel, 8 Dec 16:17: 105 things
-- within 5 m of a room door and 238 inside a room, so even a 7 m scan comes back full there). The
-- scans in between look around the entrance of one of the 6 nearest listed buildings within 80 m
-- (two in three) or around you.
local CLOSE_RADII = { 3.5, 2.0 }
local PLAYER_RADII = { 30.0, 15.0, 7.0 }
local ENTRANCE_RADII = { 12.0, 6.0, 3.5 }
local ENTRANCES_KEPT = 6
local ENTRANCES_WITHIN = 80.0
local GAP_AFTER_CLOSE = 0.1 -- seconds from the end of a scan to the next one
local GAP_AFTER_WIDE = 0.2
local ITEMS_PER_TICK = 25
local DOORS_PER_TICK = 8

-- ---------------------------------------------------------------------------
-- Native call helpers
-- ---------------------------------------------------------------------------

local failed_once: { [string]: boolean } = {}
local seen_native: { [string]: boolean } = {}
local tracing = false -- the self-test logs each native before its first call
-- A native that crashes inside the game ("internal") can leave the game hung even though VISE
-- catches the crash (seen 8 Dec 14:07). After one, the mod makes no more game calls this session.
local halted = false

-- Calls a native inside pcall. Returns ok, results... Logs the first failure per native.
local function call(name: string, sig: string, ...: any)
    if halted then
        return false
    end
    if not seen_native[name] then
        seen_native[name] = true
        if tracing then
            log("selftest: first call of " .. name)
        end
    end
    local res = table.pack(pcall(vise.native.call, name, sig, ...))
    if not res[1] then
        local err = tostring(res[2])
        if string.find(err, "internal", 1, true) then
            halted = true
            log("STOPPED: " .. name .. " crashed inside the game (" .. err .. "); no more game calls until the game restarts")
            return false
        end
        if not failed_once[name] then
            failed_once[name] = true
            log("call failed " .. name .. ": " .. err)
        end
        return false
    end
    return true, table.unpack(res, 2, res.n)
end

local function u64_is_zero(v: any): boolean
    if v == nil then
        return true
    end
    if type(v) == "number" then
        return v == 0
    end
    if type(v) == "string" then
        return string.match(v, "^0[xX]0*$") ~= nil
    end
    return false
end

local function hex(s: any): string
    if type(s) ~= "string" then
        return tostring(s)
    end
    return (string.gsub(s, ".", function(c) return string.format("%02X", string.byte(c)) end))
end

local function player_ped(): string?
    local ok, ped = call("PLAYER::PLAYER_PED_ID", "->h")
    if ok and vise.native.handle_valid(ped) then
        return ped
    end
    return nil
end

local function player_id(): any
    local ok, id = call("PLAYER::PLAYER_ID", "->u64")
    if ok then
        return id
    end
    return nil
end

local function coords_of(ent: string): (boolean, number, number, number)
    local ok, x, y, z = call("ENTITY::GET_ENTITY_COORDS", "h,b->v3", ent, true)
    if ok and type(x) == "number" and type(y) == "number" and type(z) == "number" then
        return true, x, y, z
    end
    return false, 0, 0, 0
end

local function put_at(ped: string, x: number, y: number, z: number)
    call("ENTITY::SET_ENTITY_COORDS_NO_OFFSET", "h,v3,b,b,b,f32->", ped, x, y, z, false, false, false, 0.0)
end

local function dist2d(ax: number, ay: number, bx: number, by: number): number
    local dx, dy = ax - bx, ay - by
    return math.sqrt(dx * dx + dy * dy)
end

-- ---------------------------------------------------------------------------
-- Settings (remembered) and what was learned in game
-- ---------------------------------------------------------------------------

-- On from the first start (v4, 8 Dec: the user expected it to work without pressing Ctrl+Shift+O);
-- whatever you switch in the menu or with the keys is remembered and wins over these.
local on = { weapons = true, doors = true, aim = false, places = true, force = true, hud = true }
local learned = { step = 0, etype = 3 } -- best unlock step; entity type that lists objects
local testing = false
local test_saved: { [string]: boolean }? = nil -- your toggles while the self-test runs

do
    local ok, saved = pcall(vise.storage.get, "settings")
    if ok and type(saved) == "table" then
        for k, v in pairs(saved) do
            if on[k] ~= nil and type(v) == "boolean" then
                on[k] = v
            end
        end
    end
    local okL, l = pcall(vise.storage.get, "learned")
    if okL and type(l) == "table" then
        if type(l.step) == "number" then learned.step = l.step end
        if type(l.etype) == "number" then learned.etype = l.etype end
    end
end

local function save_settings()
    if not testing then
        pcall(vise.storage.set, "settings", on)
    end
end

local function save_learned()
    pcall(vise.storage.set, "learned", learned)
end

-- ---------------------------------------------------------------------------
-- Jobs: one multi-step job at a time (teleports, self-test); jobs wait between steps
-- ---------------------------------------------------------------------------

local clock = 0.0
local queued: { name: string, fn: () -> (), limit: number }? = nil
local job_started = -1.0
local job_limit = 15.0
local job_name = ""

-- A job that died with an error stops counting as running after its time limit.
local function job_running(): boolean
    return job_started >= 0 and clock - job_started < job_limit
end

local function add_job(name: string, fn: () -> (), limit: number?): boolean
    if job_running() or queued ~= nil then
        log(name .. ": busy with " .. (if job_running() then job_name else "another step") .. ", try again in a moment")
        return false
    end
    queued = { name = name, fn = fn, limit = limit or 15.0 }
    return true
end

-- ---------------------------------------------------------------------------
-- How long the mod takes each tick (v8), for Ctrl+Shift+L and a line every 5 minutes
-- ---------------------------------------------------------------------------

local perf = { n = 0, sum = 0.0, max = 0.0, over = 0, skip = false }
local has_clock = type(os) == "table" and type(os.clock) == "function"

local function perf_line(): string
    if perf.n == 0 then
        return "mod time per tick: not measured"
    end
    return string.format("mod time per tick: %.3f ms average, %.2f ms longest, %d of %d ticks over 1 ms",
        perf.sum / perf.n, perf.max, perf.over, perf.n)
end

-- ---------------------------------------------------------------------------
-- Weapons everywhere
-- ---------------------------------------------------------------------------

local weapons_cleared = 0
local weapons_last_log = 0.0

local function weapons_blocked(ped: string): boolean?
    local ok, blocked = call("WEAPON::_IS_WEAPON_SELECTION_DISABLED_FOR_PED", "h,u32->b", ped, 0)
    if ok then
        return blocked == true
    end
    return nil
end

local function weapons_tick(ped: string)
    if weapons_blocked(ped) == true then
        if call("WEAPON::_ENABLE_WEAPON_SELECTION_FOR_PED", "h,b->", ped, false) then
            weapons_cleared += 1
        end
    end
    if weapons_cleared > 0 and clock - weapons_last_log >= 30.0 then
        log(string.format("weapons: cleared the no-weapons bit %d times in the last %.0f s",
            weapons_cleared, clock - weapons_last_log))
        weapons_cleared = 0
        weapons_last_log = clock
    end
end

-- ---------------------------------------------------------------------------
-- Finding objects and doors (item sets)
-- ---------------------------------------------------------------------------

local scan_set: any = nil

local function itemset(): any
    if scan_set ~= nil then
        local ok, valid = call("ITEMSETS::IS_ITEMSET_VALID", "u64->b", scan_set)
        if ok and valid == true then
            return scan_set
        end
    end
    local ok, h = call("ITEMSETS::CREATE_ITEMSET", "b->u64", true)
    if ok and not u64_is_zero(h) then
        scan_set = h
        return h
    end
    return nil
end

-- Fills the item set with entities of etype near a point; returns how many it holds.
local function fill_near(x: number, y: number, z: number, r: number, etype: number): number
    local set = itemset()
    if set == nil then
        return 0
    end
    call("ITEMSETS::_CLEAR_ITEMSET", "u64->", set)
    call("ENTITY::_GET_ENTITIES_NEAR_POINT", "v3,f32,u64,i32->i32", x, y, z, r, set, etype)
    local ok, size = call("ITEMSETS::GET_ITEMSET_SIZE", "u64->i32", set)
    if ok and type(size) == "number" and size > 0 then
        return math.min(size, 2000)
    end
    return 0
end

local function entity_at(i: number): string?
    local ok, item = call("ITEMSETS::GET_INDEXED_ITEM_IN_ITEMSET", "i32,u64->u64", i, scan_set)
    if not ok or u64_is_zero(item) then
        return nil
    end
    local okE, ent = call("MISC::_GET_ENTITY_FROM_ITEM", "u64->h", item)
    if okE and vise.native.handle_valid(ent) then
        return ent
    end
    return nil
end

-- _GET_DOOR_FROM_ENTITY crashes on an object that is not a door (8 Dec 14:07), so each entity is asked
-- "object?" and "door?" first. Answers are kept for a minute (entity handles get reused).
local door_cache: { [string]: any } = {}
local door_cache_born = 0.0

local function door_of(ent: string): any
    if clock - door_cache_born > 60 then
        door_cache = {}
        door_cache_born = clock
    end
    local c = door_cache[ent]
    if c ~= nil then
        return if c == false then nil else c
    end
    door_cache[ent] = false
    local okO, isobj = call("ENTITY::IS_ENTITY_AN_OBJECT", "h->b", ent)
    if not okO or isobj ~= true then
        return nil
    end
    local okD, isdoor = call("OBJECT::_IS_PROP_A_DOOR", "h->b", ent)
    if not okD or isdoor ~= true then
        return nil
    end
    local ok, door = call("OBJECT::_GET_DOOR_FROM_ENTITY", "h->u64", ent)
    if ok and not u64_is_zero(door) then
        door_cache[ent] = door
        return door
    end
    return nil
end

local function door_locked(door: any): boolean?
    local ok, locked = call("OBJECT::_IS_LOCKED_DOOR", "u64->b", door)
    if ok then
        return locked == true
    end
    return nil
end

-- ---------------------------------------------------------------------------
-- Unlocking doors
-- ---------------------------------------------------------------------------

local STEP_NAMES = { "flags request (mask 1, value 0)", "flags request (value 0, mask 1)", "lock state 0", "access type unlocked" }
local STEPS: { (any) -> () } = {
    function(d) call("OBJECT::_REQUEST_SET_DOOR_FLAGS", "u64,b,i32,i32,i32->", d, true, 1, 0, 0) end,
    function(d) call("OBJECT::_REQUEST_SET_DOOR_FLAGS", "u64,b,i32,i32,i32->", d, true, 0, 1, 0) end,
    function(d) call("OBJECT::_SET_DOOR_LOCK_STATE", "u64,i32->", d, 0) end,
    function(d) call("OBJECT::_SET_DOOR_ACCESS_TYPE", "u64,u32->", d, ACCESS_UNLOCKED) end,
}

-- The order to try the steps in: the one that worked before first.
local function step_order(): { number }
    local order = {}
    if learned.step >= 1 and learned.step <= #STEPS then
        table.insert(order, learned.step)
    end
    for i = 1, #STEPS do
        if i ~= learned.step then
            table.insert(order, i)
        end
    end
    return order
end

local function hold_open(door: any)
    call("OBJECT::_SET_DOOR_OPEN_RATIO", "u64,f32,b,i32->", door, 1.0, false, 1)
end

type DoorRec = { id: any, tried: { [number]: boolean }, step: number, state: string, nxt: number, seen: number, relocks: number, near: number }
local doors: { [string]: DoorRec } = {}
local stats = { seen = 0, unlocked = 0, forced = 0, failed = 0, relocked = 0 }

local visiting_close = false -- the doors being visited come from a scan just ahead of you

-- One look at a door: called for every door the scan finds, at most every rec.nxt. followed: a look
-- between scans (it does not count as the door being seen).
local function door_visit(key: string, door: any, followed: boolean?)
    local rec = doors[key]
    if rec == nil then
        rec = { id = door, tried = {}, step = 0, state = "new", nxt = 0, seen = clock, relocks = 0, near = -100.0 }
        doors[key] = rec
        stats.seen += 1
    end
    if not followed then
        rec.seen = clock
    end
    if visiting_close then
        rec.near = clock
    end
    if clock < rec.nxt then
        return
    end
    local locked = door_locked(door)
    if locked == nil then
        rec.nxt = clock + 30
        return
    end
    if not locked then
        if rec.state == "trying" then
            rec.state = "unlocked"
            if learned.step ~= rec.step then
                learned.step = rec.step
                save_learned()
            end
            if rec.relocks < 3 then -- a door that keeps being locked is not counted or logged each time
                stats.unlocked += 1
                log(string.format("door %s: unlocked by %s", key, STEP_NAMES[rec.step]))
            end
        elseif rec.state == "new" then
            rec.state = "free"
        end
        rec.tried = {}
        -- v8: looked at again every 2 s while it is just ahead of you, every second once something
        -- has locked it again, every 10 s otherwise
        rec.nxt = clock + (if rec.relocks > 0 then 1.0 elseif clock - rec.near < 3.0 then 2.0 else 10)
        return
    end
    -- locked
    if rec.state == "unlocked" or rec.state == "free" then
        rec.relocks += 1
        if rec.relocks <= 3 then
            stats.relocked += 1
        end
        if rec.relocks == 3 then
            log("door " .. key .. ": something keeps locking it; it is unlocked again each second while you are near")
        end
        rec.state = "new"
        rec.tried = {}
    end
    local step = nil
    for _, s in ipairs(step_order()) do
        if not rec.tried[s] then
            step = s
            break
        end
    end
    if step ~= nil then
        rec.tried[step] = true
        rec.step = step
        STEPS[step](door)
        rec.state = "trying"
        rec.nxt = clock + 0.4
        return
    end
    if on.force then
        hold_open(door)
        -- v8: and the lock is asked to clear again (a script may have put it back just then)
        STEPS[if learned.step >= 1 and learned.step <= #STEPS then learned.step else 1](door)
        if rec.state ~= "forced" then
            rec.state = "forced"
            stats.forced += 1
            log("door " .. key .. ": the lock would not clear, so it is held open")
        end
        rec.nxt = clock + 2.0
    else
        if rec.state ~= "failed" then
            rec.state = "failed"
            stats.failed += 1
            log("door " .. key .. ": still locked after all 4 steps")
        end
        rec.nxt = clock + 30
    end
end

-- The scan, spread over ticks: fill the set, walk its items, then visit the doors found.
local scan = { phase = "idle", turn = 0, kind = "you", rung = 1, ok_you = 0, ent_i = 0, ent_rung = 1, ok_ent = 0, n = 0, i = 0, nxt = 0.0, found = {} :: { [string]: any }, keys = {} :: { string }, k = 0, last_items = 0, last_doors = 0, close_items = 0, close_doors = 0, full_you = 0, full_ent = 0, full_close = 0, px = 0.0, py = 0.0, pt = -10.0 }
-- { x, y, z } of the entrances of the nearest buildings with interiors (interiors_tick keeps it)
local entrances: { { number } } = {}

local function scan_tick(ped: string)
    if scan.phase == "idle" then
        if clock < scan.nxt then
            return
        end
        local ok, x, y, z = coords_of(ped)
        if not ok then
            scan.nxt = clock + 1
            return
        end
        -- v8: every other scan is the small one ahead of you; the ones in between go to an entrance
        -- (two in three, while there are listed buildings near) or around you. A scan that comes
        -- back full looks closer at once, in the same tick; around you and at entrances the radius
        -- that was not full is kept (one size bigger is tried again after 4 scans that were not full).
        scan.turn += 1
        local kind = "close"
        if scan.turn % 2 == 0 then
            kind = if #entrances > 0 and math.floor(scan.turn / 2) % 3 ~= 0 then "ent" else "you"
        end
        local cx, cy, cz, radii, rung, oks = x, y, z, PLAYER_RADII, scan.rung, scan.ok_you
        if kind == "close" then
            -- Ahead of you: 0.6 s of your speed, worked out from where you were at the last such scan
            -- (no extra game call); 2.5 m at most on foot, 8 m in a vehicle. A door's position is
            -- its hinge at floor height, yours is about 1 m above the floor.
            local dt = clock - scan.pt
            if dt > 0.05 and dt < 3.0 then
                local vx, vy = (x - scan.px) / dt, (y - scan.py) / dt
                local sp = math.sqrt(vx * vx + vy * vy)
                if sp > 0.5 and sp < 60.0 then
                    local lead = math.min(sp * 0.6, if sp > 10.0 then 8.0 else 2.5) / sp
                    cx, cy = x + vx * lead, y + vy * lead
                end
            end
            scan.px, scan.py, scan.pt = x, y, clock
            cz, radii, rung, oks = z - 0.5, CLOSE_RADII, 1, 0
        elseif kind == "ent" then
            scan.ent_i = scan.ent_i % #entrances + 1
            local e = entrances[scan.ent_i]
            cx, cy, cz, radii, rung, oks = e[1], e[2], e[3] + 1.0, ENTRANCE_RADII, scan.ent_rung, scan.ok_ent
        end
        scan.n = fill_near(cx, cy, cz, radii[rung], learned.etype)
        local full = scan.n >= 250
        if full then
            if kind == "close" then
                scan.full_close += 1
            elseif kind == "ent" then
                scan.full_ent += 1
            else
                scan.full_you += 1
            end
        end
        while scan.n >= 250 and rung < #radii do
            rung += 1
            oks = 0
            scan.n = fill_near(cx, cy, cz, radii[rung], learned.etype)
        end
        if not full and rung > 1 then
            oks += 1
            if oks >= 4 then
                rung -= 1
                oks = 0
            end
        end
        if kind == "ent" then
            scan.ent_rung, scan.ok_ent = rung, oks
        elseif kind == "you" then
            scan.rung, scan.ok_you = rung, oks
        end
        scan.kind = kind
        scan.i = 0
        scan.found = {}
        scan.phase = "walk"
        if kind == "close" then
            scan.close_items = scan.n
        else
            scan.last_items = scan.n
        end
        return
    end
    if scan.phase == "walk" then
        local last = math.min(scan.i + ITEMS_PER_TICK, scan.n)
        for i = scan.i, last - 1 do
            local ent = entity_at(i)
            if ent then
                local door = door_of(ent)
                if door ~= nil then
                    scan.found[tostring(door)] = door
                end
            end
        end
        scan.i = last
        if scan.i >= scan.n then
            scan.keys = {}
            for k in pairs(scan.found) do
                table.insert(scan.keys, k)
            end
            if scan.kind == "close" then
                scan.close_doors = #scan.keys
            else
                scan.last_doors = #scan.keys
            end
            scan.k = 0
            scan.phase = "doors"
        end
        return
    end
    -- doors
    local last = math.min(scan.k + DOORS_PER_TICK, #scan.keys)
    visiting_close = scan.kind == "close"
    for i = scan.k + 1, last do
        local key = scan.keys[i]
        door_visit(key, scan.found[key])
    end
    visiting_close = false
    scan.k = last
    if scan.k >= #scan.keys then
        scan.phase = "idle"
        scan.nxt = clock + (if scan.kind == "close" then GAP_AFTER_CLOSE else GAP_AFTER_WIDE)
        -- forget doors not seen for 2 minutes
        for key, rec in pairs(doors) do
            if clock - rec.seen > 120 then
                doors[key] = nil
            end
        end
    end
end

-- v6: a door being unlocked is looked at again 0.4 s after each step, not only when a scan happens to
-- find it again. v8: so is a door that is held open or that something locked again, while a scan saw
-- it in the last 5 s.
local follow_last = 0.0
local function doors_follow_up()
    if clock - follow_last < 0.1 then
        return
    end
    follow_last = clock
    for key, rec in pairs(doors) do
        if clock >= rec.nxt and (rec.state == "trying" or ((rec.relocks > 0 or rec.state == "forced") and clock - rec.seen < 5.0)) then
            door_visit(key, rec.id, true)
        end
    end
end

local doors_last_log = 0.0
local doors_last_line = ""
local function doors_report()
    if clock - doors_last_log >= 60.0 and (stats.unlocked + stats.forced + stats.failed + stats.relocked) > 0 then
        doors_last_log = clock
        local key = string.format("%d/%d/%d/%d/%d", stats.seen, stats.unlocked, stats.forced, stats.failed, stats.relocked)
        if key == doors_last_line then
            return
        end
        doors_last_line = key
        log(string.format("doors: %d seen, %d unlocked, %d held open, %d would not open, %d locked again (last scan: %d objects, %d doors)",
            stats.seen, stats.unlocked, stats.forced, stats.failed, stats.relocked, scan.last_items, scan.last_doors))
    end
end

-- The door you aim at (works at any range while a weapon is out).
local aim_buf = buffer.create(32)
local aim_last = 0.0

local function aimed_entity(player: any): string?
    buffer.fill(aim_buf, 0, 0)
    local ok, aiming = call("PLAYER::GET_ENTITY_PLAYER_IS_FREE_AIMING_AT", "u64,buf->b", player, aim_buf)
    if not ok or aiming ~= true then
        return nil
    end
    local ent = buffer.readstring(aim_buf, 0, 16)
    if vise.native.handle_valid(ent) then
        return ent
    end
    return nil
end

local function aim_tick(player: any)
    if clock - aim_last < 0.15 then
        return
    end
    aim_last = clock
    local ent = aimed_entity(player)
    if ent then
        local door = door_of(ent)
        if door ~= nil then
            door_visit(tostring(door), door)
        end
    end
end

-- ---------------------------------------------------------------------------
-- Interiors: where the entrances are; only a teleport pins
-- ---------------------------------------------------------------------------

type PinRec = { x: number, y: number }
local pinned: { [number]: PinRec } = {}
local interiors_last = -100.0

local function interior_at(x: number, y: number, z: number): number
    local ok, id = call("INTERIOR::GET_INTERIOR_AT_COORDS", "v3->i32", x, y, z)
    if ok and type(id) == "number" then
        return id
    end
    return 0
end

-- v8: only a teleport pins its target. v3 to v7 pinned and switched on every listed interior within
-- 80 m; with the 17 Starlet Motel rooms listed in v7 the ground there turned black and flickered, and
-- the rooms' own things filled the door scans. The game loads the rooms near you by itself (in-game
-- test 8 Dec 16:17, nothing pinned: the room you stood at was ready and solid inside).
local function pin(id: number, x: number, y: number)
    if pinned[id] == nil then
        call("INTERIOR::PIN_INTERIOR_IN_MEMORY", "i32->", id)
        call("INTERIOR::SET_INTERIOR_ACTIVE", "i32,b->", id, true)
        pinned[id] = { x = x, y = y }
    end
end

-- The nearest listed entrances (5 m apart at least) for the door scans. No game calls.
local function interiors_tick(ped: string)
    if clock - interiors_last < 1.5 then
        return
    end
    interiors_last = clock
    local ok, px, py = coords_of(ped)
    if not ok then
        return
    end
    local near = {}
    for _, it in ipairs(INTERIORS) do
        local d = dist2d(it[2], it[3], px, py)
        if d < ENTRANCES_WITHIN then
            table.insert(near, { d = d, it = it })
        end
    end
    table.sort(near, function(a, b) return a.d < b.d end)
    local list = {}
    for _, n in ipairs(near) do
        local dup = false
        for _, e in ipairs(list) do
            if dist2d(e[1], e[2], n.it[2], n.it[3]) < 5.0 then
                dup = true
                break
            end
        end
        if not dup then
            table.insert(list, { n.it[2], n.it[3], n.it[4] })
            if #list >= ENTRANCES_KEPT then
                break
            end
        end
    end
    entrances = list
end

-- A teleport's interior is released only when you are 250 m from it: releasing the one you stand in
-- makes the game put you outside (seen 8 Dec 14:13).
local unpin_last = 0.0
local function unpin_far(ped: string)
    if next(pinned) == nil or clock - unpin_last < 3.0 then
        return
    end
    unpin_last = clock
    local ok, px, py = coords_of(ped)
    if not ok then
        return
    end
    for id, p in pairs(pinned) do
        if dist2d(p.x, p.y, px, py) > 250.0 then
            call("INTERIOR::UNPIN_INTERIOR", "i32->", id)
            pinned[id] = nil
        end
    end
end

-- ---------------------------------------------------------------------------
-- Story places
-- ---------------------------------------------------------------------------

local places_next = 0
local places_ok, places_bad = 0, 0
local places_last_pass = -1000.0
local places_report = false

local function unlock_place(hash: number): boolean
    return (call("MISC::_SET_UNAVAILABLE_CONTENT_LOCATION", "u32,b->", hash, false))
end

local function places_tick()
    if not on.places then
        places_next = 0
        return
    end
    if places_next == 0 then
        if clock - places_last_pass < 20.0 then
            return
        end
        places_next = 1
        places_ok, places_bad = 0, 0
    end
    local last = math.min(places_next + 39, #PLACES)
    for i = places_next, last do
        if unlock_place(PLACES[i][1]) then
            places_ok += 1
        else
            places_bad += 1
        end
    end
    if last >= #PLACES then
        if places_report then
            places_report = false
            log(string.format("places: cleared the unavailable flag on %d places (%d calls failed); repeats every 20 s", places_ok, places_bad))
        end
        places_next = 0
        places_last_pass = clock
    else
        places_next = last + 1
    end
end

-- ---------------------------------------------------------------------------
-- Teleports (inside jobs only: they wait)
-- ---------------------------------------------------------------------------

local back_pos: { number }? = nil

-- The interior at the player's position (0 outside). GET_INTERIOR_FROM_ENTITY said 0 with the player
-- standing in Delights' lobby (8 Dec 14:13), so the position is asked instead.
local function interior_of_player(): number
    local ped = player_ped()
    if not ped then
        return 0
    end
    local ok, x, y, z = coords_of(ped)
    if not ok then
        return 0
    end
    return interior_at(x, y, z + 0.5)
end

-- Moves the player and holds it there until the area (and the interior, if any) is loaded.
-- Returns the interior at the spot (0 if none) and the interior at the player afterwards.
-- v9: a teleport holds one interior at most. Every other one an earlier teleport pinned is released,
-- but never the one you stand in (releasing that one makes the game put you outside, seen 8 Dec
-- 14:13).
local function unpin_others(keep: number)
    if next(pinned) == nil then
        return
    end
    local here = interior_of_player()
    for id in pairs(pinned) do
        if id ~= keep and id ~= here then
            call("INTERIOR::UNPIN_INTERIOR", "i32->", id)
            pinned[id] = nil
        end
    end
end

local function go_to(x: number, y: number, z: number): (number, number)
    local ped = player_ped()
    if not ped then
        return 0, 0
    end
    call("STREAMING::REQUEST_COLLISION_AT_COORD", "v3->", x, y, z)
    put_at(ped, x, y, z)
    local interior, ready = 0, false
    for i = 1, 48 do -- up to about 12 s
        vise.wait(250)
        ped = player_ped() or ped
        call("STREAMING::REQUEST_COLLISION_AT_COORD", "v3->", x, y, z)
        if interior == 0 then
            interior = interior_at(x, y, z)
            if interior ~= 0 then
                pin(interior, x, y)
                unpin_others(interior)
            end
        end
        if interior ~= 0 and not ready then
            local ok, r = call("INTERIOR::IS_INTERIOR_READY", "i32->b", interior)
            ready = ok and r == true
        end
        put_at(ped, x, y, z)
        if (ready and i >= 6) or (interior == 0 and i >= 12) then
            break
        end
    end
    vise.wait(1000)
    unpin_others(interior)
    return interior, interior_of_player()
end

-- Teleports into an interior: its listed spot (inside for most), then the middle of its rooms.
-- Returns true when the player ends up in an interior.
local function enter_interior(label: string, it: { any }): boolean
    local tries = { { it[2], it[3], it[4] + 1.0 } }
    local bx, by = it[5] or 0, it[6] or 0
    if math.abs(bx) + math.abs(by) > 1.5 then
        table.insert(tries, { it[2] + bx, it[3] + by, it[4] + 1.0 })
    end
    for n, p in ipairs(tries) do
        local at, inside = go_to(p[1], p[2], p[3])
        log(string.format("teleport %s: try %d at %.1f, %.1f, %.1f -> interior there %d, you are in %d", label, n, p[1], p[2], p[3], at, inside))
        if inside ~= 0 then
            return true
        end
    end
    return false
end

local function remember_here()
    local ped = player_ped()
    if ped then
        local ok, px, py, pz = coords_of(ped)
        if ok then
            back_pos = { px, py, pz }
        end
    end
end

local DELIGHTS_IT = { "Delights Cabaret", DELIGHTS[1], DELIGHTS[2], DELIGHTS[3], 0, 2 }
for _, it in ipairs(INTERIORS) do
    if it[1] == "Delights Cabaret" then
        DELIGHTS_IT = it
        break
    end
end

local function teleport_delights()
    add_job("teleport", function()
        if back_pos == nil then
            remember_here()
        end
        unlock_place(DELIGHTS_HASH)
        enter_interior("Delights Cabaret", DELIGHTS_IT)
    end)
end

-- Nearest interiors by distance; "next" walks outward from the last one used.
local next_from: { x: number, y: number }? = nil
local next_skip: { [string]: boolean } = {}

local function teleport_next()
    local ped = player_ped()
    if not ped then
        log("teleport next: no player ped")
        return
    end
    local ok, px, py = coords_of(ped)
    if not ok then
        return
    end
    if next_from == nil or dist2d(next_from.x, next_from.y, px, py) > 400 then
        next_from = { x = px, y = py }
        next_skip = {}
    end
    local from = next_from :: { x: number, y: number }
    local best, best_d = nil, math.huge
    for _, it in ipairs(INTERIORS) do
        local key = string.format("%s@%.0f,%.0f", it[1], it[2], it[3])
        local d = dist2d(it[2], it[3], from.x, from.y)
        if not next_skip[key] and d < best_d then
            best, best_d = it, d
        end
    end
    if best == nil then
        next_skip = {}
        log("teleport next: went through all interiors; starting over")
        return
    end
    next_skip[string.format("%s@%.0f,%.0f", best[1], best[2], best[3])] = true
    log(string.format("teleport next: %s, %.0f m from where you started", best[1], best_d))
    local target = best
    add_job("teleport", function()
        if back_pos == nil then
            remember_here()
        end
        enter_interior(target[1], target)
    end)
end

local function teleport_back()
    local p = back_pos
    if not p then
        log("teleport back: nothing to go back to")
        return
    end
    back_pos = nil
    next_from = nil
    add_job("teleport", function()
        local _, inside = go_to(p[1], p[2], p[3])
        log(string.format("teleport back: done (interior %d)", inside))
    end)
end

-- ---------------------------------------------------------------------------
-- "What's around me" probe
-- ---------------------------------------------------------------------------

local function probe()
    local ped = player_ped()
    if not ped then
        log("probe: no player ped")
        return
    end
    local ok, x, y, z = coords_of(ped)
    local okI, interior = call("INTERIOR::GET_INTERIOR_FROM_ENTITY", "h->i32", ped)
    local near, d = nil, math.huge
    for _, it in ipairs(INTERIORS) do
        local dd = dist2d(it[2], it[3], x, y)
        if dd < d then
            near, d = it, dd
        end
    end
    perf.skip = true -- this tick is long because of the listing below
    log(string.format("probe: at %.1f, %.1f, %.1f; interior here %d, the game counts you in %s; weapons_blocked=%s; nearest listed %s (%.0f m)",
        x, y, z, interior_at(x, y, z + 0.5), if okI then tostring(interior) else "?", tostring(weapons_blocked(ped)),
        if near then near[1] else "none", d))
    log(string.format("probe: doors %d seen, %d unlocked, %d held open, %d would not open; last scan %d objects, %d doors",
        stats.seen, stats.unlocked, stats.forced, stats.failed, scan.last_items, scan.last_doors))
    log(string.format("probe: %d entrances watched; full scans so far: %d around you, %d at entrances, %d ahead of you; last scan ahead: %d things, %d doors",
        #entrances, scan.full_you, scan.full_ent, scan.full_close, scan.close_items, scan.close_doors))
    local held = 0
    for _ in pairs(pinned) do
        held += 1
    end
    log(string.format("probe: %d interiors pinned (teleports only, one at most); %s", held, perf_line()))
    local player = player_id()
    if player ~= nil then
        local ent = aimed_entity(player)
        if ent then
            local door = door_of(ent)
            if door ~= nil then
                log("probe: aiming at door " .. tostring(door) .. ", locked=" .. tostring(door_locked(door)))
            else
                log("probe: aiming at entity " .. hex(ent) .. ", not a door")
            end
        end
    end
    if not ok then
        return
    end
    -- v7: details for a place that will not open: every door within 10 m, then the listed interiors
    -- within 40 m, nearest first. Takes the scan's item set, so the scan starts over afterwards.
    local r = 10.0
    local n = fill_near(x, y, z, r, learned.etype)
    if n >= 250 then -- full: the doors could be cut off, look closer
        r = 4.0
        n = fill_near(x, y, z, r, learned.etype)
    end
    local objects, shown = 0, 0
    for i = 0, math.min(n, 256) - 1 do
        local ent = entity_at(i)
        if ent then
            objects += 1
            local door = door_of(ent)
            if door ~= nil and shown < 12 then
                shown += 1
                local _, ex, ey, ez = coords_of(ent)
                local _, barred = call("OBJECT::_IS_BARRED_DOOR", "u64->b", door)
                local _, stuck = call("OBJECT::_IS_STUCK_DOOR", "u64->b", door)
                local _, ratio = call("OBJECT::_GET_DOOR_OPEN_RATIO", "u64->f32", door)
                local rec = doors[tostring(door)]
                log(string.format("probe door %s at %.1f,%.1f,%.1f (%.1f m): locked=%s barred=%s stuck=%s open=%.2f mod=%s",
                    tostring(door), ex, ey, ez, dist2d(ex, ey, x, y), tostring(door_locked(door)), tostring(barred),
                    tostring(stuck), if type(ratio) == "number" then ratio else -1, if rec then rec.state else "not seen"))
            end
        end
    end
    log(string.format("probe: %d things within %.0f m (%d entities), %d doors", n, r, objects, shown))
    local list = {}
    for _, it in ipairs(INTERIORS) do
        local dd = dist2d(it[2], it[3], x, y)
        if dd < 40 then
            table.insert(list, { d = dd, it = it })
        end
    end
    table.sort(list, function(a, b) return a.d < b.d end)
    for i = 1, math.min(#list, 12) do
        local it, dd = list[i].it, list[i].d
        local id = interior_at(it[2], it[3], it[4] + 1.0)
        local valid, ready = false, false
        if id ~= 0 then
            local _, v = call("INTERIOR::IS_VALID_INTERIOR", "i32->b", id)
            local _, r = call("INTERIOR::IS_INTERIOR_READY", "i32->b", id)
            valid, ready = v == true, r == true
        end
        log(string.format("probe interior %s at %.1f,%.1f,%.1f (%.0f m): id %d valid=%s ready=%s held=%s",
            it[1], it[2], it[3], it[4], dd, id, tostring(valid), tostring(ready), tostring(pinned[id] ~= nil)))
    end
    scan.phase = "idle"
    scan.nxt = 0
end

-- ---------------------------------------------------------------------------
-- Self-test: runs every part and writes PASS / FAIL lines
-- ---------------------------------------------------------------------------

-- wait_near: wait until the player is within 60 m of this point first (the unattended run).
local function selftest(wait_near: { number }?)
    testing = true
    tracing = true
    local saved = table.clone(on)
    test_saved = saved
    on.doors = false
    on.aim = false
    local pass, fail = 0, 0
    local function check(name: string, cond: boolean, detail: string?)
        if cond then
            pass += 1
        else
            fail += 1
        end
        log(string.format("selftest: %s %s%s", if cond then "PASS" else "FAIL", name, if detail then " (" .. detail .. ")" else ""))
    end
    local function finish(note: string)
        back_pos = nil
        on = saved
        test_saved = nil
        testing = false
        tracing = false
        pcall(function()
            local st = vise.stats()
            log(string.format("selftest: VISE tick cost last %d us, max %d us", st.last_tick_us, st.max_tick_us))
        end)
        log(string.format("selftest: END pass=%d fail=%d%s (learned: unlock step %d, entity type %d)",
            pass, fail, note, learned.step, learned.etype))
    end
    log("selftest: START (it moves you; Teleport back returns you)")

    -- 1. the player, in the world
    local ped: string? = nil
    for _ = 1, (if wait_near then 900 else 60) do
        ped = player_ped()
        if ped then
            local ok, x, y = coords_of(ped)
            if ok and not (x == 0 and y == 0) and (wait_near == nil or dist2d(x, y, wait_near[1], wait_near[2]) < 60) then
                break
            end
        end
        vise.wait(1000)
    end
    vise.wait(if wait_near then 15000 else 2000) -- let the start settle
    ped = player_ped()
    if not ped then
        check("player", false, "no player ped in time")
        finish("")
        return
    end
    local ok0, sx, sy, sz = coords_of(ped)
    check("player", ok0, string.format("ped %s at %.1f, %.1f, %.1f", hex(ped), sx, sy, sz))
    back_pos = { sx, sy, sz }

    -- 2. story places
    local okp, badp = 0, 0
    for i, p in ipairs(PLACES) do
        if unlock_place(p[1]) then
            okp += 1
        else
            badp += 1
        end
        if i % 40 == 0 then
            vise.wait(0)
        end
    end
    check("story places unlocked", okp == #PLACES, string.format("%d ok, %d failed", okp, badp))

    -- 3. Delights from outside, then inside, and weapons there
    local at, inside = go_to(DELIGHTS[1], DELIGHTS[2], DELIGHTS[3] + 1.0)
    log(string.format("selftest: at Delights' listed spot: interior there %d, player in %d", at, inside))
    local pp = player_ped()
    if pp then
        local okI, ent_in = call("INTERIOR::GET_INTERIOR_FROM_ENTITY", "h->i32", pp)
        log("selftest: GET_INTERIOR_FROM_ENTITY says " .. (if okI then tostring(ent_in) else "?"))
    end
    vise.wait(3000)
    ped = player_ped() or ped
    local okd, dx, dy, dz = coords_of(ped)
    check("teleported to Delights", okd and dist2d(dx, dy, DELIGHTS[1], DELIGHTS[2]) < 15, string.format("%.1f, %.1f, %.1f", dx, dy, dz))
    log("selftest: SNAP delights_first")
    vise.wait(3000)
    local entered = enter_interior("Delights Cabaret", DELIGHTS_IT)
    check("inside Delights", entered)
    log("selftest: SNAP delights_inside")
    vise.wait(4000)
    ped = player_ped() or ped
    local b0 = weapons_blocked(ped)
    if b0 == true then
        call("WEAPON::_ENABLE_WEAPON_SELECTION_FOR_PED", "h,b->", ped, false)
    end
    vise.wait(500)
    local b1 = weapons_blocked(ped)
    check("weapons allowed inside", b1 == false, string.format("blocked before %s, after %s", tostring(b0), tostring(b1)))

    -- 4. three other interiors, the nearest to Delights
    local near_list = {}
    for _, it in ipairs(INTERIORS) do
        local d = dist2d(it[2], it[3], DELIGHTS[1], DELIGHTS[2])
        if d > 20 and d < 3000 then
            table.insert(near_list, { d = d, it = it })
        end
    end
    table.sort(near_list, function(a, b) return a.d < b.d end)
    local tried, got = 0, 0
    for i = 1, math.min(3, #near_list) do
        local it = near_list[i].it
        tried += 1
        if enter_interior(it[1], it) then
            got += 1
        end
        log("selftest: SNAP inside_" .. string.gsub(string.lower(it[1]), "[^%w]", "_"))
        vise.wait(3000)
    end
    check("other interiors entered", got == tried, string.format("%d of %d", got, tried))
    if halted then
        finish(" (stopped: a game call crashed)")
        return
    end

    -- 5. doors: back outside Delights, wait for the objects to stream in
    go_to(DELIGHTS[1], DELIGHTS[2], DELIGHTS[3] + 1.0)
    ped = player_ped() or ped
    okd, dx, dy, dz = coords_of(ped)
    local n, prev = 0, -1
    for _ = 1, 12 do
        vise.wait(2000)
        n = fill_near(dx, dy, dz, 45.0, learned.etype)
        if n > 0 and n == prev then
            break
        end
        prev = n
    end

    -- which entity type lists objects, and doors among them (each object is asked "are you a door?" first)
    local best_type, best_doors, best_objs = learned.etype, -1, 0
    for _, t in ipairs({ 3, 4, 5, 0, 8 }) do
        n = fill_near(dx, dy, dz, 45.0, t)
        local objs, ndoors, first = 0, 0, ""
        for i = 0, math.min(n, 400) - 1 do
            local ent = entity_at(i)
            if ent then
                if first == "" then
                    first = hex(ent)
                end
                local okO, isobj = call("ENTITY::IS_ENTITY_AN_OBJECT", "h->b", ent)
                if okO and isobj == true then
                    objs += 1
                    if door_of(ent) ~= nil then
                        ndoors += 1
                    end
                end
            end
            if halted then
                break
            end
            if i % 25 == 24 then
                vise.wait(0)
            end
        end
        log(string.format("selftest: type %d at Delights: %d items, %d objects, %d doors, first %s", t, n, objs, ndoors, first))
        if halted then
            break
        end
        if ndoors > best_doors or (ndoors == best_doors and objs > best_objs) then
            best_type, best_doors, best_objs = t, ndoors, objs
        end
    end
    check("objects listed near the player", best_objs > 0, string.format("type %d: %d objects, %d doors", best_type, best_objs, best_doors))
    if halted then
        finish(" (stopped: a game call crashed)")
        return
    end
    if best_objs > 0 then
        learned.etype = best_type
        save_learned()
    end

    n = fill_near(dx, dy, dz, 45.0, learned.etype)
    local found: { [string]: any } = {}
    for i = 0, n - 1 do
        local ent = entity_at(i)
        if ent then
            local door = door_of(ent)
            if door ~= nil then
                found[tostring(door)] = door
            end
        end
        if i % 25 == 24 then
            vise.wait(0)
        end
    end
    local keys = {}
    for k in pairs(found) do
        table.insert(keys, k)
    end
    table.sort(keys)
    check("doors found around Delights", #keys > 0, string.format("%d items, %d doors", n, #keys))
    local locked_before, unlocked_now, held_open = 0, 0, 0
    for idx, key in ipairs(keys) do
        local door = found[key]
        local l0 = door_locked(door)
        local okb, barred = call("OBJECT::_IS_BARRED_DOOR", "u64->b", door)
        local oks, stuck = call("OBJECT::_IS_STUCK_DOOR", "u64->b", door)
        local okr, ratio = call("OBJECT::_GET_DOOR_OPEN_RATIO", "u64->f32", door)
        local result = "not locked"
        if l0 == true then
            locked_before += 1
            result = "still locked"
            for _, s in ipairs(step_order()) do
                STEPS[s](door)
                vise.wait(400)
                if door_locked(door) == false then
                    result = "unlocked by " .. STEP_NAMES[s]
                    unlocked_now += 1
                    if learned.step ~= s then
                        learned.step = s
                        save_learned()
                    end
                    break
                end
            end
            if result == "still locked" then
                hold_open(door)
                vise.wait(1200)
                local okr2, r2 = call("OBJECT::_GET_DOOR_OPEN_RATIO", "u64->f32", door)
                result = string.format("still locked; held open, ratio now %s", if okr2 then string.format("%.2f", r2) else "?")
                if okr2 and type(r2) == "number" and math.abs(r2) > 0.5 then
                    held_open += 1
                end
            end
        end
        if idx <= 16 then
            log(string.format("selftest: door %s locked=%s barred=%s stuck=%s ratio=%s -> %s", key, tostring(l0),
                if okb then tostring(barred) else "?", if oks then tostring(stuck) else "?",
                if okr and type(ratio) == "number" then string.format("%.2f", ratio) else "?", result))
        end
        if halted then
            break
        end
    end
    check("locked doors opened", unlocked_now + held_open == locked_before,
        string.format("%d locked, %d unlocked, %d held open", locked_before, unlocked_now, held_open))

    -- the hold-open call itself, on the first door that is shut
    for _, key in ipairs(keys) do
        local door = found[key]
        local okr, r = call("OBJECT::_GET_DOOR_OPEN_RATIO", "u64->f32", door)
        if okr and type(r) == "number" and math.abs(r) < 0.1 then
            hold_open(door)
            vise.wait(1500)
            local okr2, r2 = call("OBJECT::_GET_DOOR_OPEN_RATIO", "u64->f32", door)
            check("a door can be swung open", okr2 and type(r2) == "number" and math.abs(r2) > 0.5,
                string.format("door %s ratio %.2f -> %s", key, r, if okr2 then tostring(r2) else "?"))
            log("selftest: SNAP door_open")
            vise.wait(2000)
            call("OBJECT::_SET_DOOR_OPEN_RATIO", "u64,f32,b,i32->", door, 0.0, false, 1)
            break
        end
    end

    -- 6. the automatic door mode for a few scans, here
    stats = { seen = 0, unlocked = 0, forced = 0, failed = 0, relocked = 0 }
    doors = {}
    scan.phase = "idle"
    scan.nxt = 0
    scan.last_items = 0
    scan.last_doors = 0
    on.doors = not halted
    vise.wait(8000)
    on.doors = false
    check("auto door scan runs", scan.last_items > 0 and not halted, string.format("last scan %d items, %d doors; %d seen, %d unlocked, %d held open",
        scan.last_items, scan.last_doors, stats.seen, stats.unlocked, stats.forced))

    -- back where it started
    local _, inside_back = go_to(sx, sy, sz)
    log(string.format("selftest: back at the start (interior %d)", inside_back))
    finish(if halted then " (stopped: a game call crashed)" else "")
end

-- ---------------------------------------------------------------------------
-- Menu, keys and the on-screen line
-- ---------------------------------------------------------------------------

local bridge = MenuBridge.new()
local page = bridge:add_menu("open_access", "Open Access",
    "Enter locked places and use weapons anywhere. Your choices are remembered. Results in vise.log.")

local function set_flag(key: string, value: boolean, what: string)
    on[key] = value
    if key == "places" and value then
        places_last_pass = -1000.0
        places_report = true
    elseif key == "doors" and value then
        scan.phase = "idle"
        scan.nxt = 0
    end
    page:set_toggle(key, value)
    page:set_toggle("all", on.weapons and on.doors and on.places)
    save_settings()
    log(what .. (if value then ": ON" else ": OFF"))
end

local function set_all(value: boolean)
    set_flag("weapons", value, "weapons everywhere")
    set_flag("doors", value, "auto-unlock doors")
    set_flag("places", value, "unlock story places")
end

page:add_toggle("all", "Open everything", "Weapons everywhere, auto-unlock doors and all story places together. Ctrl+Shift+O.",
    on.weapons and on.doors and on.places, set_all)
page:add_toggle("weapons", "Weapons everywhere", "Clears the no-weapons bit that clubs and safe places set. Ctrl+Shift+W.", on.weapons,
    function(v) set_flag("weapons", v, "weapons everywhere") end)
page:add_toggle("doors", "Auto-unlock doors around me", "Finds the doors within 30 m and unlocks them; checks again every 10 s. Ctrl+Shift+D.", on.doors,
    function(v) set_flag("doors", v, "auto-unlock doors") end)
page:add_toggle("force", "Hold open doors that stay locked", "When a door's lock will not clear, swing it open and keep it open.", on.force,
    function(v) set_flag("force", v, "hold open stuck doors") end)
page:add_toggle("aim", "Unlock doors I aim at", "Any distance, with a weapon out.", on.aim,
    function(v) set_flag("aim", v, "unlock doors I aim at") end)
page:add_toggle("places", "Unlock all story places", "Clears the story 'unavailable' flag on " .. #PLACES .. " places every 20 s (not the prison, corrections or the characters' homes). Back up saves first.", on.places,
    function(v) set_flag("places", v, "unlock story places") end)
page:add_toggle("hud", "Show status on screen", "A line at the top left while something is on.", on.hud,
    function(v) set_flag("hud", v, "status line") end)
page:add_action("tp_delights", "Teleport to Delights Cabaret", "Unlocks it and puts you in its lobby.", teleport_delights)
page:add_action("tp_next", "Teleport to the next interior", "To its entrance, inside its area. Nearest first, then the next one out each time. Ctrl+Shift+N.", teleport_next)
page:add_action("tp_back", "Teleport back", "Returns to where you were before the teleports. Ctrl+Shift+B.", teleport_back)
page:add_action("probe", "Log what's around me", "Position, interior, weapon block, doors. Ctrl+Shift+L.", probe)
page:add_action("selftest", "Run self-test", "Moves you around Delights for about a minute and writes PASS / FAIL to vise.log.",
    function() add_job("selftest", function() selftest(nil) end, 900) end)

local keys = {
    all = MenuBridge.bind_key("O", { ctrl = true, shift = true }),
    weapons = MenuBridge.bind_key("W", { ctrl = true, shift = true }),
    doors = MenuBridge.bind_key("D", { ctrl = true, shift = true }),
    nxt = MenuBridge.bind_key("N", { ctrl = true, shift = true }),
    back = MenuBridge.bind_key("B", { ctrl = true, shift = true }),
    probe = MenuBridge.bind_key("L", { ctrl = true, shift = true }),
}

local status_line = ""
local function update_status()
    if halted then
        status_line = "Open Access: stopped (a game call crashed); restart the game"
        return
    end
    if not on.hud or not (on.weapons or on.doors or on.places or on.aim) then
        status_line = ""
        return
    end
    local parts = {}
    if on.weapons then table.insert(parts, "weapons") end
    if on.doors then table.insert(parts, string.format("doors %d open", stats.unlocked + stats.forced)) end
    if on.aim then table.insert(parts, "aim-unlock") end
    if on.places then table.insert(parts, "places") end
    status_line = "Open Access: " .. table.concat(parts, " | ")
end

pcall(function()
    if vise.ui.available() then
        vise.ui.on_hud(function()
            if status_line ~= "" then
                vise.ui.draw_rect(16, 18, 8 + #status_line * 7.5, 24, 0, 0, 0, 140, 4)
                vise.ui.draw_text(24, 22, status_line, 255, 255, 255, 230)
            end
        end)
    end
end)

-- Another script can start the self-test or ask for the Ctrl+Shift+L lines (the unattended test runs).
pcall(function()
    vise.events.on("open_access:probe", function(_payload: any)
        add_job("probe", probe, 5)
    end)
    vise.events.on("open_access:selftest", function(payload: any)
        local near: { number }? = nil
        if type(payload) == "table" and type(payload.x) == "number" and type(payload.y) == "number" then
            near = { payload.x, payload.y }
        end
        add_job("selftest", function() selftest(near) end, 1500)
    end)
end)

local started = false
local last_cmd: string? = nil
local menu_last_poll = 0.0

-- The command already in the menu's file at start is from an earlier session: remembered, not run.
local function poll_menu()
    local ok, raw = pcall(vise.menu.poll_cmd)
    if not ok or type(raw) ~= "string" or #raw == 0 or raw == last_cmd then
        return
    end
    last_cmd = raw
    bridge._last_seq = -math.huge
    bridge:dispatch_command_json(raw)
end

-- ---------------------------------------------------------------------------
-- Ticks
-- ---------------------------------------------------------------------------

local perf_last = 0.0

local function main_tick()
    if not started then
        started = true
        local ok, raw = pcall(vise.menu.poll_cmd)
        if ok and type(raw) == "string" then
            last_cmd = raw
        end
        bridge:sync(true)
        if on.places then
            places_report = true
        end
        log(string.format("v10 loaded (%d places, %d interiors; on: weapons=%s doors=%s places=%s). VISE menu > Extensions > Open Access",
            #PLACES, #INTERIORS, tostring(on.weapons), tostring(on.doors), tostring(on.places)))
        return
    end

    if clock - menu_last_poll >= 0.1 then
        menu_last_poll = clock
        poll_menu()
    end

    if keys.all() then set_all(not (on.weapons and on.doors and on.places)) end
    if keys.weapons() then set_flag("weapons", not on.weapons, "weapons everywhere") end
    if keys.doors() then set_flag("doors", not on.doors, "auto-unlock doors") end
    if keys.nxt() then teleport_next() end
    if keys.back() then teleport_back() end
    if keys.probe() then probe() end
    if bridge:is_dirty() then
        bridge:sync(false)
    end

    if halted then
        update_status()
        return
    end
    if next(pinned) ~= nil then
        local ped = player_ped()
        if ped then
            unpin_far(ped)
        end
    end
    if on.weapons or on.doors or on.aim then
        local ped = player_ped()
        if ped then
            if on.weapons then
                weapons_tick(ped)
            end
            if on.doors then
                scan_tick(ped)
                doors_follow_up()
                interiors_tick(ped)
                doors_report()
            end
        end
        if on.aim then
            local player = player_id()
            if player ~= nil then
                aim_tick(player)
            end
        end
    end
    places_tick()
    update_status()
    if clock - perf_last >= 300.0 then
        perf_last = clock
        if perf.n > 0 then
            log(perf_line())
            perf.n, perf.sum, perf.max, perf.over = 0, 0.0, 0.0, 0
        end
    end
end

vise.on_tick(function(dt: number)
    clock += (if type(dt) == "number" and dt > 0 and dt < 1 then dt else 1 / 60)
    if not has_clock then
        main_tick()
        return
    end
    local t0 = os.clock()
    main_tick()
    local ms = (os.clock() - t0) * 1000
    if perf.skip then
        perf.skip = false
        return
    end
    perf.n += 1
    perf.sum += ms
    if ms > perf.max then
        perf.max = ms
    end
    if ms > 1.0 then
        perf.over += 1
    end
end)

-- Runs the queued job. Jobs wait between their steps.
vise.on_tick(function(_dt: number)
    if queued == nil or job_running() then
        return
    end
    local job = queued :: { name: string, fn: () -> (), limit: number }
    queued = nil
    if halted and job.name ~= "selftest" then
        log(job.name .. ": not run, the mod stopped after a game call crashed")
        return
    end
    job_name = job.name
    job_started = clock
    job_limit = job.limit
    local ok, err = pcall(job.fn)
    if not ok then
        log(job.name .. " stopped: " .. tostring(err))
        if job.name == "selftest" then
            if test_saved then
                on = test_saved
                test_saved = nil
            end
            testing = false
            log("selftest: END pass=? fail=? (stopped by an error)")
        end
    end
    job_started = -1.0
end)
