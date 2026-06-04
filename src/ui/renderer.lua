local Resources = require("src.systems.resources")
local Sprites = require("src.ui.sprites")
local World = require("src.world")

local Renderer = {}
Renderer.__index = Renderer

local PANEL_H = 164
local MIN_ZOOM = 0.18

function Renderer.new(simulation)
    return setmetatable({
        sim = simulation,
        camera = {
            x = 0,
            y = 0,
            zoom = 0.55,
            dragging = false,
            lastX = 0,
            lastY = 0
        }
    }, Renderer)
end

function Renderer:setSimulation(simulation)
    self.sim = simulation
    self.camera.dragging = false
    self:centerCamera()
end

function Renderer:centerCamera()
    local ww, wh = love.graphics.getDimensions()
    local mapW = self.sim.world.width * World.TILE_SIZE
    local mapH = self.sim.world.height * World.TILE_SIZE
    self.camera.zoom = math.min(0.9, math.max(MIN_ZOOM, math.min(ww / mapW, (wh - PANEL_H) / mapH)))
    self.camera.x = math.max(0, (mapW - ww / self.camera.zoom) * 0.5)
    self.camera.y = math.max(0, (mapH - (wh - PANEL_H) / self.camera.zoom) * 0.5)
end

function Renderer:clampCamera()
    local ww, wh = love.graphics.getDimensions()
    local mapW = self.sim.world.width * World.TILE_SIZE
    local mapH = self.sim.world.height * World.TILE_SIZE
    local viewW = ww / self.camera.zoom
    local viewH = (wh - PANEL_H) / self.camera.zoom
    self.camera.x = math.max(0, math.min(math.max(0, mapW - viewW), self.camera.x))
    self.camera.y = math.max(0, math.min(math.max(0, mapH - viewH), self.camera.y))
end

function Renderer:updateCamera(dt)
    local speed = 520 / self.camera.zoom
    if love.keyboard.isDown("left") or love.keyboard.isDown("a") then
        self.camera.x = self.camera.x - speed * dt
    end
    if love.keyboard.isDown("right") or love.keyboard.isDown("d") then
        self.camera.x = self.camera.x + speed * dt
    end
    if love.keyboard.isDown("up") or love.keyboard.isDown("w") then
        self.camera.y = self.camera.y - speed * dt
    end
    if love.keyboard.isDown("down") or love.keyboard.isDown("s") then
        self.camera.y = self.camera.y + speed * dt
    end
    self:clampCamera()
end

function Renderer:zoomAt(amount, sx, sy)
    local oldZoom = self.camera.zoom
    local newZoom = math.max(MIN_ZOOM, math.min(2.8, oldZoom * (amount > 0 and 1.18 or 1 / 1.18)))
    if newZoom == oldZoom then
        return
    end

    local wx = self.camera.x + sx / oldZoom
    local wy = self.camera.y + sy / oldZoom
    self.camera.zoom = newZoom
    self.camera.x = wx - sx / newZoom
    self.camera.y = wy - sy / newZoom
    self:clampCamera()
end

function Renderer:screenToTile(x, y)
    local worldX = self.camera.x + x / self.camera.zoom
    local worldY = self.camera.y + y / self.camera.zoom
    return math.floor(worldX / World.TILE_SIZE) + 1, math.floor(worldY / World.TILE_SIZE) + 1
end

function Renderer:selectCommunityAtScreen(x, y)
    local _, wh = love.graphics.getDimensions()
    if y > wh - PANEL_H then
        return false
    end
    local tx, ty = self:screenToTile(x, y)
    local claim = self.sim.claims[self.sim:claimKey(tx, ty)]
    self.sim.selectedCommunityId = claim and claim.communityId or nil
    return self.sim.selectedCommunityId ~= nil
end

