-- Local PoB 2 add-on. Runs once per user request, inside the portable planner.
-- Keep OAuth, redirects, validation and API rate limiting in the stock import tab.
local job = os.getenv("COMPASS_POB_EXPORT")
if not job or not job:match("^%d+%-%d+$") then return end
local dir = "compass-" .. job .. "/"
local json = require("dkjson")
local silent = os.getenv("COMPASS_POB_SILENT")=="1"
local phase, deadline = "startup", os.time() + 105
local function write(file, body)
    local f = assert(io.open(dir .. file, "wb"))
    assert(f:write(body))
    assert(f:close())
end
local function read(file)
    local f = io.open(dir .. file, "rb")
    if not f then return end
    local text = f:read("*a")
    f:close()
    return text
end
local function state(value)
    phase = value
    write("state", value)
end
local function finish(value)
    state(value)
    main.onFrameFuncs.CompassExport = nil
    Exit()
end

-- Export only inventory, character summary, equipped skills and passive node IDs.
-- Do not apply imported data to the open build or use the build save controls.
local function export(c)
    local p = c.passives or {}
    local out = {name=c.name, class=c.class, level=c.level, league=c.league,
        equipment={}, skills={}, nodes={}}
    for _,id in ipairs(p.hashes or {}) do table.insert(out.nodes,id) end
    for _,set in pairs(p.specialisations or {}) do
        for _,id in ipairs(set) do table.insert(out.nodes,id) end
    end
    for _,skill in ipairs(c.skills or {}) do
        local group={name=skill.baseType or skill.typeLine, supports={}}
        for _,g in ipairs(skill.socketedItems or {}) do
            table.insert(group.supports, g.baseType or g.typeLine)
        end
        table.insert(out.skills,group)
    end
    for _,item in ipairs(c.equipment or {}) do
        if item.inventoryId ~= "Flask" then
            local x={properties={},inventoryId=item.inventoryId,name=item.name,typeLine=item.typeLine,
                baseType=item.baseType,frameType=item.frameType,corrupted=item.corrupted,duplicated=item.duplicated}
            for _,prop in ipairs(item.properties or {}) do
                if prop.name and prop.values and prop.values[1] then
                    table.insert(x.properties,{name=escapeGGGString(prop.name),values=prop.values})
                end
            end
            for _,k in ipairs({"runeMods","implicitMods","explicitMods","enchantMods","fracturedMods","craftedMods","desecratedMods"}) do
                if item[k] then
                    x[k]={}
                    for _,m in ipairs(item[k]) do
                        local line=type(m)=="table" and m.description or m
                        if type(line)=="string" then table.insert(x[k],escapeGGGString(line)) end
                    end
                end
            end
            table.insert(out.equipment,x)
        end
    end
    -- Same response as the visible gear, scoped to PoB's offline build importer.
    -- No account, backpack, credentials or character metadata.
    out.simulation = {name=c.name, class=c.class, level=c.level, league=c.league,
        equipment=c.equipment, skills=c.skills, passives=c.passives, jewels=c.jewels or {}}
    write("character.json",json.encode(out))
    state("saved")
end

local function download(tab,index)
    tab.controls.charSelect.selIndex=index
    state("character")
    tab:DownloadCharacter(function(c)
        if not pcall(export,c) then state("invalid") end
    end)
end
local function choose(tab)
    tab:BuildCharacterList(nil)
    local pick, list = read("target"), {}
    local selected
    for i,entry in ipairs(tab.controls.charSelect.list) do
        local c=entry.char
        list[i]={name=c.name,level=c.level,class=c.class,league=c.league}
        if c.name==pick or (not pick and tab.lastCharacterHash and common.sha1(c.name)==tab.lastCharacterHash) then
            selected=i
        end
    end
    if #list==0 then return finish("empty") end
    if pick~="*" and (selected or (not pick and #list==1)) then return download(tab,selected or 1) end
    if silent then return finish("missing") end
    write("list.json",json.encode(list))
    state("choose")
    deadline=os.time()+150
end
local lastTick = 0
local function tick()
    if GetTime()<lastTick+100 then return end
    lastTick=GetTime()
    if read("cancel") then return finish("cancelled") end
    if os.time()>deadline then return finish("timeout") end
    if phase=="saved" then return finish("done") end
    if phase=="invalid" then return finish("invalid") end
    if main.mode~="BUILD" then main:SetMode("BUILD",false,"Unnamed build"); return end
    local tab=main.modes.BUILD.importTab
    if not tab then return end
    local mode=tab.charImportMode
    if phase=="startup" then
        -- A refresh triggered by the normal import tab may still be pending.
        for _,s in pairs(launch.subScripts) do if s.type=="DOWNLOAD" then return end end
        if silent and read("logout") then
            tab.controls.logoutApiButton.onClick()
            return finish(tab.charImportMode=="AUTHENTICATION" and "signedout" or "invalid")
        end
        if mode=="AUTHENTICATION" then
            if silent then return finish("auth") end
            state("browser")
            tab.controls.authenticateButton.onClick()
        elseif mode=="GETACCOUNTNAME" then
            state("list")
            tab:DownloadCharacterList()
        elseif mode=="SELECTCHAR" then choose(tab) end
    elseif phase=="browser" or phase=="list" then
        if mode=="SELECTCHAR" then return choose(tab) end
        if mode=="DOWNLOADCHARLIST" then
            if phase~="list" then state("list") end
            return
        end
        if phase=="browser" and mode=="AUTHENTICATION" and type(tab.charImportStatus)=="function" then return end
        if mode=="AUTHENTICATION" then return finish("auth") end
        if type(tab.charImportStatus)=="function" then return finish("rate") end
        if tostring(tab.charImportStatus):find("no characters",1,true) then return finish("empty") end
        return finish("network")
    elseif phase=="choose" then
        local index=tonumber(read("select") or "")
        if index and tab.controls.charSelect.list[index] then download(tab,index) end
    elseif phase=="character" and mode~="IMPORTING" then
        if mode=="AUTHENTICATION" then return finish("auth") end
        finish(type(tab.charImportStatus)=="function" and "rate" or "network")
    end
end
main.onFrameFuncs.CompassExport=function()
    if not pcall(tick) then
        main.onFrameFuncs.CompassExport=nil
        pcall(state,"invalid")
        Exit()
    end
end
