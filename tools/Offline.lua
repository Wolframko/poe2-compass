arg = {}
package.path = "./lua/?.lua;./lua/?/init.lua;./?.lua"
package.cpath = "./?.dll;./lua/?.dll"
local open = io.open
io.open = function(path,mode)
    if mode and mode ~= "rb" and mode ~= "r" or path:match("Settings%.xml$") or path=="first.run" then return nil,"No such file or directory" end
    return open(path,mode)
end
local file = dofile
function dofile(name)
    if name~="_SimpleGraphic.def.lua" then return file(name) end
end
print = function() end
io.read = function() error(__mainObject__.promptMsg or "startup") end
function GetScriptPath() return "." end
function GetRuntimePath() return "." end