function Renderer:selectAgentAtScreen(x, y)
    local _, wh = love.graphics.getDimensions()
    if y > wh - PANEL_H then
        return false
    end

    local tx, ty = self:screenToTile(x, y)
    local best
    local bestD = 2.25
    for _, agent in ipairs(self.sim:nearAgents(tx, ty, 2, nil)) do
        if agent.alive then
            local dx = agent.x - tx
            local dy = agent.y - ty
            local d = dx * dx + dy * dy
            if d < bestD then
                best = agent
                bestD = d
            end
        end
    end

    self.sim.selectedAgentId = best and best.id or nil
    return best ~= nil
end

function Renderer:mousepressed(x, y, button)
    if button == 1 then
        if self:selectAgentAtScreen(x, y) then
            return "agent"
        end
        if self:selectCommunityAtScreen(x, y) then
            return "settlement"
        end
    elseif button == 2 or button == 3 then
        if not self:selectAgentAtScreen(x, y) then
            self.camera.dragging = true
            self.camera.lastX = x
            self.camera.lastY = y
            return "drag"
        end
        return "agent"
    end
    return nil
end

function Renderer:mousereleased(_, _, button)
    if button == 2 or button == 3 then
        self.camera.dragging = false
    end
end

function Renderer:mousemoved(_, _, dx, dy)
    if self.camera.dragging then
        self.camera.x = self.camera.x - dx / self.camera.zoom
        self.camera.y = self.camera.y - dy / self.camera.zoom
        self:clampCamera()
    end
end

local function drawCommunityBand(community, px, py, w)
    if community then
        love.graphics.setColor(community.color)
        love.graphics.rectangle("fill", px + 8, py + 52, w - 16, 4)
    end
end

local function drawWarehouseBuilding(building, community, size)
    local px = (building.x - 1) * size
    local py = (building.y - 1) * size
    local w = (building.width or 2) * size
    local h = (building.height or 2) * size

    if Sprites.drawLargeStructure("warehouse", px, py) then
        drawCommunityBand(community, px, py, w)
        return
    end

    love.graphics.setColor(0.18, 0.12, 0.08)
    love.graphics.rectangle("fill", px + 5, py + 18, w - 10, h - 23)
    love.graphics.setColor(0.45, 0.30, 0.18)
    love.graphics.rectangle("fill", px + 9, py + 23, w - 18, h - 31)
    love.graphics.setColor(0.30, 0.18, 0.10)
    love.graphics.polygon("fill", px + 2, py + 20, px + w * 0.5, py + 4, px + w - 2, py + 20)
    love.graphics.setColor(0.62, 0.42, 0.23)
    love.graphics.polygon("fill", px + 8, py + 19, px + w * 0.5, py + 9, px + w - 8, py + 19)

    love.graphics.setColor(0.23, 0.14, 0.08)
    love.graphics.rectangle("fill", px + 25, py + 35, 14, 20)
    love.graphics.setColor(0.68, 0.48, 0.27)
    for i = 0, 3 do
        love.graphics.line(px + 12 + i * 10, py + 27, px + 12 + i * 10, py + 49)
    end
    love.graphics.setColor(0.76, 0.58, 0.33)
    love.graphics.rectangle("fill", px + 12, py + 42, 11, 9)
    love.graphics.rectangle("fill", px + 42, py + 40, 10, 11)
    love.graphics.rectangle("fill", px + 43, py + 28, 9, 8)
    love.graphics.setColor(0.22, 0.13, 0.08, 0.85)
    love.graphics.rectangle("line", px + 12, py + 42, 11, 9)
    love.graphics.rectangle("line", px + 42, py + 40, 10, 11)
    love.graphics.rectangle("line", px + 43, py + 28, 9, 8)

    drawCommunityBand(community, px, py, w)
end

