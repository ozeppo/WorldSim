local Simulation = require("src.simulation")
local Sprites = require("src.ui.sprites")
local Renderer = require("src.ui.renderer")
local UI = require("src.ui.ui")
local Config = require("src.config")

local sim
local renderer
local ui
local config
local paused = false
local speed = 1
local SIM_FRAME_BUDGET_MS = 5.5
local SIM_AGENT_BATCH = 18

local function newSimulation()
    return Simulation.new({
        width = config.map.width,
        height = config.map.height,
        initialAgents = config.simulation.initialAgents,
        populationCap = config.simulation.populationCap,
        tickStep = config.simulation.tickStep,
        agentProductivity = config.simulation.agentProductivity,
        diseaseEnabled = config.simulation.diseaseEnabled,
        economyEnabled = config.simulation.economyEnabled,
        seed = config.map.seed or (os.time() % 100000),
        world = {
            continents = config.map.continents,
            continentScale = config.map.continentScale,
            archipelagos = config.map.archipelagos,
            shallowWaterDepth = config.map.shallowWaterDepth,
            rivers = config.map.rivers,
            lakes = config.map.lakes,
            resources = config.resources
        }
    })
end

function love.load()
    love.window.setTitle("Emergent World Simulation")
    love.window.setMode(1180, 760, { resizable = true, minwidth = 860, minheight = 560 })
    love.graphics.setDefaultFilter("nearest", "nearest")
    Sprites.load()
    config = Config.load("simulation_config.json")

    sim = newSimulation()
    renderer = Renderer.new(sim)
    renderer:centerCamera()
    ui = UI.new(sim)
end

function love.update(dt)
    renderer:updateCamera(dt)
    if not paused then
        sim:update(dt * speed, {
            frameBudgetMs = SIM_FRAME_BUDGET_MS,
            maxSteps = speed >= 4 and 2 or 1,
            yieldEvery = SIM_AGENT_BATCH
        })
    end
    ui:update(dt)
end

function love.draw()
    renderer:draw()
    ui:draw(paused, speed)
end

function love.keypressed(key)
    if key == "s" and (love.keyboard.isDown("lctrl") or love.keyboard.isDown("rctrl") or love.keyboard.isDown("lgui") or love.keyboard.isDown("rgui")) then
        if ui then
            ui:saveSimulation()
        end
    elseif key == "space" then
        paused = not paused
    elseif key == "=" or key == "+" then
        speed = math.min(8, speed * 2)
    elseif key == "-" then
        speed = math.max(0.25, speed / 2)
    elseif key == "r" then
        config.map.seed = os.time() % 100000
        sim = newSimulation()
        renderer:setSimulation(sim)
        ui = UI.new(sim)
    elseif key == "tab" then
        ui:nextTab()
    elseif key == "home" then
        renderer:centerCamera()
    end
end

function love.wheelmoved(_, y)
    if y ~= 0 then
        local mx, my = love.mouse.getPosition()
        renderer:zoomAt(y, mx, my)
    end
end

function love.mousepressed(x, y, button)
    if not ui:mousepressed(x, y, button) then
        local selection = renderer:mousepressed(x, y, button)
        ui:onWorldSelection(selection)
    end
end

function love.mousereleased(x, y, button)
    renderer:mousereleased(x, y, button)
end

function love.mousemoved(x, y, dx, dy)
    renderer:mousemoved(x, y, dx, dy)
end

function love.resize()
    if renderer then
        renderer:clampCamera()
    end
end
