local UI = {}
UI.__index = UI

local PANEL_H = 164
local RIGHT_PANEL_W = 244
local HISTORY_LIMIT = 42

local actionLabels = {
    searchFood = "food",
    searchWater = "water",
    rest = "rest",
    gather = "gather",
    useWarehouse = "store",
    buildHouse = "house",
    buildFarm = "farm",
    buildPaddock = "pen",
    buildMine = "mine",
    buildWarehouse = "store",
    buildShrine = "shrine",
    upgradeBuilding = "upgrade",
    worship = "pray",
    formCommunity = "settle",
    migrateCommunity = "move",
    reproduce = "birth",
    socialize = "social",
    help = "help",
    craftGear = "gear",
    attack = "attack",
    attackBuilding = "raze",
    explore = "explore"
}

local tabs = {
    { id = "world", label = "Overview" },
    { id = "selection", label = "Selection" },
    { id = "chronicle", label = "Chronicle" }
}

local iconColors = {
    people = { 0.66, 0.86, 1.0 },
    birth = { 1.0, 0.64, 0.78 },
    death = { 0.62, 0.62, 0.68 },
    food = { 0.96, 0.40, 0.26 },
    animals = { 0.82, 0.58, 0.30 },
    water = { 0.25, 0.62, 1.0 },
    wood = { 0.52, 0.34, 0.18 },
    stone = { 0.62, 0.64, 0.66 },
    iron = { 0.72, 0.78, 0.86 },
    gold = { 1.0, 0.78, 0.24 },
    house = { 0.95, 0.76, 0.42 },
    farm = { 0.36, 0.82, 0.34 },
    paddock = { 0.78, 0.58, 0.34 },
    mine = { 0.54, 0.50, 0.48 },
    warehouse = { 0.92, 0.68, 0.28 },
    shrine = { 0.68, 0.70, 1.0 },
    claim = { 0.74, 0.92, 0.52 },
    migration = { 0.78, 0.72, 1.0 },
    boat = { 0.38, 0.72, 0.92 },
    plan = { 1.0, 0.92, 0.44 },
    hunger = { 0.95, 0.48, 0.12 },
    fullness = { 0.95, 0.48, 0.12 },
    thirst = { 0.22, 0.58, 1.0 },
    hydration = { 0.22, 0.58, 1.0 },
    energy = { 0.98, 0.86, 0.26 },
    health = { 0.32, 0.86, 0.44 },
    stress = { 0.72, 0.22, 0.90 },
    calm = { 0.40, 0.82, 0.72 },
    social = { 0.92, 0.62, 1.0 },
    spirit = { 0.55, 0.68, 1.0 },
    aggression = { 0.92, 0.18, 0.14 },
    peace = { 0.42, 0.82, 0.58 },
    prosperity = { 0.22, 0.82, 0.46 },
    purpose = { 1.0, 0.78, 0.36 },
    gear = { 0.84, 0.86, 0.92 },
    relation = { 0.95, 0.42, 0.42 },
    disease = { 0.88, 0.26, 0.38 },
    cpu = { 0.92, 0.56, 0.22 },
    memory = { 0.58, 0.74, 1.0 },
    fps = { 0.44, 0.88, 0.58 }
}

local ICON_SIZE = 16
local ICON_COLS = 10
local ICON_ORDER = {
    "people", "birth", "death", "food", "animals", "water", "wood", "stone", "iron", "gold",
    "house", "farm", "paddock", "mine", "warehouse", "shrine", "claim", "migration", "boat", "plan",
    "hunger", "fullness", "thirst", "hydration", "energy", "health", "stress", "calm", "social", "spirit",
    "aggression", "peace", "prosperity", "purpose", "gear", "relation", "disease", "cpu", "memory", "fps"
}
local iconAtlas = {
    image = nil,
    quads = {},
    loaded = false,
    failed = false
}

local diseaseSnapshotFor

local function loadIconAtlas()
    if iconAtlas.loaded or iconAtlas.failed then
        return iconAtlas.loaded
    end
    if not love or not love.graphics or not love.graphics.newImage then
        iconAtlas.failed = true
        return false
    end

    local ok, image = pcall(love.graphics.newImage, "assets/ui_icons.png")
    if not ok or not image then
        iconAtlas.failed = true
        return false
    end

    image:setFilter("nearest", "nearest")
    local width, height = image:getDimensions()
    iconAtlas.image = image
    for index, name in ipairs(ICON_ORDER) do
        local col = (index - 1) % ICON_COLS
        local row = math.floor((index - 1) / ICON_COLS)
        iconAtlas.quads[name] = love.graphics.newQuad(col * ICON_SIZE, row * ICON_SIZE, ICON_SIZE, ICON_SIZE, width, height)
    end
    iconAtlas.loaded = true
    return true
end

function UI.new(sim)
    return setmetatable({
        sim = sim,
        activeTab = "world",
        selectionMode = "agent",
        tabButtons = {},
        projectButtons = {},
        chronicleButtons = {},
        selectedChronicleId = nil,
        saveButton = nil,
        saveStatus = nil,
        saveStatusTick = 0,
        diseaseHistory = {},
        lastDiseaseSampleTick = -9999,
        perf = {
            frameMs = 0,
            fps = 0,
            cpuPercent = 0,
            tickRate = 0,
            simWorkMs = 0,
            simStepMs = 0,
            simBacklog = 0,
            simPartial = false,
            luaMemoryMb = 0,
            textureMemoryMb = 0,
            drawCalls = 0,
            lastWall = love.timer and love.timer.getTime and love.timer.getTime() or os.clock(),
            lastCpu = os.clock(),
            lastTick = sim and sim.tick or 0
        }
    }, UI)
end