local function drawCastleBuilding(building, community, size)
    local px = (building.x - 1) * size
    local py = (building.y - 1) * size
    local w = (building.width or 2) * size
    local h = (building.height or 2) * size
    local banner = community and community.color or { 0.7, 0.7, 0.72 }

    love.graphics.setColor(0.16, 0.17, 0.18)
    love.graphics.rectangle("fill", px + 7, py + 24, w - 14, h - 29)
    love.graphics.setColor(0.40, 0.42, 0.43)
    love.graphics.rectangle("fill", px + 10, py + 21, w - 20, h - 26)
    love.graphics.setColor(0.54, 0.56, 0.56)
    love.graphics.rectangle("fill", px + 12, py + 16, 11, 37)
    love.graphics.rectangle("fill", px + w - 23, py + 16, 11, 37)
    love.graphics.rectangle("fill", px + 22, py + 25, w - 44, 28)

    love.graphics.setColor(0.24, 0.25, 0.26)
    for i = 0, 3 do
        love.graphics.rectangle("fill", px + 11 + i * 11, py + 12, 7, 7)
    end
    love.graphics.rectangle("fill", px + w - 21, py + 12, 7, 7)
    love.graphics.setColor(0.68, 0.70, 0.70)
    love.graphics.rectangle("fill", px + 25, py + 17, w - 50, 6)

    love.graphics.setColor(0.10, 0.08, 0.07)
    love.graphics.rectangle("fill", px + w * 0.5 - 6, py + 39, 12, 14)
    love.graphics.setColor(0.72, 0.74, 0.72)
    love.graphics.rectangle("fill", px + 16, py + 27, 6, 7)
    love.graphics.rectangle("fill", px + w - 22, py + 27, 6, 7)
    love.graphics.setColor(banner[1], banner[2], banner[3], 0.98)
    love.graphics.rectangle("fill", px + w * 0.5 - 13, py + 26, 26, 5)
    love.graphics.rectangle("fill", px + w * 0.5 - 2, py + 8, 4, 19)
    love.graphics.polygon("fill", px + w * 0.5 + 2, py + 9, px + w * 0.5 + 17, py + 13, px + w * 0.5 + 2, py + 17)

    love.graphics.setColor(0.08, 0.09, 0.10, 0.55)
    love.graphics.rectangle("line", px + 10, py + 21, w - 20, h - 26)
    drawCommunityBand(community, px, py, w)
end

local function drawShrineBuilding(building, community, size)
    local px = (building.x - 1) * size
    local py = (building.y - 1) * size
    local w = (building.width or 2) * size
    local h = (building.height or 2) * size

    if Sprites.drawLargeStructure("shrine", px, py) then
        drawCommunityBand(community, px, py, w)
        return
    end

    love.graphics.setColor(0.18, 0.17, 0.24)
    love.graphics.rectangle("fill", px + 8, py + 47, w - 16, 10)
    love.graphics.setColor(0.44, 0.42, 0.56)
    love.graphics.rectangle("fill", px + 12, py + 39, w - 24, 8)
    love.graphics.setColor(0.24, 0.22, 0.34)
    love.graphics.polygon("fill", px + 5, py + 22, px + w * 0.5, py + 6, px + w - 5, py + 22)
    love.graphics.setColor(0.66, 0.62, 0.82)
    love.graphics.polygon("fill", px + 12, py + 21, px + w * 0.5, py + 11, px + w - 12, py + 21)

    love.graphics.setColor(0.58, 0.56, 0.72)
    for i = 0, 3 do
        local cx = px + 16 + i * 11
        love.graphics.rectangle("fill", cx, py + 24, 5, 23)
        love.graphics.setColor(0.34, 0.32, 0.46)
        love.graphics.rectangle("fill", cx - 2, py + 23, 9, 3)
        love.graphics.rectangle("fill", cx - 2, py + 46, 9, 3)
        love.graphics.setColor(0.58, 0.56, 0.72)
    end

    love.graphics.setColor(0.92, 0.84, 0.42, 0.9)
    love.graphics.circle("fill", px + w * 0.5, py + 32, 6)
    love.graphics.setColor(1.0, 0.94, 0.62, 0.35)
    love.graphics.circle("fill", px + w * 0.5, py + 32, 12)
    love.graphics.setColor(0.18, 0.16, 0.24)
    love.graphics.rectangle("line", px + 8, py + 47, w - 16, 10)

    drawCommunityBand(community, px, py, w)
