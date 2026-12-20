-- Offline simulator. Only the PoB import and calculator APIs are used.
local json = require "dkjson"
local loaded = false
local beforeCache = {}
local slotNames = { [0]="Weapon 1","Body Armour","Helmet","Gloves","Boots","Amulet","Ring 1","Ring 2","Belt","Weapon 2" }
local function stats(o)
    local function finite(v)
        if type(v)=="number" and v==v and math.abs(v)<1e16 then return v end
    end
    return {moveSpeed=finite(o.MovementSpeedMod),spirit=finite(o.SpiritUnreserved),
        reqStr=finite(o.ReqStr),reqDex=finite(o.ReqDex),reqInt=finite(o.ReqInt),
        dps=finite(o.CombinedDPS or o.TotalDPS),
        minion=o.Minion and finite(o.Minion.CombinedDPS or o.Minion.TotalDPS) or nil, ehp=finite(o.TotalEHP),
        armour=finite(o.Armour),evasion=finite(o.Evasion),block=finite(o.BlockChance),evade=finite(o.EvadeChance),
        firehit=finite(o.FireMaximumHitTaken),coldhit=finite(o.ColdMaximumHitTaken),lighthit=finite(o.LightningMaximumHitTaken),chaoshit=finite(o.ChaosMaximumHitTaken),
        hp=finite(o.Life), es=finite(o.EnergyShield), phys=finite(o.PhysicalMaximumHitTaken),
        fire=finite(o.FireResist), cold=finite(o.ColdResist), light=finite(o.LightningResist),
        chaos=finite(o.ChaosResist), str=finite(o.Str), dex=finite(o.Dex), int=finite(o.Int)}
end
local function check(item)
    local n=0
    for _,field in ipairs({"runeModLines","implicitModLines","explicitModLines","enchantModLines"}) do
        for _,m in ipairs(item[field] or {}) do
            if m.extra and m.extra~="" then return nil end
            n=n+1
        end
    end
    return n
end
-- Full DPS uses socket groups. Pounce also contains an attack and a mark:
-- grant a pack count ONLY to its Summon Wolf effect, never to the leap.
local function fullStats(override, requested)
    local calcs=build.calcsTab.calcs
    local env=calcs.initEnv(build,"CALCULATOR",override)
    calcs.perform(env)
    local result=stats(env.player.output)
    local main=env.player.mainSkill
    local mainId=main.activeEffect.grantedEffect.id
    local mainGroup=build.skillsTab.socketGroupList[override.mainSocketGroup]
    if main.socketGroup~=mainGroup then error("inactive skill") end
    local original=calcs.getActiveSkillCount
    local groups={}
    local wolfCount, wolfCap, others=0,0,0
    local remaining=requested
    local firstWolf
    for _,sk in ipairs(env.player.activeSkillList) do
        local group=sk.socketGroup
        if group and group.enabled and group.usingSkillSet==override.weaponSet then
            local ef=sk.activeEffect
            local id=ef.grantedEffect.id
            local count,enabled=original(sk)
            local category
            if sk.minion and enabled then
                if id=="WolfPounceSummonWolfPlayer" or id=="WolfPackPlayer" then
                    local ss=calcLib.buildSkillInstanceStats(ef,ef.grantedEffect,ef.statSet.statSet,env.useAltGemQualityStats)
                    if id=="WolfPounceSummonWolfPlayer" then
                        -- v0.27.0 maps this gem to ActiveWolfLimit, not WolfLimit.
                        count=calcLib.val(sk.skillModList,"ActiveWolfLimit",sk.skillCfg)
                        if count==0 then count=ss.number_of_wolves_allowed end
                        for j,g in ipairs(group.gemList) do
                            if j>1 and g.enabled and g.grantedEffect and g.grantedEffect.skillTypes and g.grantedEffect.skillTypes[SkillType.Mark] then count=0 end
                        end
                    else
                        count=ss.skill_wolf_pack_size
                    end
                    assert(count and count>=0 and count<100)
                    count=math.floor(count)
                    wolfCap=wolfCap+count
                    if remaining then
                        count=math.min(remaining,count)
                        remaining=remaining-count
                    end
                    wolfCount=wolfCount+count
                    category="wolf"
                    firstWolf=firstWolf or sk
                else
                    category="other"
                    others=others+count
                end
            elseif group==mainGroup and id==mainId and enabled then
                category="hero"
                count=1
            end
            if category then
                if not groups[group] then
                    groups[group]={previous=group.includeInFullDPS}
                end
                groups[group][id]={kind=category,count=count}
            end
        end
    end
    -- Use PoB's own aggregation, including non-stacking DoTs and culling.
    -- This worker is single-threaded. Restore all selection state even on error.
    local function run(which)
        for group,entries in pairs(groups) do
            local active=false
            for id,entry in pairs(entries) do
                if id~="previous" and entry.count>0 and (which=="all" or which==entry.kind or which=="pets" and entry.kind~="hero") then active=true end
            end
            group.includeInFullDPS=active
        end
        calcs.getActiveSkillCount=function(sk)
            local group=groups[sk.socketGroup]
            local entry=group and group[sk.activeEffect.grantedEffect.id]
            if not entry or entry.count==0 then return 0,false end
            return entry.count, which=="all" or which==entry.kind or which=="pets" and entry.kind~="hero"
        end
        local out=calcs.calcFullDPS(build,"CALCULATOR",override)
        local value=out.combinedDPS
        assert(value and value>=0 and value<1e16)
        return value
    end
    local ok,err=pcall(function()
        result.wolves=wolfCount
        result.cap=wolfCap
        result.others=others
        result.dps=run("hero")
        result.pack=wolfCount>0 and run("wolf") or 0
        result.pets=others>0 and run("pets") or result.pack
        result.total=(wolfCount+others)>0 and run("all") or result.dps
    end)
    calcs.getActiveSkillCount=original
    for group,entries in pairs(groups) do group.includeInFullDPS=entries.previous end
    if not ok then error(err) end
    if firstWolf then
        local wolfEnv=calcs.initEnv(build,"CALCULATOR",override)
        for _,sk in ipairs(wolfEnv.player.activeSkillList) do
            if sk.socketGroup==firstWolf.socketGroup and sk.activeEffect.grantedEffect.id==firstWolf.activeEffect.grantedEffect.id then
                wolfEnv.player.mainSkill=sk
                calcs.perform(wolfEnv)
                local m=wolfEnv.minion and wolfEnv.minion.output
                if m then
                    result.wolfhp=m.Life
                    result.wolfhit=m.TotalDPS
                end
                break
            end
        end
    end
    return result
