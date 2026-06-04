local Building = require("src.systems.building")
local Resources = require("src.systems.resources")
local AgentAI = require("src.ai.agent_ai")

local Behavior = {}

local function clamp(v, lo, hi)
    return math.max(lo, math.min(hi, v))
end

local function resourceOrigin(sim, agent)
    local home = sim:getBuilding(agent.homeId)
    if home then
        return home.x, home.y
    end
    return agent.x, agent.y
end

local function behaviorCache(sim)
    if sim._behaviorCacheTick ~= sim.tick then
        sim._behaviorCacheTick = sim.tick
        sim._resourceTargetCache = {}
        sim._buildSiteCache = {}
        sim._resourcePressureCache = {}
    end
    return sim._resourceTargetCache, sim._buildSiteCache, sim._resourcePressureCache
end

local function cachedResourcePressure(sim, x, y, radius)
    local _, _, pressureCache = behaviorCache(sim)
    local qx = math.floor(x / 4)
    local qy = math.floor(y / 4)
    local key = radius .. ":" .. qx .. ":" .. qy
    local cached = pressureCache[key]
    if cached then
        return cached
    end
    local pressure = sim.world:resourcePressureAround(x, y, radius)
    pressureCache[key] = pressure
    return pressure
end

local function cachedResourceAt(sim, sx, sy, resource, radius)
    radius = radius or 20
    local resourceCache = behaviorCache(sim)
    local qx = math.floor(sx / 4)
    local qy = math.floor(sy / 4)
    local key = resource .. ":" .. qx .. ":" .. qy .. ":" .. radius

    if resourceCache[key] ~= nil then
        return resourceCache[key] or nil
    end

    local target = sim.world:nearestResourceIndexed(sx, sy, resource, radius, sim.tick)
    resourceCache[key] = target or false
    return target
end

local function nearestResource(sim, agent, resource, radius)
    local sx, sy = resourceOrigin(sim, agent)
    return cachedResourceAt(sim, sx, sy, resource, radius)
end

local function cachedBuildSite(sim, world, sx, sy, kind, communityId)
    local _, siteCache = behaviorCache(sim)
    local qx = math.floor(sx / 4)
    local qy = math.floor(sy / 4)
    local key = kind .. ":" .. tostring(communityId or 0) .. ":" .. qx .. ":" .. qy
    if siteCache[key] ~= nil then
        return siteCache[key] or nil
    end

    local site = world:nearestBuildSiteIndexed(sx, sy, kind, communityId, sim.tick)
    siteCache[key] = site or false
    return site
end

local function hasBetterSurvivalOption(sim, agent)
    if agent.thirst > 76 and nearestResource(sim, agent, "water") then
        return true
    end
    if agent.hunger > 76 and nearestResource(sim, agent, "food") then
        return true
    end
    return false
end

local function settlementAnchor(agent, sim)
    if agent.homeId then
        local home = sim:getBuilding(agent.homeId)
        if home then
            return home.x, home.y
        end
    end

    if agent.communityId then
        local house = sim:nearestHouse(agent.x, agent.y, agent.communityId, false)
        if house then
            return house.x, house.y
        end

        local community = sim.communities[agent.communityId]
        if community then
            return math.floor(community.x + 0.5), math.floor(community.y + 0.5)
        end
    end

    return agent.x, agent.y
end

local function isFamily(agent, other)
    return agent.parentA == other.id
        or agent.parentB == other.id
        or other.parentA == agent.id
        or other.parentB == agent.id
        or (agent.children and agent.children[other.id])
        or (other.children and other.children[agent.id])
end

local function protectedBond(agent, other)
    if isFamily(agent, other) then
        return true
    end
    return agent.communityId and other.communityId == agent.communityId
end

local function socialTrust(agent, other)
    local trust = agent.memory:trust(other.id)
    if protectedBond(agent, other) then
        trust = trust + 55
    end
    return trust
end

local function chooseTargetForHelp(agent, nearby)
    local best
    local bestNeed = 0
    for _, other in ipairs(nearby) do
        if other.alive and other.id ~= agent.id then
            local trust = socialTrust(agent, other)
            local need = math.max(other.hunger, other.thirst) + trust * 0.25
            if need > bestNeed and trust > -35 then
                best = other
                bestNeed = need
            end
        end
    end
    return best
end

local function chooseAttackTarget(agent, nearby)
    local best
    local bestScore = -math.huge
    for _, other in ipairs(nearby) do
        if other.alive and other.id ~= agent.id and not protectedBond(agent, other) then
            local trust = socialTrust(agent, other)
            local resourceTemptation = other.inventory.food * 0.9 + other.inventory.wood * 0.15 + other.inventory.stone * 0.1
            local score = -trust + resourceTemptation - other.energy * 0.15
            if score > bestScore then
                best = other
                bestScore = score
            end
        end
    end
    return best, bestScore
end

local function nearestAgentOfCommunity(agent, sim, communityId)
    local best
    local bestD = math.huge
    for _, other in ipairs(sim.agents) do
        if other.alive and other.communityId == communityId and other.id ~= agent.id then
            local dx = other.x - agent.x
            local dy = other.y - agent.y
            local d = dx * dx + dy * dy
            if d < bestD then
                best = other
                bestD = d
            end
        end
    end
    return best
end

local function nearestEnemyBuilding(agent, sim, communityId)
    local best
    local bestD = math.huge
    for _, building in ipairs(sim.world.buildings) do
        if building.active ~= false and building.communityId and building.communityId ~= agent.communityId then
            if not communityId or building.communityId == communityId then
                local dx = building.x - agent.x
                local dy = building.y - agent.y
                local d = dx * dx + dy * dy
                local value = building.isCastle and -42 or (building.type == "warehouse" and -26 or (building.type == "farm" and -8 or 0))
                local border = agent.communityId and sim.borderConflict and sim:borderConflict(agent.communityId, building.communityId) or 0
                if border > 0 then
                    value = value - math.min(30, border * 0.55)
                end
                local relation = agent.communityId and sim.relation and sim:relation(agent.communityId, building.communityId) or 0
                if relation < -20 then
                    value = value + relation * 0.18
                end
                if d + value < bestD then
                    best = building
                    bestD = d + value
                end
            end
        end
    end
    return best
end