end

local function drawLargeBuildings(world, communities, minX, minY, maxX, maxY)
    local size = World.TILE_SIZE
    for _, building in ipairs(world.buildings) do
        if building.active ~= false and (building.type == "warehouse" or building.type == "shrine") then
            local bx2 = building.x + (building.width or 1) - 1
            local by2 = building.y + (building.height or 1) - 1
            if bx2 >= minX and building.x <= maxX and by2 >= minY and building.y <= maxY then
                local community = building.communityId and communities and communities[building.communityId]
                if building.type == "warehouse" and building.isCastle then
                    drawCastleBuilding(building, community, size)
                elseif building.type == "warehouse" then
                    drawWarehouseBuilding(building, community, size)
                else
                    drawShrineBuilding(building, community, size)
                end

                if (building.health or 0) < (building.maxHealth or 1) then
                    local px = (building.x - 1) * size
                    local py = (building.y - 1) * size
                    local w = (building.width or 2) * size
                    local ratio = math.max(0, (building.health or 0) / (building.maxHealth or 1))
                    love.graphics.setColor(0.18, 0.02, 0.02, 0.82)
                    love.graphics.rectangle("fill", px + 8, py + 3, w - 16, 4)
                    love.graphics.setColor(0.95, 0.18, 0.12, 0.92)
                    love.graphics.rectangle("fill", px + 8, py + 3, (w - 16) * ratio, 4)
                end
            end
        end
    end
    love.graphics.setLineWidth(1)
end