function UI:update(dt)
    self.perf.frameMs = (dt or 0) * 1000
    self.perf.fps = love.timer and love.timer.getFPS and love.timer.getFPS() or 0
    self.perf.luaMemoryMb = collectgarbage("count") / 1024
    local realtime = self.sim and self.sim.realtime or {}
    self.perf.simWorkMs = realtime.workMs or 0
    self.perf.simStepMs = realtime.avgStepMs or realtime.lastStepMs or 0
    self.perf.simBacklog = realtime.backlogTicks or 0
    self.perf.simPartial = realtime.partialStep == true

    local now = love.timer and love.timer.getTime and love.timer.getTime() or os.clock()
    local wallElapsed = now - (self.perf.lastWall or now)
    if wallElapsed >= 0.45 then
        local cpuNow = os.clock()
        local cpuElapsed = cpuNow - (self.perf.lastCpu or cpuNow)
        self.perf.cpuPercent = wallElapsed > 0 and math.max(0, cpuElapsed / wallElapsed * 100) or 0
        self.perf.tickRate = wallElapsed > 0 and ((self.sim.tick or 0) - (self.perf.lastTick or 0)) / wallElapsed or 0
        self.perf.lastWall = now
        self.perf.lastCpu = cpuNow
        self.perf.lastTick = self.sim.tick or 0

        if love.graphics and love.graphics.getStats then
            local stats = love.graphics.getStats()
            self.perf.textureMemoryMb = (stats.texturememory or 0) / 1024 / 1024
            self.perf.drawCalls = stats.drawcalls or 0
        end
    end

    if self.sim and (self.sim.tick or 0) >= (self.lastDiseaseSampleTick or -9999) + 12 then
        self.lastDiseaseSampleTick = self.sim.tick or 0
        self.diseaseHistory[#self.diseaseHistory + 1] = self:diseaseSnapshot()
        while #self.diseaseHistory > HISTORY_LIMIT do
            table.remove(self.diseaseHistory, 1)
        end
    end
end

function UI:diseaseSnapshot()
    return diseaseSnapshotFor(self.sim)
end

function UI:nextTab()
    local index = 1
    for i, tab in ipairs(tabs) do
        if tab.id == self.activeTab then
            index = i
            break
        end
    end
    self.activeTab = tabs[index % #tabs + 1].id
end

function UI:onWorldSelection(kind)
    if kind == "agent" or kind == "settlement" then
        self.activeTab = "selection"
        self.selectionMode = kind
    end
end

function UI:saveSimulation()
    if not self.sim or not self.sim.saveToFile then
        self.saveStatus = "Save unavailable"
        self.saveStatusTick = self.sim and self.sim.tick or 0
        return false
    end
    local ok, result = self.sim:saveToFile()
    self.saveStatus = ok and ("Saved " .. tostring(result)) or ("Save failed: " .. tostring(result))
    self.saveStatusTick = self.sim.tick or 0
    return ok
end

local function clamp(v, lo, hi)
    return math.max(lo, math.min(hi, v))
end

local function avg(agents, field)
    if #agents == 0 then
        return 0
    end
    local sum = 0
    for _, agent in ipairs(agents) do
        sum = sum + (agent[field] or 0)
    end
    return sum / #agents
end

local function wellbeing(agent, field)
    if agent.wellbeing then
        return agent:wellbeing(field)
    end
    if field == "fullness" then
        return 100 - (agent.hunger or 0)
    elseif field == "hydration" then
        return 100 - (agent.thirst or 0)
    elseif field == "calm" then
        return 100 - (agent.stress or 0)
    elseif field == "social" then
        return 100 - (agent.socialNeed or 0)
    elseif field == "peace" then
        return 100 - (agent.aggression or 0)
    end
    return agent[field] or 0
end

local function avgWellbeing(agents, field)
    if #agents == 0 then
        return 0
    end
    local sum = 0
    for _, agent in ipairs(agents) do
        sum = sum + wellbeing(agent, field)
    end
    return sum / #agents
end

local function countBoats(agents)
    local count = 0
    local planned = 0
    for _, agent in ipairs(agents) do
        if (agent.boatDurability or 0) > 0 then
            count = count + 1
        end
        if agent.planAction then
            planned = planned + 1
        end
    end
    return count, planned
end

local function countKeys(tbl)
    local count = 0
    for _ in pairs(tbl or {}) do
        count = count + 1
    end
    return count
end

local function countRoutes(routes)
    local count = 0
    for _ in pairs(routes or {}) do
        count = count + 1
    end
    return count
end

function diseaseSnapshotFor(sim)
    local agents = sim and sim.agents or {}
    local infected = 0
    local severe = 0
    local diseaseSum = 0
    local worstAgent = nil
    local byKind = {}
    for _, agent in ipairs(agents) do
        local disease = agent.disease or 0
        if agent.alive and disease > 0 then
            infected = infected + 1
            diseaseSum = diseaseSum + disease
            local kind = agent.diseaseKind or "unknown"
            local label = agent.diseaseName and agent:diseaseName() or kind
            local bucket = byKind[kind] or { kind = kind, label = label, count = 0, severity = 0 }
            bucket.count = bucket.count + 1
            bucket.severity = bucket.severity + disease
            byKind[kind] = bucket
            if disease >= 40 or (agent.health or 100) < 45 then
                severe = severe + 1
            end
            if not worstAgent or disease > (worstAgent.disease or 0) then
                worstAgent = agent
            end
        end
    end

    local settlements = 0
    local pressureSettlements = 0
    local highPressure = 0
    local pressureSum = 0
    local maxPressure = 0
    local worstCommunity = nil
    for _, community in pairs(sim and sim.communities or {}) do
        if (community.members or 0) > 0 then
            settlements = settlements + 1
            local pressure = community.diseasePressure or 0
            pressureSum = pressureSum + pressure
            if pressure > 0 then
                pressureSettlements = pressureSettlements + 1
            end
            if pressure >= 45 then
                highPressure = highPressure + 1
            end
            if pressure > maxPressure then
                maxPressure = pressure
                worstCommunity = community
            end
        end
    end

    return {
        tick = sim and sim.tick or 0,
        enabled = not sim or sim.diseaseEnabled ~= false,
        infected = infected,
        severe = severe,
        population = #agents,
        infectedRatio = #agents > 0 and infected / #agents or 0,
        avgDisease = infected > 0 and diseaseSum / infected or 0,
        settlements = settlements,
        pressureSettlements = pressureSettlements,
        highPressure = highPressure,
        avgPressure = settlements > 0 and pressureSum / settlements or 0,
        maxPressure = maxPressure,
        worstCommunity = worstCommunity,
        worstAgent = worstAgent,
        byKind = byKind
    }
end

local function rankedDiseaseKinds(snapshot)
    local ranked = {}
    for _, item in pairs(snapshot.byKind or {}) do
        ranked[#ranked + 1] = item
    end
    table.sort(ranked, function(a, b)
        if a.count == b.count then
            return a.severity > b.severity
        end
        return a.count > b.count
    end)
    return ranked
end

local function rankedDiseaseCommunities(sim)
    local ranked = {}
    for _, community in pairs(sim.communities or {}) do
        if (community.members or 0) > 0 then
            ranked[#ranked + 1] = {
                community = community,
                score = (community.diseasePressure or 0) + (community.infected or 0) * 3
            }
        end
    end
    table.sort(ranked, function(a, b)
        return a.score > b.score
    end)
    return ranked
end

local function countSimulationNodes(sim)
    local communities = 0
    for _, community in pairs(sim.communities or {}) do
        if (community.members or 0) > 0 then
            communities = communities + 1
        end
    end

    local nations = 0
    for _, nation in pairs(sim.nations or {}) do
        if (nation.members or 0) > 0 then
            nations = nations + 1
        end
    end

    local buildings = 0
    for _, building in ipairs(sim.world and sim.world.buildings or {}) do
        if building.active ~= false then
            buildings = buildings + 1
        end
    end

    local routes = 0
    for _ in pairs(sim.tradeRoutes or {}) do
        routes = routes + 1
    end

    return #((sim and sim.agents) or {}) + communities + nations + buildings + routes, {
        agents = #((sim and sim.agents) or {}),
        communities = communities,
        nations = nations,
        buildings = buildings,
        routes = routes
    }
end

local function selectedAgent(sim)
    return sim.agentById and sim:agentById(sim.selectedAgentId) or nil
end

local function selectedCommunity(sim)
    return sim.selectedCommunityId and sim.communities[sim.selectedCommunityId] or nil
end

local function topCommunity(sim)
    local best
    for _, community in pairs(sim.communities) do
        if not best or (community.members or 0) > (best.members or 0) then
            best = community
        end
    end
    return best
end

local function topNation(sim)
    local best
    for _, nation in pairs(sim.nations or {}) do
        if not best or (nation.dominance or 0) > (best.dominance or 0) then
            best = nation
        end
    end
    return best
end

local function relationSummary(sim, community)
    local worstName = "-"
    local worst = 0
    for otherId, relation in pairs(community.relations or {}) do
        if relation < worst and sim.communities[otherId] then
            worst = relation
            worstName = sim.communities[otherId].name
        end
    end
    return worstName, worst
end

local function rankedActions(sim)
    local ranked = {}
    for action, count in pairs(sim.stats.actions or {}) do
        ranked[#ranked + 1] = { action = actionLabels[action] or action, count = count }
    end
    table.sort(ranked, function(a, b)
        return a.count > b.count
    end)
    return ranked
end

local function taskMixLine(sim, community)
    if not community then
        return "-"
    end
    local scopeId = community.nationId or -community.id
    local counts = {}
    for _, agent in ipairs(sim.agents or {}) do
        if agent.alive and agent.nationTaskNationId == scopeId and agent.nationTask and (agent.nationTaskExpires or 0) > sim.tick then
            counts[agent.nationTask] = (counts[agent.nationTask] or 0) + 1
        end
    end
    local ranked = {}
    for task, count in pairs(counts) do
        ranked[#ranked + 1] = { task = task, count = count }
    end
    table.sort(ranked, function(a, b)
        return a.count > b.count
    end)
    local parts = {}
    for i = 1, math.min(4, #ranked) do
        parts[#parts + 1] = ranked[i].task .. " " .. ranked[i].count
    end
    return #parts > 0 and table.concat(parts, "   ") or "-"
end

local function setColor(color, alpha)
    love.graphics.setColor(color[1], color[2], color[3], alpha or color[4] or 1)
end

local function drawIcon(x, y, name, scale)
    scale = scale or 1
    if loadIconAtlas() and iconAtlas.quads[name] then
        love.graphics.setColor(1, 1, 1)
        love.graphics.draw(iconAtlas.image, iconAtlas.quads[name], math.floor(x), math.floor(y), 0, scale, scale)
        return
    end

    local s = 14 * scale
    local c = iconColors[name] or { 1, 1, 1 }
    setColor(c)

    if name == "people" then
        love.graphics.circle("fill", x + s * 0.34, y + s * 0.32, s * 0.20)
        love.graphics.circle("fill", x + s * 0.68, y + s * 0.34, s * 0.18)
        love.graphics.rectangle("fill", x + s * 0.18, y + s * 0.58, s * 0.66, s * 0.28)
    elseif name == "birth" then
        love.graphics.circle("fill", x + s * 0.5, y + s * 0.36, s * 0.20)
        love.graphics.rectangle("fill", x + s * 0.36, y + s * 0.58, s * 0.28, s * 0.28)
    elseif name == "death" then
        love.graphics.setLineWidth(2)
        love.graphics.line(x + s * 0.25, y + s * 0.25, x + s * 0.75, y + s * 0.75)
        love.graphics.line(x + s * 0.75, y + s * 0.25, x + s * 0.25, y + s * 0.75)
        love.graphics.setLineWidth(1)
    elseif name == "food" or name == "fullness" then
        love.graphics.circle("fill", x + s * 0.44, y + s * 0.55, s * 0.28)
        love.graphics.rectangle("fill", x + s * 0.56, y + s * 0.24, s * 0.16, s * 0.42)
    elseif name == "animals" then
        love.graphics.ellipse("fill", x + s * 0.50, y + s * 0.58, s * 0.34, s * 0.22)
        love.graphics.circle("fill", x + s * 0.78, y + s * 0.48, s * 0.14)
    elseif name == "water" or name == "thirst" or name == "hydration" then
        love.graphics.polygon("fill", x + s * 0.5, y + s * 0.12, x + s * 0.78, y + s * 0.58, x + s * 0.5, y + s * 0.90, x + s * 0.22, y + s * 0.58)
    elseif name == "wood" then
        love.graphics.rectangle("fill", x + s * 0.30, y + s * 0.18, s * 0.42, s * 0.68)
        love.graphics.setColor(0.26, 0.16, 0.08)
        love.graphics.line(x + s * 0.44, y + s * 0.22, x + s * 0.44, y + s * 0.82)
    elseif name == "stone" then
        love.graphics.polygon("fill", x + s * 0.18, y + s * 0.72, x + s * 0.36, y + s * 0.32, x + s * 0.68, y + s * 0.20, x + s * 0.86, y + s * 0.66, x + s * 0.58, y + s * 0.86)
    elseif name == "gold" then
        love.graphics.circle("fill", x + s * 0.50, y + s * 0.50, s * 0.34)
        love.graphics.setColor(0.36, 0.24, 0.04)
        love.graphics.circle("line", x + s * 0.50, y + s * 0.50, s * 0.24)
    elseif name == "iron" or name == "gear" then
        love.graphics.polygon("fill", x + s * 0.50, y + s * 0.12, x + s * 0.84, y + s * 0.50, x + s * 0.50, y + s * 0.88, x + s * 0.16, y + s * 0.50)
    elseif name == "house" then
        love.graphics.polygon("fill", x + s * 0.12, y + s * 0.48, x + s * 0.50, y + s * 0.16, x + s * 0.88, y + s * 0.48)
        love.graphics.rectangle("fill", x + s * 0.24, y + s * 0.48, s * 0.52, s * 0.38)
    elseif name == "farm" then
        love.graphics.rectangle("fill", x + s * 0.18, y + s * 0.22, s * 0.64, s * 0.60)
        love.graphics.setColor(0.16, 0.46, 0.16)
        love.graphics.line(x + s * 0.30, y + s * 0.24, x + s * 0.30, y + s * 0.82)
        love.graphics.line(x + s * 0.50, y + s * 0.24, x + s * 0.50, y + s * 0.82)
        love.graphics.line(x + s * 0.70, y + s * 0.24, x + s * 0.70, y + s * 0.82)
    elseif name == "warehouse" then
        love.graphics.rectangle("fill", x + s * 0.18, y + s * 0.34, s * 0.64, s * 0.48)
        love.graphics.polygon("fill", x + s * 0.16, y + s * 0.34, x + s * 0.50, y + s * 0.14, x + s * 0.84, y + s * 0.34)
    elseif name == "shrine" or name == "spirit" then
        love.graphics.rectangle("fill", x + s * 0.44, y + s * 0.18, s * 0.12, s * 0.62)
        love.graphics.rectangle("fill", x + s * 0.24, y + s * 0.34, s * 0.52, s * 0.12)
    elseif name == "calm" then
        love.graphics.circle("line", x + s * 0.50, y + s * 0.50, s * 0.34)
        love.graphics.circle("fill", x + s * 0.50, y + s * 0.50, s * 0.12)
    elseif name == "stress" then
        love.graphics.setLineWidth(2)
        love.graphics.line(x + s * 0.20, y + s * 0.28, x + s * 0.48, y + s * 0.50, x + s * 0.34, y + s * 0.50, x + s * 0.74, y + s * 0.82)
        love.graphics.setLineWidth(1)
    elseif name == "peace" then
        love.graphics.circle("fill", x + s * 0.50, y + s * 0.50, s * 0.32)
        love.graphics.setColor(0.08, 0.09, 0.10)
        love.graphics.rectangle("fill", x + s * 0.32, y + s * 0.45, s * 0.36, s * 0.10)
    elseif name == "aggression" then
        love.graphics.polygon("fill", x + s * 0.5, y + s * 0.12, x + s * 0.78, y + s * 0.82, x + s * 0.22, y + s * 0.82)
    elseif name == "energy" then
        love.graphics.polygon("fill", x + s * 0.58, y + s * 0.08, x + s * 0.28, y + s * 0.52, x + s * 0.52, y + s * 0.52, x + s * 0.40, y + s * 0.92, x + s * 0.78, y + s * 0.42, x + s * 0.54, y + s * 0.42)
    elseif name == "health" then
        love.graphics.rectangle("fill", x + s * 0.42, y + s * 0.16, s * 0.16, s * 0.68)
        love.graphics.rectangle("fill", x + s * 0.18, y + s * 0.42, s * 0.64, s * 0.16)
    elseif name == "disease" then
        love.graphics.circle("fill", x + s * 0.50, y + s * 0.50, s * 0.30)
        love.graphics.setColor(0.08, 0.09, 0.10)
        love.graphics.circle("fill", x + s * 0.38, y + s * 0.42, s * 0.05)
        love.graphics.circle("fill", x + s * 0.58, y + s * 0.56, s * 0.06)
        love.graphics.circle("fill", x + s * 0.54, y + s * 0.35, s * 0.04)
    elseif name == "cpu" then
        love.graphics.rectangle("fill", x + s * 0.22, y + s * 0.22, s * 0.56, s * 0.56)
        love.graphics.setColor(0.08, 0.09, 0.10)
        love.graphics.rectangle("line", x + s * 0.34, y + s * 0.34, s * 0.32, s * 0.32)
    elseif name == "memory" then
        love.graphics.rectangle("fill", x + s * 0.22, y + s * 0.26, s * 0.56, s * 0.48)
        love.graphics.setColor(0.08, 0.09, 0.10)
        love.graphics.line(x + s * 0.32, y + s * 0.38, x + s * 0.68, y + s * 0.38)
        love.graphics.line(x + s * 0.32, y + s * 0.50, x + s * 0.68, y + s * 0.50)
        love.graphics.line(x + s * 0.32, y + s * 0.62, x + s * 0.68, y + s * 0.62)
    elseif name == "fps" then
        love.graphics.setLineWidth(2)
        love.graphics.arc("line", x + s * 0.50, y + s * 0.58, s * 0.34, math.pi, 0)
        love.graphics.line(x + s * 0.50, y + s * 0.58, x + s * 0.70, y + s * 0.40)
        love.graphics.setLineWidth(1)
    elseif name == "prosperity" or name == "purpose" then
        love.graphics.circle("fill", x + s * 0.50, y + s * 0.50, s * 0.34)
        love.graphics.setColor(0.08, 0.09, 0.10)
        love.graphics.circle("line", x + s * 0.50, y + s * 0.50, s * 0.22)
    else
        love.graphics.rectangle("fill", x + s * 0.22, y + s * 0.22, s * 0.56, s * 0.56)
    end
    love.graphics.setColor(1, 1, 1)
end

local function drawMetric(x, y, w, icon, label, value, maxValue)
    maxValue = maxValue or 100
    if w <= 34 then
        return
    end
    love.graphics.setColor(0.08, 0.09, 0.10, 0.78)
    love.graphics.rectangle("fill", x, y, w, 22)
    drawIcon(x + 4, y + 4, icon, 0.85)
    love.graphics.setColor(0.20, 0.22, 0.24, 1)
    love.graphics.rectangle("fill", x + 24, y + 13, w - 30, 5)
    setColor(iconColors[icon] or { 1, 1, 1 })
    love.graphics.rectangle("fill", x + 24, y + 13, (w - 30) * clamp((value or 0) / maxValue, 0, 1), 5)
    love.graphics.setColor(1, 1, 1)
    love.graphics.printf(label .. " " .. math.floor(value or 0), x + 24, y + 2, w - 28)
end

local function drawPill(x, y, icon, text, w)
    w = w or 96
    if w <= 30 then
        return
    end
    love.graphics.setColor(0.08, 0.09, 0.10, 0.78)
    love.graphics.rectangle("fill", x, y, w, 22)
    drawIcon(x + 5, y + 4, icon, 0.82)
    love.graphics.setColor(1, 1, 1)
    love.graphics.printf(tostring(text), x + 25, y + 4, w - 29)
end

local function drawSystemMetric(x, y, w, icon, label, value, maxValue, suffix)
    local ratio = clamp((value or 0) / (maxValue or 100), 0, 1)
    love.graphics.setColor(0.08, 0.09, 0.10, 0.82)
    love.graphics.rectangle("fill", x, y, w, 25)
    drawIcon(x + 6, y + 6, icon, 0.78)
    love.graphics.setColor(0.66, 0.70, 0.74)
    love.graphics.print(label, x + 28, y + 3)
    love.graphics.setColor(1, 1, 1)
    love.graphics.printf(string.format("%.1f%s", value or 0, suffix or ""), x + 78, y + 3, w - 84, "right")
    love.graphics.setColor(0.20, 0.22, 0.24, 1)
    love.graphics.rectangle("fill", x + 28, y + 18, w - 34, 4)
    setColor(iconColors[icon] or { 1, 1, 1 })
    love.graphics.rectangle("fill", x + 28, y + 18, (w - 34) * ratio, 4)
end

local function drawSparkline(history, x, y, w, h, field, maxValue, color)
    love.graphics.setColor(0.08, 0.09, 0.10, 0.78)
    love.graphics.rectangle("fill", x, y, w, h)
    love.graphics.setColor(0.18, 0.20, 0.22)
    love.graphics.line(x, y + h * 0.5, x + w, y + h * 0.5)
    if #history < 2 then
        return
    end
    setColor(color or iconColors.disease)
    love.graphics.setLineWidth(2)
    for i = 2, #history do
        local a = history[i - 1][field] or 0
        local b = history[i][field] or 0
        local x1 = x + (i - 2) / math.max(1, #history - 1) * w
        local x2 = x + (i - 1) / math.max(1, #history - 1) * w
        local y1 = y + h - clamp(a / maxValue, 0, 1) * h
        local y2 = y + h - clamp(b / maxValue, 0, 1) * h
        love.graphics.line(x1, y1, x2, y2)
    end
    love.graphics.setLineWidth(1)
end

local function activeNationName(nation)
    return nation and nation.name or "local"
end

local function diplomacySummary(sim, nation)
    if not nation then
        return "diplomacy local"
    end
    local wars, allies, hostile = 0, 0, 0
    for otherId, state in pairs(nation.diplomacy or {}) do
        if sim.nations and sim.nations[otherId] then
            if state.state == "war" then
                wars = wars + 1
            elseif state.state == "allied" then
                allies = allies + 1
            elseif state.state == "hostile" or state.state == "tense" then
                hostile = hostile + 1
            end
        end
    end
    return "diplomacy W" .. tostring(wars)
        .. " A" .. tostring(allies)
        .. " T" .. tostring(hostile)
        .. " mobilization " .. tostring(math.floor((nation.mobilization or 0) * 100))
end

local function drawSectionTitle(x, y, w, title, subtitle)
    love.graphics.setColor(0.90, 0.94, 0.96)
    love.graphics.printf(title, x, y, w)
    if subtitle then
        love.graphics.setColor(0.58, 0.64, 0.68)
        love.graphics.printf(subtitle, x, y + 16, w)
    end
end

local function drawStatRow(items, x, y, w)
    local gap = 6
    local count = math.max(1, #items)
    local itemW = math.max(66, math.floor((w - gap * (count - 1)) / count))
    for i, item in ipairs(items) do
        local px = x + (i - 1) * (itemW + gap)
        if px + itemW <= x + w + 1 then
            drawPill(px, y, item.icon, item.text, itemW)
        end
    end
end

local function drawMetricRow(items, x, y, w)
    local gap = 6
    local count = math.max(1, #items)
    local itemW = math.max(88, math.floor((w - gap * (count - 1)) / count))
    for i, item in ipairs(items) do
        local px = x + (i - 1) * (itemW + gap)
        if px + itemW <= x + w + 1 then
            drawMetric(px, y, itemW, item.icon, item.label, item.value, item.max)
        end
    end
end

local function latestChronicle(sim, limit)
    local source = sim and sim.chronicle or {}
    local result = {}
    for i = #source, math.max(1, #source - (limit or 6) + 1), -1 do
        result[#result + 1] = source[i]
    end
    return result
end

local function eventColor(event)
    if not event then
        return { 0.68, 0.72, 0.76 }
    end
    if event.importance == "high" then
        return { 0.95, 0.66, 0.42 }
    elseif event.kind == "disease" then
        return iconColors.disease
    elseif event.kind == "nation" then
        return iconColors.claim
    elseif event.kind == "trade" then
        return iconColors.water
    elseif event.kind == "conflict" or event.kind == "war" then
        return iconColors.aggression
    end
    return { 0.74, 0.80, 0.84 }
end

local function selectedChronicleEvent(sim, id)
    local chronicle = sim and sim.chronicle or {}
    if id then
        for _, event in ipairs(chronicle) do
            if event.id == id then
                return event
            end
        end
    end
    return chronicle[#chronicle]
end

local function drawTabs(self, panelY, ww)
    self.tabButtons = {}
    local x = 12
    for _, tab in ipairs(tabs) do
        local w = math.max(72, love.graphics.getFont():getWidth(tab.label) + 24)
        local active = self.activeTab == tab.id
        love.graphics.setColor(active and 0.18 or 0.09, active and 0.22 or 0.11, active and 0.25 or 0.13, 0.96)
        love.graphics.rectangle("fill", x, panelY + 7, w, 22)
        love.graphics.setColor(active and 0.88 or 0.42, active and 0.94 or 0.46, active and 1.0 or 0.50, 1)
        love.graphics.rectangle("line", x, panelY + 7, w, 22)
        love.graphics.setColor(1, 1, 1)
        love.graphics.print(tab.label, x + 12, panelY + 11)
        self.tabButtons[#self.tabButtons + 1] = { id = tab.id, x = x, y = panelY + 7, w = w, h = 22 }
        x = x + w + 6
    end
    love.graphics.setColor(0.46, 0.50, 0.54)
    love.graphics.printf("Click selects   RMB drag   Wheel zoom   WASD pan   Space pause   Ctrl+S save", x + 10, panelY + 12, math.max(120, ww - x - 22), "right")
end

function UI:drawWorldPanel(x, y, w, paused, speed)
    local sim = self.sim
    local boats, planned = countBoats(sim.agents)
    local topSettle = topCommunity(sim)
    local nation = topNation(sim)
    local snap = diseaseSnapshotFor(sim)
    local totals = sim.world.totals or {}

    drawSectionTitle(
        x,
        y,
        w,
        "World tick " .. tostring(sim.tick) .. "   speed " .. tostring(speed) .. "x" .. (paused and "   paused" or ""),
        "Top settlement: " .. (topSettle and topSettle.name or "-") .. "   Leading nation: " .. (nation and nation.name or "-")
    )

    drawStatRow({
        { icon = "people", text = tostring(#sim.agents) },
        { icon = "birth", text = tostring(sim.stats.births or 0) },
        { icon = "death", text = tostring(sim.stats.deaths or 0) },
        { icon = "warehouse", text = tostring(sim:communityCount()) },
        { icon = "claim", text = tostring(sim:nationCount()) },
        { icon = "water", text = tostring(countRoutes(sim.tradeRoutes)) },
        { icon = "boat", text = tostring(boats) },
        { icon = "plan", text = tostring(planned) }
    }, x, y + 34, math.min(w, 760))

    drawMetricRow({
        { icon = "fullness", label = "Food", value = avgWellbeing(sim.agents, "fullness") },
        { icon = "hydration", label = "Water", value = avgWellbeing(sim.agents, "hydration") },
        { icon = "calm", label = "Calm", value = avgWellbeing(sim.agents, "calm") },
        { icon = "prosperity", label = "Prosper", value = avg(sim.agents, "prosperity") },
        { icon = "disease", label = "Infected", value = snap.infectedRatio * 100 },
        { icon = "spirit", label = "Spirit", value = avg(sim.agents, "spirituality") }
    }, x, y + 64, math.min(w, 760))

    local resourceX = x + math.min(w, 780)
    if resourceX + 260 < x + w then
        drawStatRow({
            { icon = "food", text = tostring(math.floor(totals.food or 0)) },
            { icon = "wood", text = tostring(math.floor(totals.wood or 0)) },
            { icon = "stone", text = tostring(math.floor(totals.stone or 0)) },
            { icon = "iron", text = tostring(math.floor(totals.iron or 0)) },
            { icon = "gold", text = tostring(math.floor(totals.gold or 0)) }
        }, resourceX, y + 34, x + w - resourceX)
        love.graphics.setColor(0.66, 0.70, 0.74)
        love.graphics.printf("global stock", resourceX, y + 60, x + w - resourceX)
    end

    local events = latestChronicle(sim, 2)
    love.graphics.setColor(0.70, 0.76, 0.80)
    love.graphics.printf("Recent events", x, y + 96, 130)
    for i, event in ipairs(events) do
        setColor(eventColor(event))
        love.graphics.printf("t" .. tostring(event.tick) .. "  " .. event.title, x + 116, y + 96 + (i - 1) * 18, w - 116)
    end
end

function UI:drawAgentPanel(x, y, w)
    local sim = self.sim
    local agent = selectedAgent(sim)
    if not agent then
        love.graphics.setColor(0.74, 0.78, 0.82)
        love.graphics.printf("Right-click an agent to inspect needs, task, memory-facing state and inventory.", x, y + 28, w, "center")
        return
    end

    local community = agent.communityId and sim.communities[agent.communityId]
    local nation = community and community.nationId and sim.nations[community.nationId]
    love.graphics.setColor(1, 1, 1)
    love.graphics.printf("Agent #" .. agent.id .. "   " .. tostring(agent.action or "-") .. "   task " .. tostring(agent.projectTask or agent.nationTask or "-"), x, y, w)

    local colW = math.max(112, math.floor((w - 18) / 4))
    drawMetric(x, y + 22, colW, "fullness", "Full", wellbeing(agent, "fullness"))
    drawMetric(x + colW + 6, y + 22, colW, "hydration", "Water", wellbeing(agent, "hydration"))
    drawMetric(x + (colW + 6) * 2, y + 22, colW, "energy", "Rested", agent.energy)
    drawMetric(x + (colW + 6) * 3, y + 22, colW, "health", "Health", agent.health)
    drawMetric(x, y + 50, colW, "calm", "Calm", wellbeing(agent, "calm"))
    drawMetric(x + colW + 6, y + 50, colW, "social", "Social", wellbeing(agent, "social"))
    drawMetric(x + (colW + 6) * 2, y + 50, colW, "spirit", "Spirit", agent.spirituality or 0)
    drawMetric(x + (colW + 6) * 3, y + 50, colW, "peace", "Peace", wellbeing(agent, "peace"))
    drawMetric(x, y + 78, colW, "prosperity", "Prosper", agent.prosperity or 0)
    drawMetric(x + colW + 6, y + 78, colW, "purpose", "Purpose", agent.purpose or 0)

    local invX = x + (colW + 6) * 2
    drawPill(invX, y + 78, "food", tostring(agent.inventory.food or 0), 72)
    drawPill(invX + 78, y + 78, "animals", tostring(agent.inventory.animals or 0), 72)
    drawPill(invX + 156, y + 78, "wood", tostring(agent.inventory.wood or 0), 72)
    drawPill(invX + 234, y + 78, "stone", tostring(agent.inventory.stone or 0), 72)
    drawPill(invX + 312, y + 78, "iron", tostring(agent.inventory.iron or 0), 72)
    drawPill(invX + 390, y + 78, "gold", tostring(agent.inventory.gold or 0), 72)

    love.graphics.setColor(0.84, 0.88, 0.92)
    love.graphics.printf("Home " .. tostring(agent.homeId or "-") .. "   Age " .. string.format("%.1f", agent.age) .. "   Role " .. tostring(agent.rolePreference or "-") .. "   Settlement " .. (community and community.name or "-") .. "   " .. (nation and nation.name or "local settlement AI"), x, y + 107, w)
end

function UI:drawSettlementPanel(x, y, w)
    local sim = self.sim
    local selected = selectedCommunity(sim)
    self.projectButtons = {}
    if not selected then
        love.graphics.setColor(0.74, 0.78, 0.82)
        love.graphics.printf("Left-click claimed land to inspect a settlement and force its strategy while testing.", x, y + 28, w, "center")
        return
    end

    local nation = selected.nationId and sim.nations and sim.nations[selected.nationId]
    local worstName, worst = relationSummary(sim, selected)
    love.graphics.setColor(selected.color)
    love.graphics.rectangle("fill", x, y + 2, 12, 12)
    love.graphics.setColor(1, 1, 1)
    love.graphics.printf(selected.name .. " #" .. selected.id .. "   " .. (nation and nation.name or "Local micro AI"), x + 18, y, w - 18)

    drawPill(x, y + 22, "people", tostring(selected.members or 0), 78)
    drawPill(x + 84, y + 22, "house", tostring(selected.houses or 0), 78)
    drawPill(x + 168, y + 22, "farm", tostring(selected.farms or 0), 78)
    drawPill(x + 252, y + 22, "animals", tostring(selected.paddocks or 0), 78)
    drawPill(x + 336, y + 22, "mine", tostring(selected.mines or 0), 78)
    drawPill(x + 420, y + 22, "warehouse", tostring(selected.warehouses or 0), 84)
    drawPill(x + 510, y + 22, "shrine", tostring(selected.shrines or 0), 78)
    drawPill(x + 594, y + 22, "water", tostring(selected.ports or 0), 78)
    drawPill(x + 678, y + 22, "claim", tostring(countKeys(selected.claims)), 84)

    local barW = math.max(96, math.floor((w - 24) / 5))
    drawMetric(x, y + 50, barW, "prosperity", "Prosper", selected.avgProsperity or 0)
    drawMetric(x + barW + 6, y + 50, barW, "spirit", "Spirit", selected.avgSpirituality or 0)
    drawMetric(x + (barW + 6) * 2, y + 50, barW, "gear", "Arms", (selected.avgArmament or 0) * 100)
    drawMetric(x + (barW + 6) * 3, y + 50, barW, "relation", worstName .. " " .. math.floor(worst), math.abs(worst), 100)
    drawMetric(x + (barW + 6) * 4, y + 50, barW, "stress", "Disease", selected.diseasePressure or 0)

    drawPill(x, y + 78, "food", tostring(math.floor(selected.store.food or 0)), 78)
    drawPill(x + 84, y + 78, "animals", tostring(math.floor(selected.store.animals or 0)), 78)
    drawPill(x + 168, y + 78, "wood", tostring(math.floor(selected.store.wood or 0)), 78)
    drawPill(x + 252, y + 78, "stone", tostring(math.floor(selected.store.stone or 0)), 78)
    drawPill(x + 336, y + 78, "iron", tostring(math.floor(selected.store.iron or 0)), 78)
    drawPill(x + 420, y + 78, "gold", tostring(math.floor(selected.store.gold or 0)), 78)

    love.graphics.setColor(0.78, 0.82, 0.86)
    love.graphics.printf("Active tasks: " .. taskMixLine(sim, selected), x, y + 108, w)
end

function UI:drawSelectionPanel(x, y, w)
    local sim = self.sim
    local agent = selectedAgent(sim)
    local community = selectedCommunity(sim)

    if self.selectionMode == "agent" and agent then
        local agentCommunity = agent.communityId and sim.communities[agent.communityId]
        local nation = agentCommunity and agentCommunity.nationId and sim.nations[agentCommunity.nationId]
        drawSectionTitle(
            x,
            y,
            w,
            "Agent " .. tostring(agent.id) .. "   " .. tostring(agent.action or "idle"),
            (agentCommunity and agentCommunity.name or "wanderer") .. "   " .. activeNationName(nation) .. "   age " .. string.format("%.1f", agent.age or 0)
        )
        drawMetricRow({
            { icon = "fullness", label = "Food", value = wellbeing(agent, "fullness") },
            { icon = "hydration", label = "Water", value = wellbeing(agent, "hydration") },
            { icon = "energy", label = "Energy", value = agent.energy or 0 },
            { icon = "health", label = "Health", value = agent.health or 0 },
            { icon = "calm", label = "Calm", value = wellbeing(agent, "calm") },
            { icon = "prosperity", label = "Prosper", value = agent.prosperity or 0 }
        }, x, y + 36, math.min(w, 760))

        local invX = x + math.min(w, 780)
        if invX + 250 < x + w then
            drawStatRow({
                { icon = "food", text = tostring(agent.inventory.food or 0) },
                { icon = "animals", text = tostring(agent.inventory.animals or 0) },
                { icon = "wood", text = tostring(agent.inventory.wood or 0) },
                { icon = "stone", text = tostring(agent.inventory.stone or 0) },
                { icon = "iron", text = tostring(agent.inventory.iron or 0) },
                { icon = "gold", text = tostring(agent.inventory.gold or 0) }
            }, invX, y + 36, x + w - invX)
            love.graphics.setColor(0.66, 0.70, 0.74)
            love.graphics.printf("inventory   role " .. tostring(agent.rolePreference or "-") .. "   task " .. tostring(agent.projectTask or agent.nationTask or "-"), invX, y + 66, x + w - invX)
        end

        local disease = agent.diseaseName and agent:diseaseName() or nil
        love.graphics.setColor(0.74, 0.80, 0.84)
        love.graphics.printf(
            "Purpose " .. tostring(math.floor(agent.purpose or 0))
                .. "   Social " .. tostring(math.floor(wellbeing(agent, "social")))
                .. "   Peace " .. tostring(math.floor(wellbeing(agent, "peace")))
                .. "   Disease " .. (disease or "-") .. " " .. tostring(math.floor(agent.disease or 0)),
            x,
            y + 94,
            w
        )
        return
    end

    if community then
        self.selectionMode = "settlement"
        local nation = community.nationId and sim.nations and sim.nations[community.nationId]
        local worstName, worst = relationSummary(sim, community)
        drawSectionTitle(
            x,
            y,
            w,
            community.name,
            activeNationName(nation) .. "   members " .. tostring(community.members or 0) .. "   claims " .. tostring(countKeys(community.claims))
        )
        drawStatRow({
            { icon = "people", text = tostring(community.members or 0) },
            { icon = "house", text = tostring(community.houses or 0) },
            { icon = "farm", text = tostring(community.farms or 0) },
            { icon = "animals", text = tostring(community.paddocks or 0) },
            { icon = "mine", text = tostring(community.mines or 0) },
            { icon = "warehouse", text = tostring(community.warehouses or 0) },
            { icon = "shrine", text = tostring(community.shrines or 0) },
            { icon = "water", text = tostring(community.ports or 0) }
        }, x, y + 34, math.min(w, 760))

        drawMetricRow({
            { icon = "prosperity", label = "Prosper", value = community.avgProsperity or 0 },
            { icon = "spirit", label = "Spirit", value = community.avgSpirituality or 0 },
            { icon = "gear", label = "Arms", value = (community.avgArmament or 0) * 100 },
            { icon = "disease", label = "Disease", value = community.diseasePressure or 0 },
            { icon = "relation", label = "Worst", value = math.abs(worst), max = 100 }
        }, x, y + 64, math.min(w, 760))

        local storeX = x + math.min(w, 780)
        if storeX + 250 < x + w then
            drawStatRow({
                { icon = "food", text = tostring(math.floor(community.store.food or 0)) },
                { icon = "animals", text = tostring(math.floor(community.store.animals or 0)) },
                { icon = "wood", text = tostring(math.floor(community.store.wood or 0)) },
                { icon = "stone", text = tostring(math.floor(community.store.stone or 0)) },
                { icon = "iron", text = tostring(math.floor(community.store.iron or 0)) },
                { icon = "gold", text = tostring(math.floor(community.store.gold or 0)) }
            }, storeX, y + 34, x + w - storeX)
            love.graphics.setColor(0.66, 0.70, 0.74)
            love.graphics.printf("warehouse stock", storeX, y + 64, x + w - storeX)
        end

        love.graphics.setColor(0.74, 0.80, 0.84)
        love.graphics.printf("Tasks: " .. taskMixLine(sim, community) .. "   weakest relation: " .. worstName .. " " .. tostring(math.floor(worst)), x, y + 96, w)
        love.graphics.setColor(0.62, 0.70, 0.74)
        love.graphics.printf(diplomacySummary(sim, nation), x, y + 114, w)
        return
    end

    drawSectionTitle(x, y, w, "Nothing selected", "Click an agent or claimed land to inspect it.")
end

function UI:drawResourcesPanel(x, y, w)
    local sim = self.sim
    local totals = sim.world.totals
    love.graphics.setColor(1, 1, 1)
    love.graphics.printf("World stock, structures and current action mix", x, y, w)

    drawPill(x, y + 24, "food", tostring(math.floor(totals.food or 0)), 92)
    drawPill(x + 100, y + 24, "animals", tostring(math.floor(totals.animals or 0)), 92)
    drawPill(x + 200, y + 24, "wood", tostring(math.floor(totals.wood or 0)), 92)
    drawPill(x + 300, y + 24, "stone", tostring(math.floor(totals.stone or 0)), 92)
    drawPill(x + 400, y + 24, "iron", tostring(math.floor(totals.iron or 0)), 92)
    drawPill(x + 500, y + 24, "gold", tostring(math.floor(totals.gold or 0)), 92)
    drawPill(x + 600, y + 24, "house", tostring(totals.houses or 0), 78)
    drawPill(x + 684, y + 24, "farm", tostring(totals.farms or 0), 78)
    drawPill(x + 768, y + 24, "warehouse", tostring(totals.warehouses or 0), 84)
    drawPill(x + 858, y + 24, "shrine", tostring(totals.shrines or 0), 78)
    drawPill(x + 942, y + 24, "water", tostring(totals.ports or 0), 78)

    local ranked = rankedActions(sim)
    local ax = x
    local ay = y + 62
    for i = 1, math.min(8, #ranked) do
        local item = ranked[i]
        local label = item.action .. " " .. item.count
        drawPill(ax, ay, item.action == "food" and "food" or "plan", label, 112)
        ax = ax + 120
        if ax + 112 > x + w then
            ax = x
            ay = ay + 26
        end
    end
end

function UI:drawDiseasePanel(x, y, w)
    local sim = self.sim
    local snap = diseaseSnapshotFor(sim)
    local ranked = rankedDiseaseCommunities(sim)
    local diseaseKinds = rankedDiseaseKinds(snap)
    local status = snap.enabled and "enabled" or "off"
    local infectedPct = snap.population > 0 and snap.infectedRatio * 100 or 0

    love.graphics.setColor(1, 1, 1)
    love.graphics.printf("Disease spread, pressure and outbreak trend   " .. status, x, y, w)

    drawPill(x, y + 22, "disease", tostring(snap.infected), 86)
    drawPill(x + 94, y + 22, "health", tostring(snap.severe), 86)
    drawPill(x + 188, y + 22, "warehouse", tostring(snap.pressureSettlements), 98)
    drawPill(x + 294, y + 22, "stress", tostring(snap.highPressure), 86)
    drawPill(x + 388, y + 22, "people", string.format("%.1f%%", infectedPct), 96)

    local barW = math.max(100, math.floor((w - 24) / 5))
    drawMetric(x, y + 50, barW, "disease", "Infected", infectedPct, 100)
    drawMetric(x + barW + 6, y + 50, barW, "stress", "Avg press", snap.avgPressure, 100)
    drawMetric(x + (barW + 6) * 2, y + 50, barW, "relation", "Max press", snap.maxPressure, 100)
    drawMetric(x + (barW + 6) * 3, y + 50, barW, "health", "Severity", snap.avgDisease, 100)
    drawMetric(x + (barW + 6) * 4, y + 50, barW, "house", "Settles", snap.settlements, math.max(1, snap.settlements))

    local worst = snap.worstCommunity
    local worstText = worst and (worst.name .. " pressure " .. math.floor(worst.diseasePressure or 0) .. " infected " .. tostring(worst.infected or 0)) or "No active settlement pressure"
    love.graphics.setColor(0.84, 0.88, 0.92)
    love.graphics.printf("Hotspot: " .. worstText, x, y + 78, w)

    local chartW = math.min(360, math.max(220, math.floor(w * 0.38)))
    drawSparkline(self.diseaseHistory, x, y + 98, chartW, 30, "infected", math.max(1, snap.population), iconColors.disease)
    love.graphics.setColor(0.62, 0.66, 0.70)
    love.graphics.print("infected trend", x + 8, y + 104)

    local listX = x + chartW + 18
    local listW = math.max(220, w - chartW - 18)
    love.graphics.setColor(0.74, 0.78, 0.82)
    love.graphics.printf("Top pressure", listX, y + 98, listW)
    for i = 1, math.min(3, #ranked) do
        local item = ranked[i]
        local community = item.community
        local line = string.format("%s  P%d  I%d", community.name, math.floor(community.diseasePressure or 0), community.infected or 0)
        love.graphics.setColor(i == 1 and 0.94 or 0.78, i == 1 and 0.72 or 0.80, i == 1 and 0.76 or 0.84)
        love.graphics.printf(line, listX, y + 98 + i * 17, listW)
    end

    local diseaseX = listX + math.min(250, listW * 0.52)
    if diseaseX + 170 < x + w then
        love.graphics.setColor(0.74, 0.78, 0.82)
        love.graphics.printf("Types", diseaseX, y + 98, x + w - diseaseX)
        for i = 1, math.min(3, #diseaseKinds) do
            local item = diseaseKinds[i]
            local avgSeverity = item.count > 0 and item.severity / item.count or 0
            love.graphics.setColor(0.82, 0.76, 0.86)
            love.graphics.printf(string.format("%s  %d  S%d", item.label, item.count, math.floor(avgSeverity)), diseaseX, y + 98 + i * 17, x + w - diseaseX)
        end
    end
end

function UI:drawChroniclePanel(x, y, w)
    local sim = self.sim
    self.chronicleButtons = {}
    local listW = math.min(520, math.max(320, math.floor(w * 0.48)))
    local detailX = x + listW + 18
    local detailW = math.max(220, x + w - detailX)

    drawSectionTitle(x, y, listW, "World chronicle", "Recent events with the state of the world at that tick.")

    local events = latestChronicle(sim, 5)
    local rowY = y + 34
    for i, event in ipairs(events) do
        local ey = rowY + (i - 1) * 22
        local active = self.selectedChronicleId == event.id or (not self.selectedChronicleId and i == 1)
        love.graphics.setColor(active and 0.12 or 0.07, active and 0.15 or 0.08, active and 0.17 or 0.09, 0.92)
        love.graphics.rectangle("fill", x, ey, listW, 20)
        setColor(eventColor(event))
        love.graphics.printf("t" .. tostring(event.tick), x + 8, ey + 3, 54)
        love.graphics.setColor(0.88, 0.92, 0.94)
        love.graphics.printf(event.title, x + 66, ey + 3, listW - 72)
        self.chronicleButtons[#self.chronicleButtons + 1] = { id = event.id, x = x, y = ey, w = listW, h = 20 }
    end

    local event = selectedChronicleEvent(sim, self.selectedChronicleId)
    if not event then
        love.graphics.setColor(0.70, 0.76, 0.80)
        love.graphics.printf("No events yet.", detailX, y + 38, detailW)
        return
    end

    drawSectionTitle(detailX, y, detailW, event.title, "tick " .. tostring(event.tick) .. "   " .. tostring(event.kind))
    love.graphics.setColor(0.78, 0.84, 0.88)
    love.graphics.printf(event.detail or "", detailX, y + 34, detailW)

    local stats = event.stats or {}
    drawStatRow({
        { icon = "people", text = tostring(stats.population or 0) },
        { icon = "warehouse", text = tostring(stats.settlements or 0) },
        { icon = "claim", text = tostring(stats.nations or 0) },
        { icon = "birth", text = tostring(stats.births or 0) },
        { icon = "death", text = tostring(stats.deaths or 0) },
        { icon = "disease", text = tostring(stats.infected or 0) },
        { icon = "water", text = tostring(stats.routes or 0) }
    }, detailX, y + 76, detailW)
    drawMetric(detailX, y + 106, math.min(180, detailW), "prosperity", "Prosper", stats.avgProsperity or 0)
end

function UI:drawSystemPanel(ww, panelY)
    local x = math.max(12, ww - RIGHT_PANEL_W - 12)
    local y = 12
    local h = math.max(176, math.min(252, panelY - 24))
    self.rightPanelBounds = { x = x, y = y, w = RIGHT_PANEL_W, h = h }

    love.graphics.setColor(0.04, 0.05, 0.06, 0.88)
    love.graphics.rectangle("fill", x, y, RIGHT_PANEL_W, h)
    love.graphics.setColor(0.25, 0.28, 0.31, 0.95)
    love.graphics.rectangle("line", x, y, RIGHT_PANEL_W, h)
    love.graphics.setColor(1, 1, 1)
    love.graphics.printf("System", x + 10, y + 10, RIGHT_PANEL_W - 20)

    local p = self.perf or {}
    local metricX = x + 10
    local metricY = y + 34
    local metricW = RIGHT_PANEL_W - 20
    drawSystemMetric(metricX, metricY, metricW, "fps", "FPS", p.fps or 0, 120, "")
    drawSystemMetric(metricX, metricY + 29, metricW, "cpu", "CPU", p.cpuPercent or 0, 100, "%")
    drawSystemMetric(metricX, metricY + 58, metricW, "memory", "Lua MB", p.luaMemoryMb or 0, 512, "")
    drawSystemMetric(metricX, metricY + 87, metricW, "water", "Sim", p.simWorkMs or 0, 16.6, "ms")
    drawSystemMetric(metricX, metricY + 116, metricW, "plan", "Ticks/s", p.tickRate or 0, 120, "")
    local nodes, nodeParts = countSimulationNodes(self.sim)
    drawSystemMetric(metricX, metricY + 145, metricW, "people", "Nodes", nodes, math.max(100, nodes), "")

    local buttonY = y + h - 54
    self.saveButton = { x = metricX, y = buttonY, w = metricW, h = 24 }
    love.graphics.setColor(0.12, 0.16, 0.18, 0.96)
    love.graphics.rectangle("fill", metricX, buttonY, metricW, 24)
    love.graphics.setColor(0.42, 0.62, 0.72, 0.95)
    love.graphics.rectangle("line", metricX, buttonY, metricW, 24)
    love.graphics.setColor(0.92, 0.96, 0.98)
    love.graphics.printf("Save state", metricX, buttonY + 5, metricW, "center")

    love.graphics.setColor(0.68, 0.72, 0.76)
    local nodeLine = "A" .. tostring(nodeParts.agents)
            .. " C" .. tostring(nodeParts.communities)
            .. " N" .. tostring(nodeParts.nations)
            .. " B" .. tostring(nodeParts.buildings)
            .. " R" .. tostring(nodeParts.routes)
    local backlog = p.simBacklog and p.simBacklog > 0.2 and (" lag " .. string.format("%.1f", p.simBacklog)) or ""
    local partial = p.simPartial and " partial" or ""
    love.graphics.printf(nodeLine .. backlog .. partial .. "   draw " .. tostring(math.floor(p.drawCalls or 0)), x + 10, y + h - 24, RIGHT_PANEL_W - 20)

    if self.saveStatus and ((self.sim.tick or 0) - (self.saveStatusTick or 0) < 180) then
        love.graphics.setColor(0.72, 0.84, 0.78)
        love.graphics.printf(self.saveStatus, x + 10, buttonY - 18, RIGHT_PANEL_W - 20)
    end
end

function UI:draw(paused, speed)
    local ww, wh = love.graphics.getDimensions()
    local panelY = wh - PANEL_H
    self.projectButtons = {}

    love.graphics.setColor(0.04, 0.05, 0.06, 0.94)
    love.graphics.rectangle("fill", 0, panelY, ww, PANEL_H)
    drawTabs(self, panelY, ww)

    local x = 12
    local y = panelY + 36
    local w = ww - 24
    if self.activeTab == "selection" then
        self:drawSelectionPanel(x, y, w)
    elseif self.activeTab == "chronicle" then
        self:drawChroniclePanel(x, y, w)
    else
        self:drawWorldPanel(x, y, w, paused, speed)
    end

    self:drawSystemPanel(ww, panelY)
end

function UI:mousepressed(x, y, button)
    if button == 1 and self.saveButton
        and x >= self.saveButton.x and x <= self.saveButton.x + self.saveButton.w
        and y >= self.saveButton.y and y <= self.saveButton.y + self.saveButton.h then
        self:saveSimulation()
        return true
    end
    local panel = self.rightPanelBounds
    if panel and x >= panel.x and x <= panel.x + panel.w and y >= panel.y and y <= panel.y + panel.h then
        return true
    end
    if button ~= 1 then
        return false
    end
    for _, tab in ipairs(self.tabButtons or {}) do
        if x >= tab.x and x <= tab.x + tab.w and y >= tab.y and y <= tab.y + tab.h then
            self.activeTab = tab.id
            return true
        end
    end
    for _, item in ipairs(self.projectButtons or {}) do
        if x >= item.x and x <= item.x + item.w and y >= item.y and y <= item.y + item.h then
            self.sim:setCommunityProject(item.communityId, item.kind)
            return true
        end
    end
    for _, item in ipairs(self.chronicleButtons or {}) do
        if x >= item.x and x <= item.x + item.w and y >= item.y and y <= item.y + item.h then
            self.selectedChronicleId = item.id
            self.activeTab = "chronicle"
            return true
        end
    end
    return y >= love.graphics.getHeight() - PANEL_H
end

return UI