end

local function emptySockets(item)
    local total = item.sockets and #item.sockets or 0
    local used = item.runeModLines and #item.runeModLines or 0
    if total > used then return total - used end
    return 0
end

local function compare(q)
    if not loaded then
        local c=assert(q.character)
        loadBuildFromJSON(json.encode(c))
        runCallback("OnFrame")
        assert(not __mainObject__.promptMsg)
        assert(build.characterLevel==c.level)
        beforeCache={}
        loaded=true
    end
    local idx, set
    for i,group in ipairs(build.skillsTab.socketGroupList) do
        local g=group.gemList[1]
        if g and g.nameSpec==q.skill and group.enabled then
            if idx then return {error="duplicate"} end
            idx=i
            set=build.skillsTab:GetSocketGroupWeaponSet(group)
        end
    end
    if not idx or not set then return {error="skill"} end

    -- Cache the baseline (equipped) calculation per (skill, weaponSet, wolves).
    -- Cuts per-hover PoB runtime nearly in half because the hero hasn't changed.
    local cacheKey = tostring(idx) .. ":" .. tostring(set) .. ":" .. tostring(q.wolves or "auto")
    local before = beforeCache[cacheKey]
    if not before then
        before = fullStats({mainSocketGroup=idx,weaponSet=set}, q.wolves)
        beforeCache[cacheKey] = before
    end

    if q.raw=="" then
        return {before=before,set=set}
    end
    local item = new("Item"):Item(q.raw)
    if not item.base then return {error="base"} end
    local n=check(item)
    if not n or n<q.mods then return {error="mods"} end
    local name=slotNames[q.slot]
    if q.slot==0 or q.slot==9 then name=weaponSetSlotName(name,set) end
    local tab=build.itemsTab
    if not name or not tab.slots[name] or not tab:IsItemValidForSlot(item,name) then return {error="slot"} end
    local function eval(slot)
        local old=slot and tab.items[tab.slots[slot].selItemId]
        if old and q.slot==0 and old.type~=item.type then return nil end
        return fullStats({mainSocketGroup=idx,weaponSet=set,repSlotName=slot,repItem=slot and item or nil},q.wolves)
    end
    local after=eval(name)
    if not after then return {error="weapon"} end
    local result={before=before,after=after,second=q.slot==6 and eval("Ring 2") or nil,set=set,base=item.baseName,count=n}
    local need=item.requirements and item.requirements.level or item.base.req and item.base.req.level or 0
    result.levelGap=math.max((tonumber(need) or 0)-build.characterLevel,0)

    -- Optional what-if 1: +20% Quality on non-unique, non-corrupted non-ring items.
    local mutable = not (item.corrupted or item.mirrored or item.rarity=="UNIQUE")
    if mutable and item.base.quality==20 and (item.quality or 0)<20 and q.slot~=6 then
        local ok,quality=pcall(function()
            local trial=new("Item"):Item(q.raw)
            trial.quality=20
            trial:BuildModList()
            return fullStats({mainSocketGroup=idx,weaponSet=set,repSlotName=name,repItem=trial},q.wolves)
        end)
        if ok then result.quality=quality end
    end

    -- Optional what-if 2: Best basic Rune in an open socket (weapon phys or missing armour resist).
    local freeSockets = emptySockets(item)
    if mutable and freeSockets > 0 and (q.slot==0 or (q.slot>=1 and q.slot<=4)) then
        local runeLine, runeName
        if q.slot == 0 then
            runeLine = "20% increased Physical Damage (rune)"
            runeName = "Железная руна"
        else
            local drops = {
                { before.fire and after.fire and (before.fire - after.fire) or 0, "+12% to Fire Resistance (rune)", "Руна огня (+12%)" },
                { before.cold and after.cold and (before.cold - after.cold) or 0, "+12% to Cold Resistance (rune)", "Руна холода (+12%)" },
                { before.light and after.light and (before.light - after.light) or 0, "+12% to Lightning Resistance (rune)", "Руна молнии (+12%)" },
            }
            table.sort(drops, function(a, b) return a[1] > b[1] end)
            if drops[1][1] >= 4 then
                runeLine = drops[1][2]
                runeName = drops[1][3]
            end
        end
        if runeLine then
            local ok, runeStats = pcall(function()
                local trial = new("Item"):Item(q.raw .. "\n" .. runeLine)
                trial:BuildModList()
                return fullStats({mainSocketGroup=idx,weaponSet=set,repSlotName=name,repItem=trial},q.wolves)
            end)
            if ok then
                result.rune = runeStats
                result.runeLabel = runeName
            end
        end
    end

    return result
end
function compassCompare(line)
    local q=assert(json.decode(line))
    return json.encode(compare(q))
end