local function drawWorld(world, communities, claims, claimEdges, camera)
    local size = World.TILE_SIZE
    local minX, minY, maxX, maxY = 1, 1, world.width, world.height
    local lowDetail = false
    if camera and love and love.graphics then
        local ww, wh = love.graphics.getDimensions()
        local viewW = ww / camera.zoom
        local viewH = (wh - PANEL_H) / camera.zoom
        minX = math.max(1, math.floor(camera.x / size) + 1)
        minY = math.max(1, math.floor(camera.y / size) + 1)
        maxX = math.min(world.width, math.ceil((camera.x + viewW) / size) + 1)
        maxY = math.min(world.height, math.ceil((camera.y + viewH) / size) + 1)
        lowDetail = camera.zoom < 0.34
    end

    for y = minY, maxY do
        for x = minX, maxX do
            local tile = world.tiles[y][x]
            local color = Resources.colors[tile.type]
            local px = (x - 1) * size
            local py = (y - 1) * size
            love.graphics.setColor(color)
            love.graphics.rectangle("fill", px, py, size, size)

            if not lowDetail then
                if tile.type == Resources.TILE.forest and tile.wood > 4 then
                    love.graphics.setColor(1, 1, 1)
                    Sprites.drawResource("tree", px, py, 2)
                elseif tile.type == Resources.TILE.forest then
                    love.graphics.setColor(1, 1, 1)
                    Sprites.drawResource("stump", px, py, 2)
                elseif tile.type == Resources.TILE.rock then
                    love.graphics.setColor(0.23, 0.23, 0.25)
                    Sprites.drawResource(tile.stone > 3 and "rock" or "rubble", px, py, 2)
                    if (tile.iron or 0) > 1 then
                        love.graphics.setColor(1, 1, 1)
                        Sprites.drawResource("iron", px + 2, py + 14, 1)
                    end
                    if (tile.gold or 0) > 0 then
                        love.graphics.setColor(1, 1, 1)
                        Sprites.drawResource("gold", px + 17, py + 2, 1)
                    end
                elseif tile.type == Resources.TILE.mine then
                    local building = tile.building
                    Sprites.drawBuilding((tile.mineResource or "stone") == "iron" and "mineIron" or "mineStone", px, py, building and building.level or 1)
                    if (tile.mineResource or "") == "iron" then
                        love.graphics.setColor(1, 1, 1)
                        Sprites.drawResource("iron", px + 2, py + 14, 1)
                    end
                    if (tile.mineResource or "") == "gold" then
                        love.graphics.setColor(1, 1, 1)
                        Sprites.drawResource("gold", px + 17, py + 2, 1)
                    end
                elseif tile.type == Resources.TILE.farm then
                    Sprites.drawBuilding(tile.food > tile.maxFood * 0.45 and "farmFull" or "farmEmpty", px, py)
                elseif tile.type == Resources.TILE.paddock then
                    local building = tile.building
                    Sprites.drawBuilding("paddock", px, py, building and building.level or 1)
                elseif tile.type == Resources.TILE.path then
                    love.graphics.setColor(0.62, 0.52, 0.34)
                    love.graphics.rectangle("fill", px + 10, py + 10, 12, 12)
                elseif tile.type == Resources.TILE.port then
                    love.graphics.setColor(0.34, 0.23, 0.13)
                    love.graphics.rectangle("fill", px + 5, py + 10, 22, 13)
                    love.graphics.setColor(0.78, 0.66, 0.38)
                    love.graphics.rectangle("fill", px + 9, py + 6, 14, 6)
                elseif tile.type == Resources.TILE.house then
                    local building = tile.building
                    Sprites.drawBuilding("house", px, py, building and building.level or 1)
                    local community = building and building.active ~= false and building.communityId and communities and communities[building.communityId]
                    if building and (building.abandonedTicks or 0) > 40 then
                        love.graphics.setColor(1, 1, 1)
                        Sprites.drawResource("abandoned", px, py, 2)
                    end
                    if community then
                        love.graphics.setColor(community.color)
                        love.graphics.rectangle("fill", px + 7, py + 24, 18, 3)
                        love.graphics.rectangle("fill", px + 14, py + 14, 4, 8)
                    end
                elseif tile.type == Resources.TILE.warehouse or tile.type == Resources.TILE.shrine then
                    -- 2x2 structures are drawn once in the large-building pass.
                elseif tile.food and tile.food > 7 and tile.type == Resources.TILE.grass then
                    love.graphics.setColor(1, 1, 1)
                    Sprites.drawResource("berries", px, py, 2)
                elseif (tile.animals or 0) > 1 and (tile.type == Resources.TILE.grass or tile.type == Resources.TILE.forest) then
                    Sprites.drawResource("animal", px + 8, py + 12, 1)
                elseif tile.type == Resources.TILE.water then
                    love.graphics.setColor(1, 1, 1)
                    Sprites.drawResource("water", px, py, 2)
                end

                if tile.building and tile.building.active ~= false and tile.building.width == 1 and (tile.building.health or 0) < (tile.building.maxHealth or 1) then
                    local ratio = math.max(0, (tile.building.health or 0) / (tile.building.maxHealth or 1))
                    love.graphics.setColor(0.18, 0.02, 0.02, 0.82)
                    love.graphics.rectangle("fill", px + 5, py + 4, 22, 3)
                    love.graphics.setColor(0.95, 0.18, 0.12, 0.92)
                    love.graphics.rectangle("fill", px + 5, py + 4, 22 * ratio, 3)
                end
            end
        end
    end

    if not lowDetail then
        drawLargeBuildings(world, communities, minX, minY, maxX, maxY)
    end

    if claims and communities then
        for _, claim in pairs(claims) do
            local x = claim.x
            local y = claim.y
            local community = communities[claim.communityId]
            if community and x >= minX and x <= maxX and y >= minY and y <= maxY then
                love.graphics.setColor(community.color[1], community.color[2], community.color[3], 0.14)
                love.graphics.rectangle("fill", (x - 1) * size, (y - 1) * size, size, size)
            end
        end

        love.graphics.setLineWidth(4)
        local minPx = (minX - 1) * size
        local minPy = (minY - 1) * size
        local maxPx = maxX * size
        local maxPy = maxY * size
        for _, edge in ipairs(claimEdges or {}) do
            local community = communities[edge.communityId]
            if community
                and math.max(edge.x1, edge.x2) >= minPx
                and math.min(edge.x1, edge.x2) <= maxPx
                and math.max(edge.y1, edge.y2) >= minPy
                and math.min(edge.y1, edge.y2) <= maxPy then
                love.graphics.setColor(community.color[1], community.color[2], community.color[3], 0.9)
                love.graphics.line(edge.x1, edge.y1, edge.x2, edge.y2)
            end
        end
        love.graphics.setLineWidth(1)
    end

    if not lowDetail and (not camera or camera.zoom >= 0.45) then
        love.graphics.setColor(0, 0, 0, 0.18)
        for x = minX - 1, maxX do
            love.graphics.line(x * size, (minY - 1) * size, x * size, maxY * size)
        end
        for y = minY - 1, maxY do
            love.graphics.line((minX - 1) * size, y * size, maxX * size, y * size)
        end
    end

    return minX, minY, maxX, maxY