local function communityOpportunity(agent, sim, nearby)
    local best
    local bestScore = -math.huge
    for _, other in ipairs(nearby) do
        if other.alive and other.id ~= agent.id and not isFamily(agent, other) then
            local trust = socialTrust(agent, other)
            local community = other.communityId and sim.communities[other.communityId]
            if community and other.communityId ~= agent.communityId and trust > -15 then
                local score = trust + community.houses * 8 + community.farms * 5 - community.members * 1.4
                if score > bestScore then
                    best = other
                    bestScore = score
                end
            end
        end
    end
    return best, bestScore
end

local function foreignSettlementPressure(agent, sim, x, y)
    if not agent.communityId then
        return 0
    end
    return sim.world:nearForeignHouse(x, y, agent.communityId) and 4.5 or 0
end

function Behavior.choose(agent, sim)
    local world = sim.world
    local nearby = sim:nearAgents(agent.x, agent.y, 6, agent.id)
    local rx, ry = resourceOrigin(sim, agent)
    local localResources = cachedResourcePressure(sim, rx, ry, 5)
    local overcrowding = math.max(0, #nearby - 7)
    local scarcity = clamp((80 - localResources.food) / 18, 0, 8) + clamp((2 - localResources.water) * 2, 0, 6)
    local prosperity = agent.prosperity or agent.personalProsperity or 0
    local sameCommunity = 0
    local familyNear = 0
    local trustedNear = 0

    for _, other in ipairs(nearby) do
        if protectedBond(agent, other) then
            sameCommunity = sameCommunity + 1
        end
        if isFamily(agent, other) then
            familyNear = familyNear + 1
        end
        if socialTrust(agent, other) > 20 then
            trustedNear = trustedNear + 1
        end
    end

    local communitySupport = sameCommunity * 1.8 + familyNear * 2.6 + trustedNear * 0.8
    local joinTarget, joinScore = communityOpportunity(agent, sim, nearby)
    local joinHouse = (not agent.communityId) and sim:nearestHouse(agent.x, agent.y, nil, false) or nil
    local joinHouseD2 = math.huge
    if joinHouse then
        local dx = joinHouse.x - agent.x
        local dy = joinHouse.y - agent.y
        joinHouseD2 = dx * dx + dy * dy
        if joinHouseD2 > 576 then
            joinHouse = nil
            joinHouseD2 = math.huge
        end
    end
    local needState = agent.needState and agent:needState(sim.tick) or {
        food = agent.hunger / 100,
        water = agent.thirst / 100,
        rest = (100 - agent.energy) / 100,
        social = agent.socialNeed / 100,
        reproduce = agent.fertility / 100,
        purpose = 0,
        tier1 = math.max(agent.hunger, agent.thirst) / 100,
        tier2 = math.max(100 - agent.energy, agent.socialNeed) / 100,
        tier3 = 0
    }

    local scores = {}
    local targets = {}

    scores.searchWater = agent.thirst * 1.55 + (localResources.water == 0 and 25 or 0)
    targets.searchWater = scores.searchWater > 45 and nearestResource(sim, agent, "water") or nil

    local community = agent.communityId and sim.communities[agent.communityId]
    local usesCivicAI = community and community.hasWarehouse
    local warehouse = community and sim:nearestBuilding(agent.x, agent.y, "warehouse", agent.communityId) or nil
    local members = math.max(1, community and (community.members or 1) or 1)
    local localFoodValue = localResources.food + localResources.animals * 1.7
    local foodPerCapita = localFoodValue / math.max(1, math.min(members, 18))
    local richForaging = foodPerCapita > 8 or localFoodValue > 92
    local poorForaging = foodPerCapita < 4 or localFoodValue < 42
    local homeless = not agent.homeId

    scores.searchFood = agent.hunger * 1.25 + scarcity * 4 + (richForaging and 18 or 0)
    targets.searchFood = scores.searchFood > 42 and nearestResource(sim, agent, "food") or nil

    scores.rest = agent.homeId and ((100 - agent.energy) * 1.05 + agent.stress * 0.42 + world:comfortAt(agent.x, agent.y) * 0.22) or -1

    local project = nil
    local expedition = agent.expedition
    if expedition and expedition.expires and expedition.expires < sim.tick then
        agent.expedition = nil
        expedition = nil
    end
    local isExplorer = expedition and expedition.parentCommunityId and sim.communities[expedition.parentCommunityId]
    local exploreTargetX = expedition and expedition.targetX or nil
    local exploreTargetY = expedition and expedition.targetY or nil
    local foundingColony = expedition and expedition.parentCommunityId and exploreTargetX and exploreTargetY
        and math.abs(agent.x - exploreTargetX) + math.abs(agent.y - exploreTargetY) <= 10
    if isExplorer and exploreTargetX and exploreTargetY then
        rx, ry = exploreTargetX, exploreTargetY
    end
    local hasSettlementCore = community and community.hasWarehouse and not foundingColony
    local needsSettlementCore = not hasSettlementCore
    local shouldJoinExisting = not community and not foundingColony and ((joinTarget and joinScore > -24) or (joinHouse and joinHouseD2 <= 144))
    local wantsSettlement = needsSettlementCore
        or community.houses < math.ceil((community.members or 1) / 2)
        or community.farms + (community.paddocks or 0) < math.ceil((community.members or 1) / 8)
        or (community.mines or 0) < ((community.members or 0) >= 10 and math.ceil((community.members or 0) / 20) or 0)
    local wantsGear = false
    local gatherResource = agent.inventory.wood < 52 and "wood" or "stone"
    local animalReserve = agent:availableResource("animals")
    local needsHerd = community and ((community.paddocks or 0) < math.ceil((community.members or 1) / 10) or ((community.store.animals or 0) < (community.members or 1) * 1.5))
    local warehouseCost = Building.cost("warehouse")
    local warehouseMissingWood = math.max(0, (warehouseCost.wood or 0) - agent:availableResource("wood"))
    local warehouseMissingStone = math.max(0, (warehouseCost.stone or 0) - agent:availableResource("stone"))
    if needsSettlementCore then
        gatherResource = warehouseMissingStone > 0 and "stone" or "wood"
    elseif community and (community.store.gold or 0) < math.max(2, members * 0.08) and cachedResourceAt(sim, rx, ry, "gold", 42) then
        gatherResource = "gold"
    elseif wantsGear and (agent:availableResource("iron") < 16 or (agent.inventory.iron or 0) < 8) then
        gatherResource = "iron"
    elseif community and needsHerd and animalReserve < 6 then
        gatherResource = "animals"
    end
    scores.gather = 24 + math.max(0, 52 - agent.inventory.wood) * 0.48 + math.max(0, 34 - agent.inventory.stone) * 0.55 + math.max(0, 14 - (agent.inventory.iron or 0)) * (wantsGear and 1.4 or 0.25) + math.max(0, 4 - (agent.inventory.gold or 0)) * (gatherResource == "gold" and 4.2 or 0.18) + math.max(0, 6 - animalReserve) * (needsHerd and 2.4 or 0.35) + (wantsSettlement and 14 or 0) + (needsSettlementCore and (warehouseMissingWood * 0.9 + warehouseMissingStone * 1.35 + 42) or 0)
    targets.gather = scores.gather > 30 and cachedResourceAt(sim, rx, ry, gatherResource, 26) or nil
    if agent.hunger > 78 or agent.thirst > 78 or agent.energy < 22 then
        scores.gather = scores.gather * 0.55
    end

    local sx, sy = settlementAnchor(agent, sim)
    if isExplorer and exploreTargetX and exploreTargetY then
        sx, sy = exploreTargetX, exploreTargetY
    end
    local foreignPressure = foreignSettlementPressure(agent, sim, sx, sy)
    local shrine = agent.communityId and sim:nearestBuilding(agent.x, agent.y, "shrine", agent.communityId) or nil
    local housingNeed = community and math.max(0, community.members - community.houses * 2) or (agent.homeId and 0 or 2)
    local minimumFarms = community and ((community.members or 0) >= 6 and math.ceil((community.members or 0) / 12) or 0) or 0
    local minimumPaddocks = community and ((community.members or 0) >= 10 and math.ceil((community.members or 0) / 18) or 0) or 0
    local minimumMines = community and ((community.members or 0) >= 8 and math.ceil((community.members or 0) / 18) or 0) or 0
    local farmNeed = community and math.max(0, math.ceil((community.members or 0) / 12) - community.farms, community.members - math.floor(localFoodValue / 10) - community.farms * 10, minimumFarms - community.farms) or (poorForaging and 6 or 0)
    local paddockNeed = community and math.max(0, math.ceil((community.members or 0) / 18) - (community.paddocks or 0), community.members - (community.paddocks or 0) * 14, minimumPaddocks - (community.paddocks or 0)) or 5
    local infrastructureDemand = community and ((community.houses or 0) * 0.8 + (community.farms or 0) * 0.55 + (community.warehouses or 0) * 2 + members * 0.12) or 0
    local miningNeed = math.max(0, 30 + infrastructureDemand - agent:availableResource("stone"))
        + math.max(0, 10 - agent:availableResource("iron")) * (wantsGear and 2.2 or 0.9)
        + math.max(0, 2 - agent:availableResource("gold")) * 1.4
        + math.max(0, minimumMines - (community and (community.mines or 0) or 0)) * 18
    local productionDebt = math.max(0, farmNeed) * 0.95
        + math.max(0, paddockNeed) * 0.8
        + math.max(0, minimumMines - (community and (community.mines or 0) or 0)) * 1.4

    local mineLimit = community and (math.ceil(members / 9) + (wantsGear and 3 or 1)) or 0
    local canBuildHouse = hasSettlementCore and Building.canAfford(agent, "house", nearby)
    local canBuildFarm = hasSettlementCore and (farmNeed > 0 or scarcity > 4 or poorForaging) and Building.canAfford(agent, "farm", nearby)
    local canBuildPaddock = hasSettlementCore and (paddockNeed > 0 or scarcity > 3) and Building.canAfford(agent, "paddock", nearby)
    local canBuildMine = hasSettlementCore and ((community.mines or 0) < mineLimit) and (miningNeed > 0 or wantsGear or (community.mines or 0) < minimumMines) and Building.canAfford(agent, "mine", nearby)
    local canBuildWarehouse = (((community and not community.hasWarehouse) or not community) or foundingColony)
        and not shouldJoinExisting
        and Building.canAfford(agent, "warehouse", nearby)
    local canBuildShrine = community and not community.hasShrine and Building.canAfford(agent, "shrine", nearby)

    local comfortDeficit = homeless and 42 or math.max(0, 18 - world:comfortAt(agent.x, agent.y)) * 0.4
    local houseInfrastructurePenalty = community and (community.houses or 0) >= math.ceil(members / 2) and productionDebt * 6.5 or productionDebt * 2.2
    local houseScore = canBuildHouse and (agent.stress * 0.22 + #nearby * 1.4 + (agent.communityId and 31 or 24) + housingNeed * 4.4 + (homeless and 58 or -20) + comfortDeficit - foreignPressure * 3 - houseInfrastructurePenalty) or -1
    local farmScore = canBuildFarm and (agent.hunger * 0.18 + scarcity * 6.2 + (agent.communityId and 34 or 22) + farmNeed * 5.4 + (poorForaging and 42 or 0) - (richForaging and 18 or 0)) or -1
    local paddockScore = canBuildPaddock and (38 + scarcity * 4.4 + paddockNeed * 4.8 + math.max(0, 8 - animalReserve) * 1.8) or -1
    local mineScore = canBuildMine and (34 + miningNeed * 2.0 + math.max(0, minimumMines - (community.mines or 0)) * 28 + (wantsGear and 30 or 0)) or -1
    local warehouseScore = canBuildWarehouse and ((foundingColony and 230 or (community and 88 or 172)) + (community and community.members or (#nearby + 1)) * 2.2 + prosperity * 0.35 + warehouseMissingWood * 0.7 + warehouseMissingStone * 1.1) or -1
    local shrineScore = canBuildShrine and (32 + math.max(0, 70 - (community.avgSpirituality or 100)) * 1.1 + community.members * 0.9) or -1

    local houseSite = houseScore > 18 and cachedBuildSite(sim, world, sx, sy, "house", agent.communityId) or nil
    local farmSite = farmScore > 18 and cachedBuildSite(sim, world, sx, sy, "farm", agent.communityId) or nil
    local paddockSite = paddockScore > 18 and cachedBuildSite(sim, world, sx, sy, "paddock", agent.communityId) or nil
    local mineSite = mineScore > 18 and cachedBuildSite(sim, world, sx, sy, "mine", agent.communityId) or nil
    local warehouseSite = warehouseScore > 18 and cachedBuildSite(sim, world, sx, sy, "warehouse", foundingColony and nil or agent.communityId) or nil
    local shrineSite = shrineScore > 18 and cachedBuildSite(sim, world, sx, sy, "shrine", agent.communityId) or nil

    scores.buildHouse = houseSite and houseScore or -1
    scores.buildFarm = farmSite and farmScore or -1
    scores.buildPaddock = paddockSite and paddockScore or -1
    scores.buildMine = mineSite and mineScore or -1
    scores.buildWarehouse = warehouseSite and warehouseScore or -1
    scores.buildShrine = shrineSite and shrineScore or -1
    local upgradeTarget = community and sim.nearestUpgradeableBuilding and sim:nearestUpgradeableBuilding(agent, community) or nil
    local canUpgrade = upgradeTarget and hasSettlementCore and Building.canUpgrade(agent, upgradeTarget, nearby)
    local upgradePressure = community and ((community.avgProsperity or 0) * 0.32 + math.max(0, members - (community.houses or 0) * 2) * 2.6 + (community.avgArmament or 0) * 8) or 0
    scores.upgradeBuilding = canUpgrade and (30 + upgradePressure + ((upgradeTarget.type == "warehouse" or upgradeTarget.type == "house") and 22 or 0) + ((upgradeTarget.level or 1) == 1 and 10 or 0)) or -1
    scores.worship = shrine and (math.max(0, 72 - (agent.spirituality or 100)) * 1.7 + agent.stress * 0.22) or -1
    targets.buildHouse = houseSite
    targets.buildFarm = farmSite
    targets.buildPaddock = paddockSite
    targets.buildMine = mineSite
    targets.buildWarehouse = warehouseSite
    targets.buildShrine = shrineSite
    targets.upgradeBuilding = upgradeTarget
    targets.worship = shrine

    local inventoryLoad = (agent.inventory.food or 0) + (agent.inventory.wood or 0) + (agent.inventory.stone or 0) + (agent.inventory.iron or 0) + (agent.inventory.gold or 0) + (agent.inventory.animals or 0)
    local depotScore = -1
    local depotTarget = nil

    local function setWarehouseNeed(score, withdraw, eat)
        if warehouse and score > depotScore then
            depotScore = score
            depotTarget = { x = warehouse.x, y = warehouse.y, building = warehouse, withdraw = withdraw, eat = eat }
        end
    end

    if warehouse and inventoryLoad > 0 then
        local materialLoad = (agent.inventory.wood or 0)
            + (agent.inventory.stone or 0)
            + (agent.inventory.iron or 0)
            + (agent.inventory.gold or 0)
            + (agent.inventory.animals or 0)
        setWarehouseNeed(72 + inventoryLoad * 3.2 + materialLoad * 4.8, nil, false)
    end
    if warehouse and agent.hunger > 52 and agent.inventory.food <= 0 and (community.store.food or 0) > math.max(2, members * 0.5) then
        setWarehouseNeed(70 + agent.hunger * 0.55, { food = 1 }, true)
    end
    if warehouse and agent.hunger > 76 and (agent.inventory.animals or 0) <= 0 and (community.store.animals or 0) > math.max(1, members * 0.25) then
        setWarehouseNeed(76 + agent.hunger * 0.5, { animals = 1 }, true)
    end

    local function missingFromInventory(cost)
        local missing = {}
        local total = 0
        for resource, amount in pairs(cost or {}) do
            local need = math.max(0, amount - (agent.inventory[resource] or 0))
            if need > 0 then
                missing[resource] = need
                total = total + need
            end
        end
        return missing, total
    end

    local function storeCovers(missing)
        if not community or not community.store then
            return false
        end
        for resource, amount in pairs(missing or {}) do
            if (community.store[resource] or 0) < amount then
                return false
            end
        end
        return true
    end

    if warehouse then
        local houseCost = Building.cost("house")
        local houseMissing, houseTotal = missingFromInventory(houseCost)
        if homeless and houseTotal > 0 and storeCovers(houseMissing) then
            setWarehouseNeed(118 + houseTotal * 2.2, houseCost, false)
        end

        local farmCost = Building.cost("farm")
        local farmMissing, farmTotal = missingFromInventory(farmCost)
        if (farmNeed > 0 or poorForaging) and farmTotal > 0 and storeCovers(farmMissing) then
            setWarehouseNeed(86 + farmTotal * 1.8, farmCost, false)
        end

        local paddockCost = Building.cost("paddock")
        local paddockMissing, paddockTotal = missingFromInventory(paddockCost)
        if (paddockNeed > 0 or needsHerd) and paddockTotal > 0 and storeCovers(paddockMissing) then
            setWarehouseNeed(92 + paddockTotal * 2.1, paddockCost, false)
        end

        if upgradeTarget then
            local upgradeCost = Building.upgradeCost(upgradeTarget)
            local upgradeMissing, upgradeTotal = missingFromInventory(upgradeCost)
            if upgradeTotal > 0 and storeCovers(upgradeMissing) then
                setWarehouseNeed(78 + upgradeTotal * 2.0, upgradeCost, false)
            end
        end

        if wantsGear then
            local gearMissing = {}
            local gearCost = {}
            if not agent.sword then
                gearCost = { iron = 6, wood = 4 }
                gearMissing.iron = math.max(0, gearCost.iron - (agent.inventory.iron or 0))
                gearMissing.wood = math.max(0, gearCost.wood - (agent.inventory.wood or 0))
            elseif not agent.armor then
                gearCost = { iron = 10 }
                gearMissing.iron = math.max(0, gearCost.iron - (agent.inventory.iron or 0))
            end
            local total = 0
            for _, amount in pairs(gearMissing) do
                total = total + amount
            end
            if total > 0 and storeCovers(gearMissing) then
                setWarehouseNeed(82 + total * 2, gearCost, false)
            end
        end
    end

    scores.useWarehouse = depotTarget and depotScore or -1
    targets.useWarehouse = depotTarget

    local helpTarget = chooseTargetForHelp(agent, nearby)
    scores.help = helpTarget and (agent.inventory.food > 8 and (helpTarget.hunger - 55) or -3) or -1
    targets.help = helpTarget

    local socialTarget, bond = agent.memory:bestBond(nearby)
    if not socialTarget and #nearby > 0 then
        socialTarget = nearby[math.random(1, #nearby)]
        bond = socialTrust(agent, socialTarget)
    end
    local ownSymptoms = agent.diseaseSymptomLevel and agent:diseaseSymptomLevel() or 0
    local targetSymptoms = socialTarget and socialTarget.diseaseSymptomLevel and socialTarget:diseaseSymptomLevel() or 0
    scores.socialize = socialTarget and ((agent.socialNeed * 0.72 + math.max(0, socialTrust(agent, socialTarget)) * 0.28 + communitySupport * 1.3 - agent.stress * 0.1) * (1 - ownSymptoms * 0.78) - targetSymptoms * 32) or -1
    targets.socialize = socialTarget

    scores.formCommunity = (not agent.communityId and (joinTarget or joinHouse)) and (78 + math.max(0, joinScore) * 0.45 + trustedNear * 9 + #nearby * 2) or -1
    targets.formCommunity = joinTarget

    local mate = nil
    local mateTrust = -math.huge
    for _, other in ipairs(nearby) do
        local trust = socialTrust(agent, other)
        if other.alive and other.id ~= agent.id and not isFamily(agent, other) and trust > mateTrust then
            mate = other
            mateTrust = trust
        end
    end
    local home = sim:getBuilding(agent.homeId)
    local partnerHome = mate and sim:getBuilding(mate.homeId)
    local hasFamilyHome = home or partnerHome
    local selfStable = agent.hunger < 42 and agent.thirst < 42 and agent.energy > 45 and agent.stress < 62
    local partnerStable = mate and mate.hunger < 45 and mate.thirst < 45 and mate.energy > 38 and mate.stress < 66
    local fertile = agent.age > 18 and agent.homeId and agent.fertility > 38 and agent.hunger < 58 and agent.thirst < 58 and agent.stress < 72 and agent.energy > 32
    local partnerReady = mate and mate.age > 18 and mate.homeId and mate.fertility > 34 and mate.hunger < 60 and mate.thirst < 60 and mate.stress < 76
    local settlementResources = cachedResourcePressure(sim, rx, ry, 9)
    local storedFood = community and ((community.store.food or 0) + (community.store.animals or 0) * 1.8) or 0
    local reproductionFood = settlementResources.food + settlementResources.animals * 1.6 + storedFood
    local productionReady = not community or members < 10 or (community.farms or 0) + (community.paddocks or 0) > 0
    local resourcesReady = reproductionFood > (46 + productionDebt * 2.2) and settlementResources.water > 0 and productionReady
    local fertilityReadiness = math.min(agent.fertility or 0, mate and mate.fertility or 0)
    local stabilityBonus = (selfStable and 30 or 0) + (partnerStable and 22 or 0)
    local foodReserveBonus = clamp((reproductionFood - 42) / 4, 0, 22)
    scores.reproduce = fertile and partnerReady and hasFamilyHome and resourcesReady and (fertilityReadiness * 0.74 + mateTrust * 0.36 + localResources.food * 0.035 + localResources.animals * 0.08 + communitySupport * 0.72 + prosperity * 0.24 + stabilityBonus + foodReserveBonus - productionDebt * 8.5) or -1
    targets.reproduce = mate

    local housingShortage = community and community.members > community.houses * 2 + community.farms * 3 + (community.paddocks or 0) * 2
    local migrationReady = (agent.migrationCooldown or 0) <= 0
    local cityCrowding = community and community.hasWarehouse and community.members >= 18 and overcrowding > 12
    local migrationStress = agent.communityId and migrationReady and ((agent.stress > 72 or agent.aggression > 62) or (overcrowding > 9 and scarcity > 5 and housingShortage) or cityCrowding)
    scores.migrateCommunity = migrationStress and (joinTarget or scarcity > 6 or overcrowding > 9 or cityCrowding) and (46 + agent.stress * 0.28 + agent.aggression * 0.35 + math.max(0, joinScore) * 0.18 + (cityCrowding and (overcrowding * 4.2 + prosperity * 0.35) or 0)) or -1
    targets.migrateCommunity = joinTarget

    local attackTarget, attackScore = chooseAttackTarget(agent, nearby)
    local conflictTargetId = nil
    local conflictScore = 0
    if community and sim.chooseConflictTarget then
        local targetId, score = sim:chooseConflictTarget(community)
        if score > conflictScore then
            conflictTargetId = targetId or conflictTargetId
            conflictScore = score
        end
    end
    local projectWar = false
    local borderWar = conflictTargetId and conflictScore > 26 and prosperity > 30
    local armamentPressure = conflictTargetId and conflictScore > 14 and prosperity > 30
    if (projectWar or borderWar) and conflictTargetId and prosperity > 30 then
        attackTarget = nearestAgentOfCommunity(agent, sim, conflictTargetId) or attackTarget
        attackScore = (attackScore or 0) + 80
    end
    wantsGear = armamentPressure and (not agent.sword or not agent.armor)
    local enemyBuilding = (armamentPressure or borderWar) and nearestEnemyBuilding(agent, sim, conflictTargetId) or nil
    scores.craftGear = ((not agent.sword and agent:canCraftSword()) or (not agent.armor and agent:canCraftArmor())) and (42 + ((armamentPressure or borderWar) and 46 or 0) + math.min(28, conflictScore * 0.35)) or -1
    targets.craftGear = agent
    local desperate = agent.aggression > 98 and (agent.hunger > 94 or agent.thirst > 95 or scarcity > 12)
    local canStillMove = scores.migrateCommunity > 0 or scores.formCommunity > 0
    local warDriven = borderWar and prosperity > 30 and attackTarget
    scores.attack = ((desperate and attackTarget and not canStillMove and not hasBetterSurvivalOption(sim, agent)) or warDriven) and (agent.aggression + attackScore * 0.25 + (warDriven and 70 or 0)) or -1
    targets.attack = attackTarget
    scores.attackBuilding = (borderWar and prosperity > 30 and enemyBuilding) and (70 + agent.aggression * 0.25 + (agent.sword and 24 or -10) + math.min(42, conflictScore * 0.65)) or -1
    targets.attackBuilding = enemyBuilding
    scores.explore = isExplorer and exploreTargetX and exploreTargetY and not foundingColony and (70 + prosperity * 0.25) or -1
    targets.explore = isExplorer and exploreTargetX and exploreTargetY and { x = exploreTargetX, y = exploreTargetY } or nil
    if isExplorer and exploreTargetX and exploreTargetY and math.abs(agent.x - exploreTargetX) + math.abs(agent.y - exploreTargetY) < 8 then
        scores.explore = -1
        if foundingColony then
            scores.buildWarehouse = scores.buildWarehouse > 0 and scores.buildWarehouse + 160 or scores.buildWarehouse
            scores.gather = scores.gather + 50
        else
            scores.buildHouse = scores.buildHouse > 0 and scores.buildHouse + 58 or scores.buildHouse
            scores.buildFarm = scores.buildFarm > 0 and scores.buildFarm + 36 or scores.buildFarm
            scores.buildPaddock = scores.buildPaddock > 0 and scores.buildPaddock + 34 or scores.buildPaddock
            scores.reproduce = scores.reproduce > 0 and scores.reproduce + 40 or scores.reproduce
        end
    end

    if prosperity <= 30 then
        scores.searchFood = scores.searchFood + math.max(0, agent.hunger - 35) * 1.2 + 28
        scores.searchWater = scores.searchWater + math.max(0, agent.thirst - 35) * 1.2 + 28
        scores.rest = scores.rest + math.max(0, 55 - agent.energy) * 0.9 + math.max(0, agent.stress - 35) * 0.8
        scores.help = scores.help + 10
        scores.gather = scores.gather * 0.78
        scores.buildHouse = scores.buildHouse > 0 and scores.buildHouse * (productionDebt > 2 and 0.48 or 0.72) or scores.buildHouse
        scores.buildFarm = scores.buildFarm > 0 and scores.buildFarm + 30 + farmNeed * 2 or scores.buildFarm
        scores.buildPaddock = scores.buildPaddock > 0 and scores.buildPaddock + 22 + paddockNeed * 1.5 or scores.buildPaddock
        scores.buildMine = scores.buildMine > 0 and scores.buildMine + 20 or scores.buildMine
        scores.buildWarehouse = scores.buildWarehouse > 0 and (needsSettlementCore and scores.buildWarehouse + 82 or scores.buildWarehouse * 0.45) or scores.buildWarehouse
        scores.buildShrine = scores.buildShrine > 0 and scores.buildShrine * 0.7 or scores.buildShrine
        scores.upgradeBuilding = scores.upgradeBuilding > 0 and scores.upgradeBuilding * 0.35 or scores.upgradeBuilding
        scores.worship = scores.worship > 0 and scores.worship + 38 or scores.worship
        scores.craftGear = scores.craftGear > 0 and scores.craftGear * 0.35 or scores.craftGear
        scores.attackBuilding = -1
        scores.reproduce = -1
    elseif prosperity <= 60 then
        scores.gather = scores.gather + 22 + math.max(0, 10 - agent.inventory.food) * 2.2
        scores.searchFood = scores.searchFood + math.max(0, 8 - agent.inventory.food) * 2.4
        scores.buildHouse = scores.buildHouse > 0 and scores.buildHouse + (agent.homeId and -10 or 4) - productionDebt * 2 or scores.buildHouse
        scores.buildFarm = scores.buildFarm > 0 and scores.buildFarm + scarcity * 2.4 + farmNeed * 1.8 or scores.buildFarm
        scores.buildPaddock = scores.buildPaddock > 0 and scores.buildPaddock + scarcity * 2.2 + paddockNeed * 1.5 or scores.buildPaddock
        scores.buildMine = scores.buildMine > 0 and scores.buildMine + 16 or scores.buildMine
        scores.buildWarehouse = scores.buildWarehouse > 0 and scores.buildWarehouse + 8 or scores.buildWarehouse
        scores.buildShrine = scores.buildShrine > 0 and scores.buildShrine + math.max(0, 55 - (agent.spirituality or 100)) * 0.9 or scores.buildShrine
        scores.upgradeBuilding = scores.upgradeBuilding > 0 and scores.upgradeBuilding + 8 or scores.upgradeBuilding
        scores.worship = scores.worship > 0 and scores.worship + 12 or scores.worship
        scores.craftGear = scores.craftGear > 0 and scores.craftGear + (wantsGear and 32 or 0) or scores.craftGear
    else
        scores.gather = scores.gather + 12 + math.max(0, 22 - agent.inventory.food) * 1.2
        scores.buildHouse = scores.buildHouse > 0 and scores.buildHouse + housingNeed * 1.4 + 8 - productionDebt * 1.5 or scores.buildHouse
        scores.buildFarm = scores.buildFarm > 0 and scores.buildFarm + 18 + farmNeed * 1.4 + (community and community.prosperityBonus or 0) * 0.25 or scores.buildFarm
        scores.buildPaddock = scores.buildPaddock > 0 and scores.buildPaddock + 18 + paddockNeed * 1.2 + (community and community.prosperityBonus or 0) * 0.22 or scores.buildPaddock
        scores.buildMine = scores.buildMine > 0 and scores.buildMine + 14 or scores.buildMine
        scores.buildWarehouse = scores.buildWarehouse > 0 and scores.buildWarehouse + 16 or scores.buildWarehouse
        scores.buildShrine = scores.buildShrine > 0 and scores.buildShrine + 10 or scores.buildShrine
        scores.upgradeBuilding = scores.upgradeBuilding > 0 and scores.upgradeBuilding + 18 or scores.upgradeBuilding
        scores.craftGear = scores.craftGear > 0 and scores.craftGear + (wantsGear and 40 or 6) or scores.craftGear
        scores.reproduce = scores.reproduce > 0 and scores.reproduce + 18 or scores.reproduce
    end

    if agent.homeId and agent.energy < 44 then
        local fatigue = clamp((44 - agent.energy) / 44, 0, 1)
        scores.rest = scores.rest > 0 and scores.rest + 62 + fatigue * 138 + agent.stress * 0.75 or scores.rest
        if agent.energy < 24 then
            scores.gather = scores.gather * 0.45
            scores.socialize = scores.socialize > 0 and scores.socialize * 0.55 or scores.socialize
            scores.buildHouse = scores.buildHouse > 0 and scores.buildHouse * 0.55 or scores.buildHouse
            scores.buildFarm = scores.buildFarm > 0 and scores.buildFarm * 0.55 or scores.buildFarm
            scores.buildPaddock = scores.buildPaddock > 0 and scores.buildPaddock * 0.55 or scores.buildPaddock
            scores.buildMine = scores.buildMine > 0 and scores.buildMine * 0.55 or scores.buildMine
            scores.buildWarehouse = scores.buildWarehouse > 0 and scores.buildWarehouse * 0.55 or scores.buildWarehouse
            scores.buildShrine = scores.buildShrine > 0 and scores.buildShrine * 0.55 or scores.buildShrine
            scores.upgradeBuilding = scores.upgradeBuilding > 0 and scores.upgradeBuilding * 0.55 or scores.upgradeBuilding
            scores.reproduce = scores.reproduce > 0 and scores.reproduce * 0.35 or scores.reproduce
            scores.attack = -1
            scores.attackBuilding = -1
        end
    end

    local projectDrive = 0
    if prosperity > 30 and usesCivicAI then
        local personalDrive = 0.22 + (math.sin((agent.aiSeed or agent.id or 1) * 0.017) * 0.5 + 0.5) * 0.28
        personalDrive = personalDrive + needState.purpose * 0.24 + math.max(0, 55 - (agent.purpose or 45)) * 0.004
        local welfareDrive = clamp((prosperity - 28) / 55, 0, 1)
        local pressurePenalty = 1
        if agent.hunger > 65 or agent.thirst > 65 or agent.energy < 30 or agent.stress > 76 then
            pressurePenalty = 0.42
        elseif agent.hunger > 52 or agent.thirst > 52 or agent.energy < 42 or agent.stress > 62 then
            pressurePenalty = 0.68
        end
        projectDrive = clamp(personalDrive * welfareDrive * pressurePenalty, 0.12, 0.72)
    end

    local function projectAdd(action, amount)
        scores[action] = scores[action] > 0 and scores[action] + amount * projectDrive or scores[action]
    end

    local function projectScale(action, factor)
        if scores[action] > 0 then
            scores[action] = scores[action] * (1 - (1 - factor) * projectDrive)
        end
    end

    if projectDrive > 0 then
        local nationTask = usesCivicAI and sim.assignNationTask and sim:assignNationTask(agent, {
            localResources = localResources,
            scores = scores,
            scarcity = scarcity,
            overcrowding = overcrowding
        }) or nil
        agent.projectTask = nationTask

        if nationTask == "deposit" then
            projectAdd("useWarehouse", 64)
        elseif nationTask == "stockpileFood" then
            scores.searchFood = scores.searchFood + (28 + math.max(0, 12 - agent.inventory.food) * 1.3) * projectDrive
            scores.gather = scores.gather + 10 * projectDrive
            projectAdd("buildFarm", 12 + scarcity)
            projectAdd("buildPaddock", 8)
        elseif nationTask == "stockpileWood" then
            scores.gather = scores.gather + 28 * projectDrive
            if gatherResource ~= "iron" then
                gatherResource = "wood"
                targets.gather = cachedResourceAt(sim, rx, ry, gatherResource, 26)
            end
        elseif nationTask == "stockpileStone" then
            scores.gather = scores.gather + 28 * projectDrive
            if gatherResource ~= "iron" then
                gatherResource = "stone"
                targets.gather = cachedResourceAt(sim, rx, ry, gatherResource, 26)
            end
        elseif nationTask == "buildHouse" then
            projectAdd("buildHouse", 54)
            projectAdd("useWarehouse", 18)
            scores.gather = scores.gather + 12 * projectDrive
        elseif nationTask == "buildFarm" then
            projectAdd("buildFarm", 72)
            projectAdd("useWarehouse", 14)
            scores.gather = scores.gather + 10 * projectDrive
        elseif nationTask == "buildPaddock" then
            projectAdd("buildPaddock", 66)
            projectAdd("useWarehouse", 14)
            scores.gather = scores.gather + 10 * projectDrive
        elseif nationTask == "buildMine" then
            projectAdd("buildMine", 62)
            projectAdd("useWarehouse", 12)
            scores.gather = scores.gather + 16 * projectDrive
        elseif nationTask == "buildShrine" then
            projectAdd("buildShrine", 70)
            projectAdd("useWarehouse", 12)
            scores.gather = scores.gather + 12 * projectDrive
        elseif nationTask == "craftGear" then
            projectAdd("craftGear", 50)
            projectAdd("buildMine", 18)
            scores.gather = scores.gather + 18 * projectDrive
        elseif nationTask == "raid" then
            projectAdd("craftGear", 28)
            projectAdd("attack", 24)
            projectScale("reproduce", 0.82)
        elseif nationTask == "attackBuilding" then
            projectAdd("craftGear", 22)
            projectAdd("attackBuilding", 32)
            projectScale("reproduce", 0.78)
        elseif nationTask == "explore" then
            scores.explore = scores.explore > 0 and scores.explore + 34 * projectDrive or scores.explore
            scores.gather = scores.gather + 10 * projectDrive
        elseif nationTask == "reproduce" then
            projectAdd("reproduce", 34)
            projectAdd("buildHouse", 12)
        end
    end

    if homeless then
        local houseCost = Building.cost("house")
        local missingWood = math.max(0, (houseCost.wood or 0) - agent:availableResource("wood"))
        local missingStone = math.max(0, (houseCost.stone or 0) - agent:availableResource("stone"))
        local shelterUrgency = (housingNeed > 0 and members < 12) or agent.stress > 70
        scores.rest = -1
        scores.reproduce = -1
        scores.buildHouse = scores.buildHouse > 0 and scores.buildHouse + (shelterUrgency and 108 or 48) - productionDebt * 4.5 or scores.buildHouse
        scores.gather = scores.gather + 34 + missingWood * 0.9 + missingStone * 1.2
    end

    if needsSettlementCore then
        scores.buildWarehouse = scores.buildWarehouse > 0 and scores.buildWarehouse + 160 or scores.buildWarehouse
        scores.gather = scores.gather + 58 + warehouseMissingWood * 1.2 + warehouseMissingStone * 1.6
        scores.buildHouse = -1
        scores.buildFarm = -1
        scores.buildPaddock = -1
        scores.buildMine = -1
        scores.buildShrine = -1
        scores.upgradeBuilding = -1
        scores.reproduce = -1
        scores.craftGear = -1
    end

    if richForaging then
        scores.searchFood = scores.searchFood + 14
        scores.buildFarm = scores.buildFarm > 0 and scores.buildFarm * (farmNeed > 0 and 0.82 or 0.58) or scores.buildFarm
    elseif poorForaging then
        scores.buildFarm = scores.buildFarm > 0 and scores.buildFarm + 44 or scores.buildFarm
    end

    local function scalePositive(action, factor)
        if scores[action] and scores[action] > 0 then
            scores[action] = scores[action] * factor
        end
    end

    local function addPositive(action, amount)
        if scores[action] and scores[action] > 0 then
            scores[action] = scores[action] + amount
        end
    end

    scores.searchFood = scores.searchFood + needState.food * 62 + math.max(0, agent.hunger - 54) * 0.72
    scores.searchWater = scores.searchWater + needState.water * 72 + math.max(0, agent.thirst - 52) * 0.86
    addPositive("rest", needState.rest * 48)
    addPositive("socialize", needState.social * 34 + math.max(0, 44 - (agent.satisfaction or 50)) * 0.18)
    addPositive("reproduce", needState.reproduce * 38)

    local survivalDominance = clamp((needState.tier1 - 0.56) / 0.36, 0, 1)
    if survivalDominance > 0 then
        local projectFactor = 1 - survivalDominance * 0.58
        local growthFactor = 1 - survivalDominance * 0.45
        scalePositive("gather", 1 - survivalDominance * 0.22)
        scalePositive("buildHouse", homeless and (1 - survivalDominance * 0.15) or growthFactor)
        scalePositive("buildFarm", growthFactor)
        scalePositive("buildPaddock", growthFactor)
        scalePositive("buildMine", projectFactor)
        scalePositive("buildWarehouse", needsSettlementCore and (1 - survivalDominance * 0.10) or projectFactor)
        scalePositive("buildShrine", projectFactor)
        scalePositive("upgradeBuilding", projectFactor)
        scalePositive("craftGear", projectFactor)
        scalePositive("socialize", 1 - survivalDominance * 0.28)
        scalePositive("reproduce", 1 - survivalDominance * 0.68)
        scalePositive("attack", 1 - survivalDominance * 0.35)
        scalePositive("attackBuilding", 1 - survivalDominance * 0.40)
        scalePositive("explore", projectFactor)
    end

    local secondOrderDrive = clamp((needState.tier2 - 0.48) / 0.42, 0, 1) * (1 - survivalDominance * 0.72)
    if secondOrderDrive > 0 then
        addPositive("rest", secondOrderDrive * 20)
        addPositive("socialize", secondOrderDrive * 14)
        addPositive("reproduce", secondOrderDrive * 13)
        scalePositive("attack", 1 - secondOrderDrive * 0.22)
        scalePositive("attackBuilding", 1 - secondOrderDrive * 0.20)
    end

    local civicRewardDrive = clamp(needState.purpose * (1 - survivalDominance) * (0.65 + math.max(0, prosperity - 45) / 100), 0, 1)
    if civicRewardDrive > 0.08 and agent.projectTask then
        if agent.projectTask == "deposit" then
            addPositive("useWarehouse", 18 * civicRewardDrive)
        elseif agent.projectTask == "stockpileFood" then
            scores.searchFood = scores.searchFood + 15 * civicRewardDrive
            addPositive("buildFarm", 10 * civicRewardDrive)
            addPositive("buildPaddock", 8 * civicRewardDrive)
        elseif agent.projectTask == "stockpileWood" or agent.projectTask == "stockpileStone" then
            scores.gather = scores.gather + 18 * civicRewardDrive
        elseif agent.projectTask == "buildHouse" then
            addPositive("buildHouse", 22 * civicRewardDrive)
        elseif agent.projectTask == "buildFarm" then
            addPositive("buildFarm", 20 * civicRewardDrive)
        elseif agent.projectTask == "buildPaddock" then
            addPositive("buildPaddock", 18 * civicRewardDrive)
        elseif agent.projectTask == "buildMine" then
            addPositive("buildMine", 18 * civicRewardDrive)
        elseif agent.projectTask == "buildShrine" then
            addPositive("buildShrine", 22 * civicRewardDrive)
        elseif agent.projectTask == "craftGear" then
            addPositive("craftGear", 18 * civicRewardDrive)
            addPositive("buildMine", 8 * civicRewardDrive)
        elseif agent.projectTask == "reproduce" then
            addPositive("reproduce", 18 * civicRewardDrive)
        elseif agent.projectTask == "explore" then
            addPositive("explore", 20 * civicRewardDrive)
        elseif agent.projectTask == "raid" or agent.projectTask == "attackBuilding" then
            addPositive("craftGear", 10 * civicRewardDrive)
            addPositive("attack", 10 * civicRewardDrive)
            addPositive("attackBuilding", 12 * civicRewardDrive)
        end
    end

    if agent.applyRoleBias then
        agent:applyRoleBias(scores)
    end

    local bestAction = "rest"
    local bestScore = scores.rest
    for action, score in pairs(scores) do
        if score > bestScore then
            bestAction = action
            bestScore = score
        end
    end

    bestAction = AgentAI.choose(agent, sim, scores, targets, {
        localResources = localResources,
        community = community,
        project = nil,
        scarcity = scarcity,
        overcrowding = overcrowding,
        trustedNear = trustedNear,
        sameCommunity = sameCommunity
    }, bestAction)

    local survivalLock = agent.hunger > 82 or agent.thirst > 82 or agent.energy < 18
    if not survivalLock and community and hasSettlementCore then
        local chosenScore = scores[bestAction] or -1
        local function canOverride(action, ratio)
            return scores[action] and scores[action] > 0 and targets[action] and scores[action] >= math.max(18, chosenScore * ratio)
        end

        if members >= 12 and (community.mines or 0) < math.max(1, minimumMines) and canOverride("buildMine", 0.58) then
            bestAction = "buildMine"
        elseif members >= 10 and (community.paddocks or 0) < math.max(1, minimumPaddocks) and paddockNeed > 0 and canOverride("buildPaddock", 0.56) then
            bestAction = "buildPaddock"
        elseif farmNeed > 0 and (community.farms or 0) < math.max(1, minimumFarms) and canOverride("buildFarm", 0.62) then
            bestAction = "buildFarm"
        elseif members >= 18 and not community.hasShrine and (community.avgSpirituality or 100) < 72 and canOverride("buildShrine", 0.62) then
            bestAction = "buildShrine"
        elseif members >= 24 and (community.avgProsperity or 0) > 56 and canOverride("upgradeBuilding", 0.68) then
            bestAction = "upgradeBuilding"
        elseif productionDebt > members * 0.35 and bestAction == "reproduce" then
            if canOverride("buildFarm", 0.45) then
                bestAction = "buildFarm"
            elseif canOverride("buildPaddock", 0.45) then
                bestAction = "buildPaddock"
            elseif canOverride("buildMine", 0.45) then
                bestAction = "buildMine"
            end
        end
    end

    return bestAction, targets[bestAction], {
        scarcity = scarcity,
        overcrowding = overcrowding,
        nearby = #nearby,
        communitySupport = communitySupport,
        foreignSettlementPressure = foreignPressure,
        diseasePressure = community and (community.diseasePressure or 0) or 0
    }
end

Behavior.Resources = Resources

return Behavior
