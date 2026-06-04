local Agent = require("src.entities.agent")
local Community = require("src.entities.community")
local Nation = require("src.entities.nation")
local NationAI = require("src.ai.nation_ai")
local Building = require("src.systems.building")
local Resources = require("src.systems.resources")
local World = require("src.world")

local Simulation = {}
Simulation.__index = Simulation

local CELL = 6
local PROJECT_DURATION = 200
local PROJECT_CHECK_INTERVAL = 6
local SECESSION_PROSPERITY = 68
local SECESSION_REQUIRED_TICKS = 420
local SECESSION_COOLDOWN = 360
local SECESSION_GLOBAL_COOLDOWN = 180
local CHRONICLE_LIMIT = 96
local WAR_DECLARATION_RELATION = -58
local WAR_PEACE_RELATION = -12
local WAR_MIN_DURATION = 260
local WAR_COOLDOWN = 420

local function nowSeconds()
    if love and love.timer and love.timer.getTime then
        return love.timer.getTime()
    end
    return os.clock()
end

local function clamp(v, lo, hi)
    return math.max(lo, math.min(hi, v))
end

local function cellKey(x, y)
    return math.floor((x - 1) / CELL) .. ":" .. math.floor((y - 1) / CELL)
end

function Simulation.new(config)
    config = config or {}
    local self = setmetatable({
        world = World.new(config.width or 160, config.height or 100, config.seed or os.time(), config.world or {}),
        agents = {},
        nextId = 1,
        tick = 0,
        tickStep = config.tickStep or 0.18,
        agentProductivity = config.agentProductivity or 1,
        diseaseEnabled = config.diseaseEnabled ~= false,
        economyEnabled = config.economyEnabled ~= false,
        accumulator = 0,
        populationCap = config.populationCap or 230,
        spatial = {},
        communities = {},
        nextCommunityId = 1,
        nations = {},
        nextNationId = 1,
        nextNationFoundingTick = 160,
        nextSecessionTick = 260,
        chronicle = {},
        nextChronicleId = 1,
        saveCount = 0,
        claims = {},
        claimEdges = {},
        borderPairs = {},
        buildingsByType = {},
        tradeRoutes = {},
        nextTradeRouteId = 1,
        selectedCommunityId = nil,
        selectedAgentId = nil,
        stats = {
            births = 0,
            deaths = 0,
            foundings = 0,
            migrations = 0,
            claims = 0,
            actions = {}
        },
        realtime = {
            workMs = 0,
            lastStepMs = 0,
            avgStepMs = 0,
            backlogTicks = 0,
            partialStep = false,
            completedSteps = 0
        }
    }, Simulation)

    local initialAgents = config.initialAgents or 80
    local spawnClusters = math.max(4, math.min(16, math.floor(initialAgents / 12)))
    local anchors = {}
    for i = 1, spawnClusters do
        local x, y = self.world:findSettlementSpawn()
        anchors[i] = { x = x, y = y }
    end

    local occupied = {}
    for i = 1, initialAgents do
        local anchor = anchors[((i - 1) % #anchors) + 1]
        local x, y
        for _ = 1, 18 do
            x, y = self.world:findWalkableNear(anchor.x, anchor.y, 12)
            if x and not occupied[x .. ":" .. y] then
                break
            end
        end
        if not x then
            x, y = self.world:findRandomWalkable()
        end
        occupied[x .. ":" .. y] = true
        self:addAgent(x, y, true)
    end
    self:rebuildSpatial()
    self:rebuildBuildingLists()
    self:assignHomes()
    self:updateProsperity()
    self:updateClaims()
    self.world:rebuildInfluenceCaches()
    self:updateDiplomacy()
    self:updateCommunityProjects(true)
    self:recordEvent("world", "World begins", "First people entered the map.", "low")
    return self
end

local function countActiveCommunities(communities)
    local count = 0
    for _, community in pairs(communities or {}) do
        if (community.members or 0) > 0 then
            count = count + 1
        end
    end
    return count
end

local function countActiveNations(nations)
    local count = 0
    for _, nation in pairs(nations or {}) do
        if (nation.members or 0) > 0 then
            count = count + 1
        end
    end
    return count
end

local function countActiveRoutes(routes)
    local count = 0
    for _ in pairs(routes or {}) do
        count = count + 1
    end
    return count
end

function Simulation:chronicleStats()
    local prosperity = 0
    local prosperityCount = 0
    local infected = 0
    for _, agent in ipairs(self.agents or {}) do
        if agent.alive ~= false then
            prosperity = prosperity + (agent.prosperity or agent.personalProsperity or 0)
            prosperityCount = prosperityCount + 1
            if (agent.disease or 0) > 0 then
                infected = infected + 1
            end
        end
    end
    return {
        population = #self.agents,
        settlements = countActiveCommunities(self.communities),
        nations = countActiveNations(self.nations),
        births = self.stats.births or 0,
        deaths = self.stats.deaths or 0,
        avgProsperity = prosperityCount > 0 and prosperity / prosperityCount or 0,
        infected = infected,
        routes = countActiveRoutes(self.tradeRoutes)
    }
end

function Simulation:recordEvent(kind, title, detail, importance)
    self.chronicle = self.chronicle or {}
    local event = {
        id = self.nextChronicleId or (#self.chronicle + 1),
        tick = self.tick or 0,
        kind = kind or "world",
        title = title or "Event",
        detail = detail or "",
        importance = importance or "normal",
        stats = self:chronicleStats()
    }
    self.nextChronicleId = event.id + 1
    self.chronicle[#self.chronicle + 1] = event
    while #self.chronicle > CHRONICLE_LIMIT do
        table.remove(self.chronicle, 1)
    end
    return event
end

local function jsonEscape(value)
    return tostring(value):gsub("\\", "\\\\"):gsub('"', '\\"'):gsub("\n", "\\n"):gsub("\r", "\\r"):gsub("\t", "\\t")
end

local function isArray(tbl)
    if type(tbl) ~= "table" then
        return false
    end
    local max = 0
    local count = 0
    for key in pairs(tbl) do
        if type(key) ~= "number" or key < 1 or key % 1 ~= 0 then
            return false
        end
        max = math.max(max, key)
        count = count + 1
    end
    return max == count
end

local function encodeJson(value)
    local kind = type(value)
    if kind == "nil" then
        return "null"
    elseif kind == "number" then
        if value ~= value or value == math.huge or value == -math.huge then
            return "0"
        end
        return tostring(value)
    elseif kind == "boolean" then
        return value and "true" or "false"
    elseif kind == "string" then
        return '"' .. jsonEscape(value) .. '"'
    elseif kind ~= "table" then
        return "null"
    end

    local parts = {}
    if isArray(value) then
        for i = 1, #value do
            parts[#parts + 1] = encodeJson(value[i])
        end
        return "[" .. table.concat(parts, ",") .. "]"
    end

    local keys = {}
    for key in pairs(value) do
        keys[#keys + 1] = key
    end
    table.sort(keys, function(a, b)
        return tostring(a) < tostring(b)
    end)
    for _, key in ipairs(keys) do
        parts[#parts + 1] = encodeJson(tostring(key)) .. ":" .. encodeJson(value[key])
    end
    return "{" .. table.concat(parts, ",") .. "}"
end

local function resourceCopy(store)
    return {
        food = store and store.food or 0,
        wood = store and store.wood or 0,
        stone = store and store.stone or 0,
        iron = store and store.iron or 0,
        gold = store and store.gold or 0,
        animals = store and store.animals or 0
    }
end

function Simulation:exportState()
    self.world:recount()
    Community.recount(self)
    Nation.recount(self)

    local agents = {}
    for _, agent in ipairs(self.agents or {}) do
        agents[#agents + 1] = {
            id = agent.id,
            x = agent.x,
            y = agent.y,
            age = agent.age,
            health = agent.health,
            hunger = agent.hunger,
            thirst = agent.thirst,
            energy = agent.energy,
            stress = agent.stress,
            prosperity = agent.prosperity or agent.personalProsperity or 0,
            action = agent.action,
            communityId = agent.communityId,
            homeId = agent.homeId,
            disease = agent.disease or 0,
            diseaseKind = agent.diseaseKind,
            inventory = resourceCopy(agent.inventory),
            rolePreference = agent.rolePreference,
            taskExperience = agent.taskExperience or {},
            roleExperience = agent.roleExperience or {},
            sword = agent.sword and true or false,
            armor = agent.armor and true or false
        }
    end

    local communities = {}
    for _, community in pairs(self.communities or {}) do
        communities[#communities + 1] = {
            id = community.id,
            name = community.name,
            nationId = community.nationId,
            x = community.x,
            y = community.y,
            members = community.members or 0,
            avgProsperity = community.avgProsperity or 0,
            avgSpirituality = community.avgSpirituality or 0,
            cohesion = community.cohesion or 0,
            diseasePressure = community.diseasePressure or 0,
            infected = community.infected or 0,
            houses = community.houses or 0,
            farms = community.farms or 0,
            paddocks = community.paddocks or 0,
            mines = community.mines or 0,
            warehouses = community.warehouses or 0,
            shrines = community.shrines or 0,
            ports = community.ports or 0,
            store = resourceCopy(community.store),
            claims = community.claimCount or 0
        }
    end

    local nations = {}
    for _, nation in pairs(self.nations or {}) do
        nations[#nations + 1] = {
            id = nation.id,
            name = nation.name,
            capitalCommunityId = nation.capitalCommunityId,
            members = nation.members or 0,
            settlements = #(nation.settlements or {}),
            avgProsperity = nation.avgProsperity or 0,
            dominance = nation.dominance or 0,
            store = resourceCopy(nation.store)
        }
    end

    local buildings = {}
    for _, building in ipairs(self.world.buildings or {}) do
        if building.active ~= false then
            buildings[#buildings + 1] = {
                id = building.id,
                type = building.type,
                x = building.x,
                y = building.y,
                width = building.width or 1,
                height = building.height or 1,
                communityId = building.communityId,
                health = building.health,
                maxHealth = building.maxHealth,
                level = building.level or 1
            }
        end
    end

    local routes = {}
    for _, route in pairs(self.tradeRoutes or {}) do
        routes[#routes + 1] = {
            id = route.id,
            a = route.a,
            b = route.b,
            kind = route.kind,
            length = route.length,
            createdTick = route.createdTick
        }
    end

    local tiles = {}
    for y = 1, self.world.height do
        local row = {}
        for x = 1, self.world.width do
            local tile = self.world.tiles[y][x]
            row[#row + 1] = {
                t = tile.type,
                f = tile.food or 0,
                w = tile.wood or 0,
                s = tile.stone or 0,
                i = tile.iron or 0,
                g = tile.gold or 0,
                a = tile.animals or 0,
                b = tile.building and tile.building.id or nil
            }
        end
        tiles[#tiles + 1] = row
    end

    return {
        version = 1,
        savedAt = os.date and os.date("!%Y-%m-%dT%H:%M:%SZ") or nil,
        tick = self.tick or 0,
        stats = self:chronicleStats(),
        counters = self.stats,
        world = {
            width = self.world.width,
            height = self.world.height,
            seed = self.world.seed,
            totals = self.world.totals or {},
            tiles = tiles
        },
        agents = agents,
        communities = communities,
        nations = nations,
        buildings = buildings,
        tradeRoutes = routes,
        chronicle = self.chronicle or {}
    }
end

function Simulation:saveToFile(path)
    self.saveCount = (self.saveCount or 0) + 1
    path = path or string.format("saves/worldsim_tick_%06d_%02d.json", self.tick or 0, self.saveCount)
    local data = encodeJson(self:exportState())
    local ok, err
    if love and love.filesystem and love.filesystem.write then
        if love.filesystem.createDirectory then
            love.filesystem.createDirectory("saves")
        end
        ok, err = love.filesystem.write(path, data)
    else
        local file
        file, err = io.open(path, "w")
        if file then
            file:write(data)
            file:close()
            ok = true
        end
    end
    if ok then
        self:recordEvent("world", "Simulation saved", path, "normal")
        return true, path
    end
    return false, err or "save failed"
end

function Simulation:agentById(id)
    if not id then
        return nil
    end
    for _, agent in ipairs(self.agents) do
        if agent.id == id and agent.alive then
            return agent
        end
    end
    return nil
end

function Simulation:addAgent(x, y, initial)
    local agent = Agent.new(self.nextId, x, y)
    self.nextId = self.nextId + 1
    self.agents[#self.agents + 1] = agent
    if not initial then
        self.stats.births = self.stats.births + 1
        if self.stats.births <= 5 or self.stats.births % 20 == 0 then
            self:recordEvent("people", "Births reach " .. tostring(self.stats.births), "Population is now " .. tostring(#self.agents) .. ".", "low")
        end
    end
    return agent
end

function Simulation:getBuilding(id)
    if not id then
        return nil
    end
    return self.world.buildings[id]
end

function Simulation:rebuildBuildingLists()
    self.buildingsByType = { house = {}, farm = {}, paddock = {}, mine = {}, warehouse = {}, shrine = {}, port = {} }
    for _, building in ipairs(self.world.buildings) do
        if building.active ~= false then
            local list = self.buildingsByType[building.type]
            if list then
                list[#list + 1] = building
            end
        end
    end
end

function Simulation:activeBuildings(kind)
    return self.buildingsByType[kind] or {}
end

function Simulation:nearestHouse(x, y, communityId, requireSpace)
    local best
    local bestD = math.huge
    for _, building in ipairs(self:activeBuildings("house")) do
        if building.active ~= false
            and (not communityId or building.communityId == communityId)
            and (not requireSpace or (building.occupants or 0) < (building.capacity or 4)) then
            local dx = building.x - x
            local dy = building.y - y
            local d = dx * dx + dy * dy
            if d < bestD then
                best = building
                bestD = d
            end
        end
    end
    return best
end

function Simulation:nearestBuilding(x, y, kind, communityId)
    local best
    local bestD = math.huge
    for _, building in ipairs(self:activeBuildings(kind)) do
        if building.active ~= false
            and (not communityId or building.communityId == communityId) then
            local dx = building.x - x
            local dy = building.y - y
            local d = dx * dx + dy * dy
            if d < bestD then
                best = building
                bestD = d
            end
        end
    end
    return best
end

function Simulation:nearestUpgradeableBuilding(agent, community)
    if not agent or not community then
        return nil
    end
    local best
    local bestScore = math.huge
    for _, building in ipairs(self.world.buildings or {}) do
        if building.active ~= false and building.communityId == community.id and Building.upgradeCost(building) then
            local dx = building.x - agent.x
            local dy = building.y - agent.y
            local d = dx * dx + dy * dy
            local level = building.level or 1
            local priority = 0
            if building.type == "warehouse" then
                priority = priority - 34
            elseif building.type == "house" then
                priority = priority - math.max(0, (community.members or 0) - (community.houses or 0) * 2) * 4
            elseif building.type == "farm" or building.type == "paddock" then
                priority = priority - 10
            elseif building.type == "mine" then
                priority = priority - 14
            end
            priority = priority + level * 18
            if (building.health or building.maxHealth or 1) < (building.maxHealth or 1) then
                priority = priority - 22
            end
            local score = d + priority
            if score < bestScore then
                best = building
                bestScore = score
            end
        end
    end
    return best
end

function Simulation:canAccessWarehouse(agent)
    if not agent or not agent.communityId then
        return false
    end
    local warehouse = self:nearestBuilding(agent.x, agent.y, "warehouse", agent.communityId)
    if not warehouse then
        return false
    end
    local minX = warehouse.x
    local minY = warehouse.y
    local maxX = warehouse.x + (warehouse.width or 1) - 1
    local maxY = warehouse.y + (warehouse.height or 1) - 1
    local dx = 0
    if agent.x < minX then
        dx = minX - agent.x
    elseif agent.x > maxX then
        dx = agent.x - maxX
    end
    local dy = 0
    if agent.y < minY then
        dy = minY - agent.y
    elseif agent.y > maxY then
        dy = agent.y - maxY
    end
    return dx * dx + dy * dy <= 2
end

function Simulation:depositCommunityResources(agent)
    local community = agent and agent.communityId and self.communities[agent.communityId]
    if not community or not community.hasWarehouse or not community.store or not self:canAccessWarehouse(agent) then
        return 0
    end

    local moved = 0
    for _, resource in ipairs({ "food", "wood", "stone", "iron", "gold", "animals" }) do
        local amount = agent.inventory[resource] or 0
        if amount > 0 then
            community.store[resource] = (community.store[resource] or 0) + amount
            agent.inventory[resource] = 0
            moved = moved + amount
        end
    end
    return moved
end

function Simulation:assignHomes()
    for _, building in ipairs(self.world.buildings) do
        if building.type == "house" and building.active ~= false then
            building.occupants = 0
            building.residents = {}
        end
    end

    for _, agent in ipairs(self.agents) do
        agent.homeId = nil
        agent.homeX = nil
        agent.homeY = nil
    end

    local byId = {}
    for _, agent in ipairs(self.agents) do
        if agent.alive then
            byId[agent.id] = agent
        end
    end

    local function place(agent, building)
        if not agent or not building or building.type ~= "house" then
            return false
        end
        if building.communityId and agent.communityId and building.communityId ~= agent.communityId then
            return false
        end
        if (building.occupants or 0) >= (building.capacity or 4) then
            return false
        end
        building.occupants = (building.occupants or 0) + 1
        building.residents[#building.residents + 1] = agent.id
        agent.homeId = building.id
        agent.homeX = building.x
        agent.homeY = building.y
        if building.owner == agent.id then
            agent.ownHouseId = building.id
        end
        return true
    end

    for _, building in ipairs(self.world.buildings) do
        if building.type == "house" and building.active ~= false then
            place(byId[building.owner], building)
        end
    end

    for _, agent in ipairs(self.agents) do
        if agent.alive and not agent.homeId and (agent.parentA or agent.parentB) then
            local parent = byId[agent.parentA] or byId[agent.parentB]
            place(agent, parent and self:getBuilding(parent.homeId))
        end
    end

    for _, agent in ipairs(self.agents) do
        if agent.alive and not agent.homeId and agent.communityId then
            place(agent, self:nearestHouse(agent.x, agent.y, agent.communityId, true))
        end
    end
end

function Simulation:decayAbandonedHomes()
    local removed = false
    for _, building in ipairs(self.world.buildings) do
        if building.type == "house" and building.active ~= false then
            if (building.occupants or 0) <= 0 then
                building.abandonedTicks = (building.abandonedTicks or 0) + 1
                if building.abandonedTicks > 140 then
                    local tile = self.world:get(building.x, building.y)
                    if tile and tile.building == building then
                        tile.type = "grass"
                        tile.food = 0
                        tile.wood = 0
                        tile.stone = 0
                        tile.iron = 0
                        tile.gold = 0
                        tile.animals = 0
                        tile.maxFood = 1
                        tile.maxWood = 0
                        tile.maxStone = 0
                        tile.maxIron = 0
                        tile.maxGold = 0
                        tile.maxAnimals = 0
                        tile.building = nil
                    end
                    building.active = false
                    removed = true
                end
            else
                building.abandonedTicks = 0
            end
        end
    end
    return removed
end

function Simulation:destroyBuilding(building, attacker)
    if not building or building.active == false then
        return false
    end

    local oldCommunityId = building.communityId
    building.active = false
    for y = building.y, building.y + (building.height or 1) - 1 do
        for x = building.x, building.x + (building.width or 1) - 1 do
            local tile = self.world:get(x, y)
            if tile and tile.building == building then
                tile.type = building.type == "mine" and "rock" or "grass"
                tile.food = building.type == "farm" and 2 or 0
                tile.wood = 0
                tile.stone = building.type == "warehouse" and 2 or 0
                tile.iron = building.type == "warehouse" and 1 or 0
                tile.gold = 0
                tile.animals = building.type == "paddock" and 1 or 0
                tile.maxFood = 1
                tile.maxWood = 0
                tile.maxStone = building.type == "mine" and 4 or 0
                tile.maxIron = 0
                tile.maxGold = 0
                tile.maxAnimals = 0
                tile.mineResource = nil
                tile.mineReserve = nil
                tile.building = nil
            end
        end
    end

    for _, agent in ipairs(self.agents) do
        if agent.homeId == building.id then
            agent.homeId = nil
            agent.homeX = nil
            agent.homeY = nil
            agent.stress = math.min(100, agent.stress + 16)
        end
        if agent.ownHouseId == building.id then
            agent.ownHouseId = nil
        end
    end

    if attacker and attacker.communityId and oldCommunityId and attacker.communityId ~= oldCommunityId then
        self:adjustRelation(attacker.communityId, oldCommunityId, building.type == "farm" and -10 or -18)
    end

    local owner = oldCommunityId and self.communities[oldCommunityId]
    local attackerCommunity = attacker and attacker.communityId and self.communities[attacker.communityId]
    local detail = owner and (owner.name .. " lost " .. tostring(building.type) .. " #" .. tostring(building.id)) or ("A " .. tostring(building.type) .. " was destroyed.")
    if attackerCommunity then
        detail = detail .. " Attacker: " .. attackerCommunity.name .. "."
    end
    self:recordEvent("conflict", "Structure destroyed", detail, building.type == "warehouse" and "high" or "normal")

    self:rebuildBuildingLists()
    self:rebuildClaimsFromBuildings()
    self.world:rebuildInfluenceCaches()
    self.world:markIndexDirty()
    Community.recount(self)
    Nation.recount(self)
    self.world:recount()
    return true
end

function Simulation:cleanupEmptyCommunities()
    local empty = {}
    for id, community in pairs(self.communities) do
        if (community.members or 0) <= 0 then
            empty[#empty + 1] = id
        end
    end
    if #empty == 0 then
        return false
    end

    local emptySet = {}
    for _, id in ipairs(empty) do
        emptySet[id] = true
    end

    local toDestroy = {}
    for _, building in ipairs(self.world.buildings) do
        if building.active ~= false and emptySet[building.communityId] then
            toDestroy[#toDestroy + 1] = building
        end
    end

    for _, building in ipairs(toDestroy) do
        self:destroyBuilding(building, nil)
    end

    for _, agent in ipairs(self.agents) do
        if emptySet[agent.communityId] then
            agent.communityId = nil
            agent.settleX = nil
            agent.settleY = nil
        end
    end

    for _, id in ipairs(empty) do
        local oldName = self.communities[id] and self.communities[id].name or ("Settlement " .. tostring(id))
        self:recordEvent("settlement", "Settlement collapsed", oldName .. " no longer has living members.", "high")
        self.communities[id] = nil
        for _, community in pairs(self.communities) do
            if community.relations then
                community.relations[id] = nil
            end
        end
    end

    self:rebuildBuildingLists()
    self:rebuildClaimsFromBuildings()
    self.world:rebuildInfluenceCaches()
    self.world:markIndexDirty()
    self.world:recount()
    Nation.recount(self)
    if self.cleanupTradeRoutes then
        self:cleanupTradeRoutes()
    end
    return true
end

local function settlementFoundingScore(community)
    local store = community.store or {}
    local food = (store.food or 0) + (store.animals or 0) * 1.8
    local material = (store.wood or 0) + (store.stone or 0) + (store.iron or 0) * 1.8
    return (community.members or 0) * 2.2
        + (community.avgProsperity or 0) * 1.4
        + (community.houses or 0) * 5
        + (community.farms or 0) * 7
        + (community.paddocks or 0) * 7
        + (community.mines or 0) * 5
        + food * 0.22
        + material * 0.18
end

local function canTrackSecession(sim, community, nation)
    if not community or not nation or not community.nationId then
        return false
    end
    if nation.capitalCommunityId == community.id then
        return false
    end
    if not community.hasWarehouse or (community.members or 0) < 12 then
        return false
    end
    if #(nation.settlements or {}) < 2 then
        return false
    end
    if (community.secessionCooldown or 0) > sim.tick then
        return false
    end
    return true
end

function Simulation:updateSecessionPressure()
    Nation.recount(self)

    local candidate
    local candidateScore = -math.huge
    for _, community in pairs(self.communities) do
        local nation = community.nationId and self.nations[community.nationId]
        if canTrackSecession(self, community, nation) then
            local prosperous = (community.avgProsperity or 0) >= SECESSION_PROSPERITY
                and (community.cohesion or 0) >= 58
            if prosperous then
                community.highProsperityTicks = math.min(
                    SECESSION_REQUIRED_TICKS + 80,
                    (community.highProsperityTicks or 0) + 4
                )
            else
                community.highProsperityTicks = math.max(0, (community.highProsperityTicks or 0) - 12)
            end

            if (community.highProsperityTicks or 0) >= SECESSION_REQUIRED_TICKS then
                local score = settlementFoundingScore(community)
                    + (community.highProsperityTicks or 0) * 0.08
                    + (community.cohesion or 0) * 0.55
                if score > candidateScore then
                    candidate = community
                    candidateScore = score
                end
            end
        else
            community.highProsperityTicks = math.max(0, (community.highProsperityTicks or 0) - 16)
        end
    end

    if not candidate or self.tick < (self.nextSecessionTick or 0) then
        return false
    end

    local oldNation = candidate.nationId and self.nations[candidate.nationId]
    if not oldNation or oldNation.capitalCommunityId == candidate.id or #(oldNation.settlements or {}) < 2 then
        return false
    end

    local oldNationId = oldNation.id
    local newNationId = Nation.create(self, candidate)
    local newNation = self.nations[newNationId]
    candidate.parentNationCandidate = nil
    candidate.highProsperityTicks = 0
    candidate.secessionCooldown = self.tick + SECESSION_COOLDOWN
    self.nextSecessionTick = self.tick + SECESSION_GLOBAL_COOLDOWN

    if newNation then
        newNation.relations[oldNationId] = -24
        self:fortifyCapital(candidate, newNation)
    end
    if oldNation and self.nations[oldNationId] then
        oldNation.relations[newNationId] = -30
        oldNation.project.timer = 0
    end
    for _, otherId in ipairs(oldNation.settlements or {}) do
        local other = self.communities[otherId]
        if other and other.id ~= candidate.id then
            candidate.relations[other.id] = math.min(candidate.relations[other.id] or 0, -12)
            other.relations[candidate.id] = math.min(other.relations[candidate.id] or 0, -16)
        end
    end

    Nation.recount(self)
    self:refreshNationCapitals()
    self:recordEvent(
        "nation",
        candidate.name .. " declares independence",
        candidate.name .. " broke away and founded " .. (newNation and newNation.name or "a new nation") .. ".",
        "high"
    )
    return true
end

function Simulation:updateNationMembership()
    Nation.recount(self)

    local changed = false
    for _, community in pairs(self.communities) do
        if community.nationId and not self.nations[community.nationId] then
            community.nationId = nil
            changed = true
        end
    end

    Nation.recount(self)

    for _, community in pairs(self.communities) do
        if not community.nationId and community.hasWarehouse and (community.members or 0) > 0 then
            local bestNation
            local bestScore = -math.huge
            if community.parentNationCandidate and self.nations[community.parentNationCandidate] then
                bestNation = self.nations[community.parentNationCandidate]
                bestScore = Nation.joinScore(self, community, bestNation) + 16
            end
            for _, nation in pairs(self.nations) do
                local score = Nation.joinScore(self, community, nation)
                if score > bestScore then
                    bestNation = nation
                    bestScore = score
                end
            end
            if bestNation and bestScore >= 20 then
                community.nationId = bestNation.id
                community.parentNationCandidate = nil
                bestNation.project.timer = math.min(bestNation.project.timer or 0, 12)
                self:recordEvent("nation", community.name .. " joins " .. bestNation.name, "A settlement accepted national rule.", "normal")
                changed = true
            end
        end
    end

    if changed then
        Nation.recount(self)
        self:refreshNationCapitals()
    end

    if self.lastSecessionPressureTick ~= self.tick then
        self.lastSecessionPressureTick = self.tick
        if self:updateSecessionPressure() then
            return
        end
    end

    if self.tick < (self.nextNationFoundingTick or 0) then
        return
    end

    local founder
    local bestFoundingScore = -math.huge
    for _, community in pairs(self.communities) do
        if Nation.canFound(community) then
            local score = settlementFoundingScore(community)
            if score > bestFoundingScore then
                founder = community
                bestFoundingScore = score
            end
        end
    end

    if founder then
        local nationId = Nation.create(self, founder)
        local nation = self.nations[nationId]
        self.nextNationFoundingTick = self.tick + 220
        self:fortifyCapital(founder, nation)
        Nation.recount(self)
        self:refreshNationCapitals()
        self:recordEvent("nation", (nation and nation.name or "New nation") .. " founded", founder.name .. " became its capital.", "high")
    end
end

function Simulation:updateProsperity()
    for _, agent in ipairs(self.agents) do
        local survival = ((100 - agent.hunger) + (100 - agent.thirst) + agent.energy + agent.health + (100 - agent.stress)) / 5
        local inventory = math.min(100, agent.inventory.food * 6 + (agent.inventory.animals or 0) * 4.4 + agent.inventory.wood * 1.2 + agent.inventory.stone * 1.5 + (agent.inventory.iron or 0) * 2.0)
        local community = agent.communityId and self.communities[agent.communityId]
        if community and community.hasWarehouse and community.store then
            local members = math.max(1, community.members)
            inventory = math.min(100, inventory + (community.store.food * 5 + (community.store.animals or 0) * 4.2 + community.store.wood * 0.9 + community.store.stone * 1.1 + (community.store.iron or 0) * 1.7) / members)
        end
        local housing = agent.homeId and 100 or (agent.communityId and 35 or 0)
        local spiritualPenalty = math.max(0, 45 - (agent.spirituality or 100)) * 0.28
        local morale = ((agent.satisfaction or 50) * 0.62 + (agent.purpose or 35) * 0.38)
        agent.personalProsperity = math.max(0, math.min(70, survival * 0.40 + inventory * 0.13 + housing * 0.10 + morale * 0.08 - spiritualPenalty))
    end

    Community.recount(self)
    if self:cleanupEmptyCommunities() then
        Community.recount(self)
    end
    self:updateNationMembership()

    for _, agent in ipairs(self.agents) do
        local community = agent.communityId and self.communities[agent.communityId]
        local communityBonus = community and community.prosperityBonus or 0
        agent.communityProsperity = communityBonus
        agent.prosperity = math.max(0, math.min(100, (agent.personalProsperity or 0) + communityBonus))
    end
    self:updateNationMembership()
end

function Simulation:rebuildSpatial()
    self.spatial = {}
    for _, agent in ipairs(self.agents) do
        if agent.alive then
            local key = cellKey(agent.x, agent.y)
            local bucket = self.spatial[key]
            if not bucket then
                bucket = {}
                self.spatial[key] = bucket
            end
            bucket[#bucket + 1] = agent
        end
    end
end

function Simulation:joinCommunity(agent, communityId)
    local oldCommunityId = agent.communityId
    local joined = Community.join(self, agent, communityId)
    if joined then
        if oldCommunityId and oldCommunityId ~= communityId then
            agent.migrationCooldown = 80
        end
        local nearby = self:nearAgents(agent.x, agent.y, 5, agent.id)
        for _, other in ipairs(nearby) do
            if other.communityId == communityId then
                agent.memory:record(other.id, "social", 0.5, self.tick)
                other.memory:record(agent.id, "social", 0.5, self.tick)
            end
        end
    end
    return joined
end

function Simulation:leaveCommunity(agent)
    Community.leave(self, agent)
    agent.migrationCooldown = 80
end

function Simulation:foundCommunityFromWarehouse(agent, building, contributors, parentCommunityId)
    if not agent or not building or building.type ~= "warehouse" then
        return nil
    end
    if building.communityId and self.communities[building.communityId] then
        return building.communityId
    end

    local parentNationId = parentCommunityId
        and self.communities[parentCommunityId]
        and self.communities[parentCommunityId].nationId
        or nil
    local communityId = Community.create(self, building.x, building.y, agent, nil)
    building.communityId = communityId
    local community = self.communities[communityId]
    community.parentNationCandidate = parentNationId
    community.hasWarehouse = true
    community.warehouses = 1
    community.store = community.store or { food = 0, wood = 0, stone = 0, iron = 0, animals = 0 }
    community.project = { kind = "micro", timer = 0, targetCommunityId = nil }
    community.mood = "micro"
    if parentCommunityId and self.communities[parentCommunityId] then
        community.relations[parentCommunityId] = 72
        self.communities[parentCommunityId].relations[communityId] = 72
        if parentNationId and self.nations[parentNationId] then
            local nation = self.nations[parentNationId]
            nation.project.timer = 0
        end
    end

    self:joinCommunity(agent, communityId)
    agent.expedition = nil
    local nearby = self:nearAgents(building.x, building.y, 6, agent.id)
    for _, other in ipairs(nearby) do
        local sameExpedition = parentCommunityId
            and other.expedition
            and other.expedition.parentCommunityId == parentCommunityId
        if sameExpedition or not other.communityId then
            self:joinCommunity(other, communityId)
            other.expedition = nil
            agent.memory:record(other.id, "social", 0.8, self.tick)
            other.memory:record(agent.id, "social", 0.8, self.tick)
        end
    end
    for _, other in ipairs(contributors or {}) do
        local sameExpedition = parentCommunityId
            and other.expedition
            and other.expedition.parentCommunityId == parentCommunityId
        if other.alive and (not other.communityId or sameExpedition) then
            self:joinCommunity(other, communityId)
            other.expedition = nil
        end
    end

    Community.recount(self)
    Nation.recount(self)
    self:recordEvent(
        "settlement",
        "New settlement: " .. community.name,
        "A warehouse became the center of a new settlement with " .. tostring(community.members or 0) .. " members.",
        "high"
    )
    return communityId
end

function Simulation:formOrJoinCommunity(agent, target)
    if target and target.alive and target.communityId and target.communityId ~= agent.communityId then
        return self:joinCommunity(agent, target.communityId)
    end

    local communityId = agent.communityId
    if not communityId then
        local nearbyHouse = self:nearestHouse(agent.x, agent.y, nil, false)
        if nearbyHouse and nearbyHouse.communityId then
            local dx = nearbyHouse.x - agent.x
            local dy = nearbyHouse.y - agent.y
            if dx * dx + dy * dy <= 576 then
                return self:joinCommunity(agent, nearbyHouse.communityId)
            end
        end

        local nearby = self:nearAgents(agent.x, agent.y, 8, agent.id)
        local bestCommunity
        local bestScore = -math.huge
        for _, other in ipairs(nearby) do
            local community = other.communityId and self.communities[other.communityId]
            if community then
                local freeHousing = math.max(0, (community.houses or 0) * 2 - (community.members or 0))
                local score = agent.memory:trust(other.id) + community.houses * 5 + community.farms * 2 + freeHousing * 4 - community.members * 0.18
                if score > bestScore then
                    bestCommunity = community.id
                    bestScore = score
                end
            end
        end
        if bestCommunity and bestScore > -10 then
            return self:joinCommunity(agent, bestCommunity)
        end

        return false
    end

    if target and target.alive and not target.communityId then
        self:joinCommunity(target, communityId)
        agent.memory:record(target.id, "help", 1.2, self.tick)
        target.memory:record(agent.id, "help", 1.2, self.tick)
    end

    local nearby = self:nearAgents(agent.x, agent.y, 4, agent.id)
    for _, other in ipairs(nearby) do
        if not other.communityId and (agent.memory:trust(other.id) > -8 or other.memory:trust(agent.id) > -8) then
            self:joinCommunity(other, communityId)
            agent.memory:record(other.id, "social", 0.7, self.tick)
            other.memory:record(agent.id, "social", 0.7, self.tick)
        end
    end

    Community.recount(self)
    return true
end

function Simulation:migrateAgent(agent, target)
    if target and target.alive and target.communityId and target.communityId ~= agent.communityId and agent.memory:trust(target.id) > -35 then
        return self:joinCommunity(agent, target.communityId)
    end

    local best
    local bestScore = -math.huge
    local nearby = self:nearAgents(agent.x, agent.y, 10, agent.id)
    for _, other in ipairs(nearby) do
        local community = other.communityId and self.communities[other.communityId]
        if community and other.communityId ~= agent.communityId then
            local freeHousing = math.max(0, (community.houses or 0) * 2 - (community.members or 0))
            local score = agent.memory:trust(other.id) + community.houses * 6 + community.farms * 4 + freeHousing * 5 - community.members * 0.22
            if score > bestScore then
                best = other
                bestScore = score
            end
        end
    end

    if best and bestScore > -20 then
        return self:joinCommunity(agent, best.communityId)
    end

    if agent.communityId then
        local community = self.communities[agent.communityId]
        local crowded = #self:nearAgents(agent.x, agent.y, 7, agent.id) > 18
        if community
            and community.hasWarehouse
            and crowded
            and (community.members or 0) >= 18
            and (agent.prosperity or 0) > 38
            and self.startAgentExploration
            and self:startAgentExploration(agent) then
            return true
        end
        self:leaveCommunity(agent)
        return true
    end

    return false
end

function Simulation:communityCount()
    return Community.count(self)
end

function Simulation:nationCount()
    return Nation.count(self)
end

function Simulation:nationForCommunity(communityId)
    local community = communityId and self.communities[communityId]
    return community and community.nationId and self.nations[community.nationId] or nil
end

function Simulation:assignNationTask(agent, data)
    local community = agent and agent.communityId and self.communities[agent.communityId]
    if not community then
        return nil
    end
    local nation = community.nationId and self.nations[community.nationId]
    if nation then
        return NationAI.assignAgent(agent, self, nation, data or {})
    end
    return NationAI.assignSettlementAgent(agent, self, community, data or {})
end

function Simulation:releaseCivicTask(agent)
    if NationAI.releaseAgentTask then
        NationAI.releaseAgentTask(agent, self)
    end
end

function Simulation:claimKey(x, y)
    return x .. "," .. y
end

local function claimRadiusFor(building)
    if building.isCastle then
        return 7
    elseif building.type == "warehouse" or building.type == "shrine" then
        return 5
    elseif building.type == "port" then
        return 4
    elseif building.type == "house" then
        return 3
    elseif building.type == "farm" or building.type == "paddock" or building.type == "mine" then
        return 1
    end
    return 0
end

local function claimStrengthFor(building)
    return claimRadiusFor(building) * 10 + ((building.width or 1) * (building.height or 1))
end

function Simulation:refreshClaimVisuals()
    self.claimEdges = {}
    self.borderPairs = {}
    local claimCount = 0
    for _, community in pairs(self.communities) do
        community.claims = {}
        community.claimCount = 0
    end

    for key, claim in pairs(self.claims) do
        local community = self.communities[claim.communityId]
        if community then
            community.claims[key] = true
            community.claimCount = (community.claimCount or 0) + 1
            claimCount = claimCount + 1
        end
    end

    local size = World.TILE_SIZE
    local dirs = {
        { dx = 0, dy = -1, x1 = 0, y1 = 0, x2 = 1, y2 = 0 },
        { dx = 1, dy = 0, x1 = 1, y1 = 0, x2 = 1, y2 = 1 },
        { dx = 0, dy = 1, x1 = 0, y1 = 1, x2 = 1, y2 = 1 },
        { dx = -1, dy = 0, x1 = 0, y1 = 0, x2 = 0, y2 = 1 }
    }
    for _, claim in pairs(self.claims) do
        local x = claim.x
        local y = claim.y
        local px = (x - 1) * size
        local py = (y - 1) * size
        for _, edge in ipairs(dirs) do
            local other = self.claims[self:claimKey(x + edge.dx, y + edge.dy)]
            if not other or other.communityId ~= claim.communityId then
                if not other or claim.communityId < other.communityId then
                    self.claimEdges[#self.claimEdges + 1] = {
                        communityId = claim.communityId,
                        x1 = px + edge.x1 * size,
                        y1 = py + edge.y1 * size,
                        x2 = px + edge.x2 * size,
                        y2 = py + edge.y2 * size
                    }
                end
                if other and other.communityId ~= claim.communityId then
                    local a = math.min(claim.communityId, other.communityId)
                    local b = math.max(claim.communityId, other.communityId)
                    local pair = a .. ":" .. b
                    self.borderPairs[pair] = (self.borderPairs[pair] or 0) + 1
                end
            end
        end
    end
    self.stats.claims = claimCount
end

function Simulation:applyStructureClaim(building, causeFriction)
    if not building or building.active == false or not building.communityId then
        return
    end

    local radius = claimRadiusFor(building)
    if radius <= 0 then
        return
    end

    local strength = claimStrengthFor(building)
    local minX = building.x - radius
    local minY = building.y - radius
    local maxX = building.x + (building.width or 1) - 1 + radius
    local maxY = building.y + (building.height or 1) - 1 + radius
    local overlaps = {}

    for y = minY, maxY do
        for x = minX, maxX do
            if self.world:inBounds(x, y) then
                local key = self:claimKey(x, y)
                local existing = self.claims[key]
                if existing and existing.communityId ~= building.communityId then
                    overlaps[existing.communityId] = (overlaps[existing.communityId] or 0) + 1
                end
                if not existing or existing.communityId == building.communityId or strength >= (existing.strength or 0) then
                    self.claims[key] = {
                        communityId = building.communityId,
                        strength = strength,
                        sourceBuildingId = building.id,
                        x = x,
                        y = y
                    }
                end
            end
        end
    end

    if causeFriction then
        for otherId, count in pairs(overlaps) do
            self:adjustRelation(building.communityId, otherId, -math.min(18, 1.5 + count * 0.28))
        end
    end
end

function Simulation:rebuildClaimsFromBuildings()
    self.claims = {}
    for _, building in ipairs(self.world.buildings) do
        self:applyStructureClaim(building, false)
    end
    self:refreshClaimVisuals()
end

function Simulation:updateClaims()
    self:rebuildClaimsFromBuildings()
end

function Simulation:onBuildingBuilt(building)
    self:rebuildBuildingLists()
    self:applyStructureClaim(building, true)
    self:refreshClaimVisuals()
    self.world:rebuildInfluenceCaches()
    self.world:markIndexDirty("build")
    Community.recount(self)
    Nation.recount(self)
    local community = building.communityId and self.communities[building.communityId]
    local nation = community and community.nationId and self.nations[community.nationId]
    if building.type == "warehouse" and nation and nation.capitalCommunityId == community.id then
        self:fortifyCapital(community, nation)
    end
    if community and community.project then
        community.project.timer = 0
    end
    if building.type == "warehouse" or building.type == "shrine" or building.type == "port" then
        self:recordEvent(
            "building",
            tostring(building.type):sub(1, 1):upper() .. tostring(building.type):sub(2) .. " built",
            (community and community.name or "A settlement") .. " finished " .. tostring(building.type) .. " #" .. tostring(building.id) .. ".",
            building.type == "warehouse" and "high" or "normal"
        )
    end
end

function Simulation:relation(a, b)
    if not a or not b or a == b then
        return 100
    end
    local ca = self.communities[a]
    if not ca then
        return 0
    end
    ca.relations[b] = ca.relations[b] or 0
    return ca.relations[b]
end

function Simulation:borderConflict(a, b)
    if not a or not b or a == b then
        return 0
    end
    local left = math.min(a, b)
    local right = math.max(a, b)
    return self.borderPairs[left .. ":" .. right] or 0
end

function Simulation:adjustRelation(a, b, amount)
    if not a or not b or a == b then
        return
    end
    local ca = self.communities[a]
    local cb = self.communities[b]
    if not ca or not cb then
        return
    end
    ca.relations[b] = math.max(-100, math.min(100, (ca.relations[b] or 0) + amount))
    cb.relations[a] = math.max(-100, math.min(100, (cb.relations[a] or 0) + amount))
    if ca.nationId and cb.nationId and ca.nationId ~= cb.nationId then
        local na = self.nations[ca.nationId]
        local nb = self.nations[cb.nationId]
        if na and nb then
            na.relations[cb.nationId] = math.max(-100, math.min(100, (na.relations[cb.nationId] or 0) + amount * 0.7))
            nb.relations[ca.nationId] = math.max(-100, math.min(100, (nb.relations[ca.nationId] or 0) + amount * 0.7))
        end
    end
end

local function borderPressureBetweenNations(sim, leftNationId, rightNationId)
    local pressure = 0
    for key, border in pairs(sim.borderPairs or {}) do
        local left, right = key:match("^(%d+):(%d+)$")
        left = tonumber(left)
        right = tonumber(right)
        local a = left and sim.communities[left]
        local b = right and sim.communities[right]
        if a and b
            and ((a.nationId == leftNationId and b.nationId == rightNationId)
                or (a.nationId == rightNationId and b.nationId == leftNationId)) then
            pressure = pressure + border
        end
    end
    return pressure
end

local function relationState(relation, atWar, allied)
    if atWar then
        return "war"
    elseif allied then
        return "allied"
    elseif relation >= 35 then
        return "friendly"
    elseif relation <= -35 then
        return "hostile"
    elseif relation <= -12 then
        return "tense"
    end
    return "neutral"
end

function Simulation:nationRelation(a, b)
    if not a or not b or a == b then
        return 100
    end
    local nation = self.nations[a]
    if not nation then
        return 0
    end
    nation.relations[b] = nation.relations[b] or 0
    return nation.relations[b]
end

function Simulation:setNationRelation(a, b, value)
    local na = self.nations[a]
    local nb = self.nations[b]
    if not na or not nb or a == b then
        return
    end
    value = clamp(value or 0, -100, 100)
    na.relations[b] = value
    nb.relations[a] = value
end

function Simulation:adjustNationRelation(a, b, amount)
    local value = self:nationRelation(a, b) + (amount or 0)
    self:setNationRelation(a, b, value)
end

local function chooseWarTargetCommunity(sim, attackerNation, defenderNation)
    local best
    local bestScore = -math.huge
    if not attackerNation or not defenderNation then
        return nil
    end

    for _, communityId in ipairs(defenderNation.settlements or {}) do
        local community = sim.communities[communityId]
        if community and (community.members or 0) > 0 then
            local nearestD = math.huge
            local border = 0
            for _, ownId in ipairs(attackerNation.settlements or {}) do
                local own = sim.communities[ownId]
                if own then
                    local dx = own.x - community.x
                    local dy = own.y - community.y
                    nearestD = math.min(nearestD, math.sqrt(dx * dx + dy * dy))
                    border = math.max(border, sim:borderConflict(own.id, community.id))
                end
            end

            local center = sim:nearestBuilding(community.x, community.y, "warehouse", community.id)
            local fortPenalty = center and ((center.health or center.maxHealth or 120) / math.max(1, center.maxHealth or 120)) * 12 or 0
            local capitalBonus = defenderNation.capitalCommunityId == community.id and 30 or 0
            local valueBonus = (community.warehouses or 0) * 12 + (community.mines or 0) * 6 + (community.store and (community.store.gold or 0) * 1.8 or 0)
            local weakness = math.max(0, 34 - (community.members or 0)) * 0.45 + math.max(0, 0.45 - (community.avgArmament or 0)) * 18
            local score = valueBonus + capitalBonus + weakness + border * 1.2 - (nearestD < math.huge and nearestD * 0.22 or 0) - fortPenalty
            if score > bestScore then
                best = community
                bestScore = score
            end
        end
    end
    return best
end

function Simulation:fortifyCapital(community, nation)
    if not community then
        return nil
    end
    nation = nation or (community.nationId and self.nations[community.nationId])
    local castle = self:nearestBuilding(community.x, community.y, "warehouse", community.id)
    if not castle then
        return nil
    end

    local wasCastle = castle.isCastle == true
    castle.isCastle = true
    castle.castleNationId = nation and nation.id or community.nationId
    castle.capitalCommunityId = community.id
    castle.maxHealth = math.max(castle.maxHealth or 160, 290)
    castle.health = math.max(castle.health or castle.maxHealth, castle.maxHealth)
    castle.level = math.max(castle.level or 1, 2)
    if nation then
        nation.capitalCommunityId = community.id
    end
    if not wasCastle then
        self:recordEvent(
            "building",
            "Castle established",
            community.name .. " became the capital stronghold" .. (nation and (" of " .. nation.name) or "") .. ".",
            "high"
        )
    end
    return castle
end

function Simulation:refreshNationCapitals()
    for _, building in ipairs(self.world.buildings or {}) do
        if building.type == "warehouse" and building.isCastle then
            local community = building.communityId and self.communities[building.communityId]
            local nation = community and community.nationId and self.nations[community.nationId]
            if not nation or nation.capitalCommunityId ~= community.id then
                building.isCastle = false
                building.castleNationId = nil
                building.capitalCommunityId = nil
            end
        end
    end

    for _, nation in pairs(self.nations or {}) do
        local capital = nation.capitalCommunityId and self.communities[nation.capitalCommunityId]
        if not capital or capital.nationId ~= nation.id or (capital.members or 0) <= 0 then
            local best
            local bestScore = -math.huge
            for _, communityId in ipairs(nation.settlements or {}) do
                local community = self.communities[communityId]
                if community and (community.members or 0) > 0 then
                    local score = (community.members or 0) * 2
                        + (community.warehouses or 0) * 16
                        + (community.houses or 0) * 3
                        + (community.avgProsperity or 0)
                    if score > bestScore then
                        best = community
                        bestScore = score
                    end
                end
            end
            nation.capitalCommunityId = best and best.id or nil
            capital = best
        end
        if capital then
            self:fortifyCapital(capital, nation)
        end
    end
end

function Simulation:declareWar(attackerNationId, defenderNationId, reason)
    local attacker = self.nations[attackerNationId]
    local defender = self.nations[defenderNationId]
    if not attacker or not defender or attackerNationId == defenderNationId then
        return false
    end
    attacker.wars = attacker.wars or {}
    defender.wars = defender.wars or {}
    if attacker.wars[defenderNationId] then
        return false
    end

    local targetForAttacker = chooseWarTargetCommunity(self, attacker, defender)
    local targetForDefender = chooseWarTargetCommunity(self, defender, attacker)
    attacker.wars[defenderNationId] = {
        since = self.tick,
        targetCommunityId = targetForAttacker and targetForAttacker.id or defender.capitalCommunityId,
        reason = reason or "border tension",
        score = 0
    }
    defender.wars[attackerNationId] = {
        since = self.tick,
        targetCommunityId = targetForDefender and targetForDefender.id or attacker.capitalCommunityId,
        reason = reason or "border tension",
        score = 0
    }
    attacker.alliances = attacker.alliances or {}
    defender.alliances = defender.alliances or {}
    attacker.alliances[defenderNationId] = nil
    defender.alliances[attackerNationId] = nil
    attacker.mobilization = math.max(attacker.mobilization or 0, 0.72)
    defender.mobilization = math.max(defender.mobilization or 0, 0.72)
    attacker.lastWarTick = self.tick
    defender.lastWarTick = self.tick
    self:setNationRelation(attackerNationId, defenderNationId, math.min(self:nationRelation(attackerNationId, defenderNationId), -72))
    if attacker.project then
        attacker.project.timer = 0
    end
    if defender.project then
        defender.project.timer = 0
    end
    self:recordEvent(
        "war",
        attacker.name .. " declared war on " .. defender.name,
        "Reason: " .. tostring(reason or "border tension") .. ". Target: " .. tostring(targetForAttacker and targetForAttacker.name or "enemy capital") .. ".",
        "high"
    )
    return true
end

function Simulation:endWar(a, b, reason)
    local left = self.nations[a]
    local right = self.nations[b]
    if not left or not right then
        return false
    end
    left.wars = left.wars or {}
    right.wars = right.wars or {}
    if not left.wars[b] and not right.wars[a] then
        return false
    end
    left.wars[b] = nil
    right.wars[a] = nil
    left.mobilization = math.max(0, (left.mobilization or 0) * 0.35)
    right.mobilization = math.max(0, (right.mobilization or 0) * 0.35)
    left.warExhaustion = math.max(0, (left.warExhaustion or 0) * 0.55)
    right.warExhaustion = math.max(0, (right.warExhaustion or 0) * 0.55)
    self:setNationRelation(a, b, math.max(self:nationRelation(a, b), -8))
    self:recordEvent("war", left.name .. " and " .. right.name .. " signed peace", tostring(reason or "The war cooled down."), "high")
    return true
end

function Simulation:captureCommunity(targetCommunityId, attackerCommunityId, attacker)
    local target = targetCommunityId and self.communities[targetCommunityId]
    local attackerCommunity = attackerCommunityId and self.communities[attackerCommunityId]
    local attackerNation = attackerCommunity and attackerCommunity.nationId and self.nations[attackerCommunity.nationId]
    if not target or not attackerCommunity or not attackerNation or target.nationId == attackerNation.id then
        return false
    end

    local oldNationId = target.nationId
    local oldNation = oldNationId and self.nations[oldNationId]
    local oldName = oldNation and oldNation.name or "independent rule"
    target.nationId = attackerNation.id
    target.parentNationCandidate = nil
    target.highProsperityTicks = 0
    target.secessionCooldown = self.tick + SECESSION_COOLDOWN
    target.capturedTick = self.tick

    for _, community in pairs(self.communities or {}) do
        if community.id ~= target.id then
            if community.nationId == attackerNation.id then
                target.relations[community.id] = math.max(target.relations[community.id] or 0, 24)
                community.relations[target.id] = math.max(community.relations[target.id] or 0, 20)
            elseif oldNationId and community.nationId == oldNationId then
                target.relations[community.id] = math.min(target.relations[community.id] or 0, -36)
                community.relations[target.id] = math.min(community.relations[target.id] or 0, -42)
            end
        end
    end

    local center = self:nearestBuilding(target.x, target.y, "warehouse", target.id)
    if center then
        center.health = math.max(math.floor((center.maxHealth or 160) * 0.38), center.health or 0)
        center.isCastle = false
        center.castleNationId = nil
        center.capitalCommunityId = nil
    end

    if oldNation and oldNation.capitalCommunityId == target.id then
        oldNation.capitalCommunityId = nil
    end

    self:adjustNationRelation(attackerNation.id, oldNationId, -18)
    Nation.recount(self)
    self:refreshNationCapitals()
    self:updateCommunityProjects(true)
    self:recordEvent(
        "war",
        target.name .. " captured by " .. attackerNation.name,
        "It was taken from " .. oldName .. (attacker and (" by Agent #" .. tostring(attacker.id)) or "") .. ".",
        "high"
    )
    return true
end

function Simulation:updateDiplomacy()
    for id, community in pairs(self.communities) do
        for otherId, other in pairs(self.communities) do
            if id ~= otherId then
                community.relations[otherId] = community.relations[otherId] or 0
                local dx = community.x - other.x
                local dy = community.y - other.y
                local d2 = dx * dx + dy * dy
                local a = math.min(id, otherId)
                local b = math.max(id, otherId)
                local border = self.borderPairs[a .. ":" .. b] or 0
                local pressure = d2 < 196 and -0.10 or 0.025
                pressure = pressure - math.min(border, 80) * 0.018
                local prosperity = ((community.avgProsperity or 0) + (other.avgProsperity or 0)) > 120 and 0.025 or 0
                community.relations[otherId] = math.max(-100, math.min(100, community.relations[otherId] + pressure + prosperity))
                if border > 0 and community.nationId and other.nationId and community.nationId ~= other.nationId then
                    local nation = self.nations[community.nationId]
                    if nation then
                        nation.relations[other.nationId] = math.max(-100, math.min(100, (nation.relations[other.nationId] or 0) - math.min(border, 80) * 0.008))
                    end
                end
            end
        end
    end

    for id, nation in pairs(self.nations) do
        nation.diplomacy = nation.diplomacy or {}
        nation.wars = nation.wars or {}
        nation.alliances = nation.alliances or {}
        nation.mobilization = math.max(0, (nation.mobilization or 0) * 0.965)
        nation.warExhaustion = math.max(0, (nation.warExhaustion or 0) * 0.985)
        for otherId, other in pairs(self.nations) do
            if id ~= otherId then
                other.diplomacy = other.diplomacy or {}
                other.wars = other.wars or {}
                other.alliances = other.alliances or {}
                nation.relations[otherId] = nation.relations[otherId] or 0
                local dominanceGap = (nation.dominance or 0) - (other.dominance or 0)
                local border = borderPressureBetweenNations(self, id, otherId)
                local pressure = dominanceGap > 35 and -0.018 or 0.012
                pressure = pressure - math.min(border, 100) * 0.006
                local prosperity = ((nation.avgProsperity or 0) + (other.avgProsperity or 0)) > 126 and 0.018 or 0
                local allied = nation.alliances[otherId] == true
                local atWar = nation.wars[otherId] ~= nil
                if allied then
                    prosperity = prosperity + 0.012
                    pressure = pressure * 0.35
                elseif atWar then
                    pressure = pressure - 0.028
                    nation.mobilization = math.max(nation.mobilization or 0, 0.58)
                    nation.warExhaustion = math.min(100, (nation.warExhaustion or 0) + 0.18 + math.max(0, 40 - (nation.avgProsperity or 0)) * 0.01)
                    local target = chooseWarTargetCommunity(self, nation, other)
                    if target and nation.wars[otherId] then
                        nation.wars[otherId].targetCommunityId = target.id
                    end
                end
                nation.relations[otherId] = clamp(nation.relations[otherId] + pressure + prosperity, -100, 100)
            end
        end
    end

    local handled = {}
    for id, nation in pairs(self.nations) do
        for otherId, other in pairs(self.nations) do
            if id < otherId and not handled[id .. ":" .. otherId] then
                handled[id .. ":" .. otherId] = true
                local relation = (self:nationRelation(id, otherId) + self:nationRelation(otherId, id)) * 0.5
                self:setNationRelation(id, otherId, relation)
                local border = borderPressureBetweenNations(self, id, otherId)
                local atWar = nation.wars and nation.wars[otherId] ~= nil
                local allied = nation.alliances and nation.alliances[otherId] == true

                if atWar then
                    local since = nation.wars[otherId] and nation.wars[otherId].since or self.tick
                    local longEnough = self.tick - since >= WAR_MIN_DURATION
                    local exhausted = (nation.warExhaustion or 0) > 42 or (other.warExhaustion or 0) > 42
                    if longEnough and (relation >= WAR_PEACE_RELATION or exhausted or border <= 0) then
                        self:endWar(id, otherId, exhausted and "War exhaustion forced negotiations." or "Borders cooled and diplomats restored peace.")
                    end
                else
                    if allied and relation < 22 then
                        nation.alliances[otherId] = nil
                        other.alliances[id] = nil
                        self:recordEvent("nation", nation.name .. " and " .. other.name .. " ended their alliance", "Relations cooled.", "normal")
                    elseif not allied and relation >= 58 and (nation.avgProsperity or 0) > 42 and (other.avgProsperity or 0) > 42 then
                        nation.alliances[otherId] = true
                        other.alliances[id] = true
                        self:recordEvent("nation", nation.name .. " and " .. other.name .. " formed an alliance", "Trade and shared borders became friendly.", "high")
                    end

                    local canDeclare = self.tick - math.max(nation.lastWarTick or -9999, other.lastWarTick or -9999) >= WAR_COOLDOWN
                    local borderCrisis = border >= 28 and relation <= -34
                    local rivalry = math.abs((nation.dominance or 0) - (other.dominance or 0)) > 48 and relation <= -42
                    if canDeclare
                        and (nation.members or 0) >= 14
                        and (other.members or 0) >= 14
                        and (relation <= WAR_DECLARATION_RELATION or borderCrisis or rivalry) then
                        local reason = borderCrisis and "border crisis" or (rivalry and "great power rivalry" or "hostile diplomacy")
                        self:declareWar(id, otherId, reason)
                    end
                end

                local state = relationState(relation, nation.wars and nation.wars[otherId], nation.alliances and nation.alliances[otherId])
                nation.diplomacy[otherId] = { state = state, relation = relation, border = border, updated = self.tick }
                other.diplomacy[id] = { state = state, relation = relation, border = border, updated = self.tick }
            end
        end
    end
end

function Simulation:chooseWarTarget(community)
    local targetId
    local worst = 0
    for otherId, relation in pairs(community.relations) do
        local other = self.communities[otherId]
        if other and relation < worst then
            worst = relation
            targetId = otherId
        end
    end
    return targetId, worst
end

function Simulation:chooseConflictTarget(community)
    if not community then
        return nil, 0
    end
    local nation = community.nationId and self.nations[community.nationId]
    if nation and nation.wars then
        local bestWarTarget
        local bestWarScore = 0
        for enemyNationId, war in pairs(nation.wars) do
            local enemyNation = self.nations[enemyNationId]
            if enemyNation then
                local target = war.targetCommunityId and self.communities[war.targetCommunityId]
                if not target or target.nationId ~= enemyNationId or (target.members or 0) <= 0 then
                    target = chooseWarTargetCommunity(self, nation, enemyNation)
                    if target then
                        war.targetCommunityId = target.id
                    end
                end
                if target then
                    local dx = community.x - target.x
                    local dy = community.y - target.y
                    local d = math.sqrt(dx * dx + dy * dy)
                    local border = self:borderConflict(community.id, target.id)
                    local relation = self:nationRelation(nation.id, enemyNationId)
                    local score = 58 + math.max(0, -relation) * 0.65 + (nation.mobilization or 0) * 38 + border * 1.4 - d * 0.16
                    if target.id == enemyNation.capitalCommunityId then
                        score = score + 18
                    end
                    if score > bestWarScore then
                        bestWarScore = score
                        bestWarTarget = target.id
                    end
                end
            end
        end
        if bestWarTarget then
            return bestWarTarget, bestWarScore
        end
    end

    local bestId = nil
    local bestScore = 0
    for otherId, other in pairs(self.communities) do
        if otherId ~= community.id then
            local relation = community.relations[otherId] or 0
            local border = self:borderConflict(community.id, otherId)
            local sameNation = community.nationId and other.nationId and community.nationId == other.nationId
            if not sameNation then
                local score = math.max(0, -relation) + border * 1.15
                if border > 0 and relation < 8 then
                    score = score + 14
                end
                if score > bestScore then
                    bestScore = score
                    bestId = otherId
                end
            end
        end
    end
    return bestId, bestScore
end

local function chooseExplorationTarget(sim, community, attempts)
    local targetX, targetY
    local bestScore = -math.huge
    for _ = 1, attempts or 64 do
        local x, y = sim.world:findRandomWalkable()
        local dx = x - community.x
        local dy = y - community.y
        local d2 = dx * dx + dy * dy
        local claim = sim.claims[sim:claimKey(x, y)]
        if d2 > 420 and (not claim or claim.communityId == community.id) then
            local pressure = sim.world:resourcePressureAround(x, y, 7)
            local score = pressure.food + pressure.animals * 2 + pressure.wood * 0.25 + pressure.water * 12 + math.sqrt(d2) * 0.5
            if score > bestScore then
                bestScore = score
                targetX, targetY = x, y
            end
        end
    end

    if not targetX then
        targetX, targetY = sim.world:findRandomWalkable()
    end
    return targetX, targetY
end

local function sendExpeditionTeam(sim, community, candidates, targetX, targetY)
    if #candidates < 2 then
        return nil
    end

    local explorers = {}
    local expeditionId = community.id .. ":" .. tostring(sim.tick) .. ":" .. tostring(math.random(1, 1000000))
    local count = math.min(#candidates, math.random(2, 4))
    for _ = 1, count do
        local index = math.random(1, #candidates)
        local agent = table.remove(candidates, index)
        if agent then
            explorers[agent.id] = true
            agent.expedition = {
                id = expeditionId,
                parentCommunityId = community.id,
                targetX = targetX,
                targetY = targetY,
                expires = sim.tick + PROJECT_DURATION * 3
            }
            sim:leaveCommunity(agent)
            agent.homeId = nil
            agent.homeX = nil
            agent.homeY = nil
        end
    end

    return { x = targetX, y = targetY, explorers = explorers, expeditionId = expeditionId, parentCommunityId = community.id }
end

function Simulation:prepareExplorationProject(community)
    local candidates = {}
    for _, agent in ipairs(self.agents) do
        if agent.alive and agent.communityId == community.id and agent.age > 16 and (agent.prosperity or 0) > 42 then
            candidates[#candidates + 1] = agent
        end
    end

    local targetX, targetY = chooseExplorationTarget(self, community, 80)
    return sendExpeditionTeam(self, community, candidates, targetX, targetY)
end

function Simulation:startAgentExploration(agent)
    local community = agent and agent.communityId and self.communities[agent.communityId]
    if not community or not community.hasWarehouse or agent.expedition then
        return false
    end

    local candidates = { agent }
    for _, other in ipairs(self.agents) do
        if other.alive
            and other.id ~= agent.id
            and other.communityId == community.id
            and not other.expedition
            and other.age > 16
            and (other.prosperity or 0) > 38
            and (other.hunger or 0) < 72
            and (other.thirst or 0) < 72 then
            candidates[#candidates + 1] = other
        end
    end

    local targetX, targetY = chooseExplorationTarget(self, community, 64)
    return sendExpeditionTeam(self, community, candidates, targetX, targetY) ~= nil
end

function Simulation:setCommunityProject(communityId, kind)
    local community = communityId and self.communities[communityId]
    if not community then
        return false
    end

    community.project = {
        kind = kind or "develop",
        targetCommunityId = nil,
        timer = 0
    }
    community.mood = community.project.kind
    local nation = community.nationId and self.nations[community.nationId]
    if nation then
        nation.project = {
            kind = kind or "develop",
            targetNationId = nil,
            targetCommunityId = nil,
            timer = 0
        }
        nation.assignments = {}
    end
    return true
end

function Simulation:updateCommunityProjects(force)
    Nation.recount(self)

    for _, nation in pairs(self.nations) do
        local project = NationAI.chooseMacro and NationAI.chooseMacro(nation, self) or { kind = (nation.members or 0) > 0 and "develop" or "none" }
        nation.project = nation.project or {}
        nation.project.kind = project.kind or "develop"
        nation.project.targetNationId = project.targetNationId
        nation.project.targetCommunityId = project.targetCommunityId
        nation.project.timer = project.timer or 0
    end

    for _, community in pairs(self.communities) do
        local nation = community.nationId and self.nations[community.nationId]
        local project = nation and nation.project or (NationAI.chooseSettlementMacro and NationAI.chooseSettlementMacro(community, self) or nil)
        community.project = {
            kind = community.hasWarehouse and ((project and project.kind) or "develop") or "founding",
            targetCommunityId = nil,
            timer = 0,
            nationId = nation and nation.id or nil,
            targetNationId = nil
        }
        community.mood = community.project.kind
    end
end

function Simulation:updateOvercrowdingMigration()
    for _, community in pairs(self.communities) do
        if not community.dead
            and community.hasWarehouse
            and (community.members or 0) >= 32
            and self.tick >= (community.nextOvercrowdingMigrationTick or 0) then
            local checked = 0
            local crowdSum = 0
            for _, agent in ipairs(self.agents) do
                if agent.alive and agent.communityId == community.id then
                    crowdSum = crowdSum + #self:nearAgents(agent.x, agent.y, 6, agent.id)
                    checked = checked + 1
                    if checked >= 18 then
                        break
                    end
                end
            end

            local avgCrowding = checked > 0 and crowdSum / checked or 0
            local housingDeficit = math.max(0, (community.members or 0) - (community.houses or 0) * 2)
            local store = community.store or {}
            local storedFood = (store.food or 0) + (store.animals or 0) * 1.6
            local materials = (store.wood or 0) + (store.stone or 0)
            local stableEnough = (community.avgProsperity or 0) >= 34
                and storedFood >= (community.members or 0) * 0.65
                and materials >= 18

            if stableEnough and (avgCrowding >= 22 or housingDeficit >= 10) then
                self:prepareExplorationProject(community)
                community.nextOvercrowdingMigrationTick = self.tick + 180
            else
                community.nextOvercrowdingMigrationTick = self.tick + 48
            end
        end
    end
end

local function routeKey(a, b)
    if a > b then
        a, b = b, a
    end
    return tostring(a) .. ":" .. tostring(b)
end

local function pointKey(x, y)
    return tostring(x) .. ":" .. tostring(y)
end

local function roadTileAllowed(tile)
    if not tile or tile.building then
        return false
    end
    return tile.type == Resources.TILE.grass
        or tile.type == Resources.TILE.forest
        or tile.type == Resources.TILE.sand
        or tile.type == Resources.TILE.snow
        or tile.type == Resources.TILE.path
        or tile.type == Resources.TILE.port
end

local function roadTileCost(tile, x, y, seed)
    local cost = 1
    if tile.type == Resources.TILE.path then
        cost = 0.35
    elseif tile.type == Resources.TILE.port then
        cost = 0.45
    elseif tile.type == Resources.TILE.grass then
        cost = 1.0
    elseif tile.type == Resources.TILE.sand then
        cost = 1.15
    elseif tile.type == Resources.TILE.forest then
        cost = 1.75
    elseif tile.type == Resources.TILE.snow then
        cost = 2.1
    end
    local wiggle = love.math.noise((x + seed) * 0.31, (y - seed) * 0.31)
    return cost + wiggle * 0.22
end

local function findRoadEndpoint(sim, community)
    if not community then
        return nil
    end
    local warehouse = sim:nearestBuilding(community.x, community.y, "warehouse", community.id)
    local cx = warehouse and (warehouse.x + ((warehouse.width or 1) - 1) * 0.5) or community.x
    local cy = warehouse and (warehouse.y + ((warehouse.height or 1) - 1) * 0.5) or community.y
    local best
    local bestD = math.huge
    for radius = 1, 6 do
        for y = math.max(1, math.floor(cy - radius)), math.min(sim.world.height, math.ceil(cy + radius)) do
            for x = math.max(1, math.floor(cx - radius)), math.min(sim.world.width, math.ceil(cx + radius)) do
                local tile = sim.world:get(x, y)
                if roadTileAllowed(tile) then
                    local dx = x - cx
                    local dy = y - cy
                    local d = dx * dx + dy * dy
                    if d < bestD then
                        best = { x = x, y = y }
                        bestD = d
                    end
                end
            end
        end
        if best then
            return best
        end
    end
    return nil
end

local function findRoadPath(sim, start, goal, maxDistance)
    if not start or not goal then
        return nil
    end

    local minX = math.max(1, math.floor(math.min(start.x, goal.x) - maxDistance))
    local maxX = math.min(sim.world.width, math.ceil(math.max(start.x, goal.x) + maxDistance))
    local minY = math.max(1, math.floor(math.min(start.y, goal.y) - maxDistance))
    local maxY = math.min(sim.world.height, math.ceil(math.max(start.y, goal.y) + maxDistance))
    local goalKey = pointKey(goal.x, goal.y)
    local startKey = pointKey(start.x, start.y)
    local seed = sim.world.seed or 1
    local open = { { x = start.x, y = start.y, key = startKey, g = 0, f = 0 } }
    local bestCost = { [startKey] = 0 }
    local cameFrom = {}
    local closed = {}
    local visited = 0
    local maxVisited = math.min(6500, (maxX - minX + 1) * (maxY - minY + 1))

    local function heuristic(x, y)
        return (math.abs(goal.x - x) + math.abs(goal.y - y)) * 0.92
    end

    while #open > 0 and visited < maxVisited do
        local bestIndex = 1
        local bestF = open[1].f
        for i = 2, #open do
            if open[i].f < bestF then
                bestIndex = i
                bestF = open[i].f
            end
        end

        local current = table.remove(open, bestIndex)
        if not closed[current.key] then
            closed[current.key] = true
            visited = visited + 1
            if current.key == goalKey then
                local path = {}
                local trace = goalKey
                while trace do
                    local px, py = trace:match("^(%-?%d+):(%-?%d+)$")
                    path[#path + 1] = { x = tonumber(px), y = tonumber(py) }
                    if trace == startKey then
                        break
                    end
                    trace = cameFrom[trace]
                end
                local ordered = {}
                for i = #path, 1, -1 do
                    ordered[#ordered + 1] = path[i]
                end
                return ordered
            end

            for _, dir in ipairs({ { 1, 0 }, { -1, 0 }, { 0, 1 }, { 0, -1 } }) do
                local nx = current.x + dir[1]
                local ny = current.y + dir[2]
                if nx >= minX and nx <= maxX and ny >= minY and ny <= maxY then
                    local tile = sim.world:get(nx, ny)
                    if roadTileAllowed(tile) then
                        local key = pointKey(nx, ny)
                        if not closed[key] then
                            local newCost = current.g + roadTileCost(tile, nx, ny, seed)
                            if not bestCost[key] or newCost < bestCost[key] then
                                bestCost[key] = newCost
                                cameFrom[key] = current.key
                                open[#open + 1] = {
                                    x = nx,
                                    y = ny,
                                    key = key,
                                    g = newCost,
                                    f = newCost + heuristic(nx, ny)
                                }
                            end
                        end
                    end
                end
            end
        end
    end
    return nil
end

local function storeCanPay(store, cost)
    for resource, amount in pairs(cost or {}) do
        if (store[resource] or 0) < amount then
            return false
        end
    end
    return true
end

local function spendStore(store, cost)
    for resource, amount in pairs(cost or {}) do
        store[resource] = (store[resource] or 0) - amount
    end
end

function Simulation:routeEndpointActive(communityId)
    local community = communityId and self.communities[communityId]
    return community
        and not community.dead
        and community.hasWarehouse
        and (community.members or 0) > 0
end

function Simulation:routePointInUse(x, y, exceptKey)
    local key = pointKey(x, y)
    for routeKeyValue, route in pairs(self.tradeRoutes or {}) do
        if routeKeyValue ~= exceptKey and route.kind == "path" then
            for _, point in ipairs(route.path or {}) do
                if point.key == key or (point.x == x and point.y == y) then
                    return true
                end
            end
        end
    end
    return false
end

function Simulation:removeTradeRoute(key, route)
    route = route or (self.tradeRoutes and self.tradeRoutes[key])
    if not route then
        return false
    end

    if route.kind == "path" then
        for _, point in ipairs(route.path or {}) do
            local tile = self.world:get(point.x, point.y)
            if tile and tile.type == Resources.TILE.path and not self:routePointInUse(point.x, point.y, key) then
                if point.originalType and point.originalType ~= Resources.TILE.path then
                    tile.type = point.originalType
                    tile.food = point.food or 0
                    tile.wood = point.wood or 0
                    tile.stone = point.stone or 0
                    tile.iron = point.iron or 0
                    tile.gold = point.gold or 0
                    tile.animals = point.animals or 0
                    tile.maxFood = point.maxFood or 0
                    tile.maxWood = point.maxWood or 0
                    tile.maxStone = point.maxStone or 0
                    tile.maxIron = point.maxIron or 0
                    tile.maxGold = point.maxGold or 0
                    tile.maxAnimals = point.maxAnimals or 0
                elseif point.originalType == Resources.TILE.path then
                    tile.type = Resources.TILE.grass
                    tile.food = 0
                    tile.wood = 0
                    tile.stone = 0
                    tile.iron = 0
                    tile.gold = 0
                    tile.animals = 0
                    tile.maxFood = 1
                    tile.maxWood = 0
                    tile.maxStone = 0
                    tile.maxIron = 0
                    tile.maxGold = 0
                    tile.maxAnimals = 0
                end
            end
        end
        self.world:markIndexDirty()
    end

    self.tradeRoutes[key] = nil
    return true
end

function Simulation:cleanupTradeRoutes()
    local removed = false
    for key, route in pairs(self.tradeRoutes or {}) do
        local brokenPath = false
        if route.kind == "path" then
            for _, point in ipairs(route.path or {}) do
                local tile = self.world:get(point.x, point.y)
                if not tile or tile.type ~= Resources.TILE.path then
                    brokenPath = true
                    break
                end
            end
        end
        if brokenPath or not self:routeEndpointActive(route.a) or not self:routeEndpointActive(route.b) then
            removed = self:removeTradeRoute(key, route) or removed
        end
    end
    if removed then
        self.world:recount()
    end
    return removed
end

function Simulation:updateDisease()
    if not self.diseaseEnabled then
        return
    end

    for _, community in pairs(self.communities) do
        if not community.dead and (community.members or 0) > 0 then
            local sample = 0
            local crowd = 0
            for _, agent in ipairs(self.agents) do
                if agent.alive and agent.communityId == community.id then
                    crowd = crowd + #self:nearAgents(agent.x, agent.y, 5, agent.id)
                    sample = sample + 1
                    if sample >= 20 then
                        break
                    end
                end
            end
            local avgCrowd = sample > 0 and crowd / sample or 0
            local infectedRatio = (community.infected or 0) / math.max(1, community.members or 1)
            local housingDeficit = math.max(0, (community.members or 0) - (community.houses or 0) * 2)
            community.diseasePressure = math.max(0, avgCrowd - 16) * 1.35
                + infectedRatio * 25
                + housingDeficit * 0.35
                - (community.shrines or 0) * 2.0
                - (community.ports or 0) * 0.5
            community.diseasePressure = math.max(0, math.min(100, community.diseasePressure))
            if (community.infected or 0) > 0 and not community.outbreakActive then
                community.outbreakActive = true
                self:recordEvent("disease", "Outbreak in " .. community.name, tostring(community.infected) .. " infected, pressure " .. tostring(math.floor(community.diseasePressure or 0)) .. ".", "high")
            elseif (community.infected or 0) == 0 and community.outbreakActive then
                community.outbreakActive = false
                self:recordEvent("disease", "Outbreak fades", community.name .. " has no active infections.", "normal")
            end
        elseif community then
            community.diseasePressure = 0
            community.outbreakActive = false
        end
    end
end

function Simulation:findPortSite(community)
    if not community then
        return nil
    end
    local best, bestD
    for radius = 4, 18, 2 do
        for yy = math.max(1, math.floor(community.y - radius)), math.min(self.world.height, math.ceil(community.y + radius)) do
            for xx = math.max(1, math.floor(community.x - radius)), math.min(self.world.width, math.ceil(community.x + radius)) do
                local tile = self.world:get(xx, yy)
                if tile and not tile.building
                    and (tile.type == Resources.TILE.grass or tile.type == Resources.TILE.forest or tile.type == Resources.TILE.sand)
                    and self.world:hasWaterNear(xx, yy) then
                    local dx = xx - community.x
                    local dy = yy - community.y
                    local d = dx * dx + dy * dy
                    if not bestD or d < bestD then
                        best = { x = xx, y = yy }
                        bestD = d
                    end
                end
            end
        end
        if best then
            return best
        end
    end
    return nil
end

function Simulation:buildSettlementPort(community)
    if not community or community.hasPort or not community.store then
        return false
    end
    local cost = Building.cost("port")
    if not storeCanPay(community.store, cost) then
        return false
    end
    local site = self:findPortSite(community)
    if not site then
        return false
    end
    spendStore(community.store, cost)
    local tile = self.world:get(site.x, site.y)
    tile.type = Resources.TILE.port
    tile.food, tile.wood, tile.stone, tile.iron, tile.gold, tile.animals = 0, 0, 0, 0, 0, 0
    tile.maxFood, tile.maxWood, tile.maxStone, tile.maxIron, tile.maxGold, tile.maxAnimals = 0, 0, 0, 0, 0, 0
    local building = {
        id = #self.world.buildings + 1,
        type = "port",
        x = site.x,
        y = site.y,
        owner = nil,
        communityId = community.id,
        capacity = 0,
        occupants = 0,
        residents = {},
        active = true,
        abandonedTicks = 0,
        width = 1,
        height = 1,
        maxHealth = 120,
        health = 120
    }
    tile.building = building
    self.world.buildings[#self.world.buildings + 1] = building
    community.hasPort = true
    community.ports = (community.ports or 0) + 1
    self:rebuildBuildingLists()
    self:onBuildingBuilt(building)
    return true
end

function Simulation:buildLandRoute(a, b)
    if not a or not b or not a.store then
        return nil
    end
    local start = findRoadEndpoint(self, a)
    local goal = findRoadEndpoint(self, b)
    if not start or not goal then
        return nil
    end

    local straightDistance = math.abs(goal.x - start.x) + math.abs(goal.y - start.y)
    if straightDistance < 4 or straightDistance > 95 then
        return nil
    end

    local path = findRoadPath(self, start, goal, math.max(16, straightDistance * 0.45))
    if not path or #path < 4 or #path > 140 then
        return nil
    end

    local cost = { wood = math.ceil(#path * 0.55), stone = math.ceil(#path * 0.22) }
    if not storeCanPay(a.store, cost) then
        return nil
    end

    spendStore(a.store, cost)
    local routePath = {}
    for _, p in ipairs(path) do
        local tile = self.world:get(p.x, p.y)
        if tile and roadTileAllowed(tile) then
            routePath[#routePath + 1] = {
                x = p.x,
                y = p.y,
                key = pointKey(p.x, p.y),
                originalType = tile.type,
                food = tile.food,
                wood = tile.wood,
                stone = tile.stone,
                iron = tile.iron,
                gold = tile.gold,
                animals = tile.animals,
                maxFood = tile.maxFood,
                maxWood = tile.maxWood,
                maxStone = tile.maxStone,
                maxIron = tile.maxIron,
                maxGold = tile.maxGold,
                maxAnimals = tile.maxAnimals
            }
            tile.type = Resources.TILE.path
            tile.food = 0
            tile.wood = 0
            tile.stone = 0
            tile.iron = 0
            tile.gold = 0
            tile.animals = 0
            tile.maxFood = 0
            tile.maxWood = 0
            tile.maxStone = 0
            tile.maxIron = 0
            tile.maxGold = 0
            tile.maxAnimals = 0
            tile.mineResource = nil
            tile.mineReserve = nil
        end
    end
    self.world:markIndexDirty()
    return {
        path = routePath,
        length = #routePath,
        cost = cost,
        startX = start.x,
        startY = start.y,
        endX = goal.x,
        endY = goal.y
    }
end

function Simulation:ensureTradeRoute(a, b)
    if not a or not b or a.id == b.id then
        return nil
    end
    local key = routeKey(a.id, b.id)
    local existing = self.tradeRoutes[key]
    if existing then
        if self:routeEndpointActive(existing.a) and self:routeEndpointActive(existing.b) then
            return existing
        end
        self:removeTradeRoute(key, existing)
    end
    local relation = (a.relations and a.relations[b.id]) or (b.relations and b.relations[a.id]) or 0
    if a.nationId and b.nationId and a.nationId == b.nationId then
        relation = relation + 35
    elseif a.nationId and b.nationId then
        local nationRelation = self:nationRelation(a.nationId, b.nationId)
        local atWar = self.nations[a.nationId] and self.nations[a.nationId].wars and self.nations[a.nationId].wars[b.nationId]
        if atWar then
            return nil
        end
        relation = relation + nationRelation * 0.45
        if self.nations[a.nationId] and self.nations[a.nationId].alliances and self.nations[a.nationId].alliances[b.nationId] then
            relation = relation + 24
        end
    end
    if relation < 12 then
        return nil
    end

    local dx = a.x - b.x
    local dy = a.y - b.y
    local distance = math.sqrt(dx * dx + dy * dy)
    local kind = nil
    local landRoute = nil
    if distance <= 85 then
        landRoute = self:buildLandRoute(a, b)
    end
    if landRoute then
        kind = "path"
    elseif distance <= 140 then
        if not a.hasPort then
            self:buildSettlementPort(a)
        end
        if not b.hasPort then
            self:buildSettlementPort(b)
        end
        if a.hasPort and b.hasPort then
            kind = "port"
        end
    end
    if not kind then
        return nil
    end
    local route = {
        id = self.nextTradeRouteId,
        a = a.id,
        b = b.id,
        kind = kind,
        createdTick = self.tick,
        path = landRoute and landRoute.path or nil,
        length = landRoute and landRoute.length or nil,
        startX = landRoute and landRoute.startX or nil,
        startY = landRoute and landRoute.startY or nil,
        endX = landRoute and landRoute.endX or nil,
        endY = landRoute and landRoute.endY or nil
    }
    self.nextTradeRouteId = self.nextTradeRouteId + 1
    self.tradeRoutes[key] = route
    self:recordEvent(
        "trade",
        "Trade route opened",
        a.name .. " connected with " .. b.name .. " by " .. (kind == "path" and "road" or "sea route") .. ".",
        "normal"
    )
    return route
end

function Simulation:tradeBetween(a, b, route)
    local relation = (a.relations and a.relations[b.id]) or (b.relations and b.relations[a.id]) or 0
    local trust = math.max(0, relation + ((a.nationId and b.nationId and a.nationId == b.nationId) and 45 or 0))
    if a.nationId and b.nationId and a.nationId ~= b.nationId then
        local nation = self.nations[a.nationId]
        if nation and nation.wars and nation.wars[b.nationId] then
            return
        end
        trust = math.max(0, trust + self:nationRelation(a.nationId, b.nationId) * 0.35 + ((nation and nation.alliances and nation.alliances[b.nationId]) and 20 or 0))
    end
    if trust <= 0 then
        return
    end
    local capacity = route.kind == "port" and 14 or 8
    capacity = capacity * math.min(2.0, 0.65 + trust / 80)
    local prices = { food = 0.16, wood = 0.10, stone = 0.13, iron = 0.58, animals = 0.42 }
    local resources = { "food", "wood", "stone", "iron", "animals" }

    local function reserve(community, resource)
        local members = math.max(1, community.members or 1)
        if resource == "food" then
            return members * 2.4
        elseif resource == "animals" then
            return members * 0.45
        elseif resource == "iron" then
            return math.max(4, members * 0.10)
        elseif resource == "stone" then
            return members * 0.42
        end
        return members * 0.50
    end

    local function buyFrom(seller, buyer, resource)
        if not seller.store or not buyer.store then
            return
        end
        seller.store.gold = seller.store.gold or 0
        buyer.store.gold = buyer.store.gold or 0
        local price = prices[resource] or 1
        local sellerReserve = reserve(seller, resource)
        local buyerReserve = reserve(buyer, resource)
        local surplus = math.max(0, (seller.store[resource] or 0) - sellerReserve * 1.35)
        local shortage = math.max(0, buyerReserve - (buyer.store[resource] or 0))
        local affordable = buyer.store.gold / price
        local moved = math.min(capacity, surplus, shortage, affordable)
        if moved <= 0 then
            return
        end
        seller.store[resource] = (seller.store[resource] or 0) - moved
        buyer.store[resource] = (buyer.store[resource] or 0) + moved
        buyer.store.gold = buyer.store.gold - moved * price
        seller.store.gold = seller.store.gold + moved * price
    end

    for _, resource in ipairs(resources) do
        buyFrom(a, b, resource)
        buyFrom(b, a, resource)
    end
end

function Simulation:updateTradeEconomy()
    if not self.economyEnabled then
        return
    end
    self:cleanupTradeRoutes()
    local list = {}
    for _, community in pairs(self.communities) do
        if not community.dead and community.hasWarehouse and (community.members or 0) > 0 then
            list[#list + 1] = community
        end
    end
    table.sort(list, function(a, b) return (a.members or 0) > (b.members or 0) end)
    local checked = 0
    for i = 1, #list do
        for j = i + 1, #list do
            local a, b = list[i], list[j]
            local dx = a.x - b.x
            local dy = a.y - b.y
            local d2 = dx * dx + dy * dy
            if d2 <= 19600 then
                local route = self:ensureTradeRoute(a, b)
                if route then
                    self:tradeBetween(a, b, route)
                end
                checked = checked + 1
                if checked >= 18 then
                    return
                end
            end
        end
    end
end

function Simulation:syncCommunityStores()
    for _, community in pairs(self.communities) do
        if community.hasWarehouse then
            community.store = community.store or { food = 0, wood = 0, stone = 0, iron = 0, gold = 0, animals = 0 }
            community.store.gold = community.store.gold or 0
        end
    end
end

function Simulation:withdrawCommunityResource(agent, resource, amount)
    local community = agent.communityId and self.communities[agent.communityId]
    if not community or not community.hasWarehouse or not community.store or not self:canAccessWarehouse(agent) then
        return 0
    end
    local stored = community.store[resource] or 0
    local available = stored
    if resource == "food" then
        local reserve = math.max(0, community.members or 0) * 2
        if (agent.hunger or 0) < 58 then
            available = math.max(0, stored - reserve)
        elseif (agent.hunger or 0) < 78 then
            available = math.max(0, stored - reserve * 0.5)
        end
    elseif resource == "animals" then
        local reserve = math.max(0, community.members or 0) * 0.4
        if (agent.hunger or 0) < 82 then
            available = math.max(0, stored - reserve)
        end
    end
    local taken = math.min(available, amount)
    community.store[resource] = (community.store[resource] or 0) - taken
    return taken
end

function Simulation:nearAgents(x, y, radius, excludeId)
    local result = {}
    local minCellX = math.floor((x - radius - 1) / CELL)
    local maxCellX = math.floor((x + radius - 1) / CELL)
    local minCellY = math.floor((y - radius - 1) / CELL)
    local maxCellY = math.floor((y + radius - 1) / CELL)
    local r2 = radius * radius

    for cy = minCellY, maxCellY do
        for cx = minCellX, maxCellX do
            local bucket = self.spatial[cx .. ":" .. cy]
            if bucket then
                for _, agent in ipairs(bucket) do
                    if agent.id ~= excludeId then
                        local dx = agent.x - x
                        local dy = agent.y - y
                        if dx * dx + dy * dy <= r2 then
                            result[#result + 1] = agent
                        end
                    end
                end
            end
        end
    end

    return result
end

function Simulation:update(dt, options)
    options = options or {}
    self.accumulator = self.accumulator + dt
    local steps = 0
    local maxSteps = options.maxSteps or 3
    local frameBudgetMs = options.frameBudgetMs
    local yieldEvery = options.yieldEvery
    local start = nowSeconds()
    local workStart = start

    while (self._stepCoroutine or self.accumulator >= self.tickStep) and steps < maxSteps do
        if frameBudgetMs and (nowSeconds() - start) * 1000 >= frameBudgetMs then
            break
        end

        if not self._stepCoroutine then
            self.accumulator = self.accumulator - self.tickStep
            self._stepStartTime = nowSeconds()
            self._stepCoroutine = coroutine.create(function()
                self:step({ yieldEvery = yieldEvery })
            end)
        end

        local ok, err = coroutine.resume(self._stepCoroutine)
        if not ok then
            self._stepCoroutine = nil
            error(err)
        end

        if coroutine.status(self._stepCoroutine) == "dead" then
            self._stepCoroutine = nil
            steps = steps + 1
            local stepMs = (nowSeconds() - (self._stepStartTime or nowSeconds())) * 1000
            self._stepStartTime = nil
            self.realtime = self.realtime or {}
            self.realtime.lastStepMs = stepMs
            self.realtime.avgStepMs = (self.realtime.avgStepMs or stepMs) * 0.86 + stepMs * 0.14
            self.realtime.completedSteps = (self.realtime.completedSteps or 0) + 1
        end
    end

    if steps >= maxSteps or (frameBudgetMs and (nowSeconds() - start) * 1000 >= frameBudgetMs) then
        self.accumulator = math.min(self.accumulator, self.tickStep * 8)
    end

    self.realtime = self.realtime or {}
    self.realtime.workMs = (nowSeconds() - workStart) * 1000
    self.realtime.backlogTicks = math.max(0, self.accumulator / math.max(0.0001, self.tickStep))
    self.realtime.partialStep = self._stepCoroutine ~= nil
    self.realtime.completedThisFrame = steps
end

function Simulation:maybeYieldStep(options, counter)
    local every = options and options.yieldEvery
    local co, isMain = coroutine.running()
    if every and every > 0 and counter % every == 0 and co and not isMain then
        coroutine.yield()
    end
end

function Simulation:step(options)
    options = options or {}
    self.tick = self.tick + 1
    self:rebuildSpatial()

    if self.tick % 4 == 1 then
        self:rebuildBuildingLists()
        self:assignHomes()
        self:updateProsperity()
    end
    if self.tick % 30 == 0 then
        self:updateDiplomacy()
    end
    if self.tick % 18 == 0 then
        self:updateDisease()
    end
    if self.tick % 60 == 15 then
        self:updateTradeEconomy()
    end
    if self.tick % PROJECT_CHECK_INTERVAL == 1 then
        self:updateCommunityProjects(false)
    end
    if self.tick % 24 == 5 then
        self:updateOvercrowdingMigration()
    end
    self.stats.actions = {}

    local processedAgents = 0
    for _, agent in ipairs(self.agents) do
        if agent.alive then
            agent:tick(self)
            self.stats.actions[agent.action] = (self.stats.actions[agent.action] or 0) + 1
        end
        processedAgents = processedAgents + 1
        self:maybeYieldStep(options, processedAgents)
    end

    local alive = {}
    local deaths = 0
    for _, agent in ipairs(self.agents) do
        if agent.alive then
            alive[#alive + 1] = agent
        else
            deaths = deaths + 1
        end
    end
    self.agents = alive
    self.stats.deaths = self.stats.deaths + deaths
    if deaths > 0 then
        self:recordEvent("people", tostring(deaths) .. (deaths == 1 and " death" or " deaths"), "Population fell to " .. tostring(#self.agents) .. ".", deaths >= 5 and "high" or "normal")
    end

    if self.tick % 4 == 0 then
        self.world:update(true, 4)
    end
    self:rebuildSpatial()
    if self.tick % 4 == 0 then
        self:rebuildBuildingLists()
        self:assignHomes()
        local removedBuildings = self:decayAbandonedHomes()
        if removedBuildings then
            self:rebuildBuildingLists()
            self:rebuildClaimsFromBuildings()
            self.world:rebuildInfluenceCaches()
            self.world:markIndexDirty("build")
        end
        self:assignHomes()
        self:syncCommunityStores()
        self:updateProsperity()
        if self.tick % 120 == 0 then
            Nation.recount(self)
            self:refreshNationCapitals()
        end
    end
end

return Simulation