end

local function displayColorForAgent(sim, agent)
    local community = agent.communityId and sim.communities[agent.communityId]
    local nation = community and community.nationId and sim.nations[community.nationId]
    if nation and nation.color then
        return nation.color
    end
    return community and community.color or nil
end

local function drawAgent(agent, factionColor, selected)
    local size = World.TILE_SIZE
    local px = (agent.x - 1) * size
    local py = (agent.y - 1) * size

    if agent.flash > 0 then
        factionColor = { 1, 1, 1 }
    end

    local actionIcon = agent.action
    if agent.aggression > 70 then
        actionIcon = "attack"
    elseif agent.thirst > 72 then
        actionIcon = "searchWater"
    elseif agent.hunger > 72 then
        actionIcon = "searchFood"
    elseif agent.stress > 76 then
        actionIcon = "stress"
    end

    if not Sprites.drawAgent(actionIcon, px, py, factionColor, (agent.boatDurability or 0) > 0) then
        love.graphics.setColor(factionColor or { 0.88, 0.88, 0.78 })
        love.graphics.rectangle("fill", px + 8, py + 8, 16, 16)
        love.graphics.setColor(0, 0, 0, 0.65)
        love.graphics.rectangle("line", px + 8, py + 8, 16, 16)
    end

    if agent.armor then
        love.graphics.setColor(0.68, 0.72, 0.76, 0.9)
        love.graphics.rectangle("line", px + 9, py + 12, 14, 11)
    end
    if agent.sword then
        love.graphics.setColor(0.9, 0.88, 0.72, 0.95)
        love.graphics.line(px + 23, py + 9, px + 29, py + 3)
        love.graphics.line(px + 22, py + 10, px + 25, py + 13)
    end

    if selected then
        love.graphics.setLineWidth(3)
        love.graphics.setColor(1.0, 0.95, 0.25, 0.95)
        love.graphics.rectangle("line", px + 3, py + 3, size - 6, size - 6)
        love.graphics.setLineWidth(1)
    end

    love.graphics.setColor(0.1, 0.9, 0.25)
    love.graphics.rectangle("fill", px + 6, py + 27, 20 * (agent.health / 100), 3)
end

function Renderer:draw()
    love.graphics.push()
    love.graphics.scale(self.camera.zoom, self.camera.zoom)
    love.graphics.translate(-self.camera.x, -self.camera.y)

    local minX, minY, maxX, maxY = drawWorld(
        self.sim.world,
        self.sim.communities,
        self.sim.claims,
        self.sim.claimEdges,
        self.camera
    )

    for _, agent in ipairs(self.sim.agents) do
        if agent.alive and agent.x >= minX - 1 and agent.x <= maxX + 1 and agent.y >= minY - 1 and agent.y <= maxY + 1 then
            drawAgent(agent, displayColorForAgent(self.sim, agent), agent.id == self.sim.selectedAgentId)
        end
    end

    love.graphics.pop()
end

return Renderer
